#include "fiber/browser/window/window_shortcuts_linux.h"

#include <algorithm>
#include <utility>

#include "chrome/app/chrome_command_ids.h"
#include "chrome/browser/ui/accelerator_table.h"
#include "chrome/browser/ui/browser_command_controller.h"
#include "components/input/native_web_keyboard_event.h"
#include "content/public/browser/keyboard_event_processing_result.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/key_passthrough.h"
#include "fiber/browser/window/window_ui.h"
#include "ui/base/window_open_disposition.h"
#include "ui/content_accelerators/accelerator_util.h"
#include "ui/views/focus/focus_manager.h"

namespace fiber {

namespace {

// As the Mac's main menu has them (fiber_main_menu.mm), with Control for
// Command.
constexpr ui::Accelerator kTabsShortcut(ui::VKEY_S, ui::EF_CONTROL_DOWN);
constexpr ui::Accelerator kPaletteShortcut(ui::VKEY_P, ui::EF_CONTROL_DOWN);
constexpr ui::Accelerator kPrintShortcut(ui::VKEY_P,
                                         ui::EF_CONTROL_DOWN | ui::EF_ALT_DOWN);
constexpr ui::Accelerator kAddressShortcut(ui::VKEY_L, ui::EF_CONTROL_DOWN);
constexpr ui::Accelerator kSaveShortcut(ui::VKEY_S,
                                        ui::EF_CONTROL_DOWN |
                                            ui::EF_SHIFT_DOWN);
constexpr ui::Accelerator kSettingsShortcut(ui::VKEY_OEM_COMMA,
                                            ui::EF_CONTROL_DOWN);

}  // namespace

WindowShortcuts::WindowShortcuts(FiberBrowserWindow* window,
                                 views::FocusManager* focus_manager)
    : window_(window), focus_manager_(focus_manager) {
  for (const AcceleratorMapping& entry : GetAcceleratorList()) {
    accelerators_[ui::Accelerator(entry.keycode, entry.modifiers)] =
        entry.command_id;
  }
  accelerators_.erase(kTabsShortcut);
  accelerators_.erase(kPaletteShortcut);
  accelerators_[kPrintShortcut] = IDC_PRINT;
  accelerators_[kSaveShortcut] = IDC_SAVE_PAGE;
  accelerators_[kSettingsShortcut] = IDC_OPTIONS;
  for (const auto& [accelerator, command] : accelerators_) {
    focus_manager_->RegisterAccelerator(
        accelerator, ui::AcceleratorManager::kNormalPriority, this);
  }
  for (const ui::Accelerator& accelerator : {kTabsShortcut, kPaletteShortcut}) {
    focus_manager_->RegisterAccelerator(
        accelerator, ui::AcceleratorManager::kNormalPriority, this);
  }
}

WindowShortcuts::~WindowShortcuts() {
  focus_manager_->UnregisterAccelerators(this);
}

std::optional<int> WindowShortcuts::CommandFor(
    const ui::Accelerator& accelerator) const {
  auto entry = accelerators_.find(accelerator);
  return entry != accelerators_.end() ? std::make_optional(entry->second)
                                      : std::nullopt;
}

content::KeyboardEventProcessingResult WindowShortcuts::PreHandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  using Result = content::KeyboardEventProcessingResult;
  if (event.GetType() != blink::WebInputEvent::Type::kRawKeyDown) {
    return Result::NOT_HANDLED;
  }
  const ui::Accelerator accelerator =
      ui::GetAcceleratorFromNativeWebKeyboardEvent(event);
  if (IsKeptFromPages(accelerator)) {
    return AcceleratorPressed(accelerator) ? Result::HANDLED
                                           : Result::NOT_HANDLED;
  }
  const std::optional<int> command = CommandFor(accelerator);
  if (!command) {
    return Result::NOT_HANDLED;
  }
  if (chrome::BrowserCommandController::From(window_->browser())
          ->IsReservedCommandOrKey(*command, event)) {
    return AcceleratorPressed(accelerator) ? Result::HANDLED
                                           : Result::NOT_HANDLED;
  }
  return Result::NOT_HANDLED_IS_SHORTCUT;
}

bool WindowShortcuts::HandleKeyboardEvent(
    const input::NativeWebKeyboardEvent& event) {
  return unhandled_keyboard_event_handler_.HandleKeyboardEvent(event,
                                                               focus_manager_);
}

bool WindowShortcuts::IsKeptFromPages(
    const ui::Accelerator& accelerator) const {
  content::WebContents* contents = window_->GetActiveWebContents();
  return (accelerator == kTabsShortcut || accelerator == kPaletteShortcut ||
          accelerator == kAddressShortcut) &&
         !(contents && HasKeyPassthrough(contents));
}

bool WindowShortcuts::AcceleratorPressed(const ui::Accelerator& accelerator) {
  if (accelerator == kTabsShortcut || accelerator == kPaletteShortcut) {
    if (accelerator.IsRepeat()) {
      return true;
    }
    if (accelerator == kTabsShortcut) {
      window_->ui()->overlay()->ToggleTabs();
    } else {
      window_->ui()->ShowCommandPalette();
    }
    return true;
  }
  const std::optional<int> command = CommandFor(accelerator);
  if (!command || (accelerator.IsRepeat() && !IsCommandRepeatable(*command)) ||
      !window_->IsCommandEnabled(*command)) {
    return false;
  }
  window_->ExecuteCommand(*command, WindowOpenDisposition::kCurrentTab);
  return true;
}

bool WindowShortcuts::CanHandleAccelerators() const {
  return true;
}

bool WindowShortcuts::GetAcceleratorForCommandId(
    int command_id,
    ui::Accelerator* accelerator) const {
  auto entry =
      std::ranges::find(accelerators_, command_id,
                        &std::pair<const ui::Accelerator, int>::second);
  if (entry == accelerators_.end()) {
    return false;
  }
  *accelerator = entry->first;
  return true;
}

}  // namespace fiber
