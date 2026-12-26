#include "fiber/browser/dialogs/fiber_app_modal_dialog_view.h"

#include <utility>

#include "base/functional/bind.h"
#include "build/build_config.h"
#include "chrome/browser/ui/blocked_content/popunder_preventer.h"
#include "components/javascript_dialogs/app_modal_dialog_controller.h"
#include "components/strings/grit/components_strings.h"
#include "components/url_formatter/elide_url.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_delegate.h"
#include "fiber/browser/dialogs/prompt.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "ui/base/l10n/l10n_util.h"
#include "ui/strings/grit/ui_strings.h"

#if BUILDFLAG(IS_MAC)
#include "chrome/browser/chrome_browser_application_mac.h"
#endif

namespace fiber {

namespace {

enum LeaveButtonID {
  kLeave,
  kStay,
};

// Chrome's words for leaving or reloading the page, under its site.
PromptContent LeavePromptContent(
    const javascript_dialogs::AppModalDialogController& controller) {
  return {
      .topic = PromptTopic::kLeave,
      .eyebrow = url_formatter::FormatOriginForSecurityDisplay(
          controller.web_contents()
              ->GetPrimaryMainFrame()
              ->GetLastCommittedOrigin(),
          url_formatter::SchemeDisplay::OMIT_HTTP_AND_HTTPS),
      .title = controller.title(),
      .message = controller.message_text(),
      .buttons =
          {
              {kStay, l10n_util::GetStringUTF16(IDS_APP_CANCEL),
               PromptButton::Role::kCancel},
              {kLeave,
               l10n_util::GetStringUTF16(
                   controller.is_reload()
                       ? IDS_BEFORERELOAD_MESSAGEBOX_OK_BUTTON_LABEL
                       : IDS_BEFOREUNLOAD_MESSAGEBOX_OK_BUTTON_LABEL),
               PromptButton::Role::kDefault},
          },
  };
}

}  // namespace

// static
javascript_dialogs::AppModalDialogView* FiberAppModalDialogView::Create(
    std::unique_ptr<javascript_dialogs::AppModalDialogController> controller) {
  content::WebContents* web_contents = controller->web_contents();
  auto* view = new FiberAppModalDialogView(std::move(controller));
  // Like Chrome's, the page's tab comes forward as the dialog is made.
  if (web_contents->GetDelegate()) {
    web_contents->GetDelegate()->ActivateContents(web_contents);
  }
  return view;
}

FiberAppModalDialogView::FiberAppModalDialogView(
    std::unique_ptr<javascript_dialogs::AppModalDialogController> controller)
    : controller_(std::move(controller)),
      popunder_preventer_(
          std::make_unique<PopunderPreventer>(controller_->web_contents())) {}

FiberAppModalDialogView::~FiberAppModalDialogView() = default;

void FiberAppModalDialogView::OnAccepted(const std::u16string& input) {
  controller_->OnAccept(input, /*suppress_js_messages=*/false);
  delete this;
}

void FiberAppModalDialogView::OnCancelled() {
#if BUILDFLAG(IS_MAC)
  // Staying on the page stops a quit that asked it.
  if (controller_->is_before_unload_dialog()) {
    chrome_browser_application_mac::CancelTerminate();
  }
#endif
  controller_->OnCancel(/*suppress_js_messages=*/false);
  delete this;
}

void FiberAppModalDialogView::OnDismissed() {
  controller_->OnClose();
  delete this;
}

void FiberAppModalDialogView::ShowAppModalDialog() {
  content::WebContents* web_contents = controller_->web_contents();
  FiberBrowserWindow* window =
      FiberBrowserWindow::FromWebContents(web_contents);
  if (!window) {
    // There's nowhere to ask, so the answer is no.
    OnCancelled();
    return;
  }

  if (controller_->is_before_unload_dialog()) {
    leave_prompt_ = Prompt::ShowForTab(
        web_contents, LeavePromptContent(*controller_),
        base::BindOnce(&FiberAppModalDialogView::OnLeavePromptEnded,
                       base::Unretained(this)));
    return;
  }
  dialog_ = JavaScriptDialog::Show(
      web_contents, controller_->javascript_dialog_type(), controller_->title(),
      controller_->message_text(), controller_->default_prompt_text(),
      base::BindOnce(&FiberAppModalDialogView::OnDialogEnded,
                     base::Unretained(this)));
}

void FiberAppModalDialogView::OnDialogEnded(JavaScriptDialog::Result result,
                                            const std::u16string& input) {
  switch (result) {
    case JavaScriptDialog::Result::kAccepted:
      OnAccepted(input);
      return;
    case JavaScriptDialog::Result::kCancelled:
      OnCancelled();
      return;
    case JavaScriptDialog::Result::kDismissed:
      OnDismissed();
      return;
  }
}

void FiberAppModalDialogView::OnLeavePromptEnded(std::optional<int> button_id) {
  // Ending without an answer (another prompt took its place, say) stays.
  if (button_id == kLeave) {
    OnAccepted(std::u16string());
  } else {
    OnCancelled();
  }
}

void FiberAppModalDialogView::ActivateAppModalDialog() {
  content::WebContents* web_contents = controller_->web_contents();
  if (web_contents->GetDelegate()) {
    web_contents->GetDelegate()->ActivateContents(web_contents);
  }
}

void FiberAppModalDialogView::CloseAppModalDialog() {
  OnDismissed();
}

void FiberAppModalDialogView::AcceptAppModalDialog() {
  OnAccepted(dialog_ ? dialog_->GetInput()
                     : controller_->default_prompt_text());
}

void FiberAppModalDialogView::CancelAppModalDialog() {
  OnCancelled();
}

bool FiberAppModalDialogView::IsShowing() const {
  return dialog_ || leave_prompt_;
}

}  // namespace fiber
