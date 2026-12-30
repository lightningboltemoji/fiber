#include "fiber/browser/column/card_picture.h"

#include <algorithm>
#include <utility>

namespace fiber {

CardPicture::CardPicture() = default;

CardPicture::~CardPicture() = default;

// static
scoped_refptr<CardPicture> CardPicture::MakeOfPage(const SkBitmap& bitmap,
                                                   const gfx::Size& page,
                                                   bool is_soft) {
  scoped_refptr<CardPicture> picture = Make(bitmap);
  if (picture) {
    picture->page_ = page;
    picture->is_soft_ = is_soft;
  }
  return picture;
}

// static
scoped_refptr<CardPicture> CardPicture::MakeOver(
    scoped_refptr<CardPicture> behind,
    const SkBitmap& bitmap,
    const gfx::SizeF& size) {
  scoped_refptr<CardPicture> picture = Make(bitmap, size);
  if (picture) {
    picture->behind_ = std::move(behind);
  }
  return picture;
}

float CardPicture::ShownWidth(const gfx::SizeF& card) const {
  return is_soft_ || card.IsEmpty()
             ? 1
             : std::min(card.width() / card.height() / shape_, 1.f);
}

float CardPicture::ShownHeight(const gfx::SizeF& card) const {
  return is_soft_ || card.IsEmpty()
             ? 1
             : std::min(shape_ * card.height() / card.width(), 1.f);
}

}  // namespace fiber
