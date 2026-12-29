#include "fiber/browser/column/card_pictures.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "components/tabs/public/tab_interface.h"
#include "fiber/browser/column/card_picture.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/font.h"
#include "ui/gfx/font_list.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/image/image_skia.h"

namespace fiber {

namespace {

// Those that show, and the next two either way.
constexpr size_t kMostWhole = 8;
// More than there's ever room for in a window.
constexpr size_t kMostFaces = 12;

constexpr gfx::Size kFaceSize(640, 108);
constexpr int kIconSize = 56;
constexpr int kTitleHeight = 28;
constexpr SkColor kTitleColor = SkColorSetA(SK_ColorWHITE, 0x99);

scoped_refptr<CardPicture> DrawFace(const std::u16string& title,
                                    const gfx::Image& icon,
                                    float scale) {
  gfx::Canvas canvas(kFaceSize, scale, /*is_opaque=*/false);
  if (!icon.IsEmpty()) {
    const gfx::ImageSkia image = icon.AsImageSkia();
    canvas.DrawImageInt(image, 0, 0, image.width(), image.height(),
                        (kFaceSize.width() - kIconSize) / 2, 0, kIconSize,
                        kIconSize, /*filter=*/true);
  }
  const gfx::Rect text(0, kFaceSize.height() - kTitleHeight, kFaceSize.width(),
                       kTitleHeight);
  canvas.DrawStringRectWithFlags(
      title,
      gfx::FontList().Derive(5, gfx::Font::NORMAL, gfx::Font::Weight::MEDIUM),
      kTitleColor, text, gfx::Canvas::TEXT_ALIGN_CENTER);
  return CardPicture::Make(canvas.GetBitmap(), gfx::SizeF(kFaceSize));
}

}  // namespace

CardPictures::CardPictures(base::RepeatingClosure changed)
    : changed_(std::move(changed)) {}

CardPictures::~CardPictures() = default;

void CardPictures::SetNear(base::span<const int32_t> tabs) {
  if (std::ranges::equal(tabs, near_)) {
    return;
  }
  const std::vector<int32_t> before =
      std::exchange(near_, std::vector<int32_t>(tabs.begin(), tabs.end()));
  std::erase_if(whole_, [this](const auto& picture) {
    return !IsNear(picture.first, PictureSize::kWhole);
  });
  std::erase_if(small_, [this](const auto& picture) {
    return !IsNear(picture.first, PictureSize::kSmall);
  });
  if (near_.empty()) {
    faces_.clear();
  }
  const auto whole_before =
      base::span(before).first(std::min(before.size(), kMostWhole));
  for (int32_t tab : near_) {
    if (!std::ranges::contains(before, tab)) {
      Find(tab, PictureSize::kSmall);
    }
    if (IsNear(tab, PictureSize::kWhole) &&
        !std::ranges::contains(whole_before, tab)) {
      Find(tab, PictureSize::kWhole);
    }
  }
}

scoped_refptr<CardPicture> CardPictures::Get(int32_t tab) const {
  for (const Pictures* pictures : {&whole_, &small_}) {
    if (auto picture = pictures->find(tab); picture != pictures->end()) {
      return picture->second;
    }
  }
  return nullptr;
}

void CardPictures::Refresh(int32_t tab) {
  for (PictureSize size : {PictureSize::kSmall, PictureSize::kWhole}) {
    if (IsNear(tab, size)) {
      Find(tab, size);
    }
  }
}

scoped_refptr<CardPicture> CardPictures::GetFace(const std::string& key,
                                                 const std::u16string& title,
                                                 const gfx::Image& icon,
                                                 float scale) {
  auto last = std::ranges::find(faces_, key, &Face::key);
  const bool is_known = last != faces_.end();
  if (is_known && ((title.empty() && icon.IsEmpty()) ||
                   (last->title == title && last->icon == icon))) {
    std::rotate(faces_.begin(), last, last + 1);
    return faces_.front().picture;
  }
  if (is_known) {
    faces_.erase(last);
  }
  faces_.insert(faces_.begin(),
                Face{key, title, icon, DrawFace(title, icon, scale)});
  if (faces_.size() > kMostFaces) {
    faces_.pop_back();
  }
  return faces_.front().picture;
}

bool CardPictures::IsNear(int32_t tab, PictureSize size) const {
  const size_t most = size == PictureSize::kWhole ? kMostWhole : near_.size();
  return std::ranges::contains(
      base::span(near_).first(std::min(near_.size(), most)), tab);
}

void CardPictures::Find(int32_t tab, PictureSize size) {
  tabs::TabInterface* it = tabs::TabHandle(tab).Get();
  GetPagePicture(it ? it->GetContents() : nullptr, size,
                 base::BindOnce(&CardPictures::DidFind,
                                weak_factory_.GetWeakPtr(), tab, size));
}

void CardPictures::DidFind(int32_t tab,
                           PictureSize size,
                           scoped_refptr<CardPicture> picture) {
  if (picture && IsNear(tab, size)) {
    (size == PictureSize::kWhole ? whole_ : small_)[tab] = std::move(picture);
    changed_.Run();
  }
}

}  // namespace fiber
