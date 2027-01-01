#include "fiber/browser/overlay/ui_overlay.h"

#include <algorithm>
#include <array>
#include <optional>
#include <string>
#include <utility>

#include "base/auto_reset.h"
#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "build/build_config.h"
#include "chrome/browser/ui/sad_tab.h"
#include "content/public/browser/browser_task_traits.h"
#include "content/public/browser/browser_thread.h"
#include "content/public/common/result_codes.h"
#include "fiber/browser/column/column_move.h"
#include "fiber/browser/context_menu/menu_items.h"
#include "fiber/browser/overlay/frame_log.h"
#include "fiber/browser/overlay/overlay_extension_window.h"
#include "fiber/browser/overlay/overlay_extensions.h"
#include "fiber/browser/overlay/overlay_find_bar.h"
#include "fiber/browser/overlay/overlay_omnibox.h"
#include "fiber/browser/overlay/overlay_page.h"
#include "fiber/browser/overlay/overlay_profile_switcher.h"
#include "fiber/browser/overlay/overlay_prompt.h"
#include "fiber/browser/overlay/overlay_tab_index.h"
#include "fiber/browser/overlay/overlay_tabs.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/swipe/page_snapshots.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/base/clipboard/clipboard.h"
#include "ui/base/clipboard/scoped_clipboard_writer.h"
#include "ui/base/l10n/l10n_util.h"
#include "ui/events/event.h"
#include "ui/events/keycodes/keyboard_codes.h"
#include "ui/gfx/animation/animation.h"
#include "ui/gfx/geometry/point_conversions.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/range/range.h"

namespace fiber {

namespace {

using Focus = UiSurface::Focus;

// From when the UI is there, as its window's page still loads then.
constexpr base::TimeDelta kReadyDelay = base::Seconds(2);
// Enough for the frames to go on between one move of the pointer and the next.
constexpr int kIdleFrames = 12;
// The GPU process may take a while to start.
constexpr int kStartingFrames = 900;

// Whether that's one of the shortcuts for the next tab and the one before,
// which are the browser's whatever the UI shows. The key is an arrow, Tab, or a
// page's.
bool SwitchesTabs(const ui::KeyEvent& event) {
  switch (event.key_code()) {
    case ui::VKEY_LEFT:
    case ui::VKEY_RIGHT:
      return event.IsCommandDown() && event.IsAltDown();
    default:
      return event.IsControlDown();
  }
}

// A key's name in the UI, or an empty string for one that types, or that the UI
// has no use for.
std::string KeyName(const ui::KeyEvent& event, bool command) {
  const ui::KeyboardCode code = event.key_code();
  const bool alt = event.IsAltDown();
  if (command && code >= ui::VKEY_A && code <= ui::VKEY_Z) {
    return std::string(1, 'a' + (code - ui::VKEY_A));
  }
  if (alt && !command && code >= ui::VKEY_0 && code <= ui::VKEY_9) {
    return std::string(1, '0' + (code - ui::VKEY_0));
  }
  switch (code) {
    case ui::VKEY_BACK:
      return "backspace";
    case ui::VKEY_DELETE:
      return "delete";
    case ui::VKEY_LEFT:
      return SwitchesTabs(event) ? "" : "left";
    case ui::VKEY_RIGHT:
      return SwitchesTabs(event) ? "" : "right";
    case ui::VKEY_UP:
      return "up";
    case ui::VKEY_DOWN:
      return "down";
    case ui::VKEY_PRIOR:
      return SwitchesTabs(event) ? "" : "pageup";
    case ui::VKEY_NEXT:
      return SwitchesTabs(event) ? "" : "pagedown";
    case ui::VKEY_HOME:
      return "home";
    case ui::VKEY_END:
      return "end";
    case ui::VKEY_TAB:
      return SwitchesTabs(event) ? "" : "tab";
    case ui::VKEY_RETURN:
      return "enter";
    case ui::VKEY_ESCAPE:
      return "escape";
    default:
      return "";
  }
}

// Whether the shortcuts' modifier is held.
bool HasCommand(const ui::KeyEvent& event) {
#if BUILDFLAG(IS_MAC)
  return event.IsCommandDown();
#else
  return event.IsControlDown();
#endif
}

// Never what the user types.
std::string NameForLog(const ui::KeyEvent& event) {
  if (event.type() != ui::EventType::kKeyPressed) {
    return "key let go";
  }
  const bool command = HasCommand(event) || event.IsControlDown();
  const std::string name = KeyName(event, command);
  if (command) {
    return "key cmd+" + (name.empty() ? "another" : name);
  }
  return name.empty() || event.IsAltDown() ? "typing" : "key " + name;
}

// A bitmap as the UI takes them: BGRA, not premultiplied.
class Picture {
 public:
  explicit Picture(const SkBitmap& bitmap) : bitmap_(bitmap) {
    const SkImageInfo info = SkImageInfo::Make(
        bitmap.dimensions(), kBGRA_8888_SkColorType, kUnpremul_SkAlphaType);
    if (bitmap.drawsNothing() ||
        (bitmap.colorType() == info.colorType() && bitmap.isOpaque() &&
         bitmap.rowBytes() == info.minRowBytes())) {
      return;
    }
    bitmap_.reset();
    if (!bitmap_.tryAllocPixels(info) || !bitmap.readPixels(bitmap_.pixmap())) {
      bitmap_.reset();
    }
  }

  const uint8_t* pixels() const {
    return static_cast<const uint8_t*>(bitmap_.getPixels());
  }
  int width() const { return pixels() ? bitmap_.width() : 0; }
  int height() const { return pixels() ? bitmap_.height() : 0; }

 private:
  SkBitmap bitmap_;
};

// A snapshot, and what it points to.
class SwipePage {
 public:
  explicit SwipePage(const PageSnapshot* snapshot)
      : blur_(snapshot ? snapshot->blur : SkBitmap()) {
    if (!snapshot) {
      return;
    }
    for (const std::vector<uint8_t>& strip : snapshot->strips) {
      strips_.push_back({strip.data(), strip.size()});
    }
    page_ = {
        .strips = strips_.data(),
        .strip_count = strips_.size(),
        .strip_height = static_cast<uint32_t>(snapshot->strip_height),
        .pixel_height = static_cast<uint32_t>(snapshot->pixel_height),
        .blur = blur_.pixels(),
        .blur_width = static_cast<uint32_t>(blur_.width()),
        .blur_height = static_cast<uint32_t>(blur_.height()),
        .width = static_cast<float>(snapshot->page.width()),
        .height = static_cast<float>(snapshot->page.height()),
    };
  }

  const FiberUiSwipePage* page() const { return page_ ? &*page_ : nullptr; }

 private:
  const Picture blur_;
  std::vector<FiberUiBytes> strips_;
  std::optional<FiberUiSwipePage> page_;
};

FiberUiRect ToUiRect(const gfx::Rect& rect) {
  return {static_cast<float>(rect.x()), static_cast<float>(rect.y()),
          static_cast<float>(rect.width()), static_cast<float>(rect.height())};
}

std::string TextFor(int message_id) {
  return base::UTF16ToUTF8(l10n_util::GetStringUTF16(message_id));
}

// Chrome's words for `sad_tab`, as SadTabView (views) has them.
UiOverlay::Crash CrashFor(SadTab& sad_tab) {
  UiOverlay::Crash crash = {
      .title = TextFor(sad_tab.GetTitle()),
      .message = TextFor(sad_tab.GetInfoMessage()),
      .code = base::UTF16ToUTF8(l10n_util::GetStringFUTF16(
          sad_tab.GetErrorCodeFormatString(),
          base::UTF8ToUTF16(
              content::CrashExitCodeToString(sad_tab.GetCrashedErrorCode())))),
      .button = TextFor(sad_tab.GetButtonTitle()),
      .help = TextFor(sad_tab.GetHelpLinkTitle()),
  };
  for (int message_id : sad_tab.GetSubMessages()) {
    crash.suggestions.push_back(TextFor(message_id));
  }
  return crash;
}

// A menu's items, and what they point to.
struct UiMenu {
  std::vector<std::string> titles;
  std::vector<std::unique_ptr<UiMenu>> submenus;
  std::vector<FiberUiMenuItem> items;
};

std::unique_ptr<UiMenu> ToUiMenu(const std::vector<MenuItem>& items) {
  auto menu = std::make_unique<UiMenu>();
  menu->titles.reserve(items.size());
  for (const MenuItem& item : items) {
    menu->titles.push_back(base::UTF16ToUTF8(item.title));
    menu->submenus.push_back(ToUiMenu(item.submenu));
    const std::vector<FiberUiMenuItem>& submenu = menu->submenus.back()->items;
    menu->items.push_back({
        .id = item.kind == MenuItem::Kind::kSeparator ? -1 : item.id,
        .title = menu->titles.back().c_str(),
        .enabled = item.enabled,
        .checked = item.checked,
        .items = submenu.data(),
        .item_count = submenu.size(),
    });
  }
  return menu;
}

}  // namespace

UiOverlay::UiOverlay(PagesView& pages, Delegate* delegate)
    : delegate_(delegate),
      tabs_(std::make_unique<OverlayTabs>()),
      frame_log_(FrameLog::Create()) {
  surface_ = UiSurface::Create(*this, pages);
  StartFrames();
}

UiOverlay::~UiOverlay() {
  for (OverlayPrompt* prompt : prompts_) {
    prompt->Detach();
  }
  if (profile_switcher_) {
    std::exchange(profile_switcher_, nullptr)->DidCloseSoon();
  }
  surface_.reset();
  if (ui_) {
    Lib()->fiber_ui_free(ui_.ExtractAsDangling());
  }
}

void UiOverlay::StackAtTop() {
  surface_->StackAtTop();
}

void UiOverlay::ClosePopup() {
  if (popup_) {
    popup_->CloseByUser();
    if (shown_ == Shown::kTabs) {
      Close();
    }
  }
}

void UiOverlay::AddExtensionWindow(OverlayExtensionWindow* window) {
  extension_windows_.push_back(window);
}

void UiOverlay::RemoveExtensionWindow(OverlayExtensionWindow* window) {
  std::erase(extension_windows_, window);
}

void UiOverlay::ReleaseButton() {
  Lib()->fiber_ui_mouse(ui_, 2, pointer_.x(), pointer_.y(), /*shift=*/false);
}

gfx::Point UiOverlay::ToScreen(const gfx::Point& in_window) const {
  return in_window + surface_->GetOrigin();
}

void UiOverlay::SetExtensions(OverlayExtensions* extensions) {
  extensions_ = extensions;
  if (extensions_) {
    extensions_->Send();
  }
}

void UiOverlay::ToggleExtensionsMenu() {
  if (address_bar_.height) {
    return;
  }
  if (shown_ == Shown::kTabs) {
    Close();
    return;
  }
  Show(Shown::kTabs);
  if (ui_) {
    Lib()->fiber_ui_show_extensions(ui_, true);
  }
}

void UiOverlay::ShowInUi() {
  switch (shown_) {
    case Shown::kTabs:
      tabs_->SendTo(ui_, scale_);
      break;
    case Shown::kPalette:
      tabs_->SendTo(ui_, scale_);
      Lib()->fiber_ui_set_commands(ui_, palette_commands_);
      break;
    case Shown::kProfiles:
      profile_switcher_->SendTo(ui_, scale_);
      break;
    case Shown::kNothing:
    case Shown::kOmnibar:
      break;
  }
  Lib()->fiber_ui_show(ui_, static_cast<int>(shown_));
}

void UiOverlay::Show(Shown shown) {
  if (shown == Shown::kTabs && is_page_alone_) {
    return;
  }
  if (address_bar_.height && shown != Shown::kNothing &&
      shown != Shown::kProfiles) {
    return;
  }
  if (popup_ && shown != Shown::kNothing && shown != Shown::kTabs) {
    // Its page would be over them.
    popup_->CloseByUser();
  }
  holds_tabs_ = false;
  const Shown before = std::exchange(shown_, shown);
  if (before == shown) {
    return;
  }
  if (ui_) {
    ShowInUi();
  } else {
    // Tries again to make it.
    StartFrames();
  }
  if (before == Shown::kProfiles) {
    std::exchange(profile_switcher_, nullptr)->DidCloseSoon();
  }
  if (shown == Shown::kTabs) {
    delegate_->DidShowTabs();
  }
  if (before == Shown::kTabs) {
    delegate_->DidHideTabs();
    // Closing them is also an answer to what was waiting for one, such as
    // whether to undo.
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE,
        base::BindOnce(&UiOverlay::HandleUiEvents, weak_factory_.GetWeakPtr()));
  }
  if (shown != Shown::kNothing) {
    TakeFocus();
  } else if (surface_->GetFocus() == Focus::kUi) {
    delegate_->FocusPage();
  }
  if (omnibox_ && before == Shown::kOmnibar) {
    omnibox_->OnClosed();
  } else if (omnibox_ && shown == Shown::kOmnibar) {
    omnibox_->OnOpened();
  }
  if (shown == Shown::kNothing) {
    UpdateCursor(/*is_over_ui=*/false);
  }
  UpdatePrompt();
}

std::unique_ptr<ProfileSwitcherUI> UiOverlay::ShowProfileSwitcher(
    const ProfileSwitcherContent& content,
    ProfileSwitcherUI::Delegate* delegate) {
  Close();
  auto switcher = std::make_unique<OverlayProfileSwitcher>(
      weak_factory_.GetWeakPtr(), content, delegate);
  profile_switcher_ = switcher.get();
  Show(Shown::kProfiles);
  return switcher;
}

void UiOverlay::RemoveProfileSwitcher(OverlayProfileSwitcher* switcher) {
  if (profile_switcher_ == switcher) {
    Close();
  }
}

std::unique_ptr<PromptUI> UiOverlay::ShowPrompt(const PromptContent& content,
                                                std::optional<int32_t> tab_id,
                                                PromptUI::EndedCallback ended) {
  if (!tab_id) {
    Close();
  }
  auto prompt = std::make_unique<OverlayPrompt>(
      weak_factory_.GetWeakPtr(), ++last_prompt_id_, tab_id.value_or(0),
      content, std::move(ended));
  prompts_.push_back(prompt.get());
  surface_->ReturnFromQuit();
  if (ui_) {
    prompt->ShowIn(ui_, scale_);
    HandleUiEvents();
  }
  UpdatePrompt();
  return prompt;
}

void UiOverlay::RemovePrompt(OverlayPrompt* prompt) {
  std::erase(prompts_, prompt);
  if (ui_) {
    Lib()->fiber_ui_close_prompt(ui_, prompt->id());
  }
  UpdatePrompt();
}

void UiOverlay::UpdatePrompt() {
  const int32_t shown = ui_ ? Lib()->fiber_ui_shown_prompt(ui_) : 0;
  const int32_t before = std::exchange(shown_prompt_, shown);
  if (shown_ != Shown::kNothing || shown == before) {
    return;
  }
  prompt_has_focus_ = shown != 0;
  if (shown) {
    if (popup_) {
      popup_->CloseByUser();
    }
    FocusPromptSoon();
  } else {
    UpdateCursor(/*is_over_ui=*/false);
    if (surface_->GetFocus() == Focus::kUi) {
      delegate_->FocusPage();
    }
  }
}

void UiOverlay::FocusPromptSoon() {
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(
                     [](base::WeakPtr<UiOverlay> overlay) {
                       if (overlay && overlay->shown_ == Shown::kNothing &&
                           overlay->shown_prompt_ &&
                           overlay->prompt_has_focus_) {
                         overlay->surface_->TakeFocus();
                       }
                     },
                     weak_factory_.GetWeakPtr()));
}

void UiOverlay::ShowMenu(
    const std::vector<MenuItem>& items,
    const gfx::Point& at,
    base::OnceCallback<void(std::optional<int> item_id)> closed) {
  CloseMenu();
  menu_closed_ = std::move(closed);
  if (!ui_) {
    CloseMenu();
    return;
  }
  const std::unique_ptr<UiMenu> menu = ToUiMenu(items);
  const gfx::Point origin = at - surface_->GetOrigin();
  Lib()->fiber_ui_show_menu(ui_, origin.x(), origin.y(), menu->items.data(),
                            menu->items.size());
  UpdateCursor(/*is_over_ui=*/true);
}

void UiOverlay::UpdateMenuItem(int id,
                               const std::u16string& title,
                               bool enabled,
                               bool hidden) {
  if (menu_closed_) {
    Lib()->fiber_ui_update_menu_item(ui_, id, base::UTF16ToUTF8(title).c_str(),
                                     enabled, hidden);
  }
}

void UiOverlay::CloseMenu() {
  OnMenuClosed(std::nullopt);
  if (ui_) {
    Lib()->fiber_ui_close_menu(ui_);
  }
}

void UiOverlay::OnMenuClosed(std::optional<int> item_id) {
  if (!menu_closed_) {
    return;
  }
  UpdateCursor(/*is_over_ui=*/false);
  // Soon, as what's chosen may close the window.
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(std::move(menu_closed_), item_id));
}

void UiOverlay::TakeFocus() {
  surface_->TakeFocus();
  surface_->UpdateTextInput();
}

void UiOverlay::TakeFocusBack() {
  if (shown_ == Shown::kNothing) {
    delegate_->FocusPage();
  } else {
    TakeFocus();
  }
}

void UiOverlay::UpdateCursor(bool is_over_ui) {
  surface_->SetCursor(is_over_ui ? std::optional(Lib()->fiber_ui_cursor(ui_))
                                 : std::nullopt);
}

void UiOverlay::Close() {
  Show(Shown::kNothing);
}

void UiOverlay::ShowPassthrough(bool shown) {
  if (std::exchange(shows_passthrough_, shown) != shown && ui_) {
    Lib()->fiber_ui_show_passthrough(ui_, shown);
  }
}

void UiOverlay::ShowPalette(int commands) {
  palette_commands_ = commands;
  Show(Shown::kPalette);
}

void UiOverlay::SetTabIndex(OverlayTabIndex* index) {
  tab_index_ = index;
  if (ui_ && index) {
    index->SendTo(ui_);
  }
}

void UiOverlay::TabIndexChanged(bool is_text) {
  if (ui_ && shown_ == Shown::kPalette) {
    Lib()->fiber_ui_index_changed(ui_, is_text);
  }
}

void UiOverlay::ToggleTabs() {
  if (shown_ == Shown::kTabs && ui_) {
    Lib()->fiber_ui_finish_tabs(ui_);
    HandleUiEvents();
  } else {
    Show(Shown::kTabs);
  }
}

void UiOverlay::HoldTabs(const std::vector<int32_t>& recent, int by) {
  if (!ui_ || is_page_alone_ || address_bar_.height) {
    return;
  }
  Show(Shown::kTabs);
  holds_tabs_ = true;
  tabs_->SendTo(ui_, scale_);
  Lib()->fiber_ui_hold_tabs(ui_, recent.data(), recent.size(), by);
  PlaceCards();
}

void UiOverlay::StepHeldTabs(int by) {
  if (ui_ && holds_tabs_) {
    Lib()->fiber_ui_step_held_tabs(ui_, by);
  }
}

void UiOverlay::OnControlReleased() {
  if (std::exchange(holds_tabs_, false) && ui_) {
    Lib()->fiber_ui_let_go_of_tabs(ui_);
    HandleUiEvents();
  }
}

void UiOverlay::KeepPage(int32_t tab) {
  if (ui_) {
    Lib()->fiber_ui_keep_page(ui_, tab);
  }
}

void UiOverlay::CloseByUser() {
  const bool showed_tabs = shown_ == Shown::kTabs;
  const bool showed_omnibar = shown_ == Shown::kOmnibar;
  Close();
  if (showed_omnibar && delegate_->DropNewTab()) {
    return;
  }
  if (showed_tabs) {
    // One that became active under them had to wait for the keyboard.
    delegate_->RestoreFocus();
  }
}

bool UiOverlay::ListsTabs() const {
  return ui_ && Lib()->fiber_ui_lists_tabs(ui_);
}

void UiOverlay::SendTabs() {
  if (ui_) {
    tabs_->SendTo(ui_, scale_);
  }
}

void UiOverlay::UpdateList() {
  if (ListsTabs()) {
    StartFrames();
  }
}

bool UiOverlay::ConfirmByPressingAgain(int action) {
  if (!ui_ || SaysPressAgain(action)) {
    return true;
  }
  if (is_page_alone_) {
    return false;
  }
  Lib()->fiber_ui_say_again(ui_, action);
  return false;
}

bool UiOverlay::SaysPressAgain(int action) const {
  // Not for a key that's still held.
  return ui_ && Lib()->fiber_ui_says_again(ui_, action) &&
         !surface_->IsKeyRepeating();
}

void UiOverlay::ShowOpenedTab(int32_t tab, int32_t opener) {
  if (ui_ && shown_ == Shown::kNothing && !is_page_alone_) {
    tabs_->SendTo(ui_, scale_);
    Lib()->fiber_ui_show_opened_tab(ui_, tab, opener);
  }
}

void UiOverlay::SetStandIn(int kind, SadTab* sad_tab) {
  stand_in_ = kind;
  crash_ = sad_tab ? std::make_optional(CrashFor(*sad_tab)) : std::nullopt;
  SendStandIn();
}

void UiOverlay::SetSplitSides(const gfx::Rect& gap,
                              const gfx::Rect& other,
                              int kind) {
  split_gap_ = gap;
  split_other_ = other;
  split_stand_in_ = kind;
  if (ui_) {
    Lib()->fiber_ui_set_split_sides(ui_, ToUiRect(gap), ToUiRect(other), kind);
  }
}

void UiOverlay::SetPageAlone(bool alone) {
  is_page_alone_ = alone;
  if (ui_) {
    Lib()->fiber_ui_set_alone(ui_, alone);
  }
}

void UiOverlay::SetAddressBar(const AddressBar& bar) {
  address_bar_ = bar;
  if (ui_) {
    Lib()->fiber_ui_set_address_bar(ui_, bar.height, bar.start,
                                    base::UTF16ToUTF8(bar.host).c_str(),
                                    base::UTF16ToUTF8(bar.rest).c_str(),
                                    base::UTF16ToUTF8(bar.warning).c_str());
  }
}

bool UiOverlay::HasTab(int32_t tab) const {
  return tabs_->Has(tab);
}

void UiOverlay::SendStandIn() {
  if (!ui_) {
    return;
  }
  FiberUiCrash crash;
  std::vector<const char*> suggestions;
  if (crash_) {
    for (const std::string& suggestion : crash_->suggestions) {
      suggestions.push_back(suggestion.c_str());
    }
    crash = {
        .title = crash_->title.c_str(),
        .message = crash_->message.c_str(),
        .suggestions = suggestions.data(),
        .suggestion_count = suggestions.size(),
        .code = crash_->code.c_str(),
        .button = crash_->button.c_str(),
        .help = crash_->help.c_str(),
    };
  }
  Lib()->fiber_ui_set_stand_in(ui_, stand_in_, crash_ ? &crash : nullptr);
}

void UiOverlay::ShowDownloads() {
  Show(Shown::kTabs);
  if (ui_) {
    Lib()->fiber_ui_show_downloads(ui_);
  }
}

void UiOverlay::SetDownloads(std::vector<DownloadState> downloads) {
  tabs_->SetDownloads(std::move(downloads));
  if (shown_ == Shown::kTabs) {
    StartFrames();
  }
}

void UiOverlay::SetTabs(std::vector<TabState> tabs, int32_t active) {
  const bool switched = active != tabs_->active();
  tabs_->SetTabs(std::move(tabs), active);
  UpdateList();
  if (switched && ui_) {
    Lib()->fiber_ui_set_active_tab(ui_, active);
    UpdatePrompt();
    // The page that's now active takes the focus from the window's own too.
    if (prompt_has_focus_) {
      FocusPromptSoon();
    }
  }
  for (OverlayPrompt* prompt : prompts_) {
    if (prompt->tab_id() && !tabs_->Has(prompt->tab_id())) {
      prompt->EndSoon(std::nullopt);
    }
  }
}

void UiOverlay::SetSplit(int32_t left, int32_t right) {
  tabs_->SetSplit(left, right);
  UpdateList();
}

void UiOverlay::SetPeeks(std::vector<std::pair<int32_t, int32_t>> peeks) {
  tabs_->SetPeeks(std::move(peeks));
  UpdateList();
}

void UiOverlay::SetPeek(int32_t tab,
                        int how,
                        const gfx::Rect& page,
                        const gfx::Rect& card) {
  if (ui_) {
    Lib()->fiber_ui_set_peek(ui_, tab, how, ToUiRect(page), ToUiRect(card));
  }
}

void UiOverlay::SetPeekSnapshot(const SkBitmap& snapshot) {
  if (ui_) {
    const Picture picture(snapshot);
    Lib()->fiber_ui_set_peek_snapshot(ui_, picture.pixels(), picture.width(),
                                      picture.height());
  }
}

void UiOverlay::BeginSwipe(bool back) {
  if (ui_) {
    holds_swipe_ = Lib()->fiber_ui_begin_swipe(ui_, back);
  }
}

void UiOverlay::SetSwipePages(scoped_refptr<const PageSnapshot> before,
                              scoped_refptr<const PageSnapshot> after) {
  if (!ui_ || (before == before_ && after == after_)) {
    return;
  }
  FrameLog::Other other(frame_log(), "swipe pages");
  before_ = std::move(before);
  after_ = std::move(after);
  const SwipePage before_page(before_.get());
  const SwipePage after_page(after_.get());
  Lib()->fiber_ui_set_swipe_pages(ui_, before_page.page(), after_page.page());
}

void UiOverlay::MoveColumn(const ColumnMove& move, const gfx::Rect& area) {
  if (!ui_) {
    delegate_->PlaceColumn(nullptr, nullptr);
    return;
  }
  Lib()->fiber_ui_move_column(ui_, move.how, move.is_down, ToUiRect(area),
                              move.left_from, move.pin, move.left_pin);
  // So that they don't show where they belong first, until the UI's next frame.
  placed_column_ = true;
  PlaceColumn();
  PlaceCards();
}

void UiOverlay::StopColumn() {
  if (std::exchange(placed_column_, false)) {
    Lib()->fiber_ui_stop_column(ui_);
    delegate_->PlaceColumn(nullptr, nullptr);
  }
}

void UiOverlay::LetGoOfSwipe() {
  if (std::exchange(holds_swipe_, false)) {
    Lib()->fiber_ui_fingers_lifted(ui_);
  }
}

void UiOverlay::EndSwipe() {
  holds_swipe_ = false;
  if (ui_) {
    Lib()->fiber_ui_end_swipe(ui_);
  }
}

void UiOverlay::SetPins(const std::vector<PinState>& pins,
                        const std::vector<ShelfState>& shelves) {
  tabs_->SetPins(pins, shelves);
  UpdateList();
}

void UiOverlay::SetIncognito(bool incognito) {
  tabs_->SetIncognito(incognito);
  UpdateList();
}

void UiOverlay::SetPage(const gfx::Rect& bounds, int corner_radius) {
  page_bounds_ = bounds;
  page_corner_radius_ = corner_radius;
  SendPage();
}

void UiOverlay::SetLoading(bool loading, double progress) {
  loading_ = loading;
  load_progress_ = progress;
  SendPage();
}

void UiOverlay::SendPage() {
  if (ui_) {
    Lib()->fiber_ui_set_page(ui_, page_bounds_.x(), page_bounds_.y(),
                             page_bounds_.width(), page_bounds_.height(),
                             page_corner_radius_);
    Lib()->fiber_ui_set_loading(ui_, loading_, load_progress_);
  }
}

void UiOverlay::SetStatus(const std::u16string* text) {
  if (ui_) {
    Lib()->fiber_ui_set_status(
        ui_, text ? base::UTF16ToUTF8(*text).c_str() : nullptr);
  }
}

void UiOverlay::ShowOmnibar(bool user_initiated) {
  // Closing a tab from the overlay may leave a new one, which asks for this. A
  // New Tab page does on its own too, but not over what the window asks.
  if (user_initiated || handling_input_ ||
      (shown_ == Shown::kNothing &&
       !std::ranges::contains(prompts_, 0, &OverlayPrompt::tab_id))) {
    Show(Shown::kOmnibar);
  }
}

void UiOverlay::HandleUiEvents() {
  if (!ui_) {
    return;
  }
  base::AutoReset<bool> handling(&handling_input_, true);
  FiberUiEvent event;
  while (Lib()->fiber_ui_take_event(ui_, &event)) {
    switch (event.kind) {
      case FIBER_UI_SELECT_TAB:
      case FIBER_UI_OPEN_PIN:
      case FIBER_UI_OPEN_DOWNLOAD:
      case FIBER_UI_SHOW_DOWNLOAD:
      case FIBER_UI_SHOW_DOWNLOADS:
      case FIBER_UI_REVEAL_TEXT:
      case FIBER_UI_RUN_COMMAND:
      case FIBER_UI_BRING_BACK:
        Close();
        delegate_->HandleTabEvent(event);
        continue;
      case FIBER_UI_EDIT_ADDRESS:
        if (omnibox_) {
          omnibox_->Focus(/*user_initiated=*/true);
        }
        continue;
      case FIBER_UI_CLOSE:
        CloseByUser();
        continue;
      case FIBER_UI_SHOW_PAGE:
        delegate_->ShowPageOf(event.tab);
        continue;
      case FIBER_UI_GO_TO_TAB: {
        // Or the page taking the focus would close the tabs.
        base::AutoReset<bool> stay(&handling_input_, false);
        event.kind = FIBER_UI_SELECT_TAB;
        delegate_->HandleTabEvent(event);
        continue;
      }
      case FIBER_UI_REFUSE:
        surface_->Beep();
        continue;
      case FIBER_UI_RUN_EXTENSION:
        if (event.text == std::exchange(closed_popup_, std::string())) {
          continue;
        }
        [[fallthrough]];
      case FIBER_UI_PIN_EXTENSION:
      case FIBER_UI_EXTENSION_MENU:
      case FIBER_UI_MANAGE_EXTENSIONS:
        if (extensions_) {
          extensions_->HandleEvent(event);
        }
        continue;
      case FIBER_UI_REMOVE_SUGGESTION:
        if (omnibox_) {
          omnibox_->HandleEvent(event);
        }
        continue;
      case FIBER_UI_SWITCH_PROFILE:
      case FIBER_UI_CREATE_PROFILE:
      case FIBER_UI_IMPORT_PROFILE:
        if (profile_switcher_) {
          profile_switcher_->HandleEvent(event);
        }
        continue;
      case FIBER_UI_OPEN_EXTENSION_WINDOW:
      case FIBER_UI_CLOSE_EXTENSION_WINDOW: {
        auto window = std::ranges::find(extension_windows_, event.tab,
                                        &OverlayExtensionWindow::id);
        if (window != extension_windows_.end()) {
          (*window)->HandleEvent(event);
        }
        continue;
      }
      case FIBER_UI_CHOOSE:
        OnMenuClosed(event.index);
        continue;
      case FIBER_UI_CLOSE_MENU:
        OnMenuClosed(std::nullopt);
        continue;
      case FIBER_UI_FIND:
      case FIBER_UI_CLOSE_FIND:
        if (find_bar_) {
          find_bar_->HandleEvent(event);
        }
        continue;
      case FIBER_UI_EDIT:
        Edit(event.index);
        continue;
      case FIBER_UI_PAUSE_DOWNLOAD:
      case FIBER_UI_RESUME_DOWNLOAD:
      case FIBER_UI_CANCEL_DOWNLOAD:
        if (std::ranges::any_of(prompts_, [&event](OverlayPrompt* prompt) {
              return prompt->HandleDownloadEvent(event);
            })) {
          continue;
        }
        break;
      case FIBER_UI_END_PROMPT: {
        auto prompt =
            std::ranges::find(prompts_, event.tab, &OverlayPrompt::id);
        if (prompt != prompts_.end()) {
          (*prompt)->EndSoon(event.index < 0 ? std::nullopt
                                             : std::optional(event.index));
        }
        UpdatePrompt();
        continue;
      }
      default:
        break;
    }
    if (event.kind > FIBER_UI_SELECT_TAB) {
      // The tabs stay open, whatever page that shows.
      base::AutoReset<bool> stay(&handling_input_, false);
      delegate_->HandleTabEvent(event);
      continue;
    }
    if (omnibox_) {
      omnibox_->HandleEvent(event);
    }
  }
  if (find_bar_) {
    find_bar_->UpdateFocus();
  }
}

// static
void UiOverlay::OnUiChanged(void* overlay) {
  if (auto& self = *static_cast<base::WeakPtr<UiOverlay>*>(overlay)) {
    self->StartFrames();
  }
}

// static
void UiOverlay::Wake(void* overlay) {
  content::GetUIThreadTaskRunner({})->PostTask(
      FROM_HERE,
      base::BindOnce(
          [](base::WeakPtr<UiOverlay>* overlay) {
            if (*overlay && (*overlay)->ui_) {
              Lib()->fiber_ui_run_tasks((*overlay)->ui_);
              (*overlay)->HandleUiEvents();
            }
          },
          base::Unretained(static_cast<base::WeakPtr<UiOverlay>*>(overlay))));
}

void UiOverlay::StartFrames() {
  idle_frames_ = 0;
  if (!std::exchange(running_, true)) {
    surface_->StartFrames();
  }
}

void UiOverlay::GetTabsReady() {
  if (ui_ && shown_ == Shown::kNothing) {
    tabs_->SendTo(ui_, scale_);
    Lib()->fiber_ui_get_tabs_ready(ui_);
  }
}

bool UiOverlay::UpdateSize() {
  const gfx::Size size = surface_->GetSize();
  const float scale = surface_->GetScale();
  if (size == size_ && scale == scale_ && surface_->CanDraw() &&
      !Lib()->fiber_ui_has_lost_gpu(ui_)) {
    return true;
  }
  if (size.IsEmpty() || !Lib() || !surface_->HasGpu()) {
    return false;
  }
  size_ = size;
  scale_ = scale;
  if (!ui_) {
    // Leaked, as the UI's threads can call Wake() after the overlay is gone.
    auto* self = new base::WeakPtr<UiOverlay>(weak_factory_.GetWeakPtr());
    ui_ = surface_->MakeUi(&OnUiChanged, &Wake, self);
    if (!ui_) {
      return false;
    }
    if (omnibox_) {
      omnibox_->Send();
    }
    tabs_->SendTo(ui_, scale_);
    SendPage();
    SendStandIn();
    SetNewTabFrom(new_tab_from_);
    SetSplitSides(split_gap_, split_other_, split_stand_in_);
    SetPageAlone(is_page_alone_);
    SetAddressBar(AddressBar(address_bar_));
    Lib()->fiber_ui_show_passthrough(ui_, shows_passthrough_);
    if (extensions_) {
      extensions_->Send();
    }
    if (tab_index_) {
      tab_index_->SendTo(ui_);
    }
    for (OverlayExtensionWindow* window : extension_windows_) {
      window->Send();
    }
    ShowInUi();
    Lib()->fiber_ui_set_active_tab(ui_, tabs_->active());
    Lib()->fiber_ui_set_focused(ui_, surface_->GetFocus() == Focus::kUi);
    Lib()->fiber_ui_set_active(ui_, surface_->GetFocus() != Focus::kNothing);
    for (OverlayPrompt* prompt : prompts_) {
      prompt->ShowIn(ui_, scale_);
    }
    UpdatePrompt();
    content::GetUIThreadTaskRunner({base::TaskPriority::BEST_EFFORT})
        ->PostDelayedTask(FROM_HERE,
                          base::BindOnce(&UiOverlay::GetTabsReady,
                                         weak_factory_.GetWeakPtr()),
                          kReadyDelay);
  } else {
    Lib()->fiber_ui_set_size(ui_, size.width(), size.height(), scale);
  }
  return surface_->FitUi();
}

void UiOverlay::KeepFocus() {
  const Focus focus = surface_->GetFocus();
  if (focus == Focus::kUi) {
    surface_->UpdateTextInput();
  } else if (shown_ != Shown::kNothing && focus != Focus::kOverPage) {
    surface_->TakeFocus();
  }
  if (holds_tabs_ && !IsControlDown()) {
    // The page had the focus as it was let go of.
    OnControlReleased();
  }
}

bool UiOverlay::IsControlDown() const {
  return surface_->IsControlDown();
}

void UiOverlay::PressNode(uint64_t node, bool is_right_button) {
  if (ui_) {
    Lib()->fiber_ui_press_node(ui_, node, is_right_button);
    HandleUiEvents();
  }
}

void UiOverlay::OnFocusChanged(Focus gained, Focus lost) {
  // A copy, as one may go for it.
  for (OverlayPage* page : std::vector<raw_ptr<OverlayPage>>(pages_)) {
    if (std::ranges::contains(pages_, page)) {
      page->OnFocusChanged(page->HasFocus());
    }
  }
  if (ui_ && (gained == Focus::kNothing) != (lost == Focus::kNothing)) {
    Lib()->fiber_ui_set_active(ui_, gained != Focus::kNothing);
  }
  if (ui_ && (gained == Focus::kUi || lost == Focus::kUi)) {
    Lib()->fiber_ui_set_focused(ui_, gained == Focus::kUi);
    if (find_bar_) {
      find_bar_->UpdateFocus();
    }
  }
  if (gained == Focus::kUi) {
    return;
  }
  if (gained == Focus::kNothing) {
    CloseMenu();
    LetGoOfSwipe();
  }
  if (gained == Focus::kWindow && lost == Focus::kOverPage) {
    // Its page's process is gone, as an extension's is with it.
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE,
        base::BindOnce(
            [](base::WeakPtr<UiOverlay> overlay) {
              if (overlay && overlay->surface_->GetFocus() == Focus::kWindow) {
                overlay->TakeFocusBack();
              }
            },
            GetWeakPtr()));
  }
  if (gained != Focus::kNothing && shown_ == Shown::kNothing &&
      prompt_has_focus_) {
    // Chrome focuses a page as it loads and as its window is activated.
    if (surface_->IsMouseButtonDown()) {
      prompt_has_focus_ = false;
    } else {
      FocusPromptSoon();
    }
  }
  if (lost != Focus::kUi) {
    return;
  }
  if (ui_) {
    // Its release goes to what has the focus now.
    Lib()->fiber_ui_set_alt(ui_, false);
  }
  if (gained == Focus::kNothing) {
    OnControlReleased();
  }
  if (shown_ == Shown::kNothing || gained == Focus::kNothing ||
      gained == Focus::kOverPage) {
    return;
  }
  // Held tabs stay open as the window goes to another.
  if (handling_input_ && !holds_tabs_) {
    Close();
  } else if (ui_) {
    // The page takes the focus whenever the window is activated.
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE,
        base::BindOnce(&UiOverlay::KeepFocus, weak_factory_.GetWeakPtr()));
  }
}

void UiOverlay::OnFrame() {
  if (frame_log_) {
    frame_log_->Begin(surface_->GetFrameTime());
  }
  auto idle = [this] {
    if (!ui_ || !Lib()->fiber_ui_shows_anything(ui_)) {
      surface_->Hide();
    }
    if (++idle_frames_ >
        (surface_->CanDraw() ? kIdleFrames : kStartingFrames)) {
      running_ = false;
      surface_->StopFrames();
    }
  };
  if (!UpdateSize()) {
    idle();
    return;
  }
  if (ListsTabs()) {
    tabs_->SendTo(ui_, scale_);
  }
  Lib()->fiber_ui_set_reduced_motion(ui_,
                                     gfx::Animation::PrefersReducedMotion());
  if (const std::optional<uint32_t> accent = surface_->GetAccentColor()) {
    Lib()->fiber_ui_set_accent(ui_, *accent);
  }
  const FiberUiFrame frame = surface_->Draw();
  base::ScopedClosureRunner log(base::BindOnce(
      [](FrameLog* log, FiberUiFrame frame) {
        if (log) {
          log->End(frame);
        }
      },
      frame_log_.get(), frame));
  switch (frame) {
    case FIBER_UI_SAME:
      if (redraws_cards_) {
        PlaceCards();
      }
      idle();
      return;
    case FIBER_UI_WAITS:
      return;
    case FIBER_UI_MOVED:
      idle_frames_ = 0;
      PlaceColumn();
      PlaceCards();
      return;
    case FIBER_UI_DREW:
      break;
  }
  idle_frames_ = 0;
  KeepFocus();
  surface_->UpdateAccessibility();
  for (OverlayPage* page : pages_) {
    page->Place();
  }
  PlacePeek();
  float x = 0;
  const bool places_swipe = Lib()->fiber_ui_swipe(ui_, &x);
  if (std::exchange(placed_swipe_, places_swipe) || places_swipe) {
    delegate_->PlaceSwipe(x);
    // It ends as it's drawn.
    HandleUiEvents();
  }
  PlaceColumn();
  PlaceCards();
}

void UiOverlay::PlacePeek() {
  FiberUiPanel card;
  float cover = 0;
  const bool places = ui_ && Lib()->fiber_ui_peek(ui_, &card, &cover);
  if (std::exchange(placed_peek_, places) || places) {
    delegate_->PlacePeek(places && card.width ? &card : nullptr, cover);
  }
}

void UiOverlay::PlaceColumn() {
  FiberUiPanel front, left;
  const bool places = ui_ && Lib()->fiber_ui_column(ui_, &front, &left);
  if (std::exchange(placed_column_, places) || places) {
    delegate_->PlaceColumn(places ? &front : nullptr,
                           places && left.width ? &left : nullptr);
  }
}

float UiOverlay::GetCardScale() {
  const float share = ui_ ? Lib()->fiber_ui_card_share(ui_) : 0;
  return share ? share * surface_->GetScale() : 1;
}

void UiOverlay::SetNewTabFrom(int32_t tab) {
  new_tab_from_ = tab;
  if (ui_) {
    Lib()->fiber_ui_set_new_tab_from(ui_, tab);
  }
}

void UiOverlay::RedrawCards() {
  redraws_cards_ = true;
  StartFrames();
}

void UiOverlay::TellNearTabs() {
  if (!ui_) {
    return;
  }
  std::array<int32_t, 64> tabs;
  size_t in_sight = 0;
  const size_t count =
      Lib()->fiber_ui_near_tabs(ui_, tabs.data(), tabs.size(), &in_sight);
  delegate_->SetNearTabs(base::span(tabs).first(count),
                         base::span(tabs).first(in_sight));
}

void UiOverlay::PlaceCards() {
  if (!ui_) {
    return;
  }
  redraws_cards_ = false;
  TellNearTabs();
  std::array<FiberUiCard, 16> cards;
  const size_t count = Lib()->fiber_ui_cards(ui_, cards.data(), cards.size());
  if (std::exchange(shows_cards_, count > 0) || count > 0) {
    delegate_->ShowCards(base::span(cards).first(count));
  }
  FiberUiPanel active, shown, split;
  if (!Lib()->fiber_ui_back(ui_, &active, &shown, &split)) {
    if (std::exchange(backdrop_, std::nullopt)) {
      delegate_->PlaceBack(nullptr, nullptr, nullptr);
    }
    return;
  }
  if (!backdrop_) {
    backdrop_ = 0;
  }
  const int32_t backdrop = Lib()->fiber_ui_backdrop(ui_);
  if (backdrop && std::exchange(backdrop_, backdrop) != backdrop) {
    delegate_->SetBackdropOf(backdrop);
  }
  delegate_->PlaceBack(&active, &shown, &split);
}

std::pair<std::u16string, gfx::Image> UiOverlay::GetFace(
    const FiberUiCard& card) const {
  return tabs_->GetFace(card.key, card.tab);
}

void UiOverlay::SetPageDrawn(int32_t tab) {
  if (ui_) {
    Lib()->fiber_ui_set_page_drawn(ui_, tab);
  }
}

void UiOverlay::OnMouseEvent(ui::MouseEvent& event, bool is_over_page) {
  if (!ui_) {
    return;
  }
  const gfx::PointF at = event.root_location_f();
  pointer_ = gfx::ToFlooredPoint(at);
  const bool pressed = event.type() == ui::EventType::kMousePressed;
  click_flags_ = event.flags();
  if (is_over_page) {
    UpdateCursor(/*is_over_ui=*/false);
    return;
  }
  if (pressed) {
    LetGoOfSwipe();
    if (!event.IsControlDown()) {
      // Its release went elsewhere.
      OnControlReleased();
    }
    closed_popup_ = popup_ ? popup_->extension_id() : std::string();
    if (popup_) {
      popup_->CloseByUser();
    }
  }
  if (shown_ == Shown::kNothing) {
    Lib()->fiber_ui_point_at_page(ui_, at.x(), at.y());
    if (!Lib()->fiber_ui_has_panel(ui_)) {
      return;
    }
  }
  // Where a middle click opens a suggestion is up to `click_flags_`.
  const int primary = shown_ == Shown::kOmnibar ? ui::EF_LEFT_MOUSE_BUTTON |
                                                      ui::EF_MIDDLE_MOUSE_BUTTON
                                                : ui::EF_LEFT_MOUSE_BUTTON;
  const bool left = event.changed_button_flags() & primary;
  const bool right = event.changed_button_flags() & ui::EF_RIGHT_MOUSE_BUTTON;
  auto mouse = [&](int kind) {
    return Lib()->fiber_ui_mouse(ui_, kind, at.x(), at.y(),
                                 event.IsShiftDown());
  };
  bool used = shown_ != Shown::kNothing;
  switch (event.type()) {
    case ui::EventType::kMouseMoved:
    case ui::EventType::kMouseDragged:
      used |= mouse(0);
      UpdateCursor(used);
      break;
    case ui::EventType::kMousePressed:
      used |= left && mouse(1);
      used |= right && mouse(3);
      if (used && shown_ == Shown::kNothing && !menu_closed_ &&
          (shown_prompt_ || (find_bar_ && find_bar_->is_shown()))) {
        prompt_has_focus_ = shown_prompt_ != 0;
        TakeFocus();
      }
      break;
    case ui::EventType::kMouseReleased:
      used |= left && mouse(2);
      used |= right && mouse(4);
      break;
    case ui::EventType::kMousewheel:
      used |= mouse(0);
      if (used) {
        Lib()->fiber_ui_scroll(ui_, at.x(), at.y(),
                               event.AsMouseWheelEvent()->x_offset(),
                               event.AsMouseWheelEvent()->y_offset(), 0);
      }
      break;
    default:
      return;
  }
  if (used) {
    event.SetHandled();
    event.StopPropagation();
  }
  HandleUiEvents();
}

void UiOverlay::OnScrollEvent(ui::ScrollEvent& event, bool is_over_page) {
  if (!ui_) {
    return;
  }
  const bool held_swipe = holds_swipe_;
  if (event.type() == ui::EventType::kScroll) {
    Lib()->fiber_ui_fingers_moved(ui_, event.x_offset());
  } else if (event.type() == ui::EventType::kScrollFlingStart) {
    Lib()->fiber_ui_fingers_lifted(ui_);
    holds_swipe_ = false;
  }
  if (held_swipe) {
    // The page they're over moves out from under them.
    event.SetHandled();
    event.StopPropagation();
    return;
  }
  if (is_over_page) {
    return;
  }
  const gfx::PointF at = event.root_location_f();
  // What fingers are swiping may have left the pointer.
  if (!Lib()->fiber_ui_mouse(ui_, 0, at.x(), at.y(), /*shift=*/false) &&
      !scrolling_) {
    return;
  }
  const bool lifted = event.type() == ui::EventType::kScrollFlingStart;
  const bool moved = event.type() == ui::EventType::kScroll;
  const int phase = lifted ? 3 : scrolling_ ? 2 : 1;
  scrolling_ = !lifted;
  Lib()->fiber_ui_scroll(ui_, at.x(), at.y(), moved ? event.x_offset() : 0,
                         moved ? event.y_offset() : 0, phase);
  event.SetHandled();
  event.StopPropagation();
}

void UiOverlay::OnKeyEvent(ui::KeyEvent& event) {
  FrameLog::Other other(frame_log_.get(),
                        frame_log_ ? NameForLog(event) : std::string());
  LetGoOfSwipe();
  const bool pressed = event.type() == ui::EventType::kKeyPressed;
  if (ui_ && shows_passthrough_ && event.key_code() == ui::VKEY_ESCAPE &&
      !event.is_repeat()) {
    // The page gets it too.
    Lib()->fiber_ui_hold_escape(ui_, pressed);
  }
  const Focus focus = surface_->GetFocus();
  if (pressed && crash_ && shown_ == Shown::kNothing &&
      event.key_code() == ui::VKEY_RETURN &&
      (focus == Focus::kPage || focus == Focus::kWindow)) {
    // The page that would have it is gone.
    delegate_->HandleTabEvent({.kind = FIBER_UI_RELOAD_CRASHED});
    event.StopPropagation();
    event.SetHandled();
    return;
  }
  if (!ui_ || focus == Focus::kOverPage ||
      (shown_ == Shown::kNothing && focus != Focus::kUi && !menu_closed_)) {
    return;
  }
  // Nothing under the panel gets keys, whether or not the UI uses them.
  event.StopPropagation();
  if (event.key_code() == ui::VKEY_MENU) {
    OnAltChanged(pressed);
    event.SetHandled();
    return;
  }
  if (holds_tabs_ && (pressed ? !event.IsControlDown()
                              : event.key_code() == ui::VKEY_CONTROL)) {
    OnControlReleased();
    event.SetHandled();
    return;
  }
  if (!pressed) {
    return;
  }
  if (event.is_repeat() && event.IsAltDown() && shown_ == Shown::kTabs &&
      (event.key_code() == ui::VKEY_RETURN ||
       (event.key_code() >= ui::VKEY_0 && event.key_code() <= ui::VKEY_9))) {
    // Held down, a tab's number would be another's, and a pin's bead would go
    // on to close the tab it took back.
    event.SetHandled();
    return;
  }
  base::AutoReset<bool> handling(&handling_input_, true);
  if (HandleClipboardKey(event)) {
    event.SetHandled();
    return;
  }
  const bool command = HasCommand(event);
  const std::string name = KeyName(event, command);
  const char16_t character = event.GetCharacter();
  std::string text;
  if (name.empty() && !command && !event.IsControlDown() &&
      !event.IsAltDown() && character >= ' ') {
    text = base::UTF16ToUTF8(std::u16string(1, character));
  }
  const bool used =
      (!name.empty() || !text.empty()) &&
      Lib()->fiber_ui_key(ui_, name.empty() ? text.c_str() : name.c_str(),
                          name.empty() ? text.c_str() : nullptr, command,
                          event.IsShiftDown(), event.IsAltDown());
  HandleUiEvents();
  if (used || delegate_->ProcessUnusedKey(event)) {
    event.SetHandled();
  }
}

void UiOverlay::OnAltChanged(bool is_held) {
  if (ui_ && surface_->GetFocus() == Focus::kUi) {
    Lib()->fiber_ui_set_alt(ui_, is_held);
    HandleUiEvents();
  }
}

UiOverlay::Field UiOverlay::GetField() const {
  if (ShowsOmnibar()) {
    return Field::kAddress;
  }
  if (!ui_) {
    return Field::kNone;
  }
  // Rune tells no caret for a password.
  if (Lib()->fiber_ui_types_password(ui_)) {
    return Field::kPassword;
  }
  return GetCaret() ? Field::kText : Field::kNone;
}

std::optional<gfx::Rect> UiOverlay::GetCaret() const {
  FiberUiPanel caret;
  if (!ui_ || !Lib()->fiber_ui_caret(ui_, &caret)) {
    return std::nullopt;
  }
  return gfx::ToEnclosingRect(
      gfx::RectF(caret.x, caret.y, caret.width, caret.height));
}

void UiOverlay::Compose(const std::u16string& text,
                        const gfx::Range& selection) {
  if (ui_) {
    Lib()->fiber_ui_compose(ui_, base::UTF16ToUTF8(text).c_str(),
                            selection.GetMin(), selection.GetMax());
    HandleUiEvents();
  }
}

std::u16string UiOverlay::GetText(gfx::Range* selection) const {
  size_t start = 0;
  size_t end = 0;
  const std::string text =
      ui_ ? Lib()->fiber_ui_typed_text(ui_, &start, &end) : "";
  *selection = gfx::Range(start, end);
  return base::UTF8ToUTF16(text);
}

void UiOverlay::SelectText(const gfx::Range& range) {
  if (ui_) {
    Lib()->fiber_ui_select(ui_, range.GetMin(), range.GetMax());
    HandleUiEvents();
  }
}

void UiOverlay::InsertText(const std::u16string& text) {
  if (ui_) {
    Lib()->fiber_ui_commit(ui_, base::UTF16ToUTF8(text).c_str());
    HandleUiEvents();
  }
}

bool UiOverlay::HandleClipboardKey(const ui::KeyEvent& event) {
  if (!HasCommand(event) || event.IsAltDown() || GetField() == Field::kNone) {
    return false;
  }
  switch (event.key_code()) {
    case ui::VKEY_C:
      Copy(/*cuts=*/false);
      return true;
    case ui::VKEY_X:
      Copy(/*cuts=*/true);
      return true;
    case ui::VKEY_V:
      Paste();
      return true;
    default:
      return false;
  }
}

void UiOverlay::Copy(bool cuts) {
  const std::string selected = ui_ ? Lib()->fiber_ui_selected_text(ui_) : "";
  if (selected.empty()) {
    return;
  }
  ui::ScopedClipboardWriter(ui::ClipboardBuffer::kCopyPaste)
      .WriteText(base::UTF8ToUTF16(selected));
  if (cuts) {
    PressKey("backspace", /*command=*/false, /*shift=*/false);
  }
}

void UiOverlay::Edit(int edit) {
  switch (edit) {
    case FIBER_UI_CUT:
      Copy(/*cuts=*/true);
      break;
    case FIBER_UI_COPY:
      Copy(/*cuts=*/false);
      break;
    case FIBER_UI_PASTE:
      Paste();
      break;
    case FIBER_UI_SELECT_ALL:
      PressShortcut("a", /*shift=*/false);
      break;
  }
}

void UiOverlay::PressShortcut(const char* key, bool shift) {
  PressKey(key, /*command=*/true, shift);
}

void UiOverlay::PressKey(const char* key, bool command, bool shift) {
  if (ui_) {
    Lib()->fiber_ui_key(ui_, key, /*text=*/nullptr, command, shift,
                        /*alt=*/false);
    HandleUiEvents();
  }
}

void UiOverlay::Paste() {
  ui::Clipboard::GetForCurrentThread()->ReadText(
      ui::ClipboardBuffer::kCopyPaste, /*data_dst=*/std::nullopt,
      base::BindOnce(
          [](base::WeakPtr<UiOverlay> overlay, std::u16string text) {
            if (overlay && overlay->GetField() != Field::kNone) {
              std::ranges::replace(text, u'\n', u' ');
              overlay->InsertText(text);
            }
          },
          weak_factory_.GetWeakPtr()));
}

}  // namespace fiber
