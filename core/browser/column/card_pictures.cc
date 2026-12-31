#include "fiber/browser/column/card_pictures.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "base/task/thread_pool.h"
#include "base/time/time.h"
#include "components/tabs/public/tab_interface.h"
#include "fiber/browser/column/card_picture.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/font.h"
#include "ui/gfx/font_list.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/image/image_skia.h"
#include "ui/gfx/text_elider.h"

namespace fiber {

namespace {

// What the whole ones take together, and how many there are for all that, which
// is the one that shows, with those before and after it.
constexpr size_t kWholeBytes = 160'000'000;
constexpr size_t kLeastWhole = 3;
constexpr size_t kMostWhole = 8;
// How soon another whole one is made ready: with an arrow held down, tabs go by
// quicker than theirs could be.
constexpr base::TimeDelta kPassing = base::Milliseconds(60);
// More than there's ever room for in a window.
constexpr size_t kMostFaces = 12;

constexpr gfx::Size kFaceSize(640, 108);
// The least beside it, on a card of a split's side.
constexpr int kFaceMargin = 24;
constexpr int kIconSize = 56;
constexpr int kTitleHeight = 28;
constexpr SkColor kTitleColor = SkColorSetA(SK_ColorWHITE, 0x99);
constexpr SkColor kTitleOverPictureColor = SkColorSetA(SK_ColorWHITE, 0xE6);

scoped_refptr<CardPicture> DrawFace(const std::u16string& title,
                                    const gfx::Image& icon,
                                    int width,
                                    float scale,
                                    scoped_refptr<CardPicture> behind) {
  const gfx::Size size(
      std::clamp(width - 2 * kFaceMargin, kIconSize, kFaceSize.width()),
      kFaceSize.height());
  gfx::Canvas canvas(size, scale, /*is_opaque=*/false);
  if (!icon.IsEmpty()) {
    const gfx::ImageSkia image = icon.AsImageSkia();
    canvas.DrawImageInt(image, 0, 0, image.width(), image.height(),
                        (size.width() - kIconSize) / 2, 0, kIconSize, kIconSize,
                        /*filter=*/true);
  }
  const gfx::Rect text(0, size.height() - kTitleHeight, size.width(),
                       kTitleHeight);
  const gfx::FontList fonts =
      gfx::FontList().Derive(5, gfx::Font::NORMAL, gfx::Font::Weight::MEDIUM);
  // Or on Linux one that's too long fades out at both ends.
  canvas.DrawStringRectWithFlags(
      gfx::ElideText(title, fonts, text.width(), gfx::ELIDE_TAIL), fonts,
      behind ? kTitleOverPictureColor : kTitleColor, text,
      gfx::Canvas::TEXT_ALIGN_CENTER | gfx::Canvas::NO_ELLIPSIS);
  return CardPicture::MakeOver(std::move(behind), canvas.GetBitmap(),
                               gfx::SizeF(size));
}

// Of tens of megabytes each, which takes a while.
void Free(std::vector<scoped_refptr<CardPicture>> pictures) {
  if (!pictures.empty()) {
    base::ThreadPool::PostTask(
        FROM_HERE, {base::TaskPriority::BEST_EFFORT},
        base::BindOnce([](std::vector<scoped_refptr<CardPicture>>) {},
                       std::move(pictures)));
  }
}

}  // namespace

CardPictures::CardPictures(PeekOf peek_of, base::RepeatingClosure changed)
    : peek_of_(std::move(peek_of)), changed_(std::move(changed)) {}

CardPictures::~CardPictures() = default;

void CardPictures::SetNear(base::span<const int32_t> tabs) {
  if (std::ranges::equal(tabs, near_)) {
    return;
  }
  const std::vector<int32_t> before =
      std::exchange(near_, std::vector<int32_t>(tabs.begin(), tabs.end()));
  LetGo();
  if (near_.empty()) {
    faces_.clear();
    soft_.clear();
    passes_.Stop();
    return;
  }
  for (int32_t tab : near_) {
    if (!std::ranges::contains(before, tab)) {
      Find(tab, PictureSize::kSmall);
    }
  }
  if (before.empty()) {
    FindWhole();
  } else {
    passes_.Start(FROM_HERE, kPassing, this, &CardPictures::FindWhole);
  }
}

void CardPictures::FindWhole() {
  for (int32_t tab : near_) {
    if (IsNear(tab, PictureSize::kWhole) && !whole_.contains(tab) &&
        finding_.insert(tab).second) {
      Find(tab, PictureSize::kWhole);
    }
  }
}

void CardPictures::LetGo() {
  std::vector<scoped_refptr<CardPicture>> gone;
  for (const auto& [size, pictures] :
       {std::pair(PictureSize::kWhole, &whole_),
        std::pair(PictureSize::kSmall, &small_)}) {
    std::erase_if(*pictures, [&](auto& picture) {
      const bool is_near = IsNear(picture.first, size);
      if (!is_near) {
        gone.push_back(std::move(picture.second));
      }
      return !is_near;
    });
  }
  Free(std::move(gone));
}

size_t CardPictures::MostWhole() const {
  return whole_bytes_
             ? std::clamp(kWholeBytes / whole_bytes_, kLeastWhole, kMostWhole)
             : kLeastWhole;
}

scoped_refptr<CardPicture> CardPictures::Get(int32_t tab,
                                             const gfx::Size& page) {
  for (const Pictures* pictures : {&whole_, &small_}) {
    if (auto picture = pictures->find(tab);
        picture != pictures->end() && picture->second->page() == page) {
      return picture->second;
    }
  }
  const auto [soft, is_new] = soft_.try_emplace(tab);
  if (is_new) {
    tabs::TabInterface* it = tabs::TabHandle(tab).Get();
    soft->second =
        GetSoftPicture(it ? it->GetContents() : nullptr, peek_of_.Run(tab));
  }
  return soft->second;
}

bool CardPictures::IsSaved(int32_t tab) const {
  tabs::TabInterface* it = tabs::TabHandle(tab).Get();
  return it && IsPictureSaved(it->GetContents());
}

void CardPictures::Refresh(int32_t tab) {
  soft_.erase(tab);
  for (PictureSize size : {PictureSize::kSmall, PictureSize::kWhole}) {
    if (IsNear(tab, size)) {
      Find(tab, size);
    }
  }
}

scoped_refptr<CardPicture> CardPictures::GetFace(
    const std::string& key,
    const std::u16string& title,
    const gfx::Image& icon,
    int width,
    float scale,
    scoped_refptr<CardPicture> behind) {
  auto last = std::ranges::find(faces_, key, &Face::key);
  const bool is_known = last != faces_.end();
  if (is_known && ((title.empty() && icon.IsEmpty()) ||
                   (last->title == title && last->icon == icon &&
                    last->width == width && last->behind == behind))) {
    std::rotate(faces_.begin(), last, last + 1);
    return faces_.front().picture;
  }
  if (is_known) {
    faces_.erase(last);
  }
  faces_.insert(faces_.begin(),
                Face{key, title, icon, width, behind,
                     DrawFace(title, icon, width, scale, behind)});
  if (faces_.size() > kMostFaces) {
    faces_.pop_back();
  }
  return faces_.front().picture;
}

bool CardPictures::IsNear(int32_t tab, PictureSize size) const {
  const size_t most = size == PictureSize::kWhole ? MostWhole() : near_.size();
  return std::ranges::contains(
      base::span(near_).first(std::min(near_.size(), most)), tab);
}

void CardPictures::Find(int32_t tab, PictureSize size) {
  tabs::TabInterface* it = tabs::TabHandle(tab).Get();
  GetPagePicture(it ? it->GetContents() : nullptr, peek_of_.Run(tab), size,
                 base::BindOnce(&CardPictures::DidFind,
                                weak_factory_.GetWeakPtr(), tab, size));
}

void CardPictures::DidFind(int32_t tab,
                           PictureSize size,
                           scoped_refptr<CardPicture> picture) {
  const bool is_whole = size == PictureSize::kWhole;
  if (is_whole) {
    finding_.erase(tab);
  }
  if (!picture || !IsNear(tab, size)) {
    return;
  }
  if (is_whole &&
      std::exchange(whole_bytes_, picture->bytes()) != picture->bytes()) {
    // There may be room for more of them, or fewer.
    LetGo();
    passes_.Start(FROM_HERE, kPassing, this, &CardPictures::FindWhole);
  }
  Free({std::exchange((is_whole ? whole_ : small_)[tab], std::move(picture))});
  changed_.Run();
}

}  // namespace fiber
