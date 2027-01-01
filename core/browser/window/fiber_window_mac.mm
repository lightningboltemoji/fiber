#import "fiber/browser/window/fiber_window_mac.h"

#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>

#include <algorithm>

#include "base/apple/foundation_util.h"
#include "chrome/app/chrome_command_ids.h"
#include "fiber/branding/mark.h"
#include "fiber/browser/window/window_controls_mac.h"
#include "fiber/browser/window/window_ui_mac.h"

namespace {

constexpr NSSize kDefaultSize = {1280, 820};
constexpr NSSize kMinSize = {480, 320};
constexpr NSTimeInterval kReturnDuration = 0.25;
// A veil's black.
constexpr CGFloat kVeilOpacity = 0.6;

constexpr NSWindowStyleMask kStyle =
    NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
    NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable |
    NSWindowStyleMaskFullSizeContentView;

}  // namespace

@interface NSWindow (Private)
+ (Class)frameViewClassForStyleMask:(NSWindowStyleMask)style;
@end

@interface FiberWindow ()
+ (BOOL)hidesTrafficLights;
@end

@implementation FiberWindow {
  CALayer* _veil;
  NSBox* _cover;
}

@synthesize owner = _owner;

+ (Class)frameViewClassForStyleMask:(NSWindowStyleMask)style {
  return FiberFrameViewClass([super frameViewClassForStyleMask:style]);
}

+ (FiberWindow*)windowWithFrame:(NSRect)frame incognito:(BOOL)incognito {
  FiberWindow* window = [[self alloc]
      initWithContentRect:NSIsEmptyRect(frame)
                              ? NSRect{NSZeroPoint, kDefaultSize}
                              : [NSWindow contentRectForFrameRect:frame
                                                        styleMask:kStyle]
                styleMask:kStyle
                  backing:NSBackingStoreBuffered
                    defer:NO];
  window.releasedWhenClosed = NO;
  window.delegate = window;
  window.minSize = kMinSize;
  window.title = @"Fiber";
  if (incognito) {
    // The page keeps the system's appearance.
    window.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
  }
  // The page fills it, under the traffic lights. The title is for the Window
  // menu and Mission Control. Pages under the title bar get its clicks and
  // don't move the window, by a patch to RenderWidgetHostViewCocoa's
  // -mouseDownCanMoveWindow.
  window.titleVisibility = NSWindowTitleHidden;
  window.titlebarAppearsTransparent = YES;
  window.acceptsMouseMovedEvents = YES;
  window.collectionBehavior |= NSWindowCollectionBehaviorFullScreenPrimary;
  // Fiber has its own tabs; keeps AppKit from merging windows.
  window.tabbingMode = NSWindowTabbingModeDisallowed;
  window.contentView.wantsLayer = YES;
  for (NSWindowButton button :
       {NSWindowCloseButton, NSWindowMiniaturizeButton, NSWindowZoomButton}) {
    // Until the tabs are open (FiberWindowControls).
    [window standardWindowButton:button].hidden = [self hidesTrafficLights];
  }
  if (NSIsEmptyRect(frame)) {
    [window center];
  }
  return window;
}

+ (BOOL)hidesTrafficLights {
  return YES;
}

+ (CGFloat)titleBarHeight {
  return NSHeight([NSWindow
      frameRectForContentRect:NSZeroRect
                    styleMask:kStyle & ~NSWindowStyleMaskFullSizeContentView]);
}

// AppKit has a layer all across the title bar that samples what's behind it,
// for nothing to be seen by. It does so again whenever a page moves there,
// which costs as much as a panel's glass.
- (void)quietTitleBar {
  NSView* titleBar = [self standardWindowButton:NSWindowCloseButton].superview;
  Class backdrop = NSClassFromString(@"CABackdropLayer");
  for (CALayer* layer in titleBar.layer.sublayers) {
    if ([layer isKindOfClass:backdrop] && layer.filters.count == 0) {
      layer.hidden = YES;
    }
  }
}

- (void)holdPage {
  _cover = [[NSBox alloc] initWithFrame:self.contentView.bounds];
  _cover.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
  _cover.boxType = NSBoxCustom;
  _cover.borderWidth = 0;
  _cover.fillColor = NSColor.windowBackgroundColor;
  _cover.wantsLayer = YES;
  _cover.layer.zPosition = 2000;
  NSImage* mark = [[NSImage alloc]
      initWithData:[@(fiber::kMarkSvg) dataUsingEncoding:NSUTF8StringEncoding]];
  [mark setTemplate:YES];
  // As stand_in.rs has it.
  constexpr CGFloat kHeight = 184;
  mark.size = NSMakeSize(kHeight * mark.size.width / mark.size.height, kHeight);
  NSImageView* view = [NSImageView imageViewWithImage:mark];
  view.contentTintColor = [NSColor colorWithSRGBRed:0x80 / 255.0
                                              green:0x80 / 255.0
                                               blue:0x80 / 255.0
                                              alpha:0x38 / 255.0];
  view.frame = _cover.contentView.bounds;
  view.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
  [_cover.contentView addSubview:view];
  [self.contentView addSubview:_cover];
}

- (void)showPage {
  [_cover removeFromSuperview];
  _cover = nil;
}

- (void)setRoomForDevTools:(NSSize)devtools {
  const NSSize least = NSMakeSize(kMinSize.width + devtools.width,
                                  kMinSize.height + devtools.height);
  if (NSEqualSizes(least, self.minSize)) {
    return;
  }
  self.minSize = least;
  NSRect frame = self.frame;
  if (self.styleMask & NSWindowStyleMaskFullScreen ||
      (NSWidth(frame) >= least.width && NSHeight(frame) >= least.height)) {
    return;
  }
  // From its top left corner.
  const CGFloat top = NSMaxY(frame);
  frame.size.width = std::max(NSWidth(frame), least.width);
  frame.size.height = std::max(NSHeight(frame), least.height);
  frame.origin.y = top - NSHeight(frame);
  [self setFrame:frame display:YES];
}

- (void)returnFromQuit {
  if (self.alphaValue == 1) {
    return;
  }
  [self setVeil:0 duration:kReturnDuration];
  [NSAnimationContext runAnimationGroup:^(NSAnimationContext* context) {
    context.duration = kReturnDuration;
    self.animator.alphaValue = 1;
  }];
}

- (void)setVeil:(CGFloat)amount duration:(NSTimeInterval)duration {
  if (!_veil) {
    _veil = [CALayer layer];
    _veil.backgroundColor = NSColor.blackColor.CGColor;
    _veil.opacity = 0;
    _veil.zPosition = 1000;
    [self.contentView.layer addSublayer:_veil];
  }
  const float from = (_veil.presentationLayer ?: _veil).opacity;
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  _veil.frame = self.contentView.layer.bounds;
  _veil.opacity = amount * kVeilOpacity;
  if (duration > 0) {
    CABasicAnimation* animation =
        [CABasicAnimation animationWithKeyPath:@"opacity"];
    animation.fromValue = @(from);
    animation.toValue = @(_veil.opacity);
    animation.duration = duration;
    [_veil addAnimation:animation forKey:@"opacity"];
  } else {
    [_veil removeAnimationForKey:@"opacity"];
  }
  [CATransaction commit];
  if (self.owner) {
    self.owner->SetVeilBlur(amount, duration);
  }
}

// MARK: Events

- (void)sendEvent:(NSEvent*)event {
  if (!self.owner || !self.owner->HandleEvent(event)) {
    [super sendEvent:event];
    return;
  }
  const bool isPress = event.type == NSEventTypeLeftMouseDown ||
                       event.type == NSEventTypeRightMouseDown;
  if (isPress && !self.keyWindow) {
    // As AppKit does for a click it hears of.
    [self makeKeyAndOrderFront:nil];
  }
}

- (BOOL)performKeyEquivalent:(NSEvent*)event {
  // Before the page with focus sees the shortcut.
  return (self.owner && self.owner->HandleKeyEquivalent(event)) ||
         [super performKeyEquivalent:event];
}

- (BOOL)makeFirstResponder:(NSResponder*)responder {
  const BOOL made = [super makeFirstResponder:responder];
  if (self.owner) {
    self.owner->OnFocusChanged();
  }
  return made;
}

// MARK: The main menu

- (void)toggleToolbarShown:(id)sender {
  if (self.owner) {
    self.owner->overlay()->ToggleTabs();
  }
}

- (void)toggleCommandPalette:(id)sender {
  if (self.owner) {
    self.owner->ToggleCommandPalette();
  }
}

- (void)toggleKeyPassthrough:(id)sender {
  if (self.owner) {
    self.owner->ToggleKeyPassthrough();
  }
}

- (void)commandDispatch:(id)sender {
  if (self.owner) {
    self.owner->ExecuteCommand([sender tag], /*event=*/nil);
  }
}

// For items that open their page where the modifier keys say, like History's.
- (void)commandDispatchUsingKeyModifiers:(id)sender {
  if (self.owner) {
    self.owner->ExecuteCommand([sender tag], NSApp.currentEvent);
  }
}

- (BOOL)validateUserInterfaceItem:(id<NSValidatedUserInterfaceItem>)item {
  const SEL action = item.action;
  NSMenuItem* menuItem = base::apple::ObjCCast<NSMenuItem>(item);
  if (action == @selector(commandDispatch:) ||
      action == @selector(commandDispatchUsingKeyModifiers:)) {
    // Pin Tab has a checkmark on a pinned tab, as in Chrome.
    if (item.tag == IDC_WINDOW_PIN_TAB && self.owner) {
      menuItem.state = self.owner->IsActiveTabPinned() ? NSControlStateValueOn
                                                       : NSControlStateValueOff;
    }
    return self.owner && self.owner->IsCommandEnabled(item.tag);
  }
  if (action == @selector(toggleToolbarShown:)) {
    menuItem.title = self.owner && self.owner->overlay()->ShowsTabs()
                         ? @"Hide Tabs"
                         : @"Show Tabs";
    return self.owner && !self.owner->HasAddressBar();
  }
  if (action == @selector(toggleCommandPalette:)) {
    return self.owner && !self.owner->HasAddressBar();
  }
  if (action == @selector(toggleKeyPassthrough:)) {
    const bool isOn = self.owner && self.owner->HasKeyPassthrough();
    menuItem.state = isOn ? NSControlStateValueOn : NSControlStateValueOff;
    return isOn || (self.owner && self.owner->CanStartKeyPassthrough());
  }
  return [super validateUserInterfaceItem:item];
}

- (BOOL)validateMenuItem:(NSMenuItem*)item {
  return [self validateUserInterfaceItem:item];
}

// MARK: NSWindowDelegate

// Closing goes through the browser, which runs unload handlers and closes the
// tabs first; the window really closes when its owner is done with it.
- (BOOL)windowShouldClose:(NSWindow*)sender {
  if (!self.owner) {
    return YES;
  }
  self.owner->OnCloseRequested();
  return NO;
}

- (void)windowDidBecomeMain:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnActivationChanged(true);
  }
}

- (void)windowDidResignMain:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnActivationChanged(false);
  }
}

- (void)windowDidBecomeKey:(NSNotification*)notification {
  [self quietTitleBar];
  if (self.owner) {
    self.owner->OnFocusChanged();
  }
}

- (void)windowDidResignKey:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnFocusChanged();
  }
}

- (void)windowDidMove:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnFrameChanged();
  }
}

- (void)windowDidResize:(NSNotification*)notification {
  if (self.owner && !self.inLiveResize) {
    self.owner->OnFrameChanged();
  }
}

- (void)windowDidEndLiveResize:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnFrameChanged();
  }
}

- (void)windowWillEnterFullScreen:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnFullscreenChanging(true);
  }
}

- (void)windowWillExitFullScreen:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnFullscreenChanging(false);
  }
}

- (void)windowDidEnterFullScreen:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnFullscreenChanged();
  }
}

- (void)windowDidExitFullScreen:(NSNotification*)notification {
  if (self.owner) {
    self.owner->OnFullscreenChanged();
  }
}

@end

@implementation FiberPopupWindow

+ (Class)frameViewClassForStyleMask:(NSWindowStyleMask)style {
  return [NSWindow frameViewClassForStyleMask:style];
}

+ (BOOL)hidesTrafficLights {
  return NO;
}

@end
