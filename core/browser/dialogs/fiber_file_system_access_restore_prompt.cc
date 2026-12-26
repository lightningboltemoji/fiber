#include <memory>
#include <optional>
#include <utility>

#include "base/functional/bind.h"
#include "base/location.h"
#include "base/memory/weak_ptr.h"
#include "base/task/sequenced_task_runner.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/file_system_access/file_system_access_ui_helpers.h"
#include "chrome/grit/generated_resources.h"
#include "components/permissions/permission_uma_constants.h"
#include "components/strings/grit/components_strings.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/dialogs/prompt_site.h"
#include "fiber/browser/dialogs/tab_prompt.h"
#include "fiber/browser/hooks/file_system_access_prompt.h"
#include "ui/base/l10n/l10n_util.h"

namespace fiber {

namespace {

using permissions::PermissionAction;
using RequestData = FileSystemAccessPermissionRequestManager::RequestData;

enum ButtonID {
  kAllowEveryVisit,
  kAllowThisTime,
  kDontAllow,
};

// Chrome's words (see FileSystemAccessRestorePermissionBubbleView).
PromptContent ContentForPrompt(const RequestData& request,
                               content::WebContents* web_contents) {
  PromptContent content{.topic = PromptTopic::kFiles};
  content.eyebrow = l10n_util::GetStringFUTF16(
      IDS_PERMISSIONS_BUBBLE_PROMPT,
      SiteForPrompt(
          Profile::FromBrowserContext(web_contents->GetBrowserContext()),
          request.origin.GetURL()));
  content.title = l10n_util::GetStringUTF16(
      IDS_FILE_SYSTEM_ACCESS_RESTORE_PERMISSION_DESCRIPTION);
  for (const auto& file : request.file_request_data) {
    content.list_items.push_back(
        {.text = file_system_access_ui_helper::GetPathForDisplayAsParagraph(
             file.path_info)});
  }

  // Allowing waits on a click, and on the prompt having been up a moment, so
  // a page can't rush the user into it.
  content.buttons = {
      {kDontAllow, l10n_util::GetStringUTF16(IDS_PERMISSION_DONT_ALLOW),
       PromptButton::Role::kOther},
      {kAllowThisTime,
       l10n_util::GetStringUTF16(IDS_PERMISSION_ALLOW_THIS_TIME),
       PromptButton::Role::kConfirm},
      {kAllowEveryVisit,
       l10n_util::GetStringUTF16(IDS_PERMISSION_ALLOW_EVERY_VISIT),
       PromptButton::Role::kConfirm},
  };
  return content;
}

// Owns itself until it answers.
class RestorePrompt {
 public:
  RestorePrompt(const RequestData& request,
                base::OnceCallback<void(PermissionAction)> callback,
                content::WebContents* web_contents)
      : callback_(std::move(callback)) {
    ui_ = TabPrompt::Show(
        web_contents, ContentForPrompt(request, web_contents),
        base::BindOnce(&RestorePrompt::OnEnded, base::Unretained(this)));
  }

 private:
  void OnEnded(std::optional<int> button_id) {
    // Posted: a prompt can end as another takes its place, and answering can
    // show the next.
    base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(&RestorePrompt::Answer,
                                  weak_factory_.GetWeakPtr(), button_id));
  }

  // Deletes this. Ending without a button counts as dismissing, as closing
  // Chrome's bubble does.
  void Answer(std::optional<int> button_id) {
    std::unique_ptr<RestorePrompt> self(this);
    PermissionAction action = PermissionAction::DISMISSED;
    if (button_id == kAllowEveryVisit) {
      action = PermissionAction::GRANTED;
    } else if (button_id == kAllowThisTime) {
      action = PermissionAction::GRANTED_ONCE;
    } else if (button_id == kDontAllow) {
      action = PermissionAction::DENIED;
    }
    std::move(callback_).Run(action);
  }

  base::OnceCallback<void(PermissionAction)> callback_;
  std::unique_ptr<TabPrompt> ui_;
  base::WeakPtrFactory<RestorePrompt> weak_factory_{this};
};

}  // namespace

void ShowFileSystemAccessRestorePrompt(
    const RequestData& request,
    base::OnceCallback<void(PermissionAction)> callback,
    content::WebContents* web_contents) {
  new RestorePrompt(request, std::move(callback), web_contents);
}

}  // namespace fiber
