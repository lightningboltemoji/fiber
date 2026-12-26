#include "fiber/browser/window/pages_view_linux.h"

#include <algorithm>
#include <memory>

#include "content/public/browser/web_contents.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/aura/window.h"
#include "ui/base/cursor/cursor.h"
#include "ui/base/cursor/mojom/cursor_type.mojom-shared.h"
#include "ui/compositor/layer.h"
#include "ui/events/event.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/gfx/geometry/rounded_corners_f.h"
#include "ui/gfx/geometry/transform.h"
#include "ui/gfx/geometry/vector2d_f.h"
#include "ui/views/background.h"
#include "ui/views/controls/native/native_view_host.h"
#include "ui/views/controls/webview/webview.h"

namespace fiber {

namespace {

constexpr SkColor kBackgroundColor = SkColorSetRGB(0x1C, 0x1C, 0x20);

}  // namespace

PagesViewLinux::PagesViewLinux(Delegate* delegate) : PagesView(delegate) {
  SetBackground(views::CreateSolidBackground(kBackgroundColor));
}

PagesViewLinux::~PagesViewLinux() = default;

gfx::Size PagesViewLinux::GetSize() const {
  return size();
}

void PagesViewLinux::ShowPages() {
  for (views::WebView* view : views_) {
    if (!std::ranges::contains(pages(), view->web_contents(),
                               &Page::contents)) {
      // Or it's as a peek had it when it's next shown.
      Transform(view->web_contents(), nullptr);
      Cover(view->web_contents(), 0);
      view->SetWebContents(nullptr);
      view->SetVisible(false);
    }
  }
  for (const Page& page : pages()) {
    views::WebView* view = ViewFor(page.contents);
    view->holder()->SetNativeViewCornerRadii(gfx::RoundedCornersF(
        page.place == Page::Place::kPeek ? kPeekCornerRadius : 0));
    view->SetVisible(!IsHidden(page.contents));
    if (page.place == Page::Place::kPeek || page.place == Page::Place::kFront) {
      ReorderChildView(view, children().size());
    } else if (page.place == Page::Place::kDevTools) {
      ReorderChildView(view, 0);
    }
  }
}

void PagesViewLinux::PlacePage(content::WebContents* contents,
                               const gfx::Rect& bounds) {
  views::WebView* view = ViewFor(contents);
  view->SetBoundsRect(bounds);
  view->DeprecatedLayoutImmediately();
}

void PagesViewLinux::Transform(content::WebContents* contents,
                               const FiberUiPanel* card) {
  views::WebView* view = ShownViewFor(contents);
  if (!view) {
    return;
  }
  gfx::Transform transform;
  if (card && !view->bounds().IsEmpty()) {
    transform.Translate(card->x - view->x(), card->y - view->y());
    transform.Scale(card->width / view->width(), card->height / view->height());
  }
  view->holder()->native_view()->SetTransform(transform);
  view->holder()->native_view()->layer()->SetOpacity(card ? card->opacity : 1);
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
  (*view)->SetWebContents(contents);
  return *view;
}

}  // namespace fiber
