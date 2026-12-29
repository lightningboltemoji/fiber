#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_TABS_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_TABS_H_

#include <stdint.h>

#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "fiber/browser/downloads/download_state.h"
#include "fiber/browser/pins/pinned_tabs.h"
#include "fiber/browser/window/tab_state.h"
#include "ui/gfx/image/image.h"

struct FiberUi;

namespace fiber {

// What a UiOverlay lists with its tabs open. Its UI has a copy, which is only
// sent when it's to show.
class OverlayTabs {
 public:
  OverlayTabs();
  OverlayTabs(const OverlayTabs&) = delete;
  OverlayTabs& operator=(const OverlayTabs&) = delete;
  ~OverlayTabs();

  // See UiOverlay's.
  void SetTabs(std::vector<TabState> tabs, int32_t active);
  void SetSplit(int32_t left, int32_t right);
  void SetPeeks(std::vector<std::pair<int32_t, int32_t>> peeks);
  void SetPins(const std::vector<PinState>& pins,
               const std::vector<ShelfState>& shelves);
  void SetAddress(const std::u16string& address, bool incognito);
  void SetDownloads(std::vector<DownloadState> downloads);

  int32_t active() const { return active_; }
  bool Has(int32_t tab) const;
  // The title and icon of the tab, or else of the pin or shelf's page whose key
  // the UI has as `key`.
  std::pair<std::u16string, gfx::Image> GetFace(std::string_view key,
                                                int32_t tab) const;

  // These do nothing if it's all as it was the last time.
  void SendTo(FiberUi* ui, float scale);
  void SendDownloadsTo(FiberUi* ui, float scale);

 private:
  std::vector<TabState> tabs_;
  int32_t active_ = 0;
  int32_t split_left_ = 0;
  int32_t split_right_ = 0;
  std::vector<std::pair<int32_t, int32_t>> peeks_;
  std::vector<PinState> pins_;
  // Null until it's known that the window has pins, and so shelves.
  std::optional<std::vector<ShelfState>> shelves_;
  std::u16string address_;
  bool incognito_ = false;
  bool changed_ = false;
  std::vector<DownloadState> downloads_;
  bool downloads_changed_ = false;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_TABS_H_
