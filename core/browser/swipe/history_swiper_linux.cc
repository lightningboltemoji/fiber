#include "fiber/browser/swipe/history_swiper_linux.h"

#include <optional>
#include <utility>

#include "base/memory/raw_ptr.h"
#include "content/browser/renderer_host/overscroll_controller_delegate.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/preloading.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/window_ui.h"
#include "ui/base/mojom/window_open_disposition.mojom.h"
#include "ui/gfx/geometry/size.h"

namespace fiber {

namespace {

class HistorySwiper : public content::OverscrollControllerDelegate {
 public:
  explicit HistorySwiper(content::WebContents* contents)
      : contents_(contents) {}

  // content::OverscrollControllerDelegate:
  gfx::Size GetDisplaySize() const override {
    return contents_->GetContainerBounds().size();
  }

  bool OnOverscrollUpdate(float delta_x) override {
    return mode_ != content::OVERSCROLL_NONE;
  }

  void OnOverscrollComplete(content::OverscrollMode mode) override {
    content::NavigationController& controller = contents_->GetController();
    switch (std::exchange(mode_, content::OVERSCROLL_NONE)) {
      case content::OVERSCROLL_EAST:
        controller.GoBack();
        break;
      case content::OVERSCROLL_WEST:
        controller.GoForward();
        break;
      case content::OVERSCROLL_NONE:
        break;
    }
  }

  void OnOverscrollModeChange(content::OverscrollMode old_mode,
                              content::OverscrollMode new_mode,
                              content::OverscrollSource source,
                              cc::OverscrollBehavior behavior) override {
    mode_ = content::OVERSCROLL_NONE;
    const bool back = new_mode == content::OVERSCROLL_EAST;
    content::NavigationController& controller = contents_->GetController();
    if (new_mode == content::OVERSCROLL_NONE || !behavior.PropagatesXScroll() ||
        !(back ? controller.CanGoBack() : controller.CanGoForward())) {
      return;
    }
    if (back) {
      contents_->BackNavigationLikely(
          content::preloading_predictor::kBackGestureNavigation,
          ui::mojom::WindowOpenDisposition::kCurrentTab);
    }
    FiberBrowserWindow* window = FiberBrowserWindow::FromWebContents(contents_);
    if (source != content::OverscrollSource::TOUCHPAD || !window ||
        !window->ui()->BeginHistorySwipe(contents_, back)) {
      mode_ = new_mode;
    }
  }

  std::optional<float> GetMaxOverscrollDelta() const override {
    return std::nullopt;
  }

 private:
  const raw_ptr<content::WebContents> contents_;
  // Of a gesture that its window doesn't follow, which goes to the page without
  // showing it.
  content::OverscrollMode mode_ = content::OVERSCROLL_NONE;
};

}  // namespace

std::unique_ptr<content::OverscrollControllerDelegate> CreateHistorySwiper(
    content::WebContents* contents) {
  return std::make_unique<HistorySwiper>(contents);
}

}  // namespace fiber
