#ifndef FIBER_BROWSER_WINDOW_PAGES_VIEW_LINUX_H_
#define FIBER_BROWSER_WINDOW_PAGES_VIEW_LINUX_H_

#include <vector>

#include "base/memory/raw_ptr.h"
#include "fiber/browser/window/pages_view.h"
#include "ui/views/view.h"

namespace views {
class WebView;
}

namespace fiber {

class PageCardsLinux;

class PagesViewLinux : public PagesView, public views::View {
 public:
  explicit PagesViewLinux(Delegate* delegate);
  PagesViewLinux(const PagesViewLinux&) = delete;
  PagesViewLinux& operator=(const PagesViewLinux&) = delete;
  ~PagesViewLinux() override;

  // PagesView:
  void SetPages(std::vector<Page> pages,
                double split_ratio,
                content::WebContents* inspected,
                const DevToolsContentsResizingStrategy& strategy) override;
  gfx::Size GetSize() const override;
  void Transform(content::WebContents* contents,
                 const FiberUiPanel* card) override;
  void SetBackdrop(const SkBitmap& picture) override;
  void ShowCards(const std::vector<Card>& cards) override;
  void Round(content::WebContents* contents, const float* radius) override;
  void Slide(content::WebContents* contents, float x) override;
  void Cover(content::WebContents* contents, float cover) override;

  // views::View:
  void Layout(PassKey) override;
  ui::Cursor GetCursor(const ui::MouseEvent& event) override;
  bool OnMousePressed(const ui::MouseEvent& event) override;
  bool OnMouseDragged(const ui::MouseEvent& event) override;
  void OnMouseReleased(const ui::MouseEvent& event) override;
  void OnMouseCaptureLost() override;

 private:
  class Backdrop;

  // PagesView:
  void ShowPages() override;
  void PlacePage(content::WebContents* contents,
                 const gfx::Rect& bounds) override;
  float RadiusAt(Page::Place place) const override;

  // The one showing `contents`, with its page in it, or null.
  views::WebView* ShownViewFor(content::WebContents* contents) const;
  // The one showing `contents`, or a free one that now does.
  views::WebView* ViewFor(content::WebContents* contents);

  std::vector<raw_ptr<views::WebView>> views_;
  // The one behind the pages, and the one it takes the place of.
  raw_ptr<Backdrop> backdrop_ = nullptr;
  raw_ptr<Backdrop> last_backdrop_ = nullptr;
  raw_ptr<PageCardsLinux> cards_behind_ = nullptr;
  raw_ptr<PageCardsLinux> cards_ = nullptr;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_PAGES_VIEW_LINUX_H_
