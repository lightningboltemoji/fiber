#include "fiber/browser/dialogs/prompt.h"

#include <utility>

#include "base/functional/bind.h"
#include "base/location.h"
#include "base/memory/ptr_util.h"
#include "base/task/sequenced_task_runner.h"
#include "components/tabs/public/tab_interface.h"
#include "fiber/browser/dialogs/prompt_ui.h"
#include "fiber/browser/window/fiber_browser_window.h"

namespace fiber {

// static
std::unique_ptr<Prompt> Prompt::Show(gfx::NativeWindow window,
                                     const PromptContent& content,
                                     Callback callback) {
  auto prompt = base::WrapUnique(new Prompt(std::move(callback)));
  FiberBrowserWindow* fiber_window =
      FiberBrowserWindow::FromNativeWindow(window);
  if (!fiber_window) {
    prompt->EndUnansweredSoon();
    return prompt;
  }
  prompt->ui_ = fiber_window->ShowPrompt(
      content, /*tab_id=*/std::nullopt,
      base::BindOnce(&Prompt::OnEnded, prompt->weak_factory_.GetWeakPtr()));
  return prompt;
}

// static
std::unique_ptr<Prompt> Prompt::ShowForTab(content::WebContents* web_contents,
                                           const PromptContent& content,
                                           Callback callback) {
  auto prompt = base::WrapUnique(new Prompt(std::move(callback)));
  FiberBrowserWindow* window =
      FiberBrowserWindow::FromWebContents(web_contents);
  tabs::TabInterface* tab =
      tabs::TabInterface::MaybeGetFromContents(web_contents);
  if (!window || !tab) {
    prompt->EndUnansweredSoon();
    return prompt;
  }
  prompt->ui_ = window->ShowPrompt(
      content, tab->GetHandle().raw_value(),
      base::BindOnce(&Prompt::OnEnded, prompt->weak_factory_.GetWeakPtr()));
  return prompt;
}

Prompt::Prompt(Callback callback) : callback_(std::move(callback)) {}

Prompt::~Prompt() = default;

std::vector<std::u16string> Prompt::GetFieldValues() const {
  return ui_ ? ui_->GetFieldValues() : std::vector<std::u16string>();
}

void Prompt::SetDownloads(const std::vector<DownloadState>& downloads,
                          PromptUI::DownloadCallback callback) {
  if (ui_) {
    ui_->SetDownloads(downloads, std::move(callback));
  }
}

std::optional<size_t> Prompt::GetChoice() const {
  return ui_ ? ui_->GetChoice() : std::nullopt;
}

bool Prompt::IsCheckboxChecked() const {
  return ui_ && ui_->IsCheckboxChecked();
}

void Prompt::EndUnansweredSoon() {
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&Prompt::OnEnded, weak_factory_.GetWeakPtr(),
                                std::nullopt));
}

void Prompt::OnEnded(std::optional<int> button_id) {
  if (callback_) {
    // May delete this.
    std::move(callback_).Run(button_id);
  }
}

}  // namespace fiber
