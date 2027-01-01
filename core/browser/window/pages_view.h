#ifndef FIBER_BROWSER_WINDOW_PAGES_VIEW_H_
#define FIBER_BROWSER_WINDOW_PAGES_VIEW_H_

#include <optional>
#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/scoped_refptr.h"
#include "chrome/browser/devtools/devtools_contents_resizing_strategy.h"
#include "fiber/browser/column/card_picture.h"
#include "fiber/frontend/fiber_ui.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/rounded_corners_f.h"
#include "ui/gfx/geometry/size.h"

namespace content {
class WebContents;
}

namespace fiber {

// A window's pages: the active tab's, with its docked DevTools, the other side
// of its split, or the peek over it. Says where each goes; the platform's puts
// it there.
class PagesView {
 public:
  class Delegate {
   public:
    // Where the pages are has changed.
    virtual void OnPagesPlaced() = 0;
    // The user moved the gap between a split's.
    virtual void OnSplitDragged(double ratio) = 0;

   protected:
    virtual ~Delegate() = default;
  };

  struct Page {
    // DevTools go under the page they're for, which they leave room for. One in
    // front is another tab's, over the rest and as big as it is once that's
    // active: as the whole, or with a split as its left.
    enum class Place { kWhole, kLeft, kRight, kPeek, kFront, kDevTools };
    raw_ptr<content::WebContents> contents;
    Place place;
    // It's been left, for another in its place, and is still there over that
    // for as long as it takes to go (see WindowUI::DidGoToPage()).
    bool leaves = false;
    bool operator==(const Page&) const = default;
  };

  // What's drawn of a page that isn't there, or over one that is: see
  // FiberUiCard.
  struct Card {
    std::string key;
    FiberUiPanel place;
    float picture;
    float dimming;
    float edge;
    float shadow;
    bool is_behind;
    // Null for a plain one.
    scoped_refptr<CardPicture> look;
  };

  // `delegate` outlives this.
  explicit PagesView(Delegate* delegate);
  PagesView(const PagesView&) = delete;
  PagesView& operator=(const PagesView&) = delete;
  virtual ~PagesView();

  // `inspected` is the one that DevTools are for, if any of them is that.
  virtual void SetPages(std::vector<Page> pages,
                        double split_ratio,
                        content::WebContents* inspected,
                        const DevToolsContentsResizingStrategy& strategy);
  // Keeps that much of the top clear of them, for an address bar.
  void SetTop(int top);
  gfx::Rect BoundsOf(content::WebContents* contents) const;
  // How round its corners are there.
  float RadiusOf(content::WebContents* contents) const;
  // How large any tab's page is with that active, but for a peek's or a split's
  // right one.
  gfx::Size GetPageSize() const;
  // The gap between a split's pages, empty without one.
  gfx::Rect GetSplitGap() const;
  virtual gfx::Size GetSize() const = 0;

  // Shows the page in `card`, if there is one, rather than where it is.
  virtual void Transform(content::WebContents* contents,
                         const FiberUiPanel* card) = 0;
  // Shows a small picture, stretched, behind the pages, fading from the one
  // before. An empty one takes that away at once.
  virtual void SetBackdrop(const SkBitmap& picture) = 0;
  // From the back to the front, over the pages or under them.
  virtual void ShowCards(const std::vector<Card>& cards) = 0;
  // Rounds the corners of the page as it's shown, or for null as its place
  // does. Those where it meets its DevTools stay square.
  virtual void Round(content::WebContents* contents, const float* radius) = 0;
  // Shows the page that far right of where it is, but not past its place.
  virtual void Slide(content::WebContents* contents, float x) = 0;
  // Blurs and darkens the page, all the way for a `cover` of 1.
  virtual void Cover(content::WebContents* contents, float cover) = 0;

 protected:
  // Has the views of just pages(), each as its place has it, those in front
  // after the others and DevTools behind them. A page may load as it's shown,
  // which can change which they are and call this again: that one has shown
  // them all, and this one has to stop.
  virtual void ShowPages() = 0;
  virtual void PlacePage(content::WebContents* contents,
                         const gfx::Rect& bounds) = 0;
  virtual float RadiusAt(Page::Place place) const = 0;

  const std::vector<Page>& pages() const { return pages_; }
  // `radius` at each of the page's corners, but for those where it meets its
  // DevTools.
  gfx::RoundedCornersF CornersOf(content::WebContents* contents,
                                 float radius) const;
  // Whether DevTools have it out of sight.
  bool IsHidden(content::WebContents* contents) const;
  // Places all of them, as when the size changes.
  void LayOut();

  // The user presses the split's gap, twice for the pages to be as wide, and
  // drags it.
  void PressSplitGap(int x, bool is_double_click);
  bool IsDraggingSplit() const { return grab_offset_.has_value(); }
  void DragSplitGap(int x);
  void ReleaseSplitGap();

 private:
  bool HasSplit() const;
  // Has one in front be where a split's left is, if there's one.
  Page::Place Resolve(Page::Place place) const;
  gfx::Rect BoundsAt(Page::Place place) const;
  int SplitRoom() const;
  int LeftWidth() const;

  const raw_ptr<Delegate> delegate_;
  std::vector<Page> pages_;
  // Where each of them is.
  std::vector<gfx::Rect> bounds_;
  int top_ = 0;
  double split_ratio_ = 0.5;
  raw_ptr<content::WebContents> inspected_ = nullptr;
  DevToolsContentsResizingStrategy strategy_;
  // From the gap's left to the pointer, while it's dragged.
  std::optional<int> grab_offset_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_PAGES_VIEW_H_
