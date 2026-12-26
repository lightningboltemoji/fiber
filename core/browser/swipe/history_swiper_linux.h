#ifndef FIBER_BROWSER_SWIPE_HISTORY_SWIPER_LINUX_H_
#define FIBER_BROWSER_SWIPE_HISTORY_SWIPER_LINUX_H_

#include <memory>

namespace content {
class OverscrollControllerDelegate;
class WebContents;
}  // namespace content

namespace fiber {

// Hears of swipes between `contents`' pages, for its window to have the page
// follow the fingers, in place of GestureNavSimple and its arrow (see
// patches/chromium/content-browser-web_contents-web_contents_view_aura.cc.patch).
// `contents` outlives it.
std::unique_ptr<content::OverscrollControllerDelegate> CreateHistorySwiper(
    content::WebContents* contents);

}  // namespace fiber

#endif  // FIBER_BROWSER_SWIPE_HISTORY_SWIPER_LINUX_H_
