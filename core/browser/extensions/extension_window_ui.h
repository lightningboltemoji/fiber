#ifndef FIBER_BROWSER_EXTENSIONS_EXTENSION_WINDOW_UI_H_
#define FIBER_BROWSER_EXTENSIONS_EXTENSION_WINDOW_UI_H_

#include <string>

#include "ui/base/window_open_disposition.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

namespace content {
class WebContents;
}

namespace gfx {
class ImageSkia;
}

namespace input {
struct NativeWebKeyboardEvent;
}

namespace ui {
class Accelerator;
}

namespace fiber {

// A window an extension opened, in a browser window's UI
// (WindowUI::AddExtensionWindow()): a bubble with the extension's icon over the
// page, and the window's page in a panel beside it. The user drags the bubble,
// and clicks it for the panel. It shows once Expand() or Collapse() is called.
class ExtensionWindowUI {
 public:
  class Delegate {
   public:
    // The user clicked the bubble's close button.
    virtual void OnCloseRequested() = 0;
    // The user opened the panel, whose page takes focus.
    virtual void OnExpanded() = 0;
    // Whether its page has focus in the active window, in place of the browser
    // window's.
    virtual void OnActivationChanged(bool active) = 0;
    // The browser's commands, while its page has focus.
    virtual void ExecuteCommand(int command,
                                WindowOpenDisposition disposition) = 0;
    virtual bool IsCommandEnabled(int command) const = 0;

   protected:
    virtual ~Delegate() = default;
  };

  // What windows.create() counts as part of a window's height, besides its
  // page.
  static int TitleBarHeight();

  virtual ~ExtensionWindowUI() = default;

  // Null empties the panel.
  virtual void SetPage(content::WebContents* page) = 0;
  // The page's, as the extension asked. The panel shrinks where there isn't
  // room for it.
  virtual void SetContentsSize(const gfx::Size& size) = 0;
  virtual void SetIcon(const gfx::ImageSkia& icon) = 0;
  virtual void SetTitle(const std::string& title) = 0;
  // Shown above the page, for one that isn't the extension's own. Empty for
  // none.
  virtual void SetSite(const std::u16string& site) = 0;

  // Shows the bubble with the panel open, closing the window's others, or with
  // it closed.
  virtual void Expand() = 0;
  virtual void Collapse() = 0;
  virtual bool IsExpanded() const = 0;
  // Removes the bubble. Its delegate gets nothing more.
  virtual void Close() = 0;
  // In the screen, whether or not the panel is open.
  virtual gfx::Rect GetPageBounds() const = 0;

  // A key its page didn't use.
  virtual bool HandleKeyboardEvent(
      const input::NativeWebKeyboardEvent& event) = 0;
  virtual bool GetAcceleratorForCommandId(
      int command,
      ui::Accelerator* accelerator) const = 0;
  virtual void ShowEmojiPanel() = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_EXTENSIONS_EXTENSION_WINDOW_UI_H_
