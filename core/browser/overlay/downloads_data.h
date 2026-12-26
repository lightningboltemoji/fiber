#ifndef FIBER_BROWSER_OVERLAY_DOWNLOADS_DATA_H_
#define FIBER_BROWSER_OVERLAY_DOWNLOADS_DATA_H_

#include <string>
#include <vector>

#include "fiber/browser/overlay/ui_pixels.h"
#include "fiber/frontend/fiber_ui.h"

namespace fiber {

struct DownloadState;

// Downloads as the UI takes them.
class DownloadsData {
 public:
  DownloadsData(const std::vector<DownloadState>& states, float scale);
  DownloadsData(const DownloadsData&) = delete;
  DownloadsData& operator=(const DownloadsData&) = delete;
  ~DownloadsData();

  // They point into `states` and this.
  const std::vector<FiberUiDownload>& downloads() const { return downloads_; }

 private:
  struct Strings {
    std::string name;
    std::string status;
    std::string warning;
    std::string origin;
    UiPixels icon;
  };

  std::vector<Strings> strings_;
  std::vector<FiberUiDownload> downloads_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_DOWNLOADS_DATA_H_
