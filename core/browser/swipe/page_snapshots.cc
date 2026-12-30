#include "fiber/browser/swipe/page_snapshots.h"

#include <iterator>
#include <optional>
#include <utility>

#include "base/containers/lru_cache.h"
#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/no_destructor.h"
#include "base/task/bind_post_task.h"
#include "base/task/thread_pool.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/navigation_entry.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_user_data.h"
#include "fiber/browser/column/page_pictures.h"
#include "third_party/skia/include/core/SkPixmap.h"
#include "third_party/skia/include/core/SkRect.h"
#include "ui/gfx/codec/jpeg_codec.h"

namespace fiber {

namespace {

// What the snapshots may take, all tabs together: some 60 of pages that fill a
// 5K display.
constexpr size_t kBudgetBytes = 64 * 1024 * 1024;
constexpr int kQuality = 85;

constexpr int kStrips = 8;
// A multiple of the height of JPEG's blocks, or there'd be seams.
constexpr int kStripMultiple = 16;

// Null if it can't be.
scoped_refptr<PageSnapshot> Compress(const SkBitmap& picture,
                                     const gfx::Size& page) {
  auto snapshot = base::MakeRefCounted<PageSnapshot>();
  snapshot->page = page;
  snapshot->pixel_height = picture.height();
  snapshot->strip_height =
      (picture.height() / kStrips / kStripMultiple + 1) * kStripMultiple;
  for (int top = 0; top < picture.height(); top += snapshot->strip_height) {
    SkPixmap strip;
    std::optional<std::vector<uint8_t>> jpeg;
    if (picture.pixmap().extractSubset(
            &strip, SkIRect::MakeXYWH(0, top, picture.width(),
                                      snapshot->strip_height))) {
      jpeg = gfx::JPEGCodec::Encode(strip, kQuality);
    }
    if (!jpeg) {
      return nullptr;
    }
    snapshot->strips.push_back(*std::move(jpeg));
  }
  snapshot->blur = Soften(picture);
  return snapshot;
}

// Snapshots by navigation entry (their IDs are unique across tabs), the most
// recently taken first.
class SnapshotStore {
 public:
  SnapshotStore() : snapshots_(Snapshots::NO_AUTO_EVICT) {}

  // `tab` is whose it is, for Forget().
  void Put(int entry_id,
           const void* tab,
           scoped_refptr<const PageSnapshot> snapshot) {
    if (auto it = snapshots_.Peek(entry_id); it != snapshots_.end()) {
      Erase(it);
    }
    bytes_ += snapshot->bytes();
    snapshots_.Put(entry_id, Kept{tab, std::move(snapshot)});
    while (bytes_ > kBudgetBytes && snapshots_.size() > 1) {
      Erase(std::prev(snapshots_.end()));
    }
  }

  scoped_refptr<const PageSnapshot> Get(int entry_id) {
    auto it = snapshots_.Peek(entry_id);
    return it == snapshots_.end() ? nullptr : it->second.snapshot;
  }

  void Forget(const void* tab) {
    for (auto it = snapshots_.begin(); it != snapshots_.end();) {
      it = it->second.tab == tab ? Erase(it) : std::next(it);
    }
  }

 private:
  struct Kept {
    raw_ptr<const void> tab;
    scoped_refptr<const PageSnapshot> snapshot;
  };
  using Snapshots = base::LRUCache<int, Kept>;

  Snapshots::iterator Erase(Snapshots::iterator it) {
    bytes_ -= it->second.snapshot->bytes();
    return snapshots_.Erase(it);
  }

  Snapshots snapshots_;
  size_t bytes_ = 0;
};

SnapshotStore& Store() {
  static base::NoDestructor<SnapshotStore> store;
  return *store;
}

// Has a tab's snapshots go with it.
class TabSnapshots : public content::WebContentsUserData<TabSnapshots> {
 public:
  ~TabSnapshots() override { Store().Forget(this); }

  void DidCopy(int entry_id,
               const gfx::Size& page,
               base::OnceClosure done,
               const content::CopyFromSurfaceResult& result) {
    if (!result.has_value() || result->bitmap.drawsNothing()) {
      return;
    }
    SkBitmap picture = result->bitmap;
    picture.setImmutable();
    base::ThreadPool::PostTaskAndReplyWithResult(
        FROM_HERE, {base::TaskPriority::USER_VISIBLE},
        base::BindOnce(&Compress, picture, page),
        base::BindOnce(&TabSnapshots::DidCompress, weak_factory_.GetWeakPtr(),
                       entry_id, std::move(done)));
  }

  base::WeakPtr<TabSnapshots> GetWeakPtr() {
    return weak_factory_.GetWeakPtr();
  }

 private:
  friend WebContentsUserData;

  explicit TabSnapshots(content::WebContents* contents)
      : WebContentsUserData(*contents) {}

  void DidCompress(int entry_id,
                   base::OnceClosure done,
                   scoped_refptr<PageSnapshot> snapshot) {
    if (snapshot) {
      Store().Put(entry_id, this, std::move(snapshot));
      std::move(done).Run();
    }
  }

  base::WeakPtrFactory<TabSnapshots> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(TabSnapshots);

}  // namespace

PageSnapshot::PageSnapshot() = default;

PageSnapshot::~PageSnapshot() = default;

size_t PageSnapshot::bytes() const {
  size_t bytes = blur.computeByteSize();
  for (const std::vector<uint8_t>& strip : strips) {
    bytes += strip.size();
  }
  return bytes;
}

void CapturePageSnapshot(content::WebContents* web_contents,
                         base::OnceClosure done) {
  content::NavigationEntry* entry =
      web_contents->GetController().GetLastCommittedEntry();
  content::RenderWidgetHostView* view = web_contents->GetRenderWidgetHostView();
  if (!entry || !view || !view->IsSurfaceAvailableForCopy()) {
    return;
  }
  TabSnapshots::CreateForWebContents(web_contents);
  // The whole page, at the display's resolution.
  view->CopyFromSurface(
      /*src_rect=*/gfx::Rect(), /*output_size=*/gfx::Size(), base::TimeDelta(),
      base::BindPostTaskToCurrentDefault(base::BindOnce(
          &TabSnapshots::DidCopy,
          TabSnapshots::FromWebContents(web_contents)->GetWeakPtr(),
          entry->GetUniqueID(), view->GetViewBounds().size(),
          std::move(done))));
}

scoped_refptr<const PageSnapshot> PageSnapshotAtOffset(
    content::WebContents* web_contents,
    int offset) {
  content::NavigationEntry* entry =
      web_contents->GetController().GetEntryAtOffset(offset);
  return entry ? Store().Get(entry->GetUniqueID()) : nullptr;
}

}  // namespace fiber
