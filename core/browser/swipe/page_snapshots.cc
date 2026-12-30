#include "fiber/browser/swipe/page_snapshots.h"

#include <algorithm>
#include <array>
#include <cstdint>
#include <optional>
#include <utility>
#include <vector>

#include "base/barrier_callback.h"
#include "base/containers/lru_cache.h"
#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/ref_counted.h"
#include "base/memory/scoped_refptr.h"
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

// What the compressed ones may take, all tabs together: some 60 of pages that
// fill a 5K display, which are 59 MB each once they can be drawn.
constexpr size_t kBudgetBytes = 64 * 1024 * 1024;
constexpr int kQuality = 85;

// Each is compressed in strips, for as many threads to decompress at once: a
// 5K one is there in 3 ms, not 15.
constexpr int kStrips = 8;
// A multiple of the height of JPEG's blocks, or there'd be seams.
constexpr int kStripMultiple = 16;

struct Compressed : base::RefCountedThreadSafe<Compressed> {
  int width = 0;
  int height = 0;
  // Of each strip but the last.
  int strip_height = 0;
  std::vector<std::vector<uint8_t>> strips;
  // Of the whole page.
  SkBitmap blur;

  size_t bytes() const {
    size_t bytes = blur.computeByteSize();
    for (const std::vector<uint8_t>& strip : strips) {
      bytes += strip.size();
    }
    return bytes;
  }

 private:
  friend class base::RefCountedThreadSafe<Compressed>;
  ~Compressed() = default;
};

// Null if it can't be.
scoped_refptr<Compressed> Compress(const SkBitmap& picture) {
  auto compressed = base::MakeRefCounted<Compressed>();
  compressed->width = picture.width();
  compressed->height = picture.height();
  compressed->strip_height =
      (picture.height() / kStrips / kStripMultiple + 1) * kStripMultiple;
  for (int top = 0; top < picture.height(); top += compressed->strip_height) {
    SkPixmap strip;
    std::optional<std::vector<uint8_t>> jpeg;
    if (picture.pixmap().extractSubset(
            &strip, SkIRect::MakeXYWH(0, top, picture.width(),
                                      compressed->strip_height))) {
      jpeg = gfx::JPEGCodec::Encode(strip, kQuality);
    }
    if (!jpeg) {
      return nullptr;
    }
    compressed->strips.push_back(*std::move(jpeg));
  }
  compressed->blur = Soften(picture);
  return compressed;
}

// Into its place in `picture`. Returns whether it could.
bool DecompressStrip(scoped_refptr<Compressed> compressed,
                     size_t strip,
                     SkBitmap picture) {
  const int top = static_cast<int>(strip) * compressed->strip_height;
  const SkBitmap pixels = gfx::JPEGCodec::Decode(compressed->strips[strip]);
  return pixels.width() == picture.width() &&
         pixels.height() ==
             std::min(compressed->strip_height, picture.height() - top) &&
         picture.writePixels(pixels.pixmap(), 0, top);
}

// Runs `done` later, with one that draws nothing if it can't be.
void Decompress(scoped_refptr<Compressed> compressed,
                base::OnceCallback<void(SkBitmap)> done) {
  SkBitmap picture;
  if (!picture.tryAllocN32Pixels(compressed->width, compressed->height,
                                 /*isOpaque=*/true)) {
    std::move(done).Run(SkBitmap());
    return;
  }
  const size_t strips = compressed->strips.size();
  const auto did_strip = base::BarrierCallback<bool>(
      strips, base::BindPostTaskToCurrentDefault(base::BindOnce(
                  [](SkBitmap picture, base::OnceCallback<void(SkBitmap)> done,
                     std::vector<bool> did) {
                    // To be drawn without a copy.
                    picture.setImmutable();
                    std::move(done).Run(std::ranges::contains(did, false)
                                            ? SkBitmap()
                                            : picture);
                  },
                  picture, std::move(done))));
  for (size_t strip = 0; strip < strips; ++strip) {
    base::ThreadPool::PostTask(
        FROM_HERE, {base::TaskPriority::USER_BLOCKING},
        base::BindOnce(&DecompressStrip, compressed, strip, picture)
            .Then(did_strip));
  }
}

// Of tens of megabytes, which takes a while.
void Free(SkBitmap picture) {
  base::ThreadPool::PostTask(
      FROM_HERE, {base::TaskPriority::BEST_EFFORT},
      base::BindOnce([](SkBitmap) {}, std::move(picture)));
}

// Snapshots by navigation entry (their IDs are unique across tabs), the most
// recently taken first.
class SnapshotStore {
 public:
  SnapshotStore() : snapshots_(Snapshots::NO_AUTO_EVICT) {}

  // `entry_id`'s is about to be Put(), and may be the next to be shown.
  void WillLeave(int entry_id) { leaving_ = entry_id; }

  // `tab` is whose it is, for Forget().
  void Put(int entry_id,
           const void* tab,
           const SkBitmap& picture,
           const gfx::Size& page) {
    if (auto it = snapshots_.Peek(entry_id); it != snapshots_.end()) {
      Erase(it);
    }
    const int taken = ++last_taken_;
    snapshots_.Put(
        entry_id,
        Snapshot{.tab = tab, .taken = taken, .picture = picture, .page = page});
    base::ThreadPool::PostTaskAndReplyWithResult(
        FROM_HERE, {base::TaskPriority::USER_VISIBLE},
        base::BindOnce(&Compress, picture),
        base::BindOnce(&SnapshotStore::DidCompress, base::Unretained(this),
                       entry_id, taken));
  }

  // Has these ready to be drawn, and no others. 0 is none.
  void Ready(const std::array<int, 2>& entry_ids) {
    near_ = entry_ids;
    leaving_ = 0;
    for (auto& [entry_id, snapshot] : snapshots_) {
      LetGo(entry_id, snapshot);
    }
    for (int entry_id : near_) {
      if (auto it = snapshots_.Peek(entry_id); it != snapshots_.end()) {
        Sharpen(entry_id, it->second);
      }
    }
  }

  PageSnapshot Get(int entry_id,
                   base::OnceCallback<void(const PageSnapshot&)> sharpen) {
    auto it = snapshots_.Peek(entry_id);
    if (it == snapshots_.end()) {
      return {};
    }
    Snapshot& snapshot = it->second;
    if (!snapshot.picture.drawsNothing()) {
      return {snapshot.picture, snapshot.page};
    }
    snapshot.sharpen = std::move(sharpen);
    Sharpen(entry_id, snapshot);
    return {snapshot.compressed->blur, snapshot.page};
  }

  void Forget(const void* tab) {
    for (auto it = snapshots_.begin(); it != snapshots_.end();) {
      it = it->second.tab == tab ? Erase(it) : std::next(it);
    }
  }

 private:
  struct Snapshot {
    raw_ptr<const void> tab;
    // Which one it is, for what's being done with it on other threads.
    int taken = 0;
    // Until there's `compressed`, and while it's ready to be drawn.
    SkBitmap picture;
    gfx::Size page;
    scoped_refptr<Compressed> compressed;
    bool is_decompressing = false;
    base::OnceCallback<void(const PageSnapshot&)> sharpen;
  };
  using Snapshots = base::LRUCache<int, Snapshot>;

  bool IsNear(int entry_id) const {
    return entry_id == leaving_ || std::ranges::contains(near_, entry_id);
  }

  Snapshots::iterator Erase(Snapshots::iterator it) {
    if (it->second.compressed) {
      bytes_ -= it->second.compressed->bytes();
    }
    Free(std::move(it->second.picture));
    return snapshots_.Erase(it);
  }

  void LetGo(int entry_id, Snapshot& snapshot) {
    if (snapshot.compressed && !snapshot.picture.drawsNothing() &&
        !IsNear(entry_id)) {
      Free(std::exchange(snapshot.picture, SkBitmap()));
    }
  }

  void Sharpen(int entry_id, Snapshot& snapshot) {
    if (snapshot.picture.drawsNothing() &&
        !std::exchange(snapshot.is_decompressing, true)) {
      Decompress(
          snapshot.compressed,
          base::BindOnce(&SnapshotStore::DidDecompress, base::Unretained(this),
                         entry_id, snapshot.taken));
    }
  }

  void DidCompress(int entry_id,
                   int taken,
                   scoped_refptr<Compressed> compressed) {
    auto it = snapshots_.Peek(entry_id);
    if (it == snapshots_.end() || it->second.taken != taken) {
      return;
    }
    if (!compressed) {
      Erase(it);
      return;
    }
    bytes_ += compressed->bytes();
    it->second.compressed = std::move(compressed);
    LetGo(entry_id, it->second);
    while (bytes_ > kBudgetBytes && snapshots_.size() > 1) {
      Erase(std::prev(snapshots_.end()));
    }
  }

  void DidDecompress(int entry_id, int taken, SkBitmap picture) {
    auto it = snapshots_.Peek(entry_id);
    if (it == snapshots_.end() || it->second.taken != taken) {
      return;
    }
    Snapshot& snapshot = it->second;
    snapshot.is_decompressing = false;
    if (picture.drawsNothing()) {
      return;
    }
    snapshot.picture = picture;
    auto sharpen = std::move(snapshot.sharpen);
    const gfx::Size page = snapshot.page;
    LetGo(entry_id, snapshot);
    if (sharpen) {
      std::move(sharpen).Run({picture, page});
    }
  }

  Snapshots snapshots_;
  std::array<int, 2> near_ = {};
  int leaving_ = 0;
  int last_taken_ = 0;
  // What the compressed ones take.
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
               const content::CopyFromSurfaceResult& result) {
    if (!result.has_value() || result->bitmap.drawsNothing()) {
      return;
    }
    SkBitmap picture = result->bitmap;
    // It is, though it doesn't say so, and would be converted to be drawn.
    picture.setAlphaType(kOpaque_SkAlphaType);
    picture.setImmutable();
    Store().Put(entry_id, this, picture, page);
  }

  base::WeakPtr<TabSnapshots> GetWeakPtr() {
    return weak_factory_.GetWeakPtr();
  }

 private:
  friend WebContentsUserData;

  explicit TabSnapshots(content::WebContents* contents)
      : WebContentsUserData(*contents) {}

  base::WeakPtrFactory<TabSnapshots> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(TabSnapshots);

// 0 if there's no such entry.
int EntryIdAt(content::WebContents* web_contents, int offset) {
  content::NavigationEntry* entry =
      web_contents->GetController().GetEntryAtOffset(offset);
  return entry ? entry->GetUniqueID() : 0;
}

}  // namespace

void CapturePageSnapshot(content::WebContents* web_contents) {
  content::NavigationEntry* entry =
      web_contents->GetController().GetLastCommittedEntry();
  content::RenderWidgetHostView* view = web_contents->GetRenderWidgetHostView();
  if (!entry || !view || !view->IsSurfaceAvailableForCopy()) {
    return;
  }
  const int entry_id = entry->GetUniqueID();
  Store().WillLeave(entry_id);
  TabSnapshots::CreateForWebContents(web_contents);
  // The whole page, at the display's resolution.
  view->CopyFromSurface(
      /*src_rect=*/gfx::Rect(), /*output_size=*/gfx::Size(), base::TimeDelta(),
      base::BindPostTaskToCurrentDefault(base::BindOnce(
          &TabSnapshots::DidCopy,
          TabSnapshots::FromWebContents(web_contents)->GetWeakPtr(), entry_id,
          view->GetViewBounds().size())));
}

void ReadyPageSnapshots(content::WebContents* web_contents) {
  Store().Ready({EntryIdAt(web_contents, -1), EntryIdAt(web_contents, 1)});
}

PageSnapshot PageSnapshotAtOffset(
    content::WebContents* web_contents,
    int offset,
    base::OnceCallback<void(const PageSnapshot&)> sharpen) {
  return Store().Get(EntryIdAt(web_contents, offset), std::move(sharpen));
}

}  // namespace fiber
