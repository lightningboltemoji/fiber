#include "fiber/browser/window/window_ui_mac.h"

#import <QuartzCore/QuartzCore.h>

#include <cmath>

#include "base/apple/foundation_util.h"
#include "base/apple/owned_objc.h"
#include "base/strings/sys_string_conversions.h"
#include "chrome/browser/global_keyboard_shortcuts_mac.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_command_controller.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window_state.h"
#include "chrome/browser/ui/window_metadata/window_metadata_controller.h"
#include "components/input/native_web_keyboard_event.h"
#include "content/public/browser/keyboard_event_processing_result.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/extensions/fiber_extension_window.h"
#include "fiber/browser/hooks/startup_window.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/overlay/ui_surface_mac.h"
#include "fiber/browser/window/address_bar.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/fiber_main_menu.h"
#import "fiber/browser/window/fiber_window_mac.h"
#include "fiber/browser/window/key_passthrough.h"
#include "fiber/browser/window/pages_view_mac.h"
#import "fiber/browser/window/window_controls_mac.h"
#include "ui/base/accelerators/accelerator.h"
#import "ui/base/cocoa/command_dispatcher.h"
#import "ui/base/cocoa/nsmenu_additions.h"
#include "ui/base/mojom/window_show_state.mojom.h"
#include "ui/base/window_open_disposition.h"
#include "ui/base/window_open_disposition_utils.h"
#include "ui/events/event.h"
#include "ui/events/event_utils.h"
#include "ui/gfx/mac/coordinate_conversion.h"

namespace fiber {

namespace {

// From the traffic lights to the address.
constexpr CGFloat kAddressSpacing = 12;

}  // namespace

// static
std::unique_ptr<WindowUI> WindowUI::Create(FiberBrowserWindow* window) {
  return std::make_unique<WindowUIMac>(window);
}

WindowUIMac::WindowUIMac(FiberBrowserWindow* window) : WindowUI(window) {}

WindowUIMac::~WindowUIMac() {
  ns_window_.owner = nullptr;
  DestroyUi();
}

void WindowUIMac::OpenWindow() {
  BrowserWindowInterface* browser = window()->browser();
  const bool is_incognito = browser->GetProfile()->IsIncognitoProfile();
  InstallMainMenuItems();
  // Chrome's window sizer: saved placement, cascading, or a popup's requested
  // bounds.
  gfx::Rect bounds;
  ui::mojom::WindowShowState show_state;
  GetSavedPlacement(browser, address_bar_height(), &bounds, &show_state);
  const NSRect frame =
      bounds.IsEmpty() ? NSZeroRect : gfx::ScreenRectToNSRect(bounds);
  // The first browser takes over the window that's been showing since the
  // process started, unless it's Incognito, which that window isn't.
  if (browser->GetType() == BrowserWindowInterface::Type::TYPE_NORMAL &&
      !is_incognito) {
    ns_window_ = TakeStartupWindow();
  }
  if (!ns_window_) {
    Class window_class =
        HasAddressBar() ? FiberPopupWindow.class : FiberWindow.class;
    ns_window_ = [window_class windowWithFrame:frame incognito:is_incognito];
  } else if (!NSIsEmptyRect(frame) && !NSEqualRects(frame, ns_window_.frame)) {
    // Usually where it already is. Setting it anyway waits on the window
    // server, to fit it to the screen.
    [ns_window_ setFrame:frame display:YES];
  }
  pages_ = std::make_unique<PagesViewMac>(this, ns_window_.contentView);
  if (!HasAddressBar()) {
    controls_ = [[FiberWindowControls alloc] initWithWindow:ns_window_];
  }
  ns_window_.owner = this;
  restored_bounds_ = GetBounds();
}

void WindowUIMac::CloseWindow() {
  ns_window_.owner = nullptr;
  [ns_window_ close];
}

PagesView& WindowUIMac::GetPages() const {
  return *pages_;
}

UiSurfaceMac& WindowUIMac::surface() const {
  return static_cast<UiSurfaceMac&>(overlay()->surface());
}

void WindowUIMac::UpdateTitle() {
  ns_window_.title = base::SysUTF16ToNSString(
      WindowMetadataController::From(window()->browser())
          ->GetWindowTitleForCurrentTab(/*include_app_name=*/false));
}

int WindowUIMac::GetAddressBarHeight() const {
  return std::ceil(FiberWindow.titleBarHeight);
}

int WindowUIMac::GetAddressBarStart() const {
  NSButton* last = [ns_window_ standardWindowButton:NSWindowZoomButton];
  return std::ceil(NSMaxX([last convertRect:last.bounds toView:nil]) +
                   kAddressSpacing);
}

bool WindowUIMac::HandleEvent(NSEvent* event) {
  if (!overlay()) {
    return false;
  }
  if ([controls_ isOverButtons:event]) {
    return false;
  }
  if (surface().IsOverPage(event)) {
    // An extension's popup may be over the title bar.
    return surface().HandleEvent(event);
  }
  if (event.type == NSEventTypeMouseMoved) {
    // The title bar's cursor, once the UI has heard of it.
    const bool used = surface().HandleEvent(event);
    return [controls_ handleEvent:event click:nil] || used;
  }
  return [controls_ handleEvent:event
                          click:^(NSEvent* press) {
                            surface().HandleEvent(press);
                          }] ||
         surface().HandleEvent(event);
}

bool WindowUIMac::HandleKeyEquivalent(NSEvent* event) {
  return overlay() && (PerformReservedKeyEquivalent(event) ||
                       surface().HandleKeyEquivalent(event));
}

void WindowUIMac::OnFocusChanged() {
  if (overlay()) {
    surface().UpdateFocus();
  }
}

bool WindowUIMac::PerformReservedKeyEquivalent(NSEvent* event) {
  FiberExtensionWindow* extension_window =
      FiberExtensionWindow::GetActiveOver(window());
  if (!extension_window && surface().GetFocus() != UiSurface::Focus::kPage) {
    return false;
  }
  NSResponder* focus = ns_window_.firstResponder;
  // As in Chrome, a fullscreen page that locked the keyboard gets them all.
  if ([focus respondsToSelector:@selector(isKeyLocked:)] &&
      [static_cast<id<CommandDispatcherTarget>>(focus) isKeyLocked:event]) {
    return false;
  }
  NSMenuItem* item = [NSApp.mainMenu cr_menuItemForKeyEquivalentEvent:event];
  if (!item) {
    return false;
  }
  if (IsPassthroughItem(item)) {
    if (!extension_window &&
        fiber::HasKeyPassthrough(window()->GetActiveWebContents())) {
      return false;
    }
  } else {
    CommandForKeyEventResult command = CommandForKeyEvent(event);
    if (!command.found() ||
        !chrome::BrowserCommandController::From(window()->browser())
             ->IsReservedCommandOrKey(command.chrome_command,
                                      input::NativeWebKeyboardEvent(
                                          base::apple::OwnedNSEvent(event)))) {
      return false;
    }
  }
  // A disabled item's shortcut goes to the page.
  [item.menu update];
  if (!item.enabled) {
    return false;
  }
  [item.menu performActionForItemAtIndex:[item.menu indexOfItem:item]];
  return true;
}
void WindowUIMac::ExecuteCommand(int command, NSEvent* event) {
  const WindowOpenDisposition disposition =
      event ? ui::DispositionFromEventFlags(
                  ui::EventFlagsFromNative(base::apple::OwnedNSEvent(event)))
            : WindowOpenDisposition::kCurrentTab;
  if (FiberExtensionWindow* extension_window =
          FiberExtensionWindow::GetActiveOver(window())) {
    extension_window->ExecuteCommand(command, disposition);
  } else {
    window()->ExecuteCommand(command, disposition);
  }
}

bool WindowUIMac::IsCommandEnabled(int command) const {
  FiberExtensionWindow* extension_window =
      FiberExtensionWindow::GetActiveOver(window());
  return extension_window ? extension_window->IsCommandEnabled(command)
                          : window()->IsCommandEnabled(command);
}

bool WindowUIMac::IsActiveTabPinned() const {
  return window()->IsActiveTabPinned();
}

void WindowUIMac::ToggleCommandPalette() {
  if (overlay()->ShowsPalette()) {
    overlay()->Close();
  } else {
    ShowCommandPalette();
  }
}

bool WindowUIMac::HasKeyPassthrough() const {
  content::WebContents* contents = window()->GetActiveWebContents();
  return contents && fiber::HasKeyPassthrough(contents);
}

bool WindowUIMac::CanStartKeyPassthrough() const {
  return window()->CanStartKeyPassthrough();
}

bool WindowUIMac::HasAddressBar() const {
  return fiber::HasAddressBar(window()->browser());
}

void WindowUIMac::ToggleKeyPassthrough() {
  window()->SetKeyPassthrough(!HasKeyPassthrough());
}

void WindowUIMac::OnCloseRequested() {
  window()->Close();
}

void WindowUIMac::OnActivationChanged(bool active) {
  window()->OnWindowActivationChanged(active);
}

void WindowUIMac::OnFrameChanged() {
  if (IsFullscreen()) {
    return;
  }
  BrowserWindowInterface* browser = window()->browser();
  restored_bounds_ = GetBounds();
  if (chrome::ShouldSaveWindowPlacement(browser)) {
    SavePlacement(browser, address_bar_height(), restored_bounds_,
                  GetRestoredState());
  }
  if (browser->GetType() == BrowserWindowInterface::Type::TYPE_NORMAL &&
      !browser->GetProfile()->IsIncognitoProfile()) {
    RememberStartupWindowFrame(ns_window_.frame);
  }
}

void WindowUIMac::OnFullscreenChanging(bool fullscreen) {
  UpdateCorners(fullscreen);
  [controls_ setShown:overlay() && overlay()->ShowsTabs() animated:NO];
}

void WindowUIMac::OnFullscreenChanged() {
  [controls_ setShown:overlay() && overlay()->ShowsTabs() animated:YES];
  UpdateCorners(IsFullscreen());
  window()->OnWindowFullscreenChanged();
}

void WindowUIMac::OnControlsVisibleChanged() {
  UpdateCorners(IsFullscreen());
}

void WindowUIMac::SetRoomForDevTools(const gfx::Size& devtools) {
  [ns_window_ setRoomForDevTools:devtools.ToCGSize()];
}

void WindowUIMac::UpdateCorners(bool fullscreen) {
  pages_->SetRoundsCorners(!fullscreen && shows_controls());
}

void WindowUIMac::SetVeilBlur(CGFloat amount, NSTimeInterval duration) {
  pages_->SetVeil(amount, duration);
}

void WindowUIMac::DidShowTabs() {
  WindowUI::DidShowTabs();
  [controls_ setShown:YES animated:YES];
}

void WindowUIMac::DidHideTabs() {
  WindowUI::DidHideTabs();
  [controls_ setShown:NO animated:YES];
}

void WindowUIMac::ShowEmojiPanel() {
  [NSApp orderFrontCharacterPalette:nil];
}

content::KeyboardEventProcessingResult WindowUIMac::PreHandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  // Reserved keys never get here (see PerformReservedKeyEquivalent()). The
  // page sees the rest first; HandleKeyboardEvent() gets what it doesn't use.
  return content::KeyboardEventProcessingResult::NOT_HANDLED;
}

bool WindowUIMac::HandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  NSEvent* ns_event = event.os_event.Get();
  if (event.GetType() == input::NativeWebKeyboardEvent::Type::kChar ||
      ns_event.type != NSEventTypeKeyDown) {
    return false;
  }
  return [NSApp.mainMenu performKeyEquivalent:ns_event];
}

bool WindowUIMac::HandleKeyboardEventIn(
    ExtensionWindowUI::Delegate& extension_window,
    const input::NativeWebKeyboardEvent& event) {
  // To the main menu, whose commands come to it while its page has the focus.
  return HandleKeyboardEvent(event);
}

bool WindowUIMac::ProcessUnusedKey(const ui::KeyEvent& event) {
  // The main menu hears of it next.
  return false;
}

bool WindowUIMac::GetAcceleratorForCommandId(
    int command_id,
    ui::Accelerator* accelerator) const {
  return GetDefaultMacAcceleratorForCommandId(command_id, accelerator);
}

gfx::NativeWindow WindowUIMac::GetNativeWindow() const {
  return gfx::NativeWindow(ns_window_);
}

void WindowUIMac::Show() {
  const bool was_visible = ns_window_.visible;
  [ns_window_ makeKeyAndOrderFront:nil];
  window()->RestoreFocus();
  // On screen now, rather than once the main loop next goes idle, which at
  // startup is well after the browser is ready. The startup window already is.
  if (!was_visible) {
    [ns_window_ displayIfNeeded];
    [CATransaction flush];
  }
}

void WindowUIMac::ShowInactive() {
  [ns_window_ orderFront:nil];
}

void WindowUIMac::Hide() {
  [ns_window_ orderOut:nil];
}

bool WindowUIMac::IsVisible() const {
  return ns_window_.visible;
}

void WindowUIMac::Activate() {
  [ns_window_ makeKeyAndOrderFront:nil];
  [NSApp activate];
}

void WindowUIMac::Deactivate() {}

bool WindowUIMac::IsActive() const {
  // An extension's window over it may have focus instead.
  return ns_window_.mainWindow && !FiberExtensionWindow::IsActiveOver(window());
}

bool WindowUIMac::IsOnCurrentWorkspace() const {
  return ns_window_.onActiveSpace;
}

bool WindowUIMac::IsVisibleOnAllWorkspaces() const {
  return ns_window_.collectionBehavior &
         NSWindowCollectionBehaviorCanJoinAllSpaces;
}

bool WindowUIMac::IsVisibleOnScreen() const {
  return ns_window_.occlusionState & NSWindowOcclusionStateVisible;
}

void WindowUIMac::SetBounds(const gfx::Rect& bounds) {
  [ns_window_ setFrame:gfx::ScreenRectToNSRect(bounds) display:YES];
}

gfx::Rect WindowUIMac::GetBounds() const {
  return gfx::ScreenRectFromNSRect(ns_window_.frame);
}

gfx::Rect WindowUIMac::GetRestoredBounds() const {
  return IsFullscreen() ? restored_bounds_ : GetBounds();
}

ui::mojom::WindowShowState WindowUIMac::GetRestoredState() const {
  return ui::mojom::WindowShowState::kDefault;
}

gfx::Size WindowUIMac::GetContentsSize() const {
  return gfx::Size(NSSizeToCGSize(ns_window_.contentView.bounds.size)) -
         gfx::Size(0, address_bar_height());
}

void WindowUIMac::SetContentsSize(const gfx::Size& size) {
  [ns_window_ setContentSize:NSMakeSize(size.width(),
                                        size.height() + address_bar_height())];
}

bool WindowUIMac::IsMaximized() const {
  return ns_window_.zoomed;
}

bool WindowUIMac::IsMinimized() const {
  return ns_window_.miniaturized;
}

bool WindowUIMac::IsFullscreen() const {
  return ns_window_.styleMask & NSWindowStyleMaskFullScreen;
}

void WindowUIMac::SetFullscreen(bool fullscreen) {
  if (IsFullscreen() != fullscreen) {
    [ns_window_ toggleFullScreen:nil];
  }
}

void WindowUIMac::Maximize() {
  if (!IsMaximized()) {
    [ns_window_ zoom:nil];
  }
}

void WindowUIMac::Minimize() {
  [ns_window_ miniaturize:nil];
}

void WindowUIMac::Restore() {
  if (IsMinimized()) {
    [ns_window_ deminiaturize:nil];
  } else if (IsFullscreen()) {
    [ns_window_ toggleFullScreen:nil];
  } else if (IsMaximized()) {
    [ns_window_ zoom:nil];
  }
}

void WindowUIMac::FlashFrame(bool flash) {
  if (flash) {
    [NSApp requestUserAttention:NSInformationalRequest];
  }
}

ui::ZOrderLevel WindowUIMac::GetZOrderLevel() const {
  return ns_window_.level == NSFloatingWindowLevel
             ? ui::ZOrderLevel::kFloatingWindow
             : ui::ZOrderLevel::kNormal;
}

void WindowUIMac::SetZOrderLevel(ui::ZOrderLevel order) {
  ns_window_.level = order == ui::ZOrderLevel::kNormal ? NSNormalWindowLevel
                                                       : NSFloatingWindowLevel;
}

}  // namespace fiber
