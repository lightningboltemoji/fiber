#include "fiber/browser/window/pages_view_linux.h"

#include <algorithm>
#include <cmath>
#include <memory>
#include <utility>

#include "base/time/time.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/peek/peek_look.h"
#include "fiber/browser/window/page_cards_linux.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/aura/window.h"
#include "ui/aura/window_occlusion_tracker.h"
#include "ui/base/cursor/cursor.h"
#include "ui/base/cursor/mojom/cursor_type.mojom-shared.h"
#include "ui/base/metadata/metadata_header_macros.h"
#include "ui/base/metadata/metadata_impl_macros.h"
#include "ui/compositor/layer.h"
#include "ui/compositor/layer_animator.h"
#include "ui/compositor/scoped_layer_animation_settings.h"
#include "ui/events/event.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/gfx/geometry/rounded_corners_f.h"
#include "ui/gfx/geometry/transform.h"
#include "ui/gfx/geometry/vector2d_f.h"
#include "ui/gfx/image/image_skia.h"
#include "ui/views/background.h"
#include "ui/views/controls/native/native_view_host.h"
#include "ui/views/controls/webview/webview.h"
#include "ui/views/focus/focus_manager.h"

namespace fiber {

namespace {

constexpr SkColor kBackgroundColor = SkColorSetRGB(0x1C, 0x1C, 0x20);

constexpr base::TimeDelta kBackdropFade = base::Milliseconds(250);

}  // namespace

class PagesViewLinux::Backdrop : public views::View {
  METADATA_HEADER(Backdrop, views::View)

 public:
  Backdrop() {
    SetPaintToLayer();
    layer()->SetFillsBoundsOpaquely(true);
    SetCanProcessEventsWithinSubtree(false);
    SetVisible(false);
  }

  void SetPicture(const SkBitmap& picture) {
    picture_ = gfx::ImageSkia::CreateFrom1xBitmap(picture);
    SetVisible(!picture_.isNull());
    SchedulePaint();
  }

  void OnPaint(gfx::Canvas* canvas) override {
    if (!picture_.isNull()) {
      canvas->DrawImageInt(picture_, 0, 0, picture_.width(), picture_.height(),
                           0, 0, width(), height(), /*filter=*/true);
    }
  }

 private:
  gfx::ImageSkia picture_;
};

BEGIN_METADATA(PagesViewLinux, Backdrop)
END_METADATA

PagesViewLinux::PagesViewLinux(Delegate* delegate) : PagesView(delegate) {
  SetBackground(views::CreateSolidBackground(kBackgroundColor));
  last_backdrop_ = AddChildView(std::make_unique<Backdrop>());
  backdrop_ = AddChildView(std::make_unique<Backdrop>());
  cards_behind_ =
      AddChildView(std::make_unique<PageCardsLinux>(/*is_behind=*/true));
  cards_ = AddChildView(std::make_unique<PageCardsLinux>(/*is_behind=*/false));
}

PagesViewLinux::~PagesViewLinux() = default;

void PagesViewLinux::SetPages(
    std::vector<Page> pages,
    double split_ratio,
    content::WebContents* inspected,
    const DevToolsContentsResizingStrategy& strategy) {
  // Each is as large as the window until it's put on its card, which would hide
  // those it's over, and have them draw anew.
  aura::WindowOcclusionTracker::ScopedPause pause;
  PagesView::SetPages(std::move(pages), split_ratio, inspected, strategy);
}

gfx::Size PagesViewLinux::GetSize() const {
  return size();
}

void PagesViewLinux::ShowPages() {
  const std::vector<Page> shown = pages();
  for (views::WebView* view : std::vector(views_)) {
    if (!std::ranges::contains(pages(), view->web_contents(),
                               &Page::contents)) {
      // Or it's as a peek had it when it's next shown.
      Transform(view->web_contents(), nullptr);
      Cover(view->web_contents(), 0);
      // Or as it's hidden, views gives another page that shows the focus as Tab
      // does, which goes to a link in it or selects what's in a field.
      if (views::FocusManager* focus = GetFocusManager();
          focus && focus->GetFocusedView() == view) {
        focus->SetFocusedView(nullptr);
      }
      view->SetWebContents(nullptr);
      view->SetVisible(false);
    }
  }
  for (const Page& page : shown) {
    if (shown != pages()) {
      return;
    }
    views::WebView* view = ViewFor(page.contents);
    if (shown != pages()) {
      return;
    }
    view->SetVisible(!IsHidden(page.contents));
    if (page.leaves || page.place == Page::Place::kPeek ||
        page.place == Page::Place::kFront) {
      ReorderChildView(view, children().size());
    } else if (page.place == Page::Place::kDevTools) {
      // But not behind what's behind them all.
      ReorderChildView(view, 3);
    }
  }
  ReorderChildView(cards_, children().size());
}

void PagesViewLinux::PlacePage(content::WebContents* contents,
                               const gfx::Rect& bounds) {
  views::WebView* view = ViewFor(contents);
  view->SetBoundsRect(bounds);
  view->DeprecatedLayoutImmediately();
}

// The window manager rounds the window, and so the pages at its corners.
float PagesViewLinux::RadiusAt(Page::Place place) const {
  return place == Page::Place::kPeek ? kPeekCornerRadius : 0;
}

void PagesViewLinux::Transform(content::WebContents* contents,
                               const FiberUiPanel* card) {
  views::WebView* view = ShownViewFor(contents);
  if (!view) {
    return;
  }
  ui::Layer* layer = view->holder()->native_view()->layer();
  gfx::Transform transform;
  if (card && !view->bounds().IsEmpty()) {
    float width = card->width, height = card->height;
    if (layer->layer_blur() > 0) {
      // In whole pixels: the blur goes on past an edge with the last of them,
      // and one that's only partly covered would have the edge fade, by more or
      // less with each frame.
      const float scale = layer->device_scale_factor();
      width = std::round(width * scale) / scale;
      height = std::round(height * scale) / scale;
    }
    transform.Translate(card->x - view->x(), card->y - view->y());
    transform.Scale(width / view->width(), height / view->height());
  }
  view->holder()->native_view()->SetTransform(transform);
  layer->SetOpacity(card ? card->opacity : 1);
}

void PagesViewLinux::SetBackdrop(const SkBitmap& picture) {
  if (picture.drawsNothing()) {
    backdrop_->SetPicture(SkBitmap());
    last_backdrop_->SetPicture(SkBitmap());
    return;
  }
  const bool fades = backdrop_->GetVisible();
  std::swap(backdrop_, last_backdrop_);
  backdrop_->SetBoundsRect(GetLocalBounds());
  last_backdrop_->SetBoundsRect(GetLocalBounds());
  // Behind all of the pages.
  ReorderChildView(backdrop_, 0);
  ReorderChildView(last_backdrop_, 0);
  backdrop_->SetPicture(picture);
  backdrop_->layer()->GetAnimator()->StopAnimating();
  backdrop_->layer()->SetOpacity(fades ? 0 : 1);
  if (fades) {
    ui::ScopedLayerAnimationSettings settings(
        backdrop_->layer()->GetAnimator());
    settings.SetTransitionDuration(kBackdropFade);
    backdrop_->layer()->SetOpacity(1);
  }
}

void PagesViewLinux::ShowCards(const std::vector<Card>& cards) {
  for (PageCardsLinux* view : {cards_behind_.get(), cards_.get()}) {
    view->SetBoundsRect(GetLocalBounds());
    view->ShowCards(cards);
  }
}

void PagesViewLinux::Round(content::WebContents* contents,
                           const float* radius) {
  views::WebView* view = ShownViewFor(contents);
  if (!view) {
    return;
  }
  // They're scaled with the page.
  const float scale =
      view->holder()->native_view()->transform().To2dScale().x();
  view->holder()->SetNativeViewCornerRadii(CornersOf(
      contents, radius && scale > 0 ? *radius / scale : RadiusOf(contents)));
}

void PagesViewLinux::Slide(content::WebContents* contents, float x) {
  if (views::WebView* view = ShownViewFor(contents)) {
    gfx::NativeView page = view->holder()->native_view();
    page->SetTransform(gfx::Transform::MakeTranslation(x, 0));
    gfx::RectF clip(gfx::SizeF(view->size()));
    clip.Intersect(clip - gfx::Vector2dF(x, 0));
    page->layer()->SetClipRect(x ? gfx::ToEnclosingRect(clip) : gfx::Rect());
  }
}

void PagesViewLinux::Cover(content::WebContents* contents, float cover) {
  if (views::WebView* view = ShownViewFor(contents)) {
    ui::Layer* layer = view->holder()->native_view()->layer();
    layer->SetLayerBlur(kCoverBlur * cover);
    layer->SetLayerBrightness(-kCoverDimming * cover);
  }
}

void PagesViewLinux::Layout(PassKey) {
  // As in SetPages().
  aura::WindowOcclusionTracker::ScopedPause pause;
  backdrop_->SetBoundsRect(GetLocalBounds());
  last_backdrop_->SetBoundsRect(GetLocalBounds());
  LayOut();
}

ui::Cursor PagesViewLinux::GetCursor(const ui::MouseEvent& event) {
  return GetSplitGap().IsEmpty() ? ui::Cursor()
                                 : ui::mojom::CursorType::kColumnResize;
}

bool PagesViewLinux::OnMousePressed(const ui::MouseEvent& event) {
  if (GetSplitGap().IsEmpty() || !event.IsOnlyLeftMouseButton()) {
    return false;
  }
  PressSplitGap(event.x(), event.flags() & ui::EF_IS_DOUBLE_CLICK);
  return IsDraggingSplit();
}

bool PagesViewLinux::OnMouseDragged(const ui::MouseEvent& event) {
  DragSplitGap(event.x());
  return true;
}

void PagesViewLinux::OnMouseReleased(const ui::MouseEvent& event) {
  ReleaseSplitGap();
}

void PagesViewLinux::OnMouseCaptureLost() {
  ReleaseSplitGap();
}

views::WebView* PagesViewLinux::ShownViewFor(
    content::WebContents* contents) const {
  auto view =
      std::ranges::find(views_, contents, &views::WebView::web_contents);
  return contents && view != views_.end() && (*view)->holder()->native_view()
             ? *view
             : nullptr;
}

views::WebView* PagesViewLinux::ViewFor(content::WebContents* contents) {
  auto view =
      std::ranges::find(views_, contents, &views::WebView::web_contents);
  if (view != views_.end()) {
    return *view;
  }
  view = std::ranges::find(views_, nullptr, &views::WebView::web_contents);
  if (view == views_.end()) {
    views_.push_back(AddChildView(
        std::make_unique<views::WebView>(contents->GetBrowserContext())));
    view = views_.end() - 1;
  }
  views::WebView* const free = *view;
  free->SetWebContents(contents);
  return free;
}

}  // namespace fiber
