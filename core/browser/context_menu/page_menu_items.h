#ifndef FIBER_BROWSER_CONTEXT_MENU_PAGE_MENU_ITEMS_H_
#define FIBER_BROWSER_CONTEXT_MENU_PAGE_MENU_ITEMS_H_

#include <string_view>

namespace content {
class WebContents;
}

namespace fiber {

// Whether the page's context menu is Fiber's: it's a tab in a Fiber window.
bool HasPageMenu(content::WebContents* web_contents);

// Whether Fiber shows the item with that command in a page's context menu.
bool IsInPageMenu(int command_id);

// The item's SF Symbol, or empty for none.
std::string_view PageMenuSymbol(int command_id);

}  // namespace fiber

#endif  // FIBER_BROWSER_CONTEXT_MENU_PAGE_MENU_ITEMS_H_
