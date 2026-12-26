#ifndef FIBER_BROWSER_WINDOW_TAB_STATE_H_
#define FIBER_BROWSER_WINDOW_TAB_STATE_H_

#include <cstddef>
#include <cstdint>
#include <string>

#include "base/time/time.h"
#include "ui/gfx/image/image.h"
#include "url/gurl.h"

namespace tabs {
class TabInterface;
}

namespace fiber {

// What the UI shows of a tab: in its window's tab list, and in the command
// palette.
struct TabState {
  int32_t id = 0;
  std::u16string title;
  // As DisplayURL() has it, with its host and port up to `origin_end`.
  std::u16string url;
  size_t origin_end = 0;
  // Empty for none.
  gfx::Image favicon;
  GURL favicon_page;
  bool loading = false;
  base::Time last_active_time;
};

TabState TabStateFor(tabs::TabInterface* tab);

// `url` as the UI shows a tab's: a Unicode host, and no "https://".
std::u16string DisplayURL(const GURL& url);

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_TAB_STATE_H_
