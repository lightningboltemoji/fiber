#ifndef FIBER_BROWSER_OVERLAY_TABS_DATA_H_
#define FIBER_BROWSER_OVERLAY_TABS_DATA_H_

#include <string>
#include <vector>

#include "fiber/browser/overlay/ui_pixels.h"
#include "fiber/frontend/fiber_ui.h"

namespace fiber {

struct TabState;

// Tabs as fiber_ui.h has them, for as long as something there points to them.
class TabsData {
 public:
  TabsData(const std::vector<TabState>& states, float scale);
  TabsData(const TabsData&) = delete;
  TabsData& operator=(const TabsData&) = delete;
  ~TabsData();

  const std::vector<FiberUiTab>& tabs() const { return tabs_; }

 private:
  struct Strings {
    std::string title;
    std::string origin;
    std::string path;
    UiPixels favicon;
  };

  std::vector<Strings> strings_;
  std::vector<FiberUiTab> tabs_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_TABS_DATA_H_
