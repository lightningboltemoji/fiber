#include "fiber/browser/overlay/overlay_prompt.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/sequenced_task_runner.h"
#include "fiber/browser/overlay/downloads_data.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/overlay/ui_pixels.h"

namespace fiber {

namespace {

int ToUiRole(PromptButton::Role role) {
  switch (role) {
    case PromptButton::Role::kDefault:
      return FIBER_UI_DEFAULT_BUTTON;
    case PromptButton::Role::kConfirm:
      return FIBER_UI_CONFIRM_BUTTON;
    case PromptButton::Role::kCancel:
      return FIBER_UI_CANCEL_BUTTON;
    case PromptButton::Role::kOther:
      return FIBER_UI_OTHER_BUTTON;
  }
}

int ToUiTopic(PromptTopic topic) {
  switch (topic) {
    case PromptTopic::kGeneral:
      return FIBER_UI_GENERAL;
    case PromptTopic::kLocation:
      return FIBER_UI_LOCATION;
    case PromptTopic::kCamera:
      return FIBER_UI_CAMERA;
    case PromptTopic::kMicrophone:
      return FIBER_UI_MICROPHONE;
    case PromptTopic::kNotifications:
      return FIBER_UI_NOTIFICATIONS;
    case PromptTopic::kClipboard:
      return FIBER_UI_CLIPBOARD;
    case PromptTopic::kFiles:
      return FIBER_UI_FILES;
    case PromptTopic::kDownloads:
      return FIBER_UI_DOWNLOADS;
    case PromptTopic::kOpenApp:
      return FIBER_UI_OPEN_APP;
    case PromptTopic::kSignIn:
      return FIBER_UI_SIGN_IN;
    case PromptTopic::kLeave:
      return FIBER_UI_LEAVE;
    case PromptTopic::kExtension:
      return FIBER_UI_EXTENSION;
    case PromptTopic::kLocalNetwork:
      return FIBER_UI_LOCAL_NETWORK;
    case PromptTopic::kMidi:
      return FIBER_UI_MIDI;
    case PromptTopic::kWindows:
      return FIBER_UI_WINDOWS;
    case PromptTopic::kStorageAccess:
      return FIBER_UI_STORAGE_ACCESS;
    case PromptTopic::kKeyboardLock:
      return FIBER_UI_KEYBOARD_LOCK;
    case PromptTopic::kPointerLock:
      return FIBER_UI_POINTER_LOCK;
    case PromptTopic::kSpatial:
      return FIBER_UI_SPATIAL;
    case PromptTopic::kRestore:
      return FIBER_UI_RESTORE;
  }
}

}  // namespace

OverlayPrompt::OverlayPrompt(base::WeakPtr<UiOverlay> overlay,
                             int32_t id,
                             int32_t tab_id,
                             const PromptContent& content,
                             EndedCallback ended)
    : overlay_(std::move(overlay)),
      id_(id),
      tab_id_(tab_id),
      content_(content),
      ended_(std::move(ended)) {}

OverlayPrompt::~OverlayPrompt() {
  ui_ = nullptr;
  if (overlay_) {
    overlay_->RemovePrompt(this);
  }
}

void OverlayPrompt::ShowIn(FiberUi* ui, float scale) {
  ui_ = ui;
  const UiPixels icon = CopyPixels(content_.icon, scale);
  const std::string eyebrow = base::UTF16ToUTF8(content_.eyebrow);
  const std::string title = base::UTF16ToUTF8(content_.title);
  const std::string message = base::UTF16ToUTF8(content_.message);
  const std::string list_heading = base::UTF16ToUTF8(content_.list_heading);
  const std::string checkbox = base::UTF16ToUTF8(content_.checkbox_title);
  // What the lists point to.
  std::vector<std::string> strings;
  strings.reserve(2 * content_.list_items.size() + 2 * content_.choices.size() +
                  2 * content_.fields.size() + content_.buttons.size());
  auto keep = [&strings](const std::u16string& text) {
    return strings.emplace_back(base::UTF16ToUTF8(text)).c_str();
  };
  std::vector<FiberUiListItem> items;
  for (const PromptListItem& item : content_.list_items) {
    items.push_back({.text = keep(item.text), .detail = keep(item.detail)});
  }
  std::vector<FiberUiListItem> choices;
  for (const PromptListItem& choice : content_.choices) {
    choices.push_back(
        {.text = keep(choice.text), .detail = keep(choice.detail)});
  }
  std::vector<FiberUiField> fields;
  for (const PromptField& field : content_.fields) {
    fields.push_back({
        .placeholder = keep(field.placeholder),
        .text = keep(field.text),
        .password = field.kind == PromptField::Kind::kPassword,
    });
  }
  std::vector<FiberUiButton> buttons;
  for (const PromptButton& button : content_.buttons) {
    buttons.push_back({
        .id = button.id,
        .title = keep(button.title),
        .role = ToUiRole(button.role),
    });
  }
  const FiberUiPrompt prompt = {
      .topic = ToUiTopic(content_.topic),
      .icon = icon.bgra.data(),
      .icon_size = icon.size,
      .eyebrow = eyebrow.c_str(),
      .title = title.c_str(),
      .message = message.c_str(),
      .list_heading = list_heading.c_str(),
      .items = items.data(),
      .item_count = items.size(),
      .choices = choices.data(),
      .choice_count = choices.size(),
      .fields = fields.data(),
      .field_count = fields.size(),
      .checkbox = checkbox.c_str(),
      .lists_downloads = content_.lists_downloads,
      .buttons = buttons.data(),
      .button_count = buttons.size(),
  };
  Lib()->fiber_ui_show_prompt(ui_, id_, tab_id_, &prompt);
  scale_ = scale;
  SendDownloads();
}

void OverlayPrompt::SetDownloads(const std::vector<DownloadState>& downloads,
                                 DownloadCallback callback) {
  downloads_ = downloads;
  download_callback_ = std::move(callback);
  SendDownloads();
}

void OverlayPrompt::SendDownloads() {
  if (ui_ && content_.lists_downloads) {
    const DownloadsData data(downloads_, scale_);
    Lib()->fiber_ui_set_prompt_downloads(ui_, data.downloads().data(),
                                         data.downloads().size());
  }
}

bool OverlayPrompt::HandleDownloadEvent(const FiberUiEvent& event) {
  if (!std::ranges::contains(downloads_, event.text, &DownloadState::id)) {
    return false;
  }
  download_callback_.Run(event.text, event.kind == FIBER_UI_PAUSE_DOWNLOAD
                                         ? DownloadAction::kPause
                                     : event.kind == FIBER_UI_RESUME_DOWNLOAD
                                         ? DownloadAction::kResume
                                         : DownloadAction::kCancel);
  return true;
}

void OverlayPrompt::EndSoon(std::optional<int> button_id) {
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&OverlayPrompt::End, weak_factory_.GetWeakPtr(),
                                button_id));
}

void OverlayPrompt::Detach() {
  ui_ = nullptr;
  EndSoon(std::nullopt);
}

void OverlayPrompt::End(std::optional<int> button_id) {
  if (ended_) {
    // May delete this.
    std::move(ended_).Run(button_id);
  }
}

std::vector<std::u16string> OverlayPrompt::GetFieldValues() const {
  std::vector<std::u16string> values;
  for (size_t i = 0; i < content_.fields.size(); ++i) {
    values.push_back(
        ui_ ? base::UTF8ToUTF16(Lib()->fiber_ui_prompt_field(ui_, id_, i))
            : content_.fields[i].text);
  }
  return values;
}

std::optional<size_t> OverlayPrompt::GetChoice() const {
  const int choice = ui_ ? Lib()->fiber_ui_prompt_choice(ui_, id_) : -1;
  return choice < 0 ? std::nullopt : std::optional<size_t>(choice);
}

bool OverlayPrompt::IsCheckboxChecked() const {
  return ui_ && Lib()->fiber_ui_prompt_checked(ui_, id_);
}

}  // namespace fiber
