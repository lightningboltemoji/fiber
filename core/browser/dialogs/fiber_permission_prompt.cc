#include "fiber/browser/dialogs/fiber_permission_prompt.h"

#include <algorithm>
#include <optional>
#include <string>
#include <variant>
#include <vector>

#include "base/check.h"
#include "base/functional/bind.h"
#include "base/location.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/notreached.h"
#include "base/task/sequenced_task_runner.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/grit/generated_resources.h"
#include "components/content_settings/core/browser/host_content_settings_map.h"
#include "components/permissions/permission_request.h"
#include "components/permissions/permission_uma_constants.h"
#include "components/permissions/permission_util.h"
#include "components/permissions/request_type.h"
#include "components/strings/grit/components_strings.h"
#include "components/url_formatter/elide_url.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/dialogs/prompt.h"
#include "fiber/browser/dialogs/prompt_site.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "ui/base/l10n/l10n_util.h"
#include "url/gurl.h"

namespace fiber {

namespace {

using permissions::PermissionPrompt;
using permissions::PermissionRequest;
using permissions::RequestType;

enum ButtonID {
  kAllow,
  kAllowThisTime,
  kBlock,
};

// As in Chrome's prompt, a camera request goes unlisted beside one to also
// pan, tilt and zoom it.
std::vector<PermissionRequest*> VisibleRequests(
    PermissionPrompt::Delegate& delegate) {
  const bool has_camera_ptz = std::ranges::contains(
      delegate.Requests(), RequestType::kCameraPanTiltZoom,
      &PermissionRequest::request_type);
  std::vector<PermissionRequest*> requests;
  for (const auto& request : delegate.Requests()) {
    if (!(has_camera_ptz &&
          request->request_type() == RequestType::kCameraStream)) {
      requests.push_back(request.get());
    }
  }
  return requests;
}

// Whether every request can be allowed just this once.
bool CanAllowThisTime(PermissionPrompt::Delegate& delegate) {
  for (const auto& request : delegate.Requests()) {
    std::optional<ContentSettingsType> type =
        permissions::RequestTypeToContentSettingsType(request->request_type());
    if (!type ||
        !permissions::PermissionUtil::DoesSupportTemporaryGrants(*type)) {
      return false;
    }
  }
  return true;
}

// The asking site, or, as Chrome's prompt has it, "This file".
std::u16string SiteName(content::WebContents* web_contents,
                        PermissionPrompt::Delegate& delegate) {
  const GURL& url = delegate.GetRequestingOrigin();
  if (url.SchemeIsFile()) {
    return l10n_util::GetStringUTF16(IDS_PERMISSIONS_BUBBLE_PROMPT_THIS_FILE);
  }
  return SiteForPrompt(
      Profile::FromBrowserContext(web_contents->GetBrowserContext()), url);
}

PromptTopic TopicForRequest(RequestType type) {
  switch (type) {
    case RequestType::kGeolocation:
      return PromptTopic::kLocation;
    case RequestType::kCameraPanTiltZoom:
    case RequestType::kCameraStream:
      return PromptTopic::kCamera;
    case RequestType::kMicStream:
      return PromptTopic::kMicrophone;
    case RequestType::kNotifications:
      return PromptTopic::kNotifications;
    case RequestType::kClipboard:
      return PromptTopic::kClipboard;
    case RequestType::kFileSystemAccess:
      return PromptTopic::kFiles;
    case RequestType::kMultipleDownloads:
      return PromptTopic::kDownloads;
    case RequestType::kRegisterProtocolHandler:
      return PromptTopic::kOpenApp;
    case RequestType::kLocalNetwork:
    case RequestType::kLoopbackNetwork:
      return PromptTopic::kLocalNetwork;
    case RequestType::kMidiSysex:
      return PromptTopic::kMidi;
    case RequestType::kWindowManagement:
      return PromptTopic::kWindows;
    case RequestType::kStorageAccess:
      return PromptTopic::kStorageAccess;
    case RequestType::kKeyboardLock:
      return PromptTopic::kKeyboardLock;
    case RequestType::kPointerLock:
      return PromptTopic::kPointerLock;
    case RequestType::kArSession:
    case RequestType::kHandTracking:
    case RequestType::kVrSession:
      return PromptTopic::kSpatial;
    default:
      return PromptTopic::kGeneral;
  }
}

std::u16string FormatSite(const GURL& url) {
  return url_formatter::FormatUrlForSecurityDisplay(
      url, url_formatter::SchemeDisplay::OMIT_HTTP_AND_HTTPS);
}

PromptContent ContentForPrompt(content::WebContents* web_contents,
                               PermissionPrompt::Delegate& delegate) {
  const std::vector<PermissionRequest*> requests = VisibleRequests(delegate);
  PromptContent content{.topic = TopicForRequest(requests[0]->request_type())};
  if (delegate.Requests()[0]->ShouldUseTwoOriginPrompt()) {
    // Storage access, for a site embedded in the page: the sites it would
    // join, by the patterns the grant would cover.
    content_settings::PatternPair patterns =
        HostContentSettingsMap::GetPatternsForContentSettingsType(
            delegate.GetRequestingOrigin(), delegate.GetEmbeddingOrigin(),
            ContentSettingsType::STORAGE_ACCESS);
    const std::u16string embedded =
        FormatSite(patterns.first.ToRepresentativeUrl());
    content.title = l10n_util::GetStringFUTF16(
        IDS_STORAGE_ACCESS_PERMISSION_TWO_ORIGIN_PROMPT_TITLE, embedded);
    content.message = l10n_util::GetStringFUTF16(
        IDS_STORAGE_ACCESS_PERMISSION_TWO_ORIGIN_EXPLANATION, embedded,
        FormatSite(patterns.second.ToRepresentativeUrl()));
  } else {
    // The site over what it asks first, and the rest under that.
    content.eyebrow = l10n_util::GetStringFUTF16(
        IDS_PERMISSIONS_BUBBLE_PROMPT, SiteName(web_contents, delegate));
    content.title = requests[0]->GetMessageTextFragment();
    for (size_t i = 1; i < requests.size(); ++i) {
      content.list_items.push_back(
          {.text = requests[i]->GetMessageTextFragment()});
    }
  }

  // Granting waits on a click, and on the prompt having been up a moment, so
  // a page can't rush the user into it.
  const bool can_allow_this_time = CanAllowThisTime(delegate);
  content.buttons.push_back(
      {kBlock,
       l10n_util::GetStringUTF16(can_allow_this_time
                                     ? IDS_PERMISSION_NEVER_ALLOW
                                     : IDS_PERMISSION_DENY),
       PromptButton::Role::kOther});
  if (can_allow_this_time) {
    content.buttons.push_back(
        {kAllowThisTime,
         l10n_util::GetStringUTF16(IDS_PERMISSION_ALLOW_THIS_TIME),
         PromptButton::Role::kConfirm});
  }
  content.buttons.push_back({kAllow,
                             l10n_util::GetStringUTF16(IDS_PERMISSION_ALLOW),
                             PromptButton::Role::kConfirm});
  return content;
}

class FiberPermissionPrompt : public PermissionPrompt {
 public:
  FiberPermissionPrompt(content::WebContents* web_contents,
                        const PromptContent& content,
                        Delegate* delegate)
      : delegate_(delegate) {
    ui_ = Prompt::ShowForTab(web_contents, content,
                             base::BindOnce(&FiberPermissionPrompt::OnEnded,
                                            base::Unretained(this)));
  }

  // PermissionPrompt:
  bool UpdateAnchor() override { return true; }
  // The prompt waits, hidden, while its tab isn't active.
  TabSwitchingBehavior GetTabSwitchingBehavior() override {
    return kKeepPromptAlive;
  }
  permissions::PermissionPromptDisposition GetPromptDisposition()
      const override {
    return permissions::PermissionPromptDisposition::CUSTOM_MODAL_DIALOG;
  }
  bool IsAskPrompt() const override { return false; }
  std::optional<gfx::Rect> GetViewBoundsInScreen() const override {
    return std::nullopt;
  }
  std::vector<permissions::ElementAnchoredBubbleVariant> GetPromptVariants()
      const override {
    return {};
  }
  std::optional<permissions::feature_params::PermissionElementPromptPosition>
  GetPromptPosition() const override {
    return std::nullopt;
  }

 private:
  void OnEnded(std::optional<int> button_id) {
    // Posted: a prompt can end as another takes its place, and answering can
    // show the next.
    base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(&FiberPermissionPrompt::Answer,
                                  weak_factory_.GetWeakPtr(), button_id));
  }

  // Destroys this. Ending without a button counts as dismissing, as closing
  // Chrome's prompt does.
  void Answer(std::optional<int> button_id) {
    if (!button_id) {
      delegate_->Dismiss(std::monostate());
      return;
    }
    switch (*button_id) {
      case kAllow:
        delegate_->Accept(std::monostate());
        return;
      case kAllowThisTime:
        delegate_->AcceptThisTime(std::monostate());
        return;
      case kBlock:
        delegate_->Deny(std::monostate());
        return;
    }
    NOTREACHED();
  }

  // Owns this.
  raw_ptr<Delegate> delegate_;
  std::unique_ptr<Prompt> ui_;
  base::WeakPtrFactory<FiberPermissionPrompt> weak_factory_{this};
};

}  // namespace

std::unique_ptr<PermissionPrompt> ShowPermissionPrompt(
    content::WebContents* web_contents,
    PermissionPrompt::Delegate* delegate) {
  CHECK(FiberBrowserWindow::FromWebContents(web_contents));
  return std::make_unique<FiberPermissionPrompt>(
      web_contents, ContentForPrompt(web_contents, *delegate), delegate);
}

}  // namespace fiber
