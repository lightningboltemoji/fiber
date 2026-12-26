#include "fiber/browser/overlay/overlay_profile_switcher.h"

#include <algorithm>
#include <utility>

#include "base/files/file_path.h"
#include "base/functional/bind.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/sequenced_task_runner.h"
#include "chrome/browser/profiles/profile_avatar_icon_util.h"
#include "fiber/browser/hooks/built_in_icons.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/overlay/ui_pixels.h"
#include "ui/base/l10n/l10n_util.h"
#include "ui/base/resource/resource_bundle.h"
#include "ui/gfx/image/image.h"

namespace fiber {

namespace {

struct AvatarData {
  size_t index;
  std::string label;
  UiPixels pixels;
};

}  // namespace

OverlayProfileSwitcher::OverlayProfileSwitcher(
    base::WeakPtr<UiOverlay> overlay,
    const ProfileSwitcherContent& content,
    Delegate* delegate)
    : overlay_(std::move(overlay)), content_(content), delegate_(delegate) {}

OverlayProfileSwitcher::~OverlayProfileSwitcher() {
  ui_ = nullptr;
  if (overlay_) {
    overlay_->RemoveProfileSwitcher(this);
  }
}

void OverlayProfileSwitcher::SendTo(FiberUi* ui, float scale) {
  ui_ = ui;
  ui::ResourceBundle& resources = ui::ResourceBundle::GetSharedInstance();
  std::vector<AvatarData> data;
  auto add = [&](size_t index, int resource_id) {
    const std::u16string label = BuiltInAvatarLabel(index);
    data.push_back({
        .index = index,
        .label =
            label.empty()
                ? l10n_util::GetStringUTF8(
                      profiles::GetDefaultAvatarLabelResourceIDAtIndex(index))
                : base::UTF16ToUTF8(label),
        .pixels = CopyPixels(resources.GetImageNamed(resource_id), scale),
    });
  };
  const size_t placeholder = profiles::GetPlaceholderAvatarIndex();
  add(placeholder, profiles::GetPlaceholderAvatarIconResourceID());
  for (size_t i = profiles::GetModernAvatarIconStartIndex();
       i < profiles::GetDefaultAvatarIconCount(); ++i) {
    if (i != placeholder) {
      add(i, profiles::GetDefaultAvatarIconResourceIDAtIndex(i));
    }
  }
  std::vector<FiberUiAvatar> avatars;
  for (const AvatarData& avatar : data) {
    avatars.push_back({
        .index = static_cast<int>(avatar.index),
        .label = avatar.label.c_str(),
        .pixels = avatar.pixels.bgra.data(),
        .size = avatar.pixels.size,
    });
  }
  Lib()->fiber_ui_set_avatars(
      ui_, avatars.data(), avatars.size(), content_.new_profile_avatar_index,
      content_.page == ProfileSwitcherPage::kNewProfile);
  SendProfiles();
  SendImportSources();
}

void OverlayProfileSwitcher::HandleEvent(const FiberUiEvent& event) {
  switch (event.kind) {
    case FIBER_UI_IMPORT_PROFILE:
      delegate_->Import(event.index);
      // It shows how that's going.
      return;
    case FIBER_UI_SWITCH_PROFILE:
      delegate_->SwitchToProfile(base::FilePath(event.text));
      break;
    case FIBER_UI_CREATE_PROFILE:
      delegate_->CreateProfile(base::UTF8ToUTF16(event.text), event.index);
      break;
  }
  Close();
}

void OverlayProfileSwitcher::DidCloseSoon() {
  ui_ = nullptr;
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&OverlayProfileSwitcher::DidClose,
                                weak_factory_.GetWeakPtr()));
}

void OverlayProfileSwitcher::DidClose() {
  // May delete this.
  delegate_->DidClose();
}

void OverlayProfileSwitcher::SetProfiles(
    const std::vector<ProfileState>& profiles) {
  content_.profiles = profiles;
  if (ui_) {
    SendProfiles();
  }
}

void OverlayProfileSwitcher::SetImportProgress(const std::u16string& step) {
  SendImportState(step, /*failed=*/false);
}

void OverlayProfileSwitcher::SetImportFailure(const std::u16string& message) {
  SendImportState(message, /*failed=*/true);
}

void OverlayProfileSwitcher::SendImportState(const std::u16string& text,
                                             bool failed) {
  if (ui_) {
    Lib()->fiber_ui_set_import_state(ui_, base::UTF16ToUTF8(text).c_str(),
                                     failed);
  }
}

void OverlayProfileSwitcher::SendImportSources() {
  struct Data {
    std::string name;
    std::string detail;
    UiPixels picture;
  };
  std::vector<std::u16string> browsers;
  std::vector<Data> data;
  for (const ChromeProfile& source : content_.import_sources) {
    if (!std::ranges::contains(browsers, source.browser)) {
      browsers.push_back(source.browser);
    }
  }
  for (const ChromeProfile& source : content_.import_sources) {
    std::vector<std::u16string> details;
    if (browsers.size() > 1) {
      details.push_back(source.browser);
    }
    if (!source.user_name.empty()) {
      details.push_back(source.user_name);
    }
    const gfx::Image picture = gfx::Image::CreateFrom1xPNGBytes(source.picture);
    data.push_back({
        .name = base::UTF16ToUTF8(source.name),
        .detail = base::UTF16ToUTF8(base::JoinString(details, u" \u00b7 ")),
        .picture = CopyPixels(picture, /*scale=*/1),
    });
  }
  std::vector<FiberUiImportSource> sources;
  for (size_t i = 0; i < data.size(); ++i) {
    sources.push_back({
        .name = data[i].name.c_str(),
        .detail = data[i].detail.c_str(),
        .avatar = static_cast<int>(content_.import_sources[i].avatar_index),
        .picture = data[i].picture.bgra.data(),
        .picture_size = data[i].picture.size,
    });
  }
  Lib()->fiber_ui_set_import_sources(
      ui_, base::UTF16ToUTF8(base::JoinString(browsers, u" and ")).c_str(),
      sources.data(), sources.size());
}

void OverlayProfileSwitcher::Close() {
  if (overlay_) {
    overlay_->RemoveProfileSwitcher(this);
  }
}

void OverlayProfileSwitcher::SendProfiles() {
  std::vector<std::string> names;
  for (const ProfileState& profile : content_.profiles) {
    names.push_back(base::UTF16ToUTF8(profile.name));
  }
  std::vector<FiberUiProfile> profiles;
  for (size_t i = 0; i < names.size(); ++i) {
    const ProfileState& profile = content_.profiles[i];
    profiles.push_back({
        .id = profile.path.value().c_str(),
        .name = names[i].c_str(),
        .avatar = static_cast<int>(profile.avatar_index),
        .current = profile.is_current,
    });
  }
  Lib()->fiber_ui_set_profiles(ui_, profiles.data(), profiles.size());
}

}  // namespace fiber
