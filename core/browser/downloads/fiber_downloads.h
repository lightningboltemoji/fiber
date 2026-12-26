#ifndef FIBER_BROWSER_DOWNLOADS_FIBER_DOWNLOADS_H_
#define FIBER_BROWSER_DOWNLOADS_FIBER_DOWNLOADS_H_

#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/timer/wall_clock_timer.h"
#include "chrome/browser/download/download_commands.h"
#include "components/download/content/public/all_download_item_notifier.h"
#include "fiber/browser/downloads/download_state.h"
#include "ui/gfx/native_ui_types.h"

class BrowserWindowInterface;

namespace fiber {

// A Fiber window's downloads, in its tab overlay: its profile's recent ones,
// and what the user does with them, as Chrome's download bubble does.
class FiberDownloads : public download::AllDownloadItemNotifier::Observer {
 public:
  // Gets them all, what's in progress or needs review first and then the
  // newest, each time that one changes, and as this is made. None while an
  // extension has turned the browser's download UI off.
  using ChangedCallback =
      base::RepeatingCallback<void(std::vector<DownloadState>)>;

  FiberDownloads(BrowserWindowInterface* browser, ChangedCallback on_changed);
  FiberDownloads(const FiberDownloads&) = delete;
  FiberDownloads& operator=(const FiberDownloads&) = delete;
  ~FiberDownloads() override;

  // What the user does with one, by its GUID.
  void Open(const std::string& guid);
  void ShowInFolder(const std::string& guid);
  // Out of `view`, as its file. Returns once it's dropped.
  void Drag(const std::string& guid, gfx::NativeView view);
  void Pause(const std::string& guid);
  void Resume(const std::string& guid);
  void Cancel(const std::string& guid);
  void Retry(const std::string& guid);
  void Keep(const std::string& guid);
  void Discard(const std::string& guid);
  void Remove(const std::string& guid);
  void Clear();
  void ShowAll();
  void OnShown();

  base::WeakPtr<FiberDownloads> GetWeakPtr() {
    return weak_factory_.GetWeakPtr();
  }

  // download::AllDownloadItemNotifier::Observer:
  void OnManagerInitialized(content::DownloadManager* manager) override;
  void OnDownloadCreated(content::DownloadManager* manager,
                         download::DownloadItem* item) override;
  void OnDownloadUpdated(content::DownloadManager* manager,
                         download::DownloadItem* item) override;
  void OnDownloadRemoved(content::DownloadManager* manager,
                         download::DownloadItem* item) override;
  void OnDownloadDestroyed(content::DownloadManager* manager,
                           download::DownloadItem* item) override;

 private:
  download::DownloadItem* FindDownload(const std::string& guid) const;
  // Runs `command` on the download if it can take it now.
  void ExecuteCommand(const std::string& guid,
                      DownloadCommands::Command command);
  // The downloads the UI lists, in its order.
  std::vector<download::DownloadItem*> ListedDownloads() const;

  // Sends the UI the downloads soon, coalescing a burst of updates.
  void ScheduleUpdate();
  void Update();

  const raw_ptr<BrowserWindowInterface> browser_;
  const ChangedCallback on_changed_;
  bool update_scheduled_ = false;
  // Until the next listed download ages off the list, which no download
  // event reports. Wall clock, so it keeps counting while the Mac sleeps.
  base::WallClockTimer age_out_timer_;
  // Made in the constructor's body, once the rest is: it calls back as it's
  // made.
  std::optional<download::AllDownloadItemNotifier> notifier_;
  base::WeakPtrFactory<FiberDownloads> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_DOWNLOADS_FIBER_DOWNLOADS_H_
