#include "fiber/browser/overlay/downloads_data.h"

#include "base/numerics/safe_conversions.h"
#include "base/strings/utf_string_conversions.h"
#include "fiber/browser/downloads/download_state.h"
#include "fiber/browser/downloads/file_icon.h"

namespace fiber {

namespace {

int ToUiStatus(DownloadStatus status) {
  switch (status) {
    case DownloadStatus::kInProgress:
      return FIBER_UI_IN_PROGRESS;
    case DownloadStatus::kNeedsReview:
      return FIBER_UI_NEEDS_REVIEW;
    case DownloadStatus::kComplete:
      return FIBER_UI_COMPLETE;
    case DownloadStatus::kFailed:
      return FIBER_UI_FAILED;
    case DownloadStatus::kCancelled:
      return FIBER_UI_CANCELLED;
  }
}

}  // namespace

DownloadsData::DownloadsData(const std::vector<DownloadState>& states,
                             float scale)
    : strings_(states.size()) {
  for (size_t i = 0; i < states.size(); ++i) {
    const DownloadState& download = states[i];
    strings_[i] = {
        .name = base::UTF16ToUTF8(download.file_name),
        .status = base::UTF16ToUTF8(download.status_text),
        .warning = base::UTF16ToUTF8(download.warning_text),
        .origin = base::UTF16ToUTF8(download.origin),
        .icon = CopyPixels(GetFileIcon(download), scale),
    };
    downloads_.push_back({
        .id = download.id.c_str(),
        .name = strings_[i].name.c_str(),
        .status_text = strings_[i].status.c_str(),
        .warning = strings_[i].warning.c_str(),
        .origin = strings_[i].origin.c_str(),
        .status = ToUiStatus(download.status),
        .received = base::saturated_cast<uint64_t>(download.received_bytes),
        .total = base::saturated_cast<uint64_t>(download.total_bytes),
        .seconds_left = download.seconds_left,
        .paused = download.paused,
        .can_resume = download.can_resume,
        .can_retry = download.can_retry,
        .can_keep = download.can_keep,
        .missing = download.file_missing,
        .icon = strings_[i].icon.bgra.data(),
        .icon_size = strings_[i].icon.size,
    });
  }
}

DownloadsData::~DownloadsData() = default;

}  // namespace fiber
