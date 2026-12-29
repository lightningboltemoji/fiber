#include "fiber/browser/column/card_picture.h"

namespace fiber {

// static
scoped_refptr<CardPicture> CardPicture::Make(const SkBitmap& bitmap,
                                             const gfx::SizeF& size) {
  if (bitmap.drawsNothing()) {
    return nullptr;
  }
  SkBitmap pixels = bitmap;
  pixels.setImmutable();
  auto picture = base::WrapRefCounted(new CardPicture());
  picture->size_ = size;
  picture->shape_ = static_cast<float>(bitmap.width()) / bitmap.height();
  picture->bytes_ = bitmap.computeByteSize();
  picture->image_ = gfx::ImageSkia::CreateFrom1xBitmap(pixels);
  // Or it's only the sequence that made it that may draw it.
  picture->image_.MakeThreadSafe();
  return picture;
}

}  // namespace fiber
