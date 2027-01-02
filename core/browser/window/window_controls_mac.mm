#import "fiber/browser/window/window_controls_mac.h"

#import <objc/runtime.h>

#include <algorithm>
#include <array>
#include <cmath>

#import "fiber/browser/overlay/glass_mac.h"

namespace {

// How far the capsule is from the window's edges.
constexpr CGFloat kEdgeInset = 16;
// How far it goes past the traffic lights, its rim included.
constexpr NSSize kPadding = {14, 13};
constexpr CGFloat kButtonHeight = 14;
constexpr CGFloat kSpacing = 8;
// The handle's width, as a share of the capsule's.
constexpr CGFloat kHandleShare = 2.0 / 3;
// How far the pointer moves before a press off the glass drags the window.
constexpr CGFloat kDragThreshold = 3;

// Makes `subclass` answer `value` to a CGFloat getter, except in fullscreen,
// where `base`'s own lets the title bar slide down with the menu bar.
void Override(Class subclass, Class base, NSString* name, CGFloat value) {
  const SEL selector = NSSelectorFromString(name);
  Method method = class_getInstanceMethod(base, selector);
  if (!method) {
    return;
  }
  using Getter = CGFloat (*)(NSView*, SEL);
  const Getter original =
      reinterpret_cast<Getter>(method_getImplementation(method));
  IMP getter = imp_implementationWithBlock(^CGFloat(NSView* frame_view) {
    return frame_view.window.styleMask & NSWindowStyleMaskFullScreen
               ? original(frame_view, selector)
               : value;
  });
  class_addMethod(subclass, selector, getter, method_getTypeEncoding(method));
}

}  // namespace

Class FiberFrameViewClass(Class base) {
  NSString* name = [@"Fiber" stringByAppendingString:NSStringFromClass(base)];
  if (Class made = NSClassFromString(name)) {
    return made;
  }
  Class subclass = objc_allocateClassPair(base, name.UTF8String, 0);
  if (!subclass) {
    return base;
  }
  Override(subclass, base, @"_minXTitlebarWidgetInset",
           kEdgeInset + kPadding.width);
  // The buttons are centered in it.
  Override(subclass, base, @"_titlebarHeight",
           2 * (kEdgeInset + kPadding.height) + kButtonHeight);
  class_addMethod(subclass, NSSelectorFromString(@"_shouldCenterTrafficLights"),
                  imp_implementationWithBlock(^BOOL(NSView* frame_view) {
                    return YES;
                  }),
                  "B@:");
  objc_registerClassPair(subclass);
  return subclass;
}

@implementation FiberWindowControls {
  __weak NSWindow* _window;
  NSView* _bar;
  // In the bar, as far from its top as from its bottom.
  NSRect _capsule;
  NSRect _handle;
  // The traffic lights', in the window.
  NSRect _buttonsFrame;
  BOOL _isShown;
}

- (instancetype)initWithWindow:(NSWindow*)window {
  if ((self = [super init])) {
    _window = window;
    [window layoutIfNeeded];
    _buttonsFrame = NSZeroRect;
    for (NSButton* button in [self buttons]) {
      _buttonsFrame = NSUnionRect(
          _buttonsFrame, [button convertRect:button.bounds toView:nil]);
    }
    const NSRect content = window.contentView.bounds;
    const NSRect capsule =
        NSInsetRect(_buttonsFrame, -kPadding.width, -kPadding.height);
    const CGFloat gap = NSMaxY(content) - NSMaxY(capsule);
    _bar = [[NSView alloc]
        initWithFrame:NSMakeRect(0, NSMinY(capsule) - gap, NSWidth(content),
                                 NSHeight(capsule) + 2 * gap)];
    _bar.autoresizingMask = NSViewWidthSizable | NSViewMinYMargin;
    _bar.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    _bar.hidden = YES;
    _bar.wantsLayer = YES;
    const NSRect inBar = NSOffsetRect(capsule, 0, -NSMinY(_bar.frame));
    _capsule = inBar;
    _handle =
        NSMakeRect(NSMaxX(inBar) + kSpacing, NSMinY(inBar),
                   std::round(NSWidth(inBar) * kHandleShare), NSHeight(inBar));
    FiberGlass* glass = [[FiberGlass alloc] initWithFrame:_bar.bounds];
    std::array<FiberUiPanel, 2> panels;
    std::ranges::transform(
        std::array{_capsule, _handle}, panels.begin(), [](NSRect rect) {
          return FiberUiPanel{.x = static_cast<float>(NSMinX(rect)),
                              .y = static_cast<float>(NSMinY(rect)),
                              .width = static_cast<float>(NSWidth(rect)),
                              .height = static_cast<float>(NSHeight(rect)),
                              .radius = static_cast<float>(NSHeight(rect) / 2),
                              .opacity = 1};
        });
    [glass setPanels:panels];
    [_bar addSubview:glass];
    NSImageView* hand = [NSImageView
        imageViewWithImage:
            [NSImage imageWithSystemSymbolName:@"hand.raised.fingers.spread"
                      accessibilityDescription:nil]];
    hand.symbolConfiguration = [NSImageSymbolConfiguration
        configurationWithPointSize:13
                            weight:NSFontWeightMedium];
    hand.contentTintColor = NSColor.tertiaryLabelColor;
    hand.frame = _handle;
    [_bar addSubview:hand];
    [window.contentView addSubview:_bar];
    [self setShown:NO];
  }
  return self;
}

- (NSArray<NSButton*>*)buttons {
  NSMutableArray* buttons = [NSMutableArray array];
  for (NSWindowButton button :
       {NSWindowCloseButton, NSWindowMiniaturizeButton, NSWindowZoomButton}) {
    if (NSButton* view = [_window standardWindowButton:button]) {
      [buttons addObject:view];
    }
  }
  return buttons;
}

// At once, as the window server is late with what AppKit fades while the pages
// move.
- (void)setShown:(BOOL)shown {
  const BOOL isFullScreen = _window.styleMask & NSWindowStyleMaskFullScreen;
  _isShown = shown && !isFullScreen;
  _bar.hidden = !_isShown;
  for (NSButton* button in [self buttons]) {
    // AppKit shows them with the menu bar in fullscreen, without the bar.
    button.hidden = !shown && !isFullScreen;
  }
}

- (BOOL)handleEvent:(NSEvent*)event click:(void (^)(NSEvent* event))click {
  const NSPoint at = event.locationInWindow;
  if (!_isShown || !NSPointInRect(at, _bar.frame)) {
    return NO;
  }
  if (event.type == NSEventTypeMouseMoved) {
    [NSPointInRect(at, _buttonsFrame) ? NSCursor.arrowCursor
                                      : NSCursor.openHandCursor set];
    return YES;
  }
  if (event.type != NSEventTypeLeftMouseDown) {
    return NO;
  }
  const NSPoint inBar = [_bar convertPoint:at fromView:nil];
  if (NSPointInRect(inBar, _capsule) || NSPointInRect(inBar, _handle)) {
    [_window performWindowDragWithEvent:event];
    return YES;
  }
  while (NSEvent* next =
             [_window nextEventMatchingMask:NSEventMaskLeftMouseDragged |
                                            NSEventMaskLeftMouseUp]) {
    if (next.type == NSEventTypeLeftMouseUp) {
      click(event);
      click(next);
      break;
    }
    if (std::hypot(next.locationInWindow.x - at.x,
                   next.locationInWindow.y - at.y) > kDragThreshold) {
      [_window performWindowDragWithEvent:event];
      break;
    }
  }
  return YES;
}

- (BOOL)isOverButtons:(NSEvent*)event {
  return _isShown && NSPointInRect(event.locationInWindow, _buttonsFrame);
}

@end
