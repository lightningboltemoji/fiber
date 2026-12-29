#include <IOSurface/IOSurface.h>

#include "components/viz/common/resources/shared_image_format.h"
#include "fiber/browser/column/card_picture.h"
#include "third_party/skia/include/core/SkColorSpace.h"
#include "third_party/skia/include/core/SkImageInfo.h"
#include "ui/gfx/color_space.h"

namespace fiber {

// static
scoped_refptr<CardPicture> CardPicture::Make(const SkBitmap& bitmap,
                                             const gfx::SizeF& size) {
  if (bitmap.drawsNothing()) {
    return nullptr;
  }
  gfx::ScopedIOSurface surface = gfx::CreateIOSurface(
      gfx::Size(bitmap.width(), bitmap.height()),
      viz::SinglePlaneFormat::kBGRA_8888, /*should_clear=*/false);
  if (!surface ||
      IOSurfaceLock(surface.get(), 0, nullptr) != kIOReturnSuccess) {
    return nullptr;
  }
  const SkImageInfo info =
      SkImageInfo::Make(bitmap.dimensions(), kBGRA_8888_SkColorType,
                        kPremul_SkAlphaType, SkColorSpace::MakeSRGB());
  const bool copied =
      bitmap.readPixels(info, IOSurfaceGetBaseAddress(surface.get()),
                        IOSurfaceGetBytesPerRow(surface.get()), 0, 0);
  IOSurfaceUnlock(surface.get(), 0, nullptr);
  if (!copied) {
    return nullptr;
  }
  gfx::IOSurfaceSetColorSpace(surface.get(), gfx::ColorSpace::CreateSRGB());
  auto picture = base::WrapRefCounted(new CardPicture());
  picture->size_ = size;
  picture->shape_ = static_cast<float>(bitmap.width()) / bitmap.height();
  picture->bytes_ = bitmap.computeByteSize();
  picture->surface_ = std::move(surface);
  return picture;
}

}  // namespace fiber
