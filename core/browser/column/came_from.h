#ifndef FIBER_BROWSER_COLUMN_CAME_FROM_H_
#define FIBER_BROWSER_COLUMN_CAME_FROM_H_

#include <optional>

class TabStripModel;

namespace base {
class Time;
}

namespace content {
class WebContents;
}

namespace gfx {
class Range;
}

namespace tabs {
class TabInterface;
}

namespace fiber {

// The tab the user jumped to each tab from, which closing it goes back to. A
// jump is any way there but going one tab up or down, or closing another. It's
// only for as long as the browser runs.

// The user has gone to `tab` from `from`, or for null, not by a jump.
void DidGoToTab(tabs::TabInterface* tab, tabs::TabInterface* from);

// Its page is about to show, on a card or on the way to another, though the
// user may never go to it.
void WillOnlyShow(content::WebContents* contents);

// When the user was last on its tab. Chrome's own time for it
// (GetLastActiveTime()) is also of when its page only showed.
base::Time LastUsed(content::WebContents* contents);

// The page in `opener` opened `tab`, for later.
void DidOpenBehind(tabs::TabInterface* tab, tabs::TabInterface* opener);

// Null if they didn't jump to it, or if it's gone from the window.
tabs::TabInterface* TabCameFrom(const TabStripModel& model,
                                tabs::TabInterface* tab);

// For TabToReturnToAfterClosing(): where to go from the active tab, among those
// at `closing`: to the first that its page opened behind it, if the user hasn't
// been there yet, or else to where it came from. nullopt leaves it to Chrome.
std::optional<int> TabToGoBackTo(const TabStripModel& model,
                                 const gfx::Range& closing);

}  // namespace fiber

#endif  // FIBER_BROWSER_COLUMN_CAME_FROM_H_
