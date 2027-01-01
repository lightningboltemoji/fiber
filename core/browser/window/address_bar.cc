#include "fiber/browser/window/address_bar.h"

#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window_state.h"
#include "components/omnibox/browser/location_bar_model.h"
#include "components/tabs/public/tab_interface.h"
#include "fiber/browser/window/tab_state.h"
#include "ui/base/mojom/window_show_state.mojom.h"
#include "ui/display/display.h"
#include "ui/display/screen.h"
#include "ui/gfx/geometry/insets.h"
#include "ui/gfx/geometry/rect.h"

namespace fiber {

bool HasAddressBar(const BrowserWindowInterface* browser) {
  return browser->GetType() == BrowserWindowInterface::Type::TYPE_POPUP;
}

AddressBar GetAddressBar(BrowserWindowInterface* browser) {
  tabs::TabInterface* tab = browser->GetActiveTabInterface();
  if (!tab) {
    return {};
  }
  const TabState state = TabStateFor(tab);
  // A URL without a host, such as about:blank, is all host.
  const size_t end = state.origin_end ? state.origin_end : state.url.size();
  return {
      .host = state.url.substr(0, end),
      .rest = state.url.substr(end),
      .warning = LocationBarModel::From(browser)->GetSecureDisplayText(),
  };
}

void GetSavedPlacement(BrowserWindowInterface* browser,
                       int height,
                       gfx::Rect* bounds,
                       ui::mojom::WindowShowState* show_state) {
  chrome::GetSavedWindowBoundsAndShowState(browser, bounds, show_state);
  if (height && !bounds->IsEmpty() &&
      chrome::SavedBoundsAreContentBounds(browser)) {
    bounds->set_height(bounds->height() + height);
    bounds->AdjustToFit(
        display::Screen::Get()->GetDisplayMatching(*bounds).work_area());
  }
}

void SavePlacement(BrowserWindowInterface* browser,
                   int height,
                   const gfx::Rect& bounds,
                   ui::mojom::WindowShowState show_state) {
  gfx::Rect saved = bounds;
  if (chrome::SavedBoundsAreContentBounds(browser)) {
    saved.Inset(gfx::Insets::TLBR(0, 0, height, 0));
  }
  chrome::SaveWindowPlacement(browser, saved, show_state);
}

}  // namespace fiber
