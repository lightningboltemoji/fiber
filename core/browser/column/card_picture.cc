#include "fiber/browser/column/card_picture.h"

#include <algorithm>

namespace fiber {

CardPicture::CardPicture() = default;

CardPicture::~CardPicture() = default;

float CardPicture::ShownWidth(const gfx::SizeF& card) const {
  return card.IsEmpty() ? 1
                        : std::min(card.width() / card.height() / shape_, 1.f);
}

float CardPicture::ShownHeight(const gfx::SizeF& card) const {
  return card.IsEmpty() ? 1
                        : std::min(shape_ * card.height() / card.width(), 1.f);
}

}  // namespace fiber
