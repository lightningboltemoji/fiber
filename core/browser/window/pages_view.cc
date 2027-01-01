#include "fiber/browser/window/pages_view.h"

#include <algorithm>
#include <utility>

#include "base/numerics/safe_conversions.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/peek/peek_look.h"
#include "ui/gfx/geometry/insets.h"

namespace fiber {

namespace {

constexpr int kSplitGap = 10;
// The least either of a split's pages narrows to, if there's room.
constexpr int kMinPageWidth = 280;

}  // namespace

PagesView::PagesView(Delegate* delegate) : delegate_(delegate) {}

PagesView::~PagesView() = default;

void PagesView::SetPages(std::vector<Page> pages,
                         double split_ratio,
                         content::WebContents* inspected,
                         const DevToolsContentsResizingStrategy& strategy) {
  if (grab_offset_) {
    split_ratio = split_ratio_;
  }
  if (pages == pages_ && split_ratio == split_ratio_ &&
      inspected == inspected_ && strategy_.Equals(strategy)) {
    return;
  }
  inspected_ = inspected;
  strategy_.CopyFrom(strategy);
  pages_ = std::move(pages);
  split_ratio_ = split_ratio;
  ShowPages();
  LayOut();
}

void PagesView::SetTop(int top) {
  if (std::exchange(top_, top) != top) {
    LayOut();
  }
}

gfx::Rect PagesView::BoundsOf(content::WebContents* contents) const {
  auto page = std::ranges::find(pages_, contents, &Page::contents);
  const size_t index = page - pages_.begin();
  return index < bounds_.size() ? bounds_[index] : gfx::Rect();
}

float PagesView::RadiusOf(content::WebContents* contents) const {
  auto page = std::ranges::find(pages_, contents, &Page::contents);
  return page != pages_.end() ? RadiusAt(Resolve(page->place)) : 0;
}

gfx::Size PagesView::GetPageSize() const {
  return BoundsAt(Page::Place::kFront).size();
}

gfx::RoundedCornersF PagesView::CornersOf(content::WebContents* contents,
                                          float radius) const {
  auto devtools =
      std::ranges::find(pages_, Page::Place::kDevTools, &Page::place);
  // Under an address bar, they're not at the window's.
  const float upper = top_ ? 0 : radius;
  if (contents != inspected_ || devtools == pages_.end()) {
    return gfx::RoundedCornersF(upper, upper, radius, radius);
  }
  const gfx::Rect page = BoundsOf(contents);
  // DevTools go on under the page, so they have all of its place.
  const gfx::Rect place = BoundsOf(devtools->contents);
  const float left = page.x() == place.x() ? radius : 0;
  const float right = page.right() == place.right() ? radius : 0;
  const bool top = page.y() == place.y() && !top_;
  const bool bottom = page.bottom() == place.bottom();
  return gfx::RoundedCornersF(top ? left : 0, top ? right : 0,
                              bottom ? right : 0, bottom ? left : 0);
}

bool PagesView::IsHidden(content::WebContents* contents) const {
  return contents == inspected_ && strategy_.hide_inspected_contents();
}

void PagesView::LayOut() {
  bounds_.assign(pages_.size(), gfx::Rect());
  auto devtools =
      std::ranges::find(pages_, Page::Place::kDevTools, &Page::place);
  for (size_t i = 0; i < pages_.size(); ++i) {
    const Page& page = pages_[i];
    if (page.place == Page::Place::kDevTools) {
      continue;
    }
    bounds_[i] = BoundsAt(page.place);
    if (page.contents == inspected_ && devtools != pages_.end()) {
      gfx::Rect devtools_bounds, page_bounds;
      ApplyDevToolsContentsResizingStrategy(strategy_, bounds_[i],
                                            &devtools_bounds, &page_bounds);
      bounds_[devtools - pages_.begin()] = devtools_bounds;
      bounds_[i] = page_bounds;
    }
  }
  for (size_t i = 0; i < pages_.size(); ++i) {
    PlacePage(pages_[i].contents, bounds_[i]);
    Round(pages_[i].contents, nullptr);
  }
  delegate_->OnPagesPlaced();
}

bool PagesView::HasSplit() const {
  return std::ranges::contains(pages_, Page::Place::kRight, &Page::place);
}

PagesView::Page::Place PagesView::Resolve(Page::Place place) const {
  return place == Page::Place::kFront && HasSplit() ? Page::Place::kLeft
                                                    : place;
}

gfx::Rect PagesView::BoundsAt(Page::Place place) const {
  gfx::Rect bounds(GetSize());
  bounds.Inset(gfx::Insets::TLBR(top_, 0, 0, 0));
  switch (Resolve(place)) {
    case Page::Place::kWhole:
    case Page::Place::kFront:
    case Page::Place::kDevTools:
      break;
    case Page::Place::kLeft:
      bounds.set_width(LeftWidth());
      break;
    case Page::Place::kRight:
      bounds.Inset(gfx::Insets::TLBR(0, LeftWidth() + kSplitGap, 0, 0));
      break;
    case Page::Place::kPeek:
      bounds = GetPeekBounds(GetSize());
      break;
  }
  return bounds;
}

int PagesView::SplitRoom() const {
  return std::max(GetSize().width() - kSplitGap, 0);
}

int PagesView::LeftWidth() const {
  const int least = std::min(kMinPageWidth, SplitRoom() / 2);
  return std::clamp(base::ClampRound(SplitRoom() * split_ratio_), least,
                    SplitRoom() - least);
}

gfx::Rect PagesView::GetSplitGap() const {
  return HasSplit() ? gfx::Rect(LeftWidth(), 0, kSplitGap, GetSize().height())
                    : gfx::Rect();
}

void PagesView::PressSplitGap(int x, bool is_double_click) {
  if (is_double_click) {
    delegate_->OnSplitDragged(0.5);
  } else {
    grab_offset_ = x - LeftWidth();
  }
}

void PagesView::DragSplitGap(int x) {
  if (grab_offset_ && SplitRoom() > 0) {
    split_ratio_ = static_cast<double>(x - *grab_offset_) / SplitRoom();
    split_ratio_ = static_cast<double>(LeftWidth()) / SplitRoom();
    LayOut();
  }
}

void PagesView::ReleaseSplitGap() {
  if (std::exchange(grab_offset_, std::nullopt)) {
    delegate_->OnSplitDragged(split_ratio_);
  }
}

}  // namespace fiber
