#include "fiber/browser/window/page_cards_linux.h"

#include <algorithm>
#include <functional>
#include <memory>
#include <set>
#include <utility>

#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "base/time/time.h"
#include "cc/paint/paint_flags.h"
#include "fiber/browser/column/card_picture.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/base/metadata/metadata_impl_macros.h"
#include "ui/compositor/layer.h"
#include "ui/compositor/layer_animator.h"
#include "ui/compositor/scoped_layer_animation_settings.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/gfx/geometry/rounded_corners_f.h"
#include "ui/gfx/geometry/size.h"
#include "ui/gfx/geometry/size_conversions.h"
#include "ui/gfx/geometry/transform.h"
#include "ui/gfx/shadow_value.h"
#include "ui/gfx/skia_paint_util.h"

namespace fiber {

namespace {

constexpr SkColor kPlainColor = SkColorSetRGB(0x22, 0x22, 0x26);
constexpr int kShadowBlur = 40;
// A card's place is in whole points, so its shape isn't quite the same as it
// gets smaller, by up to this much of its width.
constexpr int kRounding = 4;
// How long a soft picture takes to go, for what's sharp.
constexpr base::TimeDelta kFocusTime = base::Milliseconds(200);

// A layer of a card, which is painted once and then only moves and fades.
class Part : public views::View {
  METADATA_HEADER(Part, views::View)

 public:
  using Paint = base::RepeatingCallback<void(gfx::Canvas*, const gfx::Size&)>;

  Part() {
    SetPaintToLayer();
    layer()->SetFillsBoundsOpaquely(false);
  }

  void SetPaint(Paint paint) {
    paint_ = std::move(paint);
    SchedulePaint();
  }

  void Fade(float opacity) {
    SetVisible(opacity > 0);
    layer()->SetOpacity(opacity);
  }

  void OnPaint(gfx::Canvas* canvas) override {
    if (paint_) {
      paint_.Run(canvas, size());
    }
  }

 private:
  Paint paint_;
};

BEGIN_METADATA(Part)
END_METADATA

void PaintLook(scoped_refptr<CardPicture> look,
               gfx::Canvas* canvas,
               const gfx::Size& size) {
  canvas->DrawColor(kPlainColor);
  if (!look) {
    return;
  }
  if (const CardPicture* filling = look->filling()) {
    // Its top left, for a card of another shape.
    const gfx::Size from = gfx::ScaleToFlooredSize(
        filling->image().size(), filling->ShownWidth(gfx::SizeF(size)),
        filling->ShownHeight(gfx::SizeF(size)));
    canvas->DrawImageInt(filling->image(), 0, 0, from.width(), from.height(), 0,
                         0, size.width(), size.height(), /*filter=*/true);
  }
  if (!look->size().IsEmpty()) {
    const gfx::ImageSkia& image = look->image();
    gfx::Rect to(size);
    to.ClampToCenteredSize(gfx::ToRoundedSize(look->size()));
    canvas->DrawImageInt(image, 0, 0, image.width(), image.height(), to.x(),
                         to.y(), to.width(), to.height(), /*filter=*/true);
  }
}

void PaintEdge(float radius, gfx::Canvas* canvas, const gfx::Size& size) {
  cc::PaintFlags flags;
  flags.setAntiAlias(true);
  flags.setStyle(cc::PaintFlags::kStroke_Style);
  flags.setStrokeWidth(1);
  flags.setColor(SK_ColorWHITE);
  gfx::RectF edge{gfx::SizeF(size)};
  edge.Inset(0.5f);
  canvas->DrawRoundRect(edge, radius, flags);
}

void PaintShadow(float radius, gfx::Canvas* canvas, const gfx::Size& size) {
  cc::PaintFlags flags;
  flags.setAntiAlias(true);
  flags.setColor(SK_ColorTRANSPARENT);
  flags.setLooper(gfx::CreateShadowDrawLooper(
      {gfx::ShadowValue(gfx::Vector2d(), kShadowBlur, SK_ColorBLACK)}));
  gfx::RectF inside{gfx::SizeF(size)};
  inside.Inset(kShadowBlur);
  canvas->DrawRoundRect(inside, radius, flags);
}

}  // namespace

class PageCardsLinux::Card : public views::View {
  METADATA_HEADER(Card, views::View)

 public:
  Card() {
    SetPaintToLayer(ui::LAYER_NOT_DRAWN);
    shadow_ = AddChildView(std::make_unique<Part>());
    inside_ = AddChildView(std::make_unique<views::View>());
    inside_->SetPaintToLayer(ui::LAYER_NOT_DRAWN);
    inside_->layer()->SetIsFastRoundedCorner(true);
    inside_->layer()->SetMasksToBounds(true);
    picture_ = inside_->AddChildView(std::make_unique<Part>());
    soft_ = inside_->AddChildView(std::make_unique<Part>());
    dark_ = inside_->AddChildView(std::make_unique<Part>());
    dark_->SetPaint(
        base::BindRepeating([](gfx::Canvas* canvas, const gfx::Size&) {
          canvas->DrawColor(SK_ColorBLACK);
        }));
    edge_ = inside_->AddChildView(std::make_unique<Part>());
    picture_->SetPaint(base::BindRepeating(&PaintLook, nullptr));
  }

  // It's as big as the window's pages, or only a split's side of them, and
  // scaled, so that nothing is painted again as it moves.
  void Show(const PagesView::Card& card, const gfx::Size& window) {
    const FiberUiPanel& place = card.place;
    if (place.width <= 0 || place.height <= 0 || window.IsEmpty()) {
      SetVisible(false);
      return;
    }
    SetVisible(true);
    int width =
        std::min(base::ClampRound(place.width * window.height() / place.height),
                 window.width());
    for (int same : {size().width(), window.width()}) {
      if (std::abs(width - same) <= kRounding) {
        width = same;
      }
    }
    const gfx::Size natural(width, window.height());
    const float across = place.width / natural.width();
    const float down = place.height / natural.height();
    if (size() != natural) {
      SetSize(natural);
      const gfx::Rect all(natural);
      inside_->SetBoundsRect(all);
      picture_->SetBoundsRect(all);
      soft_->SetBoundsRect(all);
      dark_->SetBoundsRect(all);
      edge_->SetBoundsRect(all);
      gfx::Rect shadow = all;
      shadow.Outset(kShadowBlur);
      shadow_->SetBoundsRect(shadow);
    }
    gfx::Transform transform;
    transform.Translate(place.x, place.y);
    transform.Scale(across, down);
    layer()->SetTransform(transform);
    layer()->SetOpacity(std::max(place.opacity, 0.01f));
    const float radius = place.radius / across;
    inside_->layer()->SetRoundedCornerRadius(gfx::RoundedCornersF(radius));
    picture_->Fade(card.picture);
    dark_->Fade(card.dimming);
    edge_->Fade(card.edge);
    shadow_->Fade(card.shadow);
    const bool was_soft = look_ && look_->is_soft() && shown_ > 0;
    const bool is_soft = card.look && card.look->is_soft() && card.picture > 0;
    if (was_soft && !is_soft) {
      // Over the picture or the page that it was for, as it comes into focus.
      soft_->SetPaint(base::BindRepeating(&PaintLook, look_));
      soft_->layer()->GetAnimator()->StopAnimating();
      soft_->Fade(shown_);
      ui::ScopedLayerAnimationSettings settings(soft_->layer()->GetAnimator());
      settings.SetTransitionDuration(kFocusTime);
      soft_->layer()->SetOpacity(0);
    }
    shown_ = card.picture;
    if (std::exchange(look_, card.look) != card.look) {
      picture_->SetPaint(base::BindRepeating(&PaintLook, look_));
    }
    // Its corners hardly change size once it's back.
    if (std::abs(radius_ - radius) > 0.5f) {
      radius_ = radius;
      edge_->SetPaint(base::BindRepeating(&PaintEdge, radius));
      shadow_->SetPaint(base::BindRepeating(&PaintShadow, radius));
    }
  }

 private:
  raw_ptr<Part> shadow_;
  raw_ptr<views::View> inside_;
  raw_ptr<Part> picture_;
  // One that was soft, on its way out.
  raw_ptr<Part> soft_;
  raw_ptr<Part> dark_;
  raw_ptr<Part> edge_;
  scoped_refptr<CardPicture> look_;
  // How much of that shows.
  float shown_ = 0;
  float radius_ = -1;
};

BEGIN_METADATA(PageCardsLinux, Card)
END_METADATA

PageCardsLinux::PageCardsLinux(bool is_behind) : is_behind_(is_behind) {
  SetPaintToLayer(ui::LAYER_NOT_DRAWN);
  SetCanProcessEventsWithinSubtree(false);
}

PageCardsLinux::~PageCardsLinux() = default;

void PageCardsLinux::ShowCards(const std::vector<PagesView::Card>& cards) {
  std::set<std::string> gone;
  for (const auto& [key, card] : cards_) {
    gone.insert(key);
  }
  size_t order = 0;
  for (const PagesView::Card& card : cards) {
    if (card.is_behind != is_behind_) {
      continue;
    }
    raw_ptr<Card>& view = cards_[card.key];
    if (!view) {
      view = AddChildView(std::make_unique<Card>());
    }
    gone.erase(card.key);
    view->Show(card, size());
    if (GetIndexOf(view) != order) {
      ReorderChildView(view, order);
    }
    ++order;
  }
  for (const std::string& key : gone) {
    RemoveChildViewT(std::exchange(cards_[key], nullptr).get());
    cards_.erase(key);
  }
}

BEGIN_METADATA(PageCardsLinux)
END_METADATA

}  // namespace fiber
