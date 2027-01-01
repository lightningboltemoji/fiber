#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_PROMPT_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_PROMPT_H_

#include <stdint.h>

#include <optional>
#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "fiber/browser/dialogs/prompt_content.h"
#include "fiber/browser/dialogs/prompt_ui.h"
#include "fiber/browser/downloads/download_state.h"

struct FiberUi;
struct FiberUiEvent;

namespace fiber {

class UiOverlay;

// A prompt in a UiOverlay, which it may outlive.
class OverlayPrompt : public PromptUI {
 public:
  // `tab_id` is 0 for the window's own.
  OverlayPrompt(base::WeakPtr<UiOverlay> overlay,
                int32_t id,
                int32_t tab_id,
                const PromptContent& content,
                EndedCallback ended);
  OverlayPrompt(const OverlayPrompt&) = delete;
  OverlayPrompt& operator=(const OverlayPrompt&) = delete;
  ~OverlayPrompt() override;

  int32_t id() const { return id_; }
  int32_t tab_id() const { return tab_id_; }

  void ShowIn(FiberUi* ui, float scale);
  // Reports how it ended, once. Not from within this: that may destroy it.
  void EndSoon(std::optional<int> button_id);
  // The overlay is going, and its UI with it.
  void Detach();

  // Returns whether it lists the download, whose button that is.
  bool HandleDownloadEvent(const FiberUiEvent& event);

  // PromptUI:
  void SetDownloads(const std::vector<DownloadState>& downloads,
                    DownloadCallback callback) override;
  std::vector<std::u16string> GetFieldValues() const override;
  std::optional<size_t> GetChoice() const override;
  bool IsCheckboxChecked() const override;

 private:
  void End(std::optional<int> button_id);
  void SendDownloads();

  const base::WeakPtr<UiOverlay> overlay_;
  const int32_t id_;
  const int32_t tab_id_;
  const PromptContent content_;
  EndedCallback ended_;
  std::vector<DownloadState> downloads_;
  DownloadCallback download_callback_;
  float scale_ = 1;
  raw_ptr<FiberUi> ui_ = nullptr;
  base::WeakPtrFactory<OverlayPrompt> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_PROMPT_H_
