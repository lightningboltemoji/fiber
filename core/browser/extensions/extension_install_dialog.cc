#include "fiber/browser/extensions/extension_install_dialog.h"

#include <optional>
#include <utility>

#include "base/functional/bind.h"
#include "base/scoped_observation.h"
#include "base/strings/utf_string_conversions.h"
#include "chrome/browser/extensions/extension_install_prompt_show_params.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/profile_browser_collection.h"
#include "chrome/browser/ui/toolbar/toolbar_actions_model.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/browser/extension_registry_observer.h"
#include "extensions/browser/install_prompt_data.h"
#include "extensions/common/extension.h"
#include "fiber/browser/dialogs/prompt.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "ui/base/mojom/dialog_button.mojom.h"
#include "ui/gfx/image/image.h"

namespace fiber {

namespace {

using extensions::InstallPromptData;

enum ButtonID {
  kAccept,
  kCancel,
  kPin,
  kDone,
};

// The Fiber window to ask in: the one the prompt is for, or else the
// profile's last active one (for a prompt from a DevTools window, say, which
// keeps Chrome's UI).
FiberBrowserWindow* WindowForPrompt(
    ExtensionInstallPromptShowParams& show_params) {
  if (content::WebContents* contents = show_params.GetParentWebContents()) {
    if (FiberBrowserWindow* window =
            FiberBrowserWindow::FromWebContents(contents)) {
      return window;
    }
  }
  if (gfx::NativeWindow parent = show_params.GetParentWindow()) {
    if (FiberBrowserWindow* window =
            FiberBrowserWindow::FromNativeWindow(parent)) {
      return window;
    }
  }
  if (!show_params.profile()) {
    return nullptr;
  }
  return FiberBrowserWindow::FromBrowser(
      ProfileBrowserCollection::GetForProfile(show_params.profile())
          ->FindTabbedBrowser());
}

PromptContent ContentForPrompt(const InstallPromptData& prompt) {
  PromptContent content{.icon = prompt.icon(),
                        .topic = PromptTopic::kExtension,
                        .title = prompt.GetDialogTitle()};
  const extensions::InstallPromptPermissions permissions =
      prompt.GetPermissions();
  for (size_t i = 0; i < permissions.permissions.size(); ++i) {
    content.list_items.push_back(
        {permissions.permissions[i], permissions.details[i]});
  }
  if (!content.list_items.empty()) {
    content.list_heading = prompt.GetPermissionsHeading();
  }

  content.buttons.push_back(
      {kCancel, prompt.GetAbortButtonLabel(), PromptButton::Role::kCancel});
  const std::u16string accept_label = prompt.GetAcceptButtonLabel();
  if (!accept_label.empty() &&
      (prompt.GetDialogButtons() &
       static_cast<int>(ui::mojom::DialogButton::kOk))) {
    // As in Chrome's dialog, accepting takes a click, unless the prompt only
    // asks someone else (an administrator, or a parent).
    const bool asks_someone_else =
        prompt.type() == InstallPromptData::EXTENSION_REQUEST_PROMPT ||
        prompt.requires_parent_permission();
    content.buttons.push_back({kAccept, accept_label,
                               asks_someone_else
                                   ? PromptButton::Role::kDefault
                                   : PromptButton::Role::kConfirm});
  }
  return content;
}

// An install prompt that's up. Owns itself until it ends.
class ExtensionInstallDialog : public extensions::ExtensionRegistryObserver {
 public:
  ExtensionInstallDialog(Profile* profile,
                         ExtensionInstallPrompt::DoneCallback done_callback,
                         std::unique_ptr<InstallPromptData> prompt)
      : done_callback_(std::move(done_callback)), prompt_(std::move(prompt)) {
    if (profile) {
      registry_observation_.Observe(
          extensions::ExtensionRegistry::Get(profile));
    }
  }

  // On `tab`'s page if it's set, else as `window`'s own.
  void Show(FiberBrowserWindow* window, content::WebContents* tab) {
    prompt_->OnDialogOpened();
    auto on_ended = base::BindOnce(&ExtensionInstallDialog::OnEnded,
                                   base::Unretained(this));
    ui_ = tab ? Prompt::ShowForTab(tab, ContentForPrompt(*prompt_),
                                   std::move(on_ended))
              : Prompt::Show(window->GetNativeWindow(),
                             ContentForPrompt(*prompt_), std::move(on_ended));
  }

 private:
  ~ExtensionInstallDialog() override = default;

  // Deletes this.
  void OnEnded(std::optional<int> button_id) {
    if (button_id == kAccept) {
      prompt_->OnDialogAccepted();
      std::move(done_callback_)
          .Run(ExtensionInstallPrompt::DoneCallbackPayload(
              ExtensionInstallPrompt::Result::ACCEPTED));
    } else {
      prompt_->OnDialogCanceled();
      std::move(done_callback_)
          .Run(ExtensionInstallPrompt::DoneCallbackPayload(
              ExtensionInstallPrompt::Result::USER_CANCELED));
    }
    delete this;
  }

  // extensions::ExtensionRegistryObserver:
  void OnExtensionUninstalled(content::BrowserContext* browser_context,
                              const extensions::Extension* extension,
                              extensions::UninstallReason reason) override {
    // What was asked about is gone.
    if (prompt_->extension() && prompt_->extension()->id() == extension->id()) {
      OnEnded(std::nullopt);
    }
  }

  ExtensionInstallPrompt::DoneCallback done_callback_;
  std::unique_ptr<InstallPromptData> prompt_;
  std::unique_ptr<Prompt> ui_;
  base::ScopedObservation<extensions::ExtensionRegistry,
                          extensions::ExtensionRegistryObserver>
      registry_observation_{this};
};

}  // namespace

void ShowExtensionInstallDialog(
    std::unique_ptr<ExtensionInstallPromptShowParams> show_params,
    ExtensionInstallPrompt::DoneCallback done_callback,
    std::unique_ptr<InstallPromptData> prompt) {
  FiberBrowserWindow* window = WindowForPrompt(*show_params);
  if (!window) {
    std::move(done_callback)
        .Run(ExtensionInstallPrompt::DoneCallbackPayload(
            ExtensionInstallPrompt::Result::ABORTED));
    return;
  }
  // Like Chrome's dialog, the tab it's for comes forward, and it's asked on
  // that tab's page.
  content::WebContents* tab = show_params->GetParentWebContents();
  if (tab && FiberBrowserWindow::FromWebContents(tab) != window) {
    tab = nullptr;
  }
  window->ActivateTab(tab);
  (new ExtensionInstallDialog(show_params->profile(), std::move(done_callback),
                              std::move(prompt)))
      ->Show(window, tab);
}

void ShowExtensionInstalled(
    BrowserWindowInterface* browser,
    scoped_refptr<const extensions::Extension> extension,
    const SkBitmap* icon) {
  FiberBrowserWindow* window = FiberBrowserWindow::FromBrowser(browser);
  if (!window) {
    return;
  }
  Profile* profile = browser->GetProfile();
  PromptContent content{
      .topic = PromptTopic::kExtension,
      .title = u"Added “" + base::UTF8ToUTF16(extension->name()) + u"”",
      .message =
          u"Open it from the extensions menu, at the end of the toolbar.",
  };
  if (icon && !icon->isNull()) {
    content.icon = gfx::Image::CreateFrom1xBitmap(*icon);
  }
  if (!profile->IsOffTheRecord()) {
    content.buttons.push_back(
        {kPin, u"Pin to Toolbar", PromptButton::Role::kOther});
  }
  content.buttons.push_back({kDone, u"Done", PromptButton::Role::kDefault});

  // Owns the prompt until it ends.
  auto holder = std::make_unique<std::unique_ptr<Prompt>>();
  std::unique_ptr<Prompt>* prompt = holder.get();
  *prompt = Prompt::Show(
      window->GetNativeWindow(), content,
      base::BindOnce(
          [](std::unique_ptr<std::unique_ptr<Prompt>> holder,
             base::WeakPtr<Profile> profile, extensions::ExtensionId id,
             std::optional<int> button_id) {
            if (button_id != kPin || !profile) {
              return;
            }
            ToolbarActionsModel* model =
                ToolbarActionsModel::Get(profile.get());
            if (model && model->HasAction(id) && !model->IsActionPinned(id) &&
                !model->IsActionForcePinned(id)) {
              model->SetActionVisibility(id, true);
            }
          },
          std::move(holder), profile->GetWeakPtr(), extension->id()));
}

}  // namespace fiber
