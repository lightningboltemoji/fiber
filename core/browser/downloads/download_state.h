#ifndef FIBER_BROWSER_DOWNLOADS_DOWNLOAD_STATE_H_
#define FIBER_BROWSER_DOWNLOADS_DOWNLOAD_STATE_H_

#include <stdint.h>

#include <string>

#include "base/files/file_path.h"

namespace download {
class DownloadItem;
}

namespace fiber {

enum class DownloadStatus {
  // Or paused.
  kInProgress,
  // Held until the user keeps or discards it: a kind of file or a site that may
  // be harmful, or a file from an insecure connection.
  kNeedsReview,
  kComplete,
  // Stopped short by an error; it may be able to pick up where it left off.
  kFailed,
  kCancelled,
};

// A download, as it is now.
struct DownloadState {
  // Its GUID.
  std::string id;
  std::u16string file_name;
  // Under the name the user saved it as; empty until they've picked it.
  base::FilePath path;
  DownloadStatus status;
  // Chrome's one line on it: "12.3/45.6 MB, 2 mins left", "Failed - Network
  // error", "Paused".
  std::u16string status_text;
  // Why it needs review, a sentence or two; empty otherwise.
  std::u16string warning_text;
  // The site it's from, as the user knows it ("example.com"), or empty.
  std::u16string origin;
  int64_t received_bytes = 0;
  // 0 while its size isn't known.
  int64_t total_bytes = 0;
  // From 0 to 1, or negative while its size isn't known.
  double progress = -1;
  // Negative while there's no estimate.
  double seconds_left = -1;
  bool paused = false;
  bool can_resume = false;
  bool can_retry = false;
  bool can_keep = false;
  // It finished, but the file has since been moved or deleted.
  bool file_missing = false;
};

DownloadState DownloadStateFor(download::DownloadItem* item);

// Whether `item`, failed or cancelled, is worth downloading again: not if it
// was blocked, or would fail the same way. As Chrome's download bubble has it.
bool DownloadStateCanRetry(const download::DownloadItem& item);

// Whether `item`, needing review, may be kept anyway: Chrome's download bubble
// only offers to delete one that's known to be malicious, or awaits a scan.
bool DownloadStateCanKeep(const download::DownloadItem& item);

}  // namespace fiber

#endif  // FIBER_BROWSER_DOWNLOADS_DOWNLOAD_STATE_H_
