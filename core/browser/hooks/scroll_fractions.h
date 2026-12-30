#ifndef FIBER_BROWSER_HOOKS_SCROLL_FRACTIONS_H_
#define FIBER_BROWSER_HOOKS_SCROLL_FRACTIONS_H_

#include <CoreGraphics/CoreGraphics.h>

#include <cstdint>

namespace fiber {

// Marks a scroll event as one of Fiber's, which moves a page by parts of a
// point. The field for points that Chromium reads has only whole ones.
inline constexpr int64_t kScrollsByFractions = 0x4669626572;

inline void SetScrollFractions(CGEventRef event, double x, double y) {
  CGEventSetIntegerValueField(event, kCGEventSourceUserData,
                              kScrollsByFractions);
  CGEventSetDoubleValueField(event, kCGScrollWheelEventFixedPtDeltaAxis1, y);
  CGEventSetDoubleValueField(event, kCGScrollWheelEventFixedPtDeltaAxis2, x);
}

// Called by WebMouseWheelEventBuilder::Build(). Leaves another's event as it
// is.
inline void GetScrollFractions(CGEventRef event, float* x, float* y) {
  if (CGEventGetIntegerValueField(event, kCGEventSourceUserData) !=
      kScrollsByFractions) {
    return;
  }
  *y = CGEventGetDoubleValueField(event, kCGScrollWheelEventFixedPtDeltaAxis1);
  *x = CGEventGetDoubleValueField(event, kCGScrollWheelEventFixedPtDeltaAxis2);
}

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_SCROLL_FRACTIONS_H_
