#include "fiber/browser/peek/peek_look.h"

#include <algorithm>

#include "base/numerics/safe_conversions.h"

namespace fiber {

namespace {

// Around the card: from the least, over a page whose shorter side is that
// narrow, to the most.
constexpr int kMinInset = 20;
constexpr int kMaxInset = 50;
constexpr int kRoomForMinInset = 480;
constexpr int kRoomForMaxInset = 1000;

}  // namespace

gfx::Rect GetPeekBounds(const gfx::Size& page) {
  const double room = std::min(page.width(), page.height());
  const double share = std::clamp(
      (room - kRoomForMinInset) / (kRoomForMaxInset - kRoomForMinInset), 0.0,
      1.0);
  gfx::Rect bounds(page);
  bounds.Inset(base::ClampRound(kMinInset + share * (kMaxInset - kMinInset)));
  return bounds;
}

}  // namespace fiber
