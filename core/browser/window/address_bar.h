#ifndef FIBER_BROWSER_WINDOW_ADDRESS_BAR_H_
#define FIBER_BROWSER_WINDOW_ADDRESS_BAR_H_

#include <string>

#include "ui/base/mojom/window_show_state.mojom-forward.h"

class BrowserWindowInterface;

namespace gfx {
class Rect;
}

namespace fiber {

// A popup's window, which a page opens, or an app to sign the user in
// (AuthSessionRequest), has a bar across its top with the page's address, as
// Chrome's does. The page is under it and can't cover it, and the user can't
// edit it. It's all there is of the browser: no omnibar, tabs or palette.
struct AddressBar {
  // The platform's: how high it is, and how much of its start the window's
  // controls take.
  int height = 0;
  int start = 0;
  // From the start of what shows of the URL through the host, and the rest.
  std::u16string host;
  std::u16string rest;
  // What's wrong with the connection, if anything is.
  std::u16string warning;
};

bool HasAddressBar(const BrowserWindowInterface* browser);

// The active tab's, without the platform's part.
AddressBar GetAddressBar(BrowserWindowInterface* browser);

// As chrome::GetSavedWindowBoundsAndShowState() and SaveWindowPlacement(), but
// for the window's bounds, where a popup's are its page's in those. `height` is
// its address bar's, or 0.
void GetSavedPlacement(BrowserWindowInterface* browser,
                       int height,
                       gfx::Rect* bounds,
                       ui::mojom::WindowShowState* show_state);
void SavePlacement(BrowserWindowInterface* browser,
                   int height,
                   const gfx::Rect& bounds,
                   ui::mojom::WindowShowState show_state);

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_ADDRESS_BAR_H_
