#include "fiber/browser/dialogs/javascript_dialog.h"

#include <optional>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "fiber/browser/dialogs/prompt.h"
#include "ui/base/l10n/l10n_util.h"
#include "ui/strings/grit/ui_strings.h"

namespace fiber {

namespace {

enum ButtonID {
  kOk,
  kCancel,
};

class JavaScriptPrompt : public JavaScriptDialog {
 public:
  JavaScriptPrompt(content::WebContents* web_contents,
                   const PromptContent& content,
                   Callback callback)
      : callback_(std::move(callback)),
        prompt_(Prompt::ShowForTab(web_contents,
                                   content,
                                   base::BindOnce(&JavaScriptPrompt::OnEnded,
                                                  base::Unretained(this)))) {}

  // JavaScriptDialog:
  std::u16string GetInput() const override {
    const std::vector<std::u16string> values = prompt_->GetFieldValues();
    return values.empty() ? std::u16string() : values[0];
  }

 private:
  void OnEnded(std::optional<int> button_id) {
    const Result result = button_id == kOk       ? Result::kAccepted
                          : button_id == kCancel ? Result::kCancelled
                                                 : Result::kDismissed;
    const std::u16string input =
        result == Result::kAccepted ? GetInput() : std::u16string();
    // May delete this.
    std::move(callback_).Run(result, input);
  }

  Callback callback_;
  std::unique_ptr<Prompt> prompt_;
};

}  // namespace

// static
std::unique_ptr<JavaScriptDialog> JavaScriptDialog::Show(
    content::WebContents* web_contents,
    content::JavaScriptDialogType type,
    const std::u16string& title,
    const std::u16string& message,
    const std::u16string& default_input,
    Callback callback) {
  PromptContent content{.title = title, .message = message};
  if (type == content::JAVASCRIPT_DIALOG_TYPE_PROMPT) {
    content.fields.push_back({.text = default_input});
  }
  if (type != content::JAVASCRIPT_DIALOG_TYPE_ALERT) {
    content.buttons.push_back({kCancel,
                               l10n_util::GetStringUTF16(IDS_APP_CANCEL),
                               PromptButton::Role::kCancel});
  }
  content.buttons.push_back({kOk, l10n_util::GetStringUTF16(IDS_APP_OK),
                             PromptButton::Role::kDefault});
  return std::make_unique<JavaScriptPrompt>(web_contents, content,
                                            std::move(callback));
}

}  // namespace fiber
