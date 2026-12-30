#ifndef FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_
#define FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_

#include <cstdint>
#include <vector>

#include "base/functional/callback_forward.h"
#include "base/memory/ref_counted.h"
#include "base/memory/scoped_refptr.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/geometry/size.h"

namespace content {
class WebContents;
}

// Snapshots of pages as the user left them, so a history swipe can show the
// page it's going to before that page draws. Keyed by navigation entry, and
// gone with their tab.
namespace fiber {

// Compressed: a page that fills a 5K display is 59 MB once it can be drawn.
struct PageSnapshot : base::RefCountedThreadSafe<PageSnapshot> {
  PageSnapshot();

  size_t bytes() const;

  // JPEGs of it from its top down, for as many threads to decompress at once.
  // Each is `strip_height` pixels high but the last, of `pixel_height`.
  std::vector<std::vector<uint8_t>> strips;
  int strip_height = 0;
  int pixel_height = 0;
  // For until those are.
  SkBitmap blur;
  // How large the page was laid out.
  gfx::Size page;

 private:
  friend class base::RefCountedThreadSafe<PageSnapshot>;
  ~PageSnapshot();
};

// Snapshots `web_contents`' page as it is now, for its current entry, and runs
// `done` once that's there to be shown. Called as a navigation away from it
// starts.
void CapturePageSnapshot(content::WebContents* web_contents,
                         base::OnceClosure done);

// The snapshot of `web_contents`' entry `offset` entries back (negative) or
// forward from the current one, or null if there's none.
scoped_refptr<const PageSnapshot> PageSnapshotAtOffset(
    content::WebContents* web_contents,
    int offset);

}  // namespace fiber

#endif  // FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_
