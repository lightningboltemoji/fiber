#import "fiber/browser/swipe/fiber_history_swiper.h"

#include <cmath>

#include "base/apple/scoped_cftyperef.h"
#include "content/public/browser/web_contents.h"
#import "fiber/browser/scroll/even_momentum.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/window_ui.h"
#include "third_party/blink/public/common/input/web_gesture_event.h"
#include "ui/events/blink/did_overscroll_params.h"
#include "ui/gfx/native_ui_types.h"

namespace {

// Scrolling this far up or down before the gesture turns horizontal makes it a
// scroll, not a swipe.
constexpr CGFloat kVerticalScrollDistance = 10;

// Tells whoever has had the gesture so far that it's over.
NSEvent* Cancelled(NSEvent* event) {
  base::apple::ScopedCFTypeRef<CGEventRef> cancelled(
      CGEventCreateCopy(event.CGEvent));
  CGEventSetIntegerValueField(cancelled.get(), kCGScrollWheelEventScrollPhase,
                              kCGScrollPhaseCancelled);
  for (const CGEventField delta :
       {kCGScrollWheelEventDeltaAxis1, kCGScrollWheelEventDeltaAxis2,
        kCGScrollWheelEventFixedPtDeltaAxis1,
        kCGScrollWheelEventFixedPtDeltaAxis2,
        kCGScrollWheelEventPointDeltaAxis1,
        kCGScrollWheelEventPointDeltaAxis2}) {
    CGEventSetIntegerValueField(cancelled.get(), delta, 0);
  }
  return [NSEvent eventWithCGEvent:cancelled.get()];
}

}  // namespace

@implementation FiberHistorySwiper {
  // Whether the page passed up the gesture's first scroll…
  BOOL _firstScrollUnconsumed;
  // …and let it overscroll sideways (its overscroll-behavior allows it). A
  // swipe needs both.
  BOOL _overscrollTriggeredByRenderer;
  // Set from the gesture's scroll-begin until the page reports on its first
  // scroll.
  BOOL _waitingForFirstGestureScroll;
  NSSize _scrollDelta;
  // The gesture can't become a swipe.
  BOOL _ruledOut;
  FiberEvenMomentum* _momentum;
}

@synthesize delegate = _delegate;

- (instancetype)initWithDelegate:(id<HistorySwiperDelegate>)delegate {
  if ((self = [super init])) {
    _delegate = delegate;
    _momentum = [[FiberEvenMomentum alloc]
        initWithView:[delegate viewThatWantsHistoryOverlay]];
  }
  return self;
}

- (BOOL)handleEvent:(NSEvent*)event {
  if (event.type != NSEventTypeScrollWheel) {
    return NO;
  }
  if ([_momentum handleEvent:event]) {
    return YES;
  }
  if (event.phase == NSEventPhaseBegan) {
    _scrollDelta = NSZeroSize;
    _ruledOut = NO;
    _firstScrollUnconsumed = NO;
    _overscrollTriggeredByRenderer = NO;
  }
  // Only a gesture's own scrolls start a swipe: not a mouse wheel's (no
  // phase), nor momentum after the fingers lift.
  if (event.phase != NSEventPhaseChanged || _ruledOut) {
    return NO;
  }

  _scrollDelta.width += event.scrollingDeltaX;
  _scrollDelta.height += event.scrollingDeltaY;
  if (std::abs(_scrollDelta.height) >= std::abs(_scrollDelta.width)) {
    _ruledOut = std::abs(_scrollDelta.height) > kVerticalScrollDistance;
    return NO;
  }

  if (!NSEvent.swipeTrackingFromScrollEventsEnabled ||
      ![_delegate shouldAllowHistorySwiping] || !_firstScrollUnconsumed ||
      !_overscrollTriggeredByRenderer) {
    return NO;
  }

  // Scrolling right goes back (fingers moving right, with natural scrolling).
  history_swiper::NavigationDirection direction =
      _scrollDelta.width > 0 ? history_swiper::kBackwards
                             : history_swiper::kForwards;
  if (![_delegate canNavigateInDirection:direction onWindow:event.window]) {
    _ruledOut = YES;
    return NO;
  }
  // Only the window's page swipes, not an extension window's over it.
  fiber::FiberBrowserWindow* window =
      fiber::FiberBrowserWindow::FromNativeWindow(
          gfx::NativeWindow(event.window));
  content::WebContents* contents =
      window ? window->GetActiveWebContents() : nullptr;
  const bool back = direction == history_swiper::kBackwards;
  if (!contents ||
      ![[_delegate viewThatWantsHistoryOverlay]
          isDescendantOf:contents->GetNativeView().GetNativeNSView()] ||
      !window->ui()->BeginHistorySwipe(contents, back)) {
    _ruledOut = YES;
    return NO;
  }
  // The rest of the gesture is the UI's, which hears of it before the page
  // does.
  _ruledOut = YES;
  // Or the page would stay as far past its edge as it has scrolled.
  [[_delegate viewThatWantsHistoryOverlay] scrollWheel:Cancelled(event)];
  if (back) {
    [_delegate backwardsSwipeNavigationLikely];
  }
  return YES;
}

- (void)rendererHandledGestureScrollEvent:(const blink::WebGestureEvent&)event
                                 consumed:(BOOL)consumed {
  switch (event.GetType()) {
    case blink::WebInputEvent::Type::kGestureScrollBegin:
      if (event.data.scroll_begin.synthetic ||
          event.data.scroll_begin.inertial_phase ==
              blink::WebGestureEvent::InertialPhaseState::kMomentum) {
        return;
      }
      _waitingForFirstGestureScroll = YES;
      break;
    case blink::WebInputEvent::Type::kGestureScrollUpdate:
      if (_waitingForFirstGestureScroll) {
        _firstScrollUnconsumed = !consumed;
      }
      _waitingForFirstGestureScroll = NO;
      break;
    default:
      break;
  }
}

- (void)onOverscrolled:(const ui::DidOverscrollParams&)params {
  _overscrollTriggeredByRenderer =
      params.overscroll_behavior.PropagatesXScroll();
}

- (void)touchesBeganWithEvent:(NSEvent*)event {
}

- (void)touchesMovedWithEvent:(NSEvent*)event {
}

- (void)touchesCancelledWithEvent:(NSEvent*)event {
}

- (void)touchesEndedWithEvent:(NSEvent*)event {
}

@end
