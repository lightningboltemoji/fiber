#include <optional>

#include "base/functional/bind.h"
#include "base/memory/raw_ptr.h"
#include "fiber/browser/dialogs/prompt.h"
#include "fiber/browser/dialogs/prompt_ui.h"
#include "fiber/browser/downloads/downloads_wait.h"

namespace fiber {

namespace {

enum ButtonID {
  kContinueBrowsing,
  kProceedNow,
};

class DownloadsWaitPrompt : public DownloadsWait::UI {
 public:
  DownloadsWaitPrompt(DownloadsWait::Reason reason,
                      gfx::NativeWindow window,
                      DownloadsWait* wait)
      : wait_(wait) {
    const bool is_quit = reason == DownloadsWait::Reason::kQuit;
    const PromptContent content{
        .topic = PromptTopic::kDownloads,
        .title = is_quit ? u"Quitting when downloads finish"
                         : u"Closing when downloads finish",
        .lists_downloads = true,
        .buttons =
            {
                {kContinueBrowsing, u"Continue Browsing",
                 PromptButton::Role::kCancel},
                {kProceedNow, is_quit ? u"Quit Now" : u"Close Now",
                 PromptButton::Role::kOther},
            },
    };
    prompt_ =
        Prompt::Show(window, content,
                     base::BindOnce(
                         [](DownloadsWait* wait, std::optional<int> button_id) {
                           if (button_id == kProceedNow) {
                             wait->ProceedNow();
                           } else {
                             wait->StopWaiting();
                           }
                         },
                         base::Unretained(wait)));
  }

  // DownloadsWait::UI:
  void SetDownloads(const std::vector<DownloadState>& downloads) override {
    prompt_->SetDownloads(
        downloads, base::BindRepeating(&DownloadsWaitPrompt::ActOnDownload,
                                       base::Unretained(this)));
  }

 private:
  void ActOnDownload(const std::string& guid, PromptUI::DownloadAction action) {
    switch (action) {
      case PromptUI::DownloadAction::kPause:
        wait_->PauseDownload(guid);
        break;
      case PromptUI::DownloadAction::kResume:
        wait_->ResumeDownload(guid);
        break;
      case PromptUI::DownloadAction::kCancel:
        wait_->CancelDownload(guid);
        break;
    }
  }

  // Owns this.
  const raw_ptr<DownloadsWait> wait_;
  std::unique_ptr<Prompt> prompt_;
};

}  // namespace

// static
std::unique_ptr<DownloadsWait::UI> DownloadsWait::CreateUI(
    Reason reason,
    gfx::NativeWindow window,
    DownloadsWait* wait) {
  return std::make_unique<DownloadsWaitPrompt>(reason, window, wait);
}

}  // namespace fiber
