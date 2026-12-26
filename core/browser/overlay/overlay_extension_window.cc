#include "fiber/browser/overlay/overlay_extension_window.h"

#include <optional>
#include <utility>

#include "base/strings/utf_string_conversions.h"
#include "components/input/native_web_keyboard_event.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/overlay/ui_pixels.h"
#include "fiber/browser/window/window_ui.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/gfx/image/image.h"

namespace fiber {

// static
int ExtensionWindowUI::TitleBarHeight() {
  return 0;
}

OverlayExtensionWindow::OverlayExtensionWindow(base::WeakPtr<UiOverlay> overlay,
                                               int32_t id,
                                               WindowUI* window,
                                               Delegate* delegate)
    : OverlayPage(std::move(overlay)),
      id_(id),
      window_(window),
      delegate_(delegate) {
  this->overlay()->AddExtensionWindow(this);
}

OverlayExtensionWindow::~OverlayExtensionWindow() {
  Close();
}

void OverlayExtensionWindow::HandleEvent(const FiberUiEvent& event) {
  if (!delegate_) {
    return;
  }
  if (event.kind == FIBER_UI_CLOSE_EXTENSION_WINDOW) {
    // May destroy this.
    delegate_->OnCloseRequested();
    return;
  }
  is_expanded_ = event.index;
  if (is_expanded_) {
    // Where it can have the focus.
    Place();
    delegate_->OnExpanded();
  } else if (HasFocus()) {
    overlay()->TakeFocusBack();
  }
}

void OverlayExtensionWindow::Send() {
  if (!delegate_ || !overlay() || !overlay()->ui()) {
    return;
  }
  const UiPixels icon = CopyPixels(gfx::Image(icon_), overlay()->scale());
  const std::string site = base::UTF16ToUTF8(site_);
  const FiberUiExtensionWindow window = {
      .title = title_.c_str(),
      .site = site.c_str(),
      .icon = icon.bgra.data(),
      .icon_size = icon.size,
      .width = static_cast<float>(size_.width()),
      .height = static_cast<float>(size_.height()),
  };
  Lib()->fiber_ui_set_extension_window(overlay()->ui(), id_, &window);
  if (is_shown_) {
    Lib()->fiber_ui_show_extension_window(overlay()->ui(), id_, is_expanded_);
  }
}

void OverlayExtensionWindow::Place() {
  FiberUiPanel page;
  if (overlay() && overlay()->ui() &&
      Lib()->fiber_ui_extension_window(overlay()->ui(), id_, &page)) {
    // Shown before the panel is first drawn, to take the focus, but not while
    // something else covers the window.
    PlaceAt(page, page.opacity || (is_expanded_ && !overlay()->IsCovered()));
  }
}

void OverlayExtensionWindow::OnFocusChanged(bool has_focus) {
  if (std::exchange(is_active_, has_focus) != has_focus && delegate_) {
    delegate_->OnActivationChanged(has_focus);
  }
}

void OverlayExtensionWindow::SetPage(content::WebContents* page) {
  OverlayPage::SetPage(page ? page->GetNativeView() : gfx::NativeView());
  Place();
}

void OverlayExtensionWindow::SetContentsSize(const gfx::Size& size) {
  size_ = size;
  Send();
}

void OverlayExtensionWindow::SetIcon(const gfx::ImageSkia& icon) {
  icon_ = icon;
  Send();
}

void OverlayExtensionWindow::SetTitle(const std::string& title) {
  title_ = title;
  Send();
}

void OverlayExtensionWindow::SetSite(const std::u16string& site) {
  site_ = site;
  Send();
}

void OverlayExtensionWindow::Expand() {
  if (overlay()) {
    // Which may be what opened it.
    overlay()->ClosePopup();
  }
  Show(/*expanded=*/true);
}

void OverlayExtensionWindow::Collapse() {
  const bool had_focus = HasFocus();
  Show(/*expanded=*/false);
  if (had_focus) {
    overlay()->TakeFocusBack();
  }
}

void OverlayExtensionWindow::Show(bool expanded) {
  is_shown_ = true;
  is_expanded_ = expanded;
  Send();
  Place();
}

bool OverlayExtensionWindow::IsExpanded() const {
  return is_expanded_;
}

void OverlayExtensionWindow::Close() {
  if (!std::exchange(delegate_, nullptr) || !overlay()) {
    return;
  }
  OverlayPage::SetPage(gfx::NativeView());
  overlay()->RemoveExtensionWindow(this);
  if (overlay()->ui()) {
    Lib()->fiber_ui_set_extension_window(overlay()->ui(), id_, nullptr);
  }
}

gfx::Rect OverlayExtensionWindow::GetPageBounds() const {
  FiberUiPanel page;
  if (!overlay() || !overlay()->ui() ||
      !Lib()->fiber_ui_extension_window(overlay()->ui(), id_, &page)) {
    return gfx::Rect(size_);
  }
  const gfx::Rect bounds =
      gfx::ToRoundedRect(gfx::RectF(page.x, page.y, page.width, page.height));
  return gfx::Rect(overlay()->ToScreen(bounds.origin()), bounds.size());
}

bool OverlayExtensionWindow::HandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  // May destroy this.
  return delegate_ && window_->HandleKeyboardEventIn(*delegate_, event);
}

bool OverlayExtensionWindow::GetAcceleratorForCommandId(
    int command,
    ui::Accelerator* accelerator) const {
  return window_->GetAcceleratorForCommandId(command, accelerator);
}

}  // namespace fiber
