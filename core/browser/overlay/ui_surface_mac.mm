#include "fiber/browser/overlay/ui_surface_mac.h"

#import <QuartzCore/QuartzCore.h>

#include <algorithm>
#include <array>
#include <cmath>

#include "base/apple/foundation_util.h"
#include "base/apple/owned_objc.h"
#include "base/compiler_specific.h"
#include "base/containers/span.h"
#include "base/memory/raw_ptr.h"
#include "base/strings/sys_string_conversions.h"
#include "base/strings/utf_string_conversions.h"
#include "base/time/time.h"
#include "fiber/browser/overlay/frame_log.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#import "fiber/browser/overlay/ui_view_mac.h"
#import "fiber/browser/window/fiber_window_mac.h"
#include "fiber/browser/window/pages_view_mac.h"
#include "ui/events/event.h"
#include "ui/events/event_utils.h"
#include "ui/events/keycodes/keyboard_codes.h"
#include "ui/gfx/mac/coordinate_conversion.h"
#include "ui/gfx/range/range.h"

@interface CATransaction (FiberPrivate)
+ (void)setLowLatency:(BOOL)lowLatency;
@end

@interface FiberUiSurfaceBridge : NSObject <FiberUiViewDelegate>
// Null until it's ready to hear of the view, and as it goes.
@property(nonatomic, assign) fiber::UiSurfaceMac* owner;
@end

@implementation FiberUiSurfaceBridge

@synthesize owner = _owner;

- (void)uiViewWantsFrame {
  if (_owner) {
    // One for what the UI draws and for the pages it moves, or they'd reach the
    // display a frame apart.
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    // The window server otherwise has to be done with a frame some 4 ms before
    // the refresh it's for, which is about as long as the glass takes it. With
    // this, under 1 ms before will do. There's no public way to ask.
    if ([CATransaction respondsToSelector:@selector(setLowLatency:)]) {
      [CATransaction setLowLatency:YES];
    }
    _owner->overlay().OnFrame();
    [CATransaction commit];
    // The frame may have closed the window.
    if (fiber::FrameLog* log =
            _owner ? _owner->overlay().frame_log() : nullptr) {
      log->DidCommit();
    }
  }
}

- (void)uiViewDidResize {
  if (_owner) {
    _owner->overlay().StartFrames();
  }
}

- (void)uiViewDidChangeFocus:(BOOL)focused {
  // The window tells of it, once it's done.
}

- (BOOL)uiViewKeyDown:(NSEvent*)event {
  return _owner && _owner->HandleKey(event) & ui::ER_HANDLED;
}

- (void)uiViewOptionDidChange:(BOOL)held {
  if (_owner) {
    _owner->overlay().OnAltChanged(held);
  }
}

- (void)uiViewControlDidRelease {
  if (_owner) {
    _owner->overlay().OnControlReleased();
  }
}

- (void)uiViewCompose:(NSString*)text selection:(NSRange)selection {
  if (_owner) {
    _owner->overlay().Compose(
        base::SysNSStringToUTF16(text),
        gfx::Range(selection.location, NSMaxRange(selection)));
  }
}

- (void)uiViewCommit:(NSString*)text {
  if (_owner) {
    _owner->overlay().InsertText(base::SysNSStringToUTF16(text));
  }
}

- (NSString*)uiViewText:(NSRange*)selection {
  gfx::Range range;
  const std::u16string text =
      _owner ? _owner->overlay().GetText(&range) : std::u16string();
  *selection = range.ToNSRange();
  return base::SysUTF16ToNSString(text);
}

- (void)uiViewSelect:(NSRange)range {
  if (_owner) {
    _owner->overlay().SelectText(gfx::Range(range));
  }
}

- (BOOL)uiViewCaret:(NSRect*)caret {
  if (!_owner ||
      _owner->overlay().GetField() == fiber::UiOverlay::Field::kNone) {
    return NO;
  }
  *caret = _owner->overlay()
               .GetCaret()
               .value_or(gfx::Rect(gfx::Point(), gfx::Size(1, 1)))
               .ToCGRect();
  return YES;
}

- (void)uiViewEdit:(FiberUiEdit)edit {
  if (!_owner) {
    return;
  }
  fiber::UiOverlay& overlay = _owner->overlay();
  switch (edit) {
    case FiberUiEditCopy:
      overlay.Copy(/*cuts=*/false);
      break;
    case FiberUiEditCut:
      overlay.Copy(/*cuts=*/true);
      break;
    case FiberUiEditPaste:
      overlay.Paste();
      break;
    case FiberUiEditSelectAll:
      overlay.PressShortcut("a", /*shift=*/false);
      break;
    case FiberUiEditUndo:
      overlay.PressShortcut("z", /*shift=*/false);
      break;
    case FiberUiEditRedo:
      overlay.PressShortcut("z", /*shift=*/true);
      break;
  }
}

- (void)uiViewPressKey:(const char*)key shift:(BOOL)shift {
  if (_owner) {
    _owner->overlay().PressKey(key, /*command=*/false, shift);
  }
}

- (void)uiViewPressNode:(uint64_t)node rightButton:(BOOL)rightButton {
  if (_owner) {
    _owner->overlay().PressNode(node, rightButton);
  }
}

- (void)uiViewWantsAccessibility {
  if (_owner) {
    _owner->TellAccessibility();
  }
}

@end

namespace fiber {

namespace {

// Long enough that what comes and goes, such as a link's URL, keeps its memory.
constexpr base::TimeDelta kIdleTime = base::Seconds(10);
constexpr size_t kMaxPanels = 64;
constexpr size_t kMaxShades = 8;
// What a wheel's notch scrolls, where AppKit counts lines.
constexpr float kLineHeight = 40;

gfx::PointF LocationOf(NSEvent* event) {
  return ui::EventLocationFromNative(base::apple::OwnedNSEvent(event));
}

}  // namespace

// static
std::unique_ptr<UiSurface> UiSurface::Create(UiOverlay& overlay,
                                             PagesView& pages) {
  return std::make_unique<UiSurfaceMac>(overlay,
                                        static_cast<PagesViewMac&>(pages));
}

UiSurfaceMac::UiSurfaceMac(UiOverlay& overlay, PagesViewMac& pages)
    : overlay_(overlay),
      pages_(pages),
      bridge_([[FiberUiSurfaceBridge alloc] init]),
      view_([[FiberUiView alloc] initWithDelegate:bridge_]) {
  NSView* pages_view = pages.view();
  view_.frame = pages_view.frame;
  [pages_view.superview addSubview:view_
                        positioned:NSWindowAbove
                        relativeTo:pages_view];
  bridge_.owner = this;
}

UiSurfaceMac::~UiSurfaceMac() {
  bridge_.owner = nullptr;
  [view_ stopFrames];
  [view_ removeFromSuperview];
}

NSWindow* UiSurfaceMac::window() const {
  return view_.window;
}

void UiSurfaceMac::StartFrames() {
  [view_ startFrames];
}

void UiSurfaceMac::StopFrames() {
  [view_ stopFrames];
}

base::TimeTicks UiSurfaceMac::GetFrameTime() const {
  return base::TimeTicks::Now() -
         base::Seconds(CACurrentMediaTime() - view_.frameTime);
}

gfx::NativeView UiSurfaceMac::GetView() const {
  return gfx::NativeView(window().contentView);
}

gfx::Size UiSurfaceMac::GetSize() const {
  return gfx::Size(NSSizeToCGSize(view_.bounds.size));
}

float UiSurfaceMac::GetScale() const {
  return window() ? window().backingScaleFactor : 2;
}

gfx::Vector2d UiSurfaceMac::GetOrigin() const {
  return gfx::ScreenRectFromNSRect(
             [window() convertRectToScreen:[view_ convertRect:view_.bounds
                                                       toView:nil]])
      .OffsetFromOrigin();
}

bool UiSurfaceMac::HasGpu() {
  return true;
}

FiberUi* UiSurfaceMac::MakeUi(void (*changed)(void*),
                               void (*wake)(void*),
                               void* data) {
  const gfx::Size size = GetSize();
  return Lib()->fiber_ui_new(size.width(), size.height(), GetScale(),
                             (__bridge void*)view_.picture, changed, wake,
                             data);
}

bool UiSurfaceMac::FitUi() {
  return true;
}

bool UiSurfaceMac::CanDraw() const {
  return overlay_->ui() != nullptr;
}

FiberUiFrame UiSurfaceMac::Draw() {
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  // In the transaction, the UI's picture has everything else in it wait for the
  // GPU: the panels under it are to go with it, but pages by themselves aren't.
  const BOOL together = !Lib()->fiber_ui_moves_apart(overlay_->ui());
  if (view_.picture.presentsWithTransaction != together) {
    view_.picture.presentsWithTransaction = together;
  }
  const FiberUiFrame frame = Lib()->fiber_ui_frame(
      overlay_->ui(), view_.frameShows - CACurrentMediaTime());
  if (frame == FIBER_UI_DREW) {
    idle_timer_.Stop();
    view_.picture.contentsScale = GetScale();
    view_.picture.hidden = NO;
    PlaceUnderlay();
  }
  [CATransaction commit];
  return frame;
}

void UiSurfaceMac::PlaceUnderlay() {
  std::array<FiberUiPanel, kMaxPanels> panels;
  std::array<FiberUiShade, kMaxShades> shades;
  FiberUi* ui = overlay_->ui();
  auto placed_panels = base::span(panels).first(
      Lib()->fiber_ui_panels(ui, panels.data(), panels.size()));
  auto placed_shades = base::span(shades).first(
      Lib()->fiber_ui_shades(ui, shades.data(), shades.size()));
  // One without corners is the veil over the whole window, which the pages are
  // blurred under.
  auto veil = std::ranges::find(placed_panels, 0.f, &FiberUiPanel::radius);
  pages_->SetBlur(veil != placed_panels.end() ? veil->opacity : 0);
  std::vector<FiberUiPanel> glass;
  std::ranges::copy_if(
      placed_panels, std::back_inserter(glass),
      [](const FiberUiPanel& panel) { return panel.radius > 0; });
  [view_ setPanels:glass shades:placed_shades];
}

void UiSurfaceMac::Hide() {
  if (view_.picture.hidden) {
    return;
  }
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  view_.picture.hidden = YES;
  [view_ setPanels:{} shades:{}];
  [CATransaction commit];
  pages_->SetBlur(0);
  idle_timer_.Start(FROM_HERE, kIdleTime, this, &UiSurfaceMac::FreeMemory);
}

void UiSurfaceMac::FreeMemory() {
  // Not by clearing the layer's `contents`, where it keeps its queue of frames:
  // it would never show another.
  Lib()->fiber_ui_clear(overlay_->ui());
}

NSView* UiSurfaceMac::OverPageWithFocus() const {
  NSView* first = base::apple::ObjCCast<NSView>(window().firstResponder);
  auto page = std::ranges::find_if(over_pages_, [first](NSView* page) {
    return first && [first isDescendantOf:page];
  });
  return page != over_pages_.end() ? *page : nil;
}

UiSurface::Focus UiSurfaceMac::GetFocus() const {
  NSResponder* first = window().firstResponder;
  return first == view_                ? Focus::kUi
         : !first || first == window() ? Focus::kWindow
         : OverPageWithFocus()         ? Focus::kOverPage
                                       : Focus::kPage;
}

void UiSurfaceMac::UpdateFocus() {
  const Focus focus = window().keyWindow ? GetFocus() : Focus::kNothing;
  NSView* page = OverPageWithFocus();
  if (focus == focus_ && page == focused_page_) {
    return;
  }
  const Focus before = std::exchange(focus_, focus);
  if (focus != Focus::kNothing && focus != Focus::kWindow) {
    focused_page_ = page;
  }
  if (focus != Focus::kUi) {
    secure_input_.reset();
  }
  overlay_->OnFocusChanged(focus, before);
}

void UiSurfaceMac::TakeFocus() {
  [window() makeFirstResponder:view_];
}

void UiSurfaceMac::UpdateTextInput() {
  const bool is_password = focus_ == Focus::kUi &&
                           overlay_->GetField() == UiOverlay::Field::kPassword;
  if (!is_password) {
    secure_input_.reset();
  } else if (!secure_input_) {
    secure_input_.emplace();
  }
  [view_ updateTextInput:is_password];
}

void UiSurfaceMac::UpdateAccessibility() {
  if (view_.accessibilityAsked) {
    TellAccessibility();
  }
}

void UiSurfaceMac::TellAccessibility() {
  if (!overlay_->ui()) {
    return;
  }
  const FiberUiNode* nodes;
  const size_t count = Lib()->fiber_ui_nodes(overlay_->ui(), &nodes);
  // SAFETY: There are `count` of them, until fiber_ui_nodes() is next called.
  [view_ updateAccessibility:UNSAFE_BUFFERS(base::span(nodes, count))];
}

void UiSurfaceMac::SetCursor(std::optional<int> cursor) {
  if (!cursor) {
    if (std::exchange(has_cursor_, false)) {
      [window() enableCursorRects];
      [window() resetCursorRects];
    }
    return;
  }
  if (!std::exchange(has_cursor_, true)) {
    [window() disableCursorRects];
  }
  switch (*cursor) {
    case FIBER_UI_HAND:
      [NSCursor.pointingHandCursor set];
      break;
    case FIBER_UI_I_BEAM:
      [NSCursor.IBeamCursor set];
      break;
    default:
      [NSCursor.arrowCursor set];
      break;
  }
}

bool UiSurfaceMac::IsMouseButtonDown() const {
  // One that's quick is up again by the time its press is handled.
  constexpr NSEventMask kPresses = NSEventMaskLeftMouseDown |
                                   NSEventMaskRightMouseDown |
                                   NSEventMaskOtherMouseDown;
  return NSEvent.pressedMouseButtons != 0 ||
         kPresses & NSEventMaskFromType(NSApp.currentEvent.type);
}

bool UiSurfaceMac::IsKeyRepeating() const {
  NSEvent* event = NSApp.currentEvent;
  return event.type == NSEventTypeKeyDown && event.isARepeat;
}

bool UiSurfaceMac::IsControlDown() const {
  return NSEvent.modifierFlags & NSEventModifierFlagControl;
}

bool UiSurfaceMac::IsOverPage(NSEvent* event) const {
  return OverPageAt(event) != nil;
}

std::optional<uint32_t> UiSurfaceMac::GetAccentColor() const {
  __block NSColor* color;
  [view_.effectiveAppearance performAsCurrentDrawingAppearance:^{
    color = [NSColor.controlAccentColor
        colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
  }];
  uint32_t rgb = 0;
  for (const CGFloat component :
       {color.redComponent, color.greenComponent, color.blueComponent}) {
    rgb = rgb << 8 | static_cast<uint32_t>(
                         std::lround(std::clamp(component, 0., 1.) * 255));
  }
  return rgb;
}

void UiSurfaceMac::ReturnFromQuit() {
  [base::apple::ObjCCast<FiberWindow>(view_.window) returnFromQuit];
}

void UiSurfaceMac::Beep() {
  NSBeep();
}

void UiSurfaceMac::AddPage(gfx::NativeView page) {
  NSView* view = page.GetNativeNSView();
  view.hidden = YES;
  view.wantsLayer = YES;
  view.layer.masksToBounds = YES;
  view.autoresizingMask = NSViewNotSizable;
  NSView* front = over_pages_.empty() ? view_ : over_pages_.back();
  [view_.superview addSubview:view positioned:NSWindowAbove relativeTo:front];
  over_pages_.push_back(view);
}

void UiSurfaceMac::RemovePage(gfx::NativeView page) {
  NSView* view = page.GetNativeNSView();
  std::erase(over_pages_, view);
  if (view.superview == view_.superview) {
    [view removeFromSuperview];
  }
  view.layer.cornerRadius = 0;
  view.alphaValue = 1;
  view.hidden = NO;
}

void UiSurfaceMac::PlacePage(gfx::NativeView page,
                             const FiberUiPanel& panel,
                             bool shows) {
  NSView* view = page.GetNativeNSView();
  const NSRect frame = NSMakeRect(
      std::round(panel.x),
      NSHeight(view_.bounds) - std::round(panel.y) - std::round(panel.height),
      std::round(panel.width), std::round(panel.height));
  if (!NSEqualRects(view.frame, frame)) {
    view.frame = frame;
  }
  view.layer.cornerRadius = panel.radius;
  view.alphaValue = panel.opacity;
  if (view.hidden == shows) {
    view.hidden = !shows;
  }
}

bool UiSurfaceMac::HasFocus(gfx::NativeView page) const {
  NSView* view = page.GetNativeNSView();
  // As its view goes, so does the first responder, before anyone's told.
  return OverPageWithFocus() == view ||
         (GetFocus() == Focus::kWindow && focused_page_ == view);
}

NSView* UiSurfaceMac::OverPageAt(NSEvent* event) const {
  const NSPoint point = [view_.superview convertPoint:event.locationInWindow
                                             fromView:nil];
  for (NSView* page : base::Reversed(over_pages_)) {
    if (!page.hidden && page.alphaValue > 0 &&
        NSPointInRect(point, page.frame)) {
      return page;
    }
  }
  return nil;
}

bool UiSurfaceMac::HandleEvent(NSEvent* event) {
  switch (event.type) {
    case NSEventTypeLeftMouseDown:
    case NSEventTypeRightMouseDown:
    case NSEventTypeOtherMouseDown:
      page_has_press_ = OverPageAt(event) != nil;
      [[fallthrough]];
    case NSEventTypeLeftMouseDragged:
    case NSEventTypeRightMouseDragged:
    case NSEventTypeOtherMouseDragged:
    case NSEventTypeLeftMouseUp:
    case NSEventTypeRightMouseUp:
    case NSEventTypeOtherMouseUp: {
      ui::MouseEvent mouse_event{base::apple::OwnedNSEvent(event)};
      if (event.type == NSEventTypeLeftMouseDown) {
        is_control_click_ = event.modifierFlags & NSEventModifierFlagControl;
      }
      if (is_control_click_ &&
          mouse_event.changed_button_flags() & ui::EF_LEFT_MOUSE_BUTTON) {
        mouse_event.set_changed_button_flags(ui::EF_RIGHT_MOUSE_BUTTON);
      }
      overlay_->OnMouseEvent(mouse_event, page_has_press_);
      return mouse_event.handled();
    }
    case NSEventTypeMouseMoved: {
      ui::MouseEvent mouse_event{base::apple::OwnedNSEvent(event)};
      overlay_->OnMouseEvent(mouse_event, OverPageAt(event) != nil);
      return mouse_event.handled();
    }
    case NSEventTypeScrollWheel: {
      const bool is_over_page = OverPageAt(event) != nil;
      const gfx::PointF at = LocationOf(event);
      const base::TimeTicks now = base::TimeTicks::Now();
      if (event.phase == NSEventPhaseNone &&
          event.momentumPhase == NSEventPhaseNone) {
        const float unit = event.hasPreciseScrollingDeltas ? 1 : kLineHeight;
        ui::MouseWheelEvent wheel_event(
            gfx::Vector2d(std::round(event.scrollingDeltaX * unit),
                          std::round(event.scrollingDeltaY * unit)),
            at, at, now, ui::EF_NONE, ui::EF_NONE);
        overlay_->OnMouseEvent(wheel_event, is_over_page);
        return wheel_event.handled();
      }
      if (event.momentumPhase != NSEventPhaseNone) {
        // The UI has coasting of its own.
        return coasts_;
      }
      const bool lifts =
          event.phase & (NSEventPhaseEnded | NSEventPhaseCancelled);
      ui::ScrollEvent scroll_event(
          lifts ? ui::EventType::kScrollFlingStart : ui::EventType::kScroll, at,
          at, now, ui::EF_NONE, event.scrollingDeltaX, event.scrollingDeltaY,
          event.scrollingDeltaX, event.scrollingDeltaY, /*finger_count=*/2);
      overlay_->OnScrollEvent(scroll_event, is_over_page);
      coasts_ = scroll_event.handled();
      return coasts_;
    }
    case NSEventTypeKeyDown:
    case NSEventTypeKeyUp:
      // The view hears of its own.
      return GetFocus() != Focus::kUi && HandleKey(event) != ui::ER_UNHANDLED;
    default:
      return false;
  }
}

bool UiSurfaceMac::HandleKeyEquivalent(NSEvent* event) {
  constexpr NSEventModifierFlags kShortcuts =
      NSEventModifierFlagCommand | NSEventModifierFlagControl;
  // AppKit asks about the arrows and the like too, which the view gets as keys.
  return event.type == NSEventTypeKeyDown && event.modifierFlags & kShortcuts &&
         GetFocus() == Focus::kUi && HandleKey(event) & ui::ER_HANDLED;
}

ui::EventResult UiSurfaceMac::HandleKey(NSEvent* event) {
  ui::KeyEvent key_event{base::apple::OwnedNSEvent(event)};
  overlay_->OnKeyEvent(key_event);
  return key_event.result();
}

}  // namespace fiber
