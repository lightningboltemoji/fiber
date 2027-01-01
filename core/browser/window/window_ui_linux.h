#ifndef FIBER_BROWSER_WINDOW_WINDOW_UI_LINUX_H_
#define FIBER_BROWSER_WINDOW_WINDOW_UI_LINUX_H_

#include <memory>

#include "base/callback_list.h"
#include "base/memory/raw_ptr.h"
#include "fiber/browser/window/window_ui.h"
#include "ui/views/widget/widget.h"

namespace fiber {

class PagesViewLinux;
class WindowShortcuts;

// A views::Widget that only holds the pages, with the UI drawn over them. The
// window manager decorates it.
class WindowUILinux : public WindowUI {
 public:
  explicit WindowUILinux(FiberBrowserWindow* window);
  WindowUILinux(const WindowUILinux&) = delete;
  WindowUILinux& operator=(const WindowUILinux&) = delete;
  ~WindowUILinux() override;

  // WindowUI:
  void SetFullscreen(bool fullscreen) override;
  gfx::Size GetContentsSize() const override;
  void SetContentsSize(const gfx::Size& size) override;
  bool IsOnCurrentWorkspace() const override;
  bool IsVisibleOnAllWorkspaces() const override;
  bool IsVisibleOnScreen() const override;
  content::KeyboardEventProcessingResult PreHandleKeyboardEvent(
      const input::NativeWebKeyboardEvent& event) override;
  bool HandleKeyboardEvent(const input::NativeWebKeyboardEvent& event) override;
  bool HandleKeyboardEventIn(
      ExtensionWindowUI::Delegate& extension_window,
      const input::NativeWebKeyboardEvent& event) override;
  bool GetAcceleratorForCommandId(int command_id,
                                  ui::Accelerator* accelerator) const override;
  bool ProcessUnusedKey(const ui::KeyEvent& event) override;

  // ui::BaseWindow:
  gfx::NativeWindow GetNativeWindow() const override;
  void Show() override;
  void ShowInactive() override;
  void Hide() override;
  bool IsVisible() const override;
  void Activate() override;
  void Deactivate() override;
  bool IsActive() const override;
  void SetBounds(const gfx::Rect& bounds) override;
  gfx::Rect GetBounds() const override;
  gfx::Rect GetRestoredBounds() const override;
  ui::mojom::WindowShowState GetRestoredState() const override;
  bool IsMaximized() const override;
  bool IsMinimized() const override;
  bool IsFullscreen() const override;
  void Maximize() override;
  void Minimize() override;
  void Restore() override;
  void FlashFrame(bool flash) override;
  ui::ZOrderLevel GetZOrderLevel() const override;
  void SetZOrderLevel(ui::ZOrderLevel order) override;

 private:
  class WidgetDelegate;

  // WindowUI:
  void OpenWindow() override;
  void CloseWindow() override;
  PagesView& GetPages() const override;
  void UpdateTitle() override;
  int GetAddressBarHeight() const override;
  int GetAddressBarStart() const override;

  // The window manager, or the widget itself, asks for the window to close.
  void OnCloseRequested(views::Widget::ClosedReason reason);

  std::unique_ptr<WidgetDelegate> widget_delegate_;
  std::unique_ptr<views::Widget> widget_;
  raw_ptr<PagesViewLinux> pages_ = nullptr;
  base::CallbackListSubscription activation_subscription_;
  std::unique_ptr<WindowShortcuts> shortcuts_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_WINDOW_UI_LINUX_H_
