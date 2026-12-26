#ifndef FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_
#define FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_

#include "third_party/skia/include/core/SkBitmap.h"

namespace content {
class WebContents;
}

// Snapshots of pages as the user left them, so a history swipe can show the
// page it's going to before that page draws. Keyed by navigation entry; only
// the most recent are kept, within a memory budget.
namespace fiber {

// Snapshots `web_contents`' page as it is now, for its current entry. Called
// as a navigation away from it starts.
void CapturePageSnapshot(content::WebContents* web_contents);

// The snapshot of `web_contents`' entry `offset` entries back (negative) or
// forward from the current one, or an empty one if there's none.
SkBitmap PageSnapshotAtOffset(content::WebContents* web_contents, int offset);

}  // namespace fiber

#endif  // FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_
