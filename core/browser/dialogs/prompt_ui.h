#ifndef FIBER_BROWSER_DIALOGS_PROMPT_UI_H_
#define FIBER_BROWSER_DIALOGS_PROMPT_UI_H_

#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"

namespace fiber {

struct DownloadState;

// A prompt in a window's UI (WindowUI::ShowPrompt()): a bubble over the page,
// which stays usable around it. Destroying it takes it down.
class PromptUI {
 public:
  // The button the user pressed, or nullopt if it ended without an answer: it
  // was dismissed, or another took its place. May destroy it.
  using EndedCallback = base::OnceCallback<void(std::optional<int> button_id)>;

  // What the user does with a download, by its GUID.
  enum class DownloadAction { kPause, kResume, kCancel };
  using DownloadCallback = base::RepeatingCallback<void(const std::string& guid,
                                                        DownloadAction action)>;

  virtual ~PromptUI() = default;

  // For content that lists downloads.
  virtual void SetDownloads(const std::vector<DownloadState>& downloads,
                            DownloadCallback callback) = 0;

  // As they stand, or as they were when it ended.
  virtual std::vector<std::u16string> GetFieldValues() const = 0;
  virtual std::optional<size_t> GetChoice() const = 0;
  virtual bool IsCheckboxChecked() const = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_DIALOGS_PROMPT_UI_H_
