#ifndef FIBER_BROWSER_WINDOW_PAGES_VIEW_MAC_H_
#define FIBER_BROWSER_WINDOW_PAGES_VIEW_MAC_H_

#import <AppKit/AppKit.h>

#include <map>

#include "base/memory/raw_ptr.h"
#include "base/timer/timer.h"
#include "fiber/browser/window/pages_view.h"

@class FiberPageCards;
@class FiberPagePane;
@class FiberPagesContainer;
@class FiberViewBlur;

namespace fiber {

class PagesViewMac : public PagesView {
 public:
  // The window's corners, which the pages' match.
  static constexpr CGFloat kCornerRadius = 16;

  // Its view goes in `parent`, as big as that.
  PagesViewMac(Delegate* delegate, NSView* parent);
  PagesViewMac(const PagesViewMac&) = delete;
  PagesViewMac& operator=(const PagesViewMac&) = delete;
  ~PagesViewMac() override;

  NSView* view() const;
  void SetRoundsCorners(bool rounds);
  // Under what covers all of the window, all the way for 1.
  void SetBlur(float amount);
  // Likewise, as the user holds the key to quit, instead of that.
  void SetVeil(CGFloat amount, NSTimeInterval duration);

  // PagesView:
  gfx::Size GetSize() const override;
  void Transform(content::WebContents* contents,
                 const FiberUiPanel* card) override;
  void SetBackdrop(const SkBitmap& picture) override;
  void ShowCards(const std::vector<Card>& cards) override;
  void Round(content::WebContents* contents, const float* radius) override;
  void Slide(content::WebContents* contents, float x) override;
  void Cover(content::WebContents* contents, float cover) override;

  // Called by its view.
  using PagesView::DragSplitGap;
  using PagesView::GetSplitGap;
  using PagesView::LayOut;
  using PagesView::PressSplitGap;
  using PagesView::ReleaseSplitGap;

 private:
  // PagesView:
  void ShowPages() override;
  void PlacePage(content::WebContents* contents,
                 const gfx::Rect& bounds) override;
  float RadiusAt(Page::Place place) const override;

  FiberPagePane* PaneFor(content::WebContents* contents) const;
  // Has the pages that moved be where they show.
  void Settle();

  FiberPagesContainer* __strong container_;
  FiberViewBlur* __strong blur_;
  CALayer* __strong backdrop_;
  FiberPageCards* __strong cards_behind_;
  FiberPageCards* __strong cards_;
  bool has_veil_ = false;
  // Each of the pages', by its address, as they may be gone before their panes.
  std::map<const void*, FiberPagePane * __strong> panes_;
  base::RetainingOneShotTimer settles_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_PAGES_VIEW_MAC_H_
