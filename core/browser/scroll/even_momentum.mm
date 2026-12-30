#import "fiber/browser/scroll/even_momentum.h"

#import <QuartzCore/QuartzCore.h>
#include <time.h>

#include <algorithm>
#include <cmath>
#include <utility>

#include "base/apple/scoped_cftyperef.h"
#include "fiber/browser/hooks/scroll_fractions.h"

namespace {

// These are what came closest to the smooth curve through each of some twenty
// recorded flicks, gentle and hard.

// How closely the page follows the events, per second. The faster it goes, the
// closer: slow, they're a point here and there.
constexpr double kFollowsSlow = 6;
constexpr double kFollowsFast = 55;
// In points a second.
constexpr double kFast = 1200;
// How fast it slows down by itself between them, per second.
constexpr double kDrag = 4.5;
// The same, once it's further on than the event that has yet to come.
constexpr double kDragAhead = 27;
// The page glides through no more than this, in seconds, that the browser was
// busy for. Then it goes by what macOS sent meanwhile.
constexpr CFTimeInterval kLongestFrame = 0.025;
// Once macOS says it's over, what's left goes in this share at a time.
constexpr double kLastShare = 0.5;
// With no events for this long, in seconds, there won't be more: the end of a
// flick can go to another view.
constexpr CFTimeInterval kLongestWait = 0.25;

// One way of the two that a page scrolls, in points since the flick began.
struct Axis {
  // Where macOS has it, by the last event.
  double told = 0;
  // Where it is on the curve, and how fast it goes.
  double at = 0;
  double speed = 0;
  // How far the page has been moved, in whole pixels.
  double sent = 0;

  // By the flick's first event, which the page gets as it is.
  explicit Axis(double first = 0) : told(first), at(first), sent(first) {}

  // `since` is the time since the last event before `told` changed, or 0 if it
  // hasn't.
  void Move(CFTimeInterval time, CFTimeInterval since) {
    time = std::min(time, kLongestFrame);
    at += speed * time;
    speed *= std::exp(-kDrag * time);
    const double direction = std::copysign(1, told);
    if (since > 0) {
      const double follows = std::lerp(kFollowsSlow, kFollowsFast,
                                       std::min(std::abs(speed) / kFast, 1.0));
      const double off = told - at;
      const double share = 1 - std::exp(-follows * since);
      at += (1 - std::exp(-2 * follows * since)) * off;
      speed += share * share * off / since;
      if (speed * direction < 0) {
        speed = 0;
      }
    } else if ((at - told) * direction > 1) {
      speed *= std::exp(-kDragAhead * time);
    }
  }

  // Up to `to`, but never back.
  double Send(double to, double pixel) {
    const double way = std::round(to / pixel) * pixel - sent;
    if (way * told <= 0) {
      return 0;
    }
    sent += way;
    return way;
  }

  bool IsThere() const { return (told - sent) * told <= 0; }
};

}  // namespace

@implementation FiberEvenMomentum {
  __weak NSView* _view;
  CADisplayLink* _displayLink;
  // The last of the flick's events, for what else they say.
  NSEvent* _event;
  // Its end, held until the page is there.
  NSEvent* _end;
  Axis _x;
  Axis _y;
  // The refreshes that the last frame and the last events were in, or 0 before
  // the first frame.
  CFTimeInterval _frame;
  CFTimeInterval _told;
  BOOL _hasEvents;
  BOOL _isSending;
}

- (instancetype)initWithView:(NSView*)view {
  if ((self = [super init])) {
    _view = view;
  }
  return self;
}

- (void)dealloc {
  [_displayLink invalidate];
}

- (BOOL)handleEvent:(NSEvent*)event {
  if (_isSending) {
    return NO;
  }
  switch (event.momentumPhase) {
    case NSEventPhaseBegan:
      [self stop];
      if (event.hasPreciseScrollingDeltas) {
        _event = event;
        _x = Axis(event.scrollingDeltaX);
        _y = Axis(event.scrollingDeltaY);
        [self startFrames];
      }
      // It's this refresh's.
      return NO;
    case NSEventPhaseChanged:
      if (!_event) {
        return NO;
      }
      _event = event;
      _x.told += event.scrollingDeltaX;
      _y.told += event.scrollingDeltaY;
      _hasEvents = YES;
      return YES;
    case NSEventPhaseEnded:
    case NSEventPhaseCancelled:
      if (!_event) {
        return NO;
      }
      _end = event;
      return YES;
    default:
      // Fingers are back, and the page stops under them.
      [self stop];
      return NO;
  }
}

- (void)startFrames {
  _displayLink = [_view displayLinkWithTarget:self
                                     selector:@selector(displayFrame:)];
  // A display that can slow down does, unless it's told not to.
  if (const float most = _view.window.screen.maximumFramesPerSecond; most > 0) {
    _displayLink.preferredFrameRateRange =
        CAFrameRateRangeMake(std::min(most, 60.f), most, most);
  }
  [_displayLink addToRunLoop:NSRunLoop.mainRunLoop
                     forMode:NSRunLoopCommonModes];
}

- (void)displayFrame:(CADisplayLink*)link {
  const CFTimeInterval now = link.timestamp;
  if (_frame == 0) {
    // The flick's first event has moved the page already, in the refresh that
    // this is in or the one before, and says how fast it goes.
    _frame = _told = now;
    _x.speed = _x.sent / link.duration;
    _y.speed = _y.sent / link.duration;
    if (!_hasEvents) {
      return;
    }
  }
  const CFTimeInterval time = now - std::exchange(_frame, now);
  if (_end || now - _told > kLongestWait) {
    [self finish:kLastShare];
    if (_x.IsThere() && _y.IsThere()) {
      [self stop];
    }
    return;
  }
  const CFTimeInterval since =
      std::exchange(_hasEvents, NO)
          ? std::max(now - std::exchange(_told, now), link.duration)
          : 0;
  _x.Move(time, since);
  _y.Move(time, since);
  [self sendX:_x.Send(_x.at, self.pixel) y:_y.Send(_y.at, self.pixel)];
}

- (CGFloat)pixel {
  return 1 / std::max(_view.window.backingScaleFactor, 1.0);
}

// Sends `share` of what's left, or all of it once that's little.
- (void)finish:(double)share {
  auto rest = [share](const Axis& axis) {
    const double left = axis.told - axis.sent;
    return axis.sent + (std::abs(left) > 2 ? left * share : left);
  };
  [self sendX:_x.Send(rest(_x), self.pixel) y:_y.Send(rest(_y), self.pixel)];
}

- (void)sendX:(double)x y:(double)y {
  if (x == 0 && y == 0) {
    return;
  }
  base::apple::ScopedCFTypeRef<CGEventRef> event(
      CGEventCreateCopy(_event.CGEvent));
  CGEventSetTimestamp(event.get(), clock_gettime_nsec_np(CLOCK_UPTIME_RAW));
  fiber::SetScrollFractions(event.get(), x, y);
  [self send:[NSEvent eventWithCGEvent:event.get()]];
}

- (void)send:(NSEvent*)event {
  _isSending = YES;
  [_view scrollWheel:event];
  _isSending = NO;
}

- (void)stop {
  [_displayLink invalidate];
  _displayLink = nil;
  if (_event) {
    // It can be a whole flick, if the browser was busy for all of it.
    [self finish:1];
  }
  NSEvent* end = _end;
  _event = nil;
  _end = nil;
  _x = _y = Axis();
  _frame = _told = 0;
  _hasEvents = NO;
  if (end) {
    [self send:end];
  }
}

@end
