#ifndef FIBER_BROWSER_COLUMN_PAGE_PICTURES_H_
#define FIBER_BROWSER_COLUMN_PAGE_PICTURES_H_

#include "base/functional/callback.h"
#include "base/functional/callback_helpers.h"
#include "third_party/skia/include/core/SkBitmap.h"

namespace content {
class WebContents;
}

namespace fiber {

// What each tab's page looked like when the user last saw it, for its card in
// the column. They're kept compressed, or a window full of tabs would take
// hundreds of megabytes, and go with their tabs.

// Takes one of the page as it is now, while it shows, and then runs `taken`,
// unless it can't.
void TakePagePicture(content::WebContents* contents,
                     base::OnceClosure taken = base::DoNothing());

// Runs `done` later with the tab's, or with an empty one if it has none.
void GetPagePicture(content::WebContents* contents,
                    base::OnceCallback<void(const SkBitmap&)> done);

// The tab's, tiny, blurred and dark, to go behind the cards. Empty without one.
SkBitmap GetPageBackdrop(content::WebContents* contents);

}  // namespace fiber

#endif  // FIBER_BROWSER_COLUMN_PAGE_PICTURES_H_
