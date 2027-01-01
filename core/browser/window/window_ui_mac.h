#ifndef FIBER_BROWSER_WINDOW_WINDOW_UI_MAC_H_
#define FIBER_BROWSER_WINDOW_WINDOW_UI_MAC_H_

#import <AppKit/AppKit.h>

#include <memory>

#include "fiber/browser/window/window_ui.h"

@class FiberWindow;
@class FiberWindowControls;

namespace fiber {

class PagesViewMac;
class UiSurfaceMac;

// A FiberWindow with the pages in it and the UI over them.
class WindowUIMac : public WindowUI {
 public:
  explicit WindowUIMac(FiberBrowserWindow* window);
  WindowUIMac(const WindowUIMac&) = delete;
  WindowUIMac& operator=(const WindowUIMac&) = delete;
  ~WindowUIMac() override;

  // Called by the FiberWindow. Whether the UI used the event.
  bool HandleEvent(NSEvent* event);
  bool HandleKeyEquivalent(NSEvent* event);
  void OnFocusChanged();
  // One of Chrome's, for an extension's window if that has the keyboard. Where
  // a page opens is up to `event`, if there is one.
  void ExecuteCommand(int command, NSEvent* event);
  bool IsCommandEnabled(int command) const;
  bool IsActiveTabPinned() const;
  void ToggleCommandPalette();
  void ToggleKeyPassthrough();
  bool HasKeyPassthrough() const;
  bool CanStartKeyPassthrough() const;
  bool HasAddressBar() const;
  void OnCloseRequested();
  void OnActivationChanged(bool active);
  void OnFrameChanged();
  void OnFullscreenChanging(bool fullscreen);
  void OnFullscreenChanged();
  void SetVeilBlur(CGFloat amount, NSTimeInterval duration);

  // WindowUI:
  void SetFullscreen(bool fullscreen) override;
  gfx::Size GetContentsSize() const override;
  void SetContentsSize(const gfx::Size& size) override;
  bool IsOnCurrentWorkspace() const override;
  bool IsVisibleOnAllWorkspaces() const override;
  bool IsVisibleOnScreen() const override;
  void ShowEmojiPanel() override;
  content::KeyboardEventProcessingResult PreHandleKeyboardEvent(
      const input::NativeWebKeyboardEvent& event) override;
  bool HandleKeyboardEvent(const input::NativeWebKeyboardEvent& event) override;
  bool HandleKeyboardEventIn(
      ExtensionWindowUI::Delegate& extension_window,
      const input::NativeWebKeyboardEvent& event) override;
  bool GetAcceleratorForCommandId(int command_id,
                                  ui::Accelerator* accelerator) const override;
  bool ProcessUnusedKey(const ui::KeyEvent& event) override;
  void DidShowTabs() override;
  void DidHideTabs() override;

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
  // WindowUI:
  void OpenWindow() override;
  void CloseWindow() override;
  PagesView& GetPages() const override;
  void UpdateTitle() override;
  int GetAddressBarHeight() const override;
  int GetAddressBarStart() const override;
  void OnControlsVisibleChanged() override;
  void SetRoomForDevTools(const gfx::Size& devtools) override;

  UiSurfaceMac& surface() const;
  // Runs `event`'s main menu item ahead of the page with focus if it's a
  // shortcut that pages don't get. Returns whether it ran.
  bool PerformReservedKeyEquivalent(NSEvent* event);
  void UpdateCorners(bool fullscreen);

  FiberWindow* __strong ns_window_;
  // Nil for a popup's, whose title bar always shows.
  FiberWindowControls* __strong controls_;
  std::unique_ptr<PagesViewMac> pages_;
  // Its frame outside fullscreen, which is the one restored.
  gfx::Rect restored_bounds_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_WINDOW_UI_MAC_H_
