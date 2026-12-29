#ifndef FIBER_BROWSER_COLUMN_PAGE_DRAWN_H_
#define FIBER_BROWSER_COLUMN_PAGE_DRAWN_H_

#include "base/functional/callback.h"

namespace content {
class WebContents;
}

namespace fiber {

// Runs `drawn` once the page, which was just put in a window, has drawn there.
// Never, if it goes first or has nothing to draw with.
void WhenPageDraws(content::WebContents* contents, base::OnceClosure drawn);

}  // namespace fiber

#endif  // FIBER_BROWSER_COLUMN_PAGE_DRAWN_H_
