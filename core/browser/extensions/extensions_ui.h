#ifndef FIBER_BROWSER_EXTENSIONS_EXTENSIONS_UI_H_
#define FIBER_BROWSER_EXTENSIONS_EXTENSIONS_UI_H_

#include <memory>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/gfx/image/image.h"

namespace content {
class WebContents;
}

namespace gfx {
class Size;
}

namespace fiber {

class FiberExtensionsToolbar;

// What the toolbar and the extensions menu show of an extension: its button
// (its action), as it is for the window's active tab.
struct ExtensionState {
  std::string id;
  std::u16string name;
  // What the extension says its button does here, or else its name.
  std::u16string tooltip;
  // Without the badge. It loads after it's first asked for, into the same
  // image.
  gfx::Image icon;
  // A few characters over the icon's corner, like a count. Empty for none.
  std::u16string badge_text;
  // Transparent for the defaults.
  SkColor badge_text_color;
  SkColor badge_background_color;
  // Whether its button does anything on this page. If not, it's dimmed, and
  // clicking it shows its menu instead.
  bool enabled;
  // Whether its button stays in the toolbar, beside the extensions menu's.
  bool pinned;
  // Not if it's pinned by policy, nor in an Incognito window.
  bool can_toggle_pin;
};

// An extension's popup, a panel from its button around its page. Destroying it
// closes it.
class ExtensionPopupUI {
 public:
  virtual ~ExtensionPopupUI() = default;

  // The page's size, which the panel fits.
  virtual void SetContentSize(const gfx::Size& size) = 0;
  // Once its page has loaded.
  virtual void Show() = 0;
};

// A window's extensions, as FiberExtensionsToolbar drives them: the extensions
// menu, and the buttons of those pinned beside it.
class ExtensionsUI {
 public:
  virtual ~ExtensionsUI() = default;

  // What the user does goes to `toolbar`, which owns this.
  virtual void SetToolbar(FiberExtensionsToolbar* toolbar) = 0;
  // The menu lists them in `extensions`' order, and the toolbar has those in
  // `pinned_ids`, in its order.
  virtual void SetExtensions(const std::vector<ExtensionState>& extensions,
                             const std::vector<std::string>& pinned_ids) = 0;
  virtual void ToggleMenu() = 0;
  virtual void CloseMenu() = 0;
  // As if the extension's button were right-clicked.
  virtual void ShowMenuFor(const std::string& id) = 0;
  // A popup with `page` in it, from the extension's button, or the menu's if it
  // isn't pinned. It closes any other. `closed` runs if the user closes it.
  virtual std::unique_ptr<ExtensionPopupUI> CreatePopup(
      const std::string& id,
      content::WebContents* page,
      base::OnceClosure closed) = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_EXTENSIONS_EXTENSIONS_UI_H_
