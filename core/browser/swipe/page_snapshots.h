#ifndef FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_
#define FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_

#include "base/functional/callback_forward.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/geometry/size.h"

namespace content {
class WebContents;
}

// Snapshots of pages as the user left them, so a history swipe can show the
// page it's going to before that page draws. Keyed by navigation entry, and
// gone with their tab. They're kept compressed, but for those that a swipe
// could go to next.
namespace fiber {

struct PageSnapshot {
  // Draws nothing if there's none.
  SkBitmap picture;
  // How large the page was laid out, all of which `picture` is of.
  gfx::Size page;
};

// Snapshots `web_contents`' page as it is now, for its current entry. Called
// as a navigation away from it starts.
void CapturePageSnapshot(content::WebContents* web_contents);

// Gets the snapshots a swipe in `web_contents` could go to ready to be drawn,
// and compresses all others. Called once it's on another entry, or the user is
// on another tab.
void ReadyPageSnapshots(content::WebContents* web_contents);

// The snapshot of `web_contents`' entry `offset` entries back (negative) or
// forward from the current one. If it isn't ready it's a blur of the page, and
// `sharpen` runs later, with the snapshot itself.
PageSnapshot PageSnapshotAtOffset(
    content::WebContents* web_contents,
    int offset,
    base::OnceCallback<void(const PageSnapshot&)> sharpen);

}  // namespace fiber

#endif  // FIBER_BROWSER_SWIPE_PAGE_SNAPSHOTS_H_
