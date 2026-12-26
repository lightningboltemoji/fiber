#ifndef FIBER_BROWSER_DOWNLOADS_FILE_ICON_H_
#define FIBER_BROWSER_DOWNLOADS_FILE_ICON_H_

#include "ui/gfx/image/image.h"

namespace fiber {

struct DownloadState;

// A finished download's file's own, or its kind's. Empty where the desktop has
// none.
gfx::Image GetFileIcon(const DownloadState& download);

}  // namespace fiber

#endif  // FIBER_BROWSER_DOWNLOADS_FILE_ICON_H_
