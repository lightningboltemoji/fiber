#include "fiber/browser/window/pages_view.h"

#include <algorithm>
#include <utility>

#include "base/numerics/safe_conversions.h"
#include "content/public/browser/web_contents.h"
#include "ui/gfx/geometry/insets.h"

namespace fiber {

namespace {

constexpr int kSplitGap = 10;
// The least either of a split's pages narrows to, if there's room.
constexpr int kMinPageWidth = 280;
// Around a peek's card: from the least, in a page area whose shorter side is
// that narrow, to the most.
constexpr int kMinPeekInset = 20;
constexpr int kMaxPeekInset = 50;
constexpr int kRoomForMinPeekInset = 480;
constexpr int kRoomForMaxPeekInset = 1000;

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

gfx::Rect PagesView::BoundsOf(content::WebContents* contents) const {
  auto page = std::ranges::find(pages_, contents, &Page::contents);
  const size_t index = page - pages_.begin();
  return index < bounds_.size() ? bounds_[index] : gfx::Rect();
}

float PagesView::RadiusOf(content::WebContents* contents) const {
  auto page = std::ranges::find(pages_, contents, &Page::contents);
  return page != pages_.end() ? RadiusAt(page->place) : 0;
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
  }
  delegate_->OnPagesPlaced();
}

gfx::Rect PagesView::BoundsAt(Page::Place place) const {
  gfx::Rect bounds(GetSize());
  switch (place) {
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
      bounds.Inset(PeekInset());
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

int PagesView::PeekInset() const {
  const double room = std::min(GetSize().width(), GetSize().height());
  const double share =
      std::clamp((room - kRoomForMinPeekInset) /
                     (kRoomForMaxPeekInset - kRoomForMinPeekInset),
                 0.0, 1.0);
  return base::ClampRound(kMinPeekInset +
                          share * (kMaxPeekInset - kMinPeekInset));
}

gfx::Rect PagesView::GetSplitGap() const {
  return std::ranges::contains(pages_, Page::Place::kLeft, &Page::place)
             ? gfx::Rect(LeftWidth(), 0, kSplitGap, GetSize().height())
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
