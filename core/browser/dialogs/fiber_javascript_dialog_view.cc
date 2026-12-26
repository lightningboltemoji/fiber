#include "fiber/browser/dialogs/fiber_javascript_dialog_view.h"

#include <utility>

#include "base/functional/bind.h"

namespace fiber {

// static
base::WeakPtr<FiberJavaScriptDialogView> FiberJavaScriptDialogView::Show(
    content::WebContents* web_contents,
    const std::u16string& title,
    content::JavaScriptDialogType dialog_type,
    const std::u16string& message_text,
    const std::u16string& default_prompt_text,
    content::JavaScriptDialogManager::DialogClosedCallback dialog_callback,
    base::OnceClosure dialog_force_closed_callback) {
  auto* view = new FiberJavaScriptDialogView(
      std::move(dialog_callback), std::move(dialog_force_closed_callback));
  view->dialog_ = JavaScriptDialog::Show(
      web_contents, dialog_type, title, message_text, default_prompt_text,
      base::BindOnce(&FiberJavaScriptDialogView::OnEnded,
                     view->weak_factory_.GetWeakPtr()));
  return view->weak_factory_.GetWeakPtr();
}

FiberJavaScriptDialogView::FiberJavaScriptDialogView(
    content::JavaScriptDialogManager::DialogClosedCallback dialog_callback,
    base::OnceClosure dialog_force_closed_callback)
    : dialog_callback_(std::move(dialog_callback)),
      dialog_force_closed_callback_(std::move(dialog_force_closed_callback)) {}

FiberJavaScriptDialogView::~FiberJavaScriptDialogView() = default;

void FiberJavaScriptDialogView::OnEnded(JavaScriptDialog::Result result,
                                        const std::u16string& input) {
  if (result == JavaScriptDialog::Result::kDismissed) {
    if (dialog_force_closed_callback_) {
      std::move(dialog_force_closed_callback_).Run();
    }
  } else if (dialog_callback_) {
    std::move(dialog_callback_)
        .Run(result == JavaScriptDialog::Result::kAccepted, input);
  }
  delete this;
}

void FiberJavaScriptDialogView::CloseDialogWithoutCallback() {
  delete this;
}

std::u16string FiberJavaScriptDialogView::GetUserInput() {
  return dialog_->GetInput();
}

}  // namespace fiber
