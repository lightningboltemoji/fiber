#include "fiber/browser/swipe/page_snapshots.h"

#include "base/containers/lru_cache.h"
#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/task/bind_post_task.h"
#include "base/task/sequenced_task_runner.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/navigation_entry.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/render_view_host.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "third_party/skia/include/core/SkBitmap.h"

namespace fiber {

namespace {

// What the snapshots may take, all tabs together: about 7 of a page that fills
// a 14-inch MacBook Pro's screen (3024 × 1964 pixels, 4 bytes each).
constexpr size_t kBudgetBytes = 160 * 1024 * 1024;

// Snapshots by navigation entry (their IDs are unique across tabs), the most
// recently taken first.
class SnapshotStore {
 public:
  SnapshotStore() : snapshots_(base::LRUCache<int, SkBitmap>::NO_AUTO_EVICT) {}

  void Put(int entry_id, const SkBitmap& snapshot) {
    if (auto it = snapshots_.Peek(entry_id); it != snapshots_.end()) {
      bytes_ -= it->second.computeByteSize();
      snapshots_.Erase(it);
    }
    bytes_ += snapshot.computeByteSize();
    snapshots_.Put(entry_id, snapshot);
    while (bytes_ > kBudgetBytes && snapshots_.size() > 1) {
      auto oldest = snapshots_.rbegin();
      bytes_ -= oldest->second.computeByteSize();
      snapshots_.Erase(oldest);
    }
  }

  SkBitmap Get(int entry_id) {
    auto it = snapshots_.Peek(entry_id);
    return it == snapshots_.end() ? SkBitmap() : it->second;
  }

 private:
  base::LRUCache<int, SkBitmap> snapshots_;
  size_t bytes_ = 0;
};

SnapshotStore& Store() {
  static base::NoDestructor<SnapshotStore> store;
  return *store;
}

}  // namespace

void CapturePageSnapshot(content::WebContents* web_contents) {
  content::NavigationEntry* entry =
      web_contents->GetController().GetLastCommittedEntry();
  content::RenderWidgetHostView* view = web_contents->GetRenderWidgetHostView();
  if (!entry || !view || !view->IsSurfaceAvailableForCopy()) {
    return;
  }
  int entry_id = entry->GetUniqueID();
  // The whole page, at the display's resolution.
  view->CopyFromSurface(
      /*src_rect=*/gfx::Rect(), /*output_size=*/gfx::Size(), base::TimeDelta(),
      base::BindPostTask(
          base::SequencedTaskRunner::GetCurrentDefault(),
          base::BindOnce(
              [](int entry_id, const content::CopyFromSurfaceResult& result) {
                if (!result.has_value() || result->bitmap.drawsNothing()) {
                  return;
                }
                SkBitmap bitmap = result->bitmap;
                // To be drawn without a copy.
                bitmap.setImmutable();
                Store().Put(entry_id, bitmap);
              },
              entry_id)));
}

SkBitmap PageSnapshotAtOffset(content::WebContents* web_contents, int offset) {
  content::NavigationEntry* entry =
      web_contents->GetController().GetEntryAtOffset(offset);
  return entry ? Store().Get(entry->GetUniqueID()) : SkBitmap();
}

}  // namespace fiber
