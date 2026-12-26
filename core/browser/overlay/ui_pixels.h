#ifndef FIBER_BROWSER_OVERLAY_UI_PIXELS_H_
#define FIBER_BROWSER_OVERLAY_UI_PIXELS_H_

#include <stdint.h>

#include <vector>

namespace gfx {
class Image;
}

namespace fiber {

// An icon as fiber_ui.h has them, for as long as something there points to it.
struct UiPixels {
  uint32_t size = 0;
  std::vector<uint8_t> bgra;
};

// Empty for an image that isn't square.
UiPixels CopyPixels(const gfx::Image& image, float scale);

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_UI_PIXELS_H_
