#ifndef FIBER_BROWSER_PEEK_PEEK_LOOK_H_
#define FIBER_BROWSER_PEEK_PEEK_LOOK_H_

#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

namespace fiber {

// How a peek looks over the page it came from, in the window and in the
// pictures of the two.

constexpr int kPeekCornerRadius = 12;
// Of the page behind it, in points and of its light.
constexpr float kCoverBlur = 20;
constexpr float kCoverDimming = 0.2;

// Its card, over a page as large as `page`.
gfx::Rect GetPeekBounds(const gfx::Size& page);

}  // namespace fiber

#endif  // FIBER_BROWSER_PEEK_PEEK_LOOK_H_
