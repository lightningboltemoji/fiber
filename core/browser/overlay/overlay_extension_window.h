#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_EXTENSION_WINDOW_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_EXTENSION_WINDOW_H_

#include <string>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "fiber/browser/extensions/extension_window_ui.h"
#include "fiber/browser/overlay/overlay_page.h"
#include "ui/gfx/image/image_skia.h"

struct FiberUiEvent;

namespace fiber {

class UiOverlay;
class WindowUI;

// A window an extension opened, in a UiOverlay.
class OverlayExtensionWindow : public ExtensionWindowUI, public OverlayPage {
 public:
  // `window` is the one it's over, whose shortcuts work in it too, though
  // `delegate` has first say in what they do. Both outlive this.
  OverlayExtensionWindow(base::WeakPtr<UiOverlay> overlay,
                         int32_t id,
                         WindowUI* window,
                         Delegate* delegate);
  OverlayExtensionWindow(const OverlayExtensionWindow&) = delete;
  OverlayExtensionWindow& operator=(const OverlayExtensionWindow&) = delete;
  ~OverlayExtensionWindow() override;

  int32_t id() const { return id_; }

  // FIBER_UI_OPEN_EXTENSION_WINDOW and FIBER_UI_CLOSE_EXTENSION_WINDOW.
  void HandleEvent(const FiberUiEvent& event);
  // Once there's a UI.
  void Send();

  // OverlayPage:
  void Place() override;
  void OnFocusChanged(bool has_focus) override;

  // ExtensionWindowUI:
  void SetPage(content::WebContents* page) override;
  void SetContentsSize(const gfx::Size& size) override;
  void SetIcon(const gfx::ImageSkia& icon) override;
  void SetTitle(const std::string& title) override;
  void SetSite(const std::u16string& site) override;
  void Expand() override;
  void Collapse() override;
  bool IsExpanded() const override;
  void Close() override;
  gfx::Rect GetPageBounds() const override;
  bool HandleKeyboardEvent(const input::NativeWebKeyboardEvent& event) override;
  bool GetAcceleratorForCommandId(int command,
                                  ui::Accelerator* accelerator) const override;
  void ShowEmojiPanel() override {}

 private:
  void Show(bool expanded);

  const int32_t id_;
  const raw_ptr<WindowUI> window_;
  // Null once it's closed.
  raw_ptr<Delegate> delegate_;
  std::string title_;
  std::u16string site_;
  gfx::ImageSkia icon_;
  gfx::Size size_;
  bool is_shown_ = false;
  bool is_expanded_ = false;
  bool is_active_ = false;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_EXTENSION_WINDOW_H_
