#include "fiber/browser/overlay/tabs_data.h"

#include "base/strings/utf_string_conversions.h"
#include "fiber/browser/window/tab_state.h"

namespace fiber {

TabsData::TabsData(const std::vector<TabState>& states, float scale)
    : strings_(states.size()) {
  for (size_t i = 0; i < states.size(); ++i) {
    const TabState& tab = states[i];
    Strings& strings = strings_[i];
    strings = {
        .title = base::UTF16ToUTF8(tab.title),
        .origin = base::UTF16ToUTF8(tab.url.substr(0, tab.origin_end)),
        .path = base::UTF16ToUTF8(tab.url.substr(tab.origin_end)),
        .favicon = CopyPixels(tab.favicon, scale),
    };
    tabs_.push_back({
        .id = tab.id,
        .title = strings.title.c_str(),
        .origin = strings.origin.c_str(),
        .path = strings.path.c_str(),
        .favicon = strings.favicon.bgra.data(),
        .favicon_size = strings.favicon.size,
        .loading = tab.loading,
        .last_used = tab.last_active_time.InSecondsFSinceUnixEpoch(),
    });
  }
}

TabsData::~TabsData() = default;

}  // namespace fiber
