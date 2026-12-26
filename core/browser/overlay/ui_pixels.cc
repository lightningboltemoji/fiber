#include "fiber/browser/overlay/ui_pixels.h"

#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/image/image.h"
#include "ui/gfx/image/image_skia.h"
#include "ui/gfx/image/image_skia_rep.h"

namespace fiber {

UiPixels CopyPixels(const gfx::Image& image, float scale) {
  UiPixels pixels;
  if (image.IsEmpty()) {
    return pixels;
  }
  const SkBitmap& bitmap =
      image.AsImageSkia().GetRepresentation(scale).GetBitmap();
  if (bitmap.drawsNothing() || bitmap.width() != bitmap.height()) {
    return pixels;
  }
  const SkImageInfo info = SkImageInfo::Make(
      bitmap.dimensions(), kBGRA_8888_SkColorType, kUnpremul_SkAlphaType);
  pixels.bgra.resize(info.computeMinByteSize());
  if (bitmap.readPixels(info, pixels.bgra.data(), info.minRowBytes(), 0, 0)) {
    pixels.size = bitmap.width();
  }
  return pixels;
}

}  // namespace fiber
