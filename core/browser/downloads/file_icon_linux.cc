#include "fiber/browser/downloads/file_icon.h"

namespace fiber {

// Desktops' icon themes take a toolkit to read.
gfx::Image GetFileIcon(const DownloadState& download) {
  return gfx::Image();
}

}  // namespace fiber
