#include "fiber/browser/window/window_ui_linux.h"

#include <utility>

#include "base/functional/bind.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window_state.h"
#include "chrome/browser/ui/window_metadata/window_metadata_controller.h"
#include "chrome/browser/ui/window_sizer/window_sizer.h"
#include "components/input/native_web_keyboard_event.h"
#include "content/public/browser/keyboard_event_processing_result.h"
#include "fiber/browser/extensions/fiber_extension_window.h"
#include "fiber/browser/overlay/overlay_tooltip.h"
#include "fiber/browser/window/address_bar.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/pages_view_linux.h"
#include "fiber/browser/window/window_shortcuts_linux.h"
#include "ui/aura/window.h"
#include "ui/base/hit_test.h"
#include "ui/base/mojom/window_show_state.mojom.h"
#include "ui/content_accelerators/accelerator_util.h"
#include "ui/events/event.h"
#include "ui/views/corewm/tooltip.h"
#include "ui/views/focus/focus_manager.h"
#include "ui/views/view.h"
#include "ui/views/widget/desktop_aura/desktop_native_widget_aura.h"
#include "ui/views/widget/desktop_aura/desktop_window_tree_host_linux.h"
#include "ui/views/widget/widget_delegate.h"
#include "ui/views/window/frame_view.h"

namespace fiber {

namespace {

constexpr int kAddressBarHeight = 36;
constexpr int kAddressBarStart = 14;

int AddressBarHeightOf(BrowserWindowInterface* browser) {
  return HasAddressBar(browser) ? kAddressBarHeight : 0;
}

class BareFrameView : public views::FrameView {
 public:
  gfx::Rect GetBoundsForClientView() const override { return GetLocalBounds(); }
  int NonClientHitTest(const gfx::Point& point) override {
    return GetLocalBounds().Contains(point) ? HTCLIENT : HTNOWHERE;
  }
};

class WindowTreeHost : public views::DesktopWindowTreeHostLinux {
 public:
  using views::DesktopWindowTreeHostLinux::DesktopWindowTreeHostLinux;

  // views::DesktopWindowTreeHostLinux:
  std::unique_ptr<views::corewm::Tooltip> CreateTooltip() override {
    return fiber::CreateTooltip();
  }
};

}  // namespace

class WindowUILinux::WidgetDelegate : public views::WidgetDelegate {
 public:
  explicit WidgetDelegate(BrowserWindowInterface* browser) : browser_(browser) {
    SetCanResize(true);
    SetCanMaximize(true);
    SetCanMinimize(true);
    SetCanFullscreen(true);
  }

  // views::WidgetDelegate:
  bool ShouldSaveWindowPlacement() const override {
    return !GetWidget()->IsFullscreen() &&
           chrome::ShouldSaveWindowPlacement(browser_);
  }
  void SaveWindowPlacement(const gfx::Rect& bounds,
                           ui::mojom::WindowShowState show_state) override {
    views::WidgetDelegate::SaveWindowPlacement(bounds, show_state);
    SavePlacement(browser_, AddressBarHeightOf(browser_), bounds, show_state);
  }
  bool GetSavedWindowPlacement(
      const views::Widget* widget,
      gfx::Rect* bounds,
      ui::mojom::WindowShowState* show_state) const override {
    GetSavedPlacement(browser_, AddressBarHeightOf(browser_), bounds,
                      show_state);
    return true;
  }
  std::u16string GetWindowTitle() const override {
    return WindowMetadataController::From(browser_)
        ->GetWindowTitleForCurrentTab(/*include_app_name=*/false);
  }
  std::unique_ptr<views::FrameView> CreateFrameView(
      views::Widget* widget) override {
    return std::make_unique<BareFrameView>();
  }

 private:
  const raw_ptr<BrowserWindowInterface> browser_;
};

// static
std::unique_ptr<WindowUI> WindowUI::Create(FiberBrowserWindow* window) {
  return std::make_unique<WindowUILinux>(window);
}

WindowUILinux::WindowUILinux(FiberBrowserWindow* window)
    : WindowUI(window),
      widget_delegate_(std::make_unique<WidgetDelegate>(window->browser())),
      widget_(std::make_unique<views::Widget>()) {}

WindowUILinux::~WindowUILinux() {
  DestroyUi();
  pages_ = nullptr;
}

void WindowUILinux::OpenWindow() {
  views::Widget::InitParams params(
      views::Widget::InitParams::CLIENT_OWNS_WIDGET);
  params.name = "FiberBrowserWindow";
  GetSavedPlacement(window()->browser(), address_bar_height(), &params.bounds,
                    &params.show_state);
  params.delegate = widget_delegate_.get();
  params.remove_standard_frame = true;
  params.wayland_app_id = "fiber";
  auto* native_widget = new views::DesktopNativeWidgetAura(widget_.get());
  params.native_widget = native_widget;
  params.desktop_window_tree_host =
      new WindowTreeHost(widget_.get(), native_widget);
  widget_->Init(std::move(params));
  widget_->MakeCloseSynchronous(
      base::BindOnce(&WindowUILinux::OnCloseRequested, base::Unretained(this)));
  pages_ =
      widget_->SetClientContentsView(std::make_unique<PagesViewLinux>(this));
  shortcuts_ =
      std::make_unique<WindowShortcuts>(window(), widget_->GetFocusManager());
  activation_subscription_ =
      widget_->RegisterPaintAsActiveChangedCallback(base::BindRepeating(
          [](WindowUILinux* ui) {
            ui->window()->OnWindowActivationChanged(
                ui->widget_->ShouldPaintAsActive());
          },
          base::Unretained(this)));
}

void WindowUILinux::CloseWindow() {
  activation_subscription_ = {};
}

PagesView& WindowUILinux::GetPages() const {
  return *pages_;
}

void WindowUILinux::UpdateTitle() {
  widget_->UpdateWindowTitle();
}

int WindowUILinux::GetAddressBarHeight() const {
  return kAddressBarHeight;
}

int WindowUILinux::GetAddressBarStart() const {
  return kAddressBarStart;
}

void WindowUILinux::OnCloseRequested(views::Widget::ClosedReason reason) {
  // It's reset once used, and the widget only closes as this is destroyed.
  widget_->MakeCloseSynchronous(
      base::BindOnce(&WindowUILinux::OnCloseRequested, base::Unretained(this)));
  window()->Close();
}

bool WindowUILinux::HandleKeyboardEventIn(
    ExtensionWindowUI::Delegate& extension_window,
    const input::NativeWebKeyboardEvent& event) {
  if (event.GetType() != blink::WebInputEvent::Type::kRawKeyDown) {
    return false;
  }
  const ui::Accelerator accelerator =
      ui::GetAcceleratorFromNativeWebKeyboardEvent(event);
  const std::optional<int> command = shortcuts_->CommandFor(accelerator);
  if (!command) {
    return shortcuts_->AcceleratorPressed(accelerator);
  }
  if (!extension_window.IsCommandEnabled(*command)) {
    return false;
  }
  // May destroy it.
  extension_window.ExecuteCommand(*command, WindowOpenDisposition::kCurrentTab);
  return true;
}

bool WindowUILinux::ProcessUnusedKey(const ui::KeyEvent& event) {
  return shortcuts_->AcceleratorPressed(ui::Accelerator(event));
}

content::KeyboardEventProcessingResult WindowUILinux::PreHandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  return shortcuts_->PreHandleKeyboardEvent(event);
}

bool WindowUILinux::HandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  return shortcuts_->HandleKeyboardEvent(event);
}

bool WindowUILinux::GetAcceleratorForCommandId(
    int command_id,
    ui::Accelerator* accelerator) const {
  return shortcuts_->GetAcceleratorForCommandId(command_id, accelerator);
}

void WindowUILinux::SetFullscreen(bool fullscreen) {
  if (IsFullscreen() != fullscreen) {
    widget_->SetFullscreen(fullscreen);
    window()->OnWindowFullscreenChanged();
  }
}

void WindowUILinux::Show() {
  if (widget_->IsVisible()) {
    widget_->Activate();
    return;
  }
  widget_->Show();
  window()->RestoreFocus();
}

bool WindowUILinux::IsOnCurrentWorkspace() const {
  return true;
}

gfx::Size WindowUILinux::GetContentsSize() const {
  return pages_->size() - gfx::Size(0, address_bar_height());
}

void WindowUILinux::SetContentsSize(const gfx::Size& size) {
  widget_->SetSize(size + gfx::Size(0, address_bar_height()));
}

ui::mojom::WindowShowState WindowUILinux::GetRestoredState() const {
  return IsMaximized() ? ui::mojom::WindowShowState::kMaximized
                       : ui::mojom::WindowShowState::kNormal;
}

gfx::NativeWindow WindowUILinux::GetNativeWindow() const {
  return widget_->GetNativeWindow();
}

void WindowUILinux::ShowInactive() {
  widget_->ShowInactive();
}

void WindowUILinux::Hide() {
  widget_->Hide();
}

bool WindowUILinux::IsVisible() const {
  return widget_->IsVisible();
}

bool WindowUILinux::IsVisibleOnScreen() const {
  return widget_->IsVisibleOnScreen();
}

bool WindowUILinux::IsVisibleOnAllWorkspaces() const {
  return widget_->IsVisibleOnAllWorkspaces();
}

void WindowUILinux::Activate() {
  widget_->Activate();
}

void WindowUILinux::Deactivate() {
  widget_->Deactivate();
}

bool WindowUILinux::IsActive() const {
  return widget_->IsActive() && !FiberExtensionWindow::IsActiveOver(window());
}

void WindowUILinux::SetBounds(const gfx::Rect& bounds) {
  widget_->SetBounds(bounds);
}

gfx::Rect WindowUILinux::GetBounds() const {
  return widget_->GetWindowBoundsInScreen();
}

gfx::Rect WindowUILinux::GetRestoredBounds() const {
  return widget_->GetRestoredBounds();
}

bool WindowUILinux::IsMaximized() const {
  return widget_->IsMaximized();
}

bool WindowUILinux::IsMinimized() const {
  return widget_->IsMinimized();
}

bool WindowUILinux::IsFullscreen() const {
  return widget_->IsFullscreen();
}

void WindowUILinux::Maximize() {
  widget_->Maximize();
}

void WindowUILinux::Minimize() {
  widget_->Minimize();
}

void WindowUILinux::Restore() {
  widget_->Restore();
}

void WindowUILinux::FlashFrame(bool flash) {
  widget_->FlashFrame(flash);
}

ui::ZOrderLevel WindowUILinux::GetZOrderLevel() const {
  return widget_->GetZOrderLevel();
}

void WindowUILinux::SetZOrderLevel(ui::ZOrderLevel order) {
  widget_->SetZOrderLevel(order);
}

}  // namespace fiber
