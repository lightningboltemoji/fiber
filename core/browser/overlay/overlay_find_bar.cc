#include "fiber/browser/overlay/overlay_find_bar.h"

#include <utility>

#include "base/strings/utf_string_conversions.h"
#include "fiber/browser/find_bar/fiber_find_bar.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"

namespace fiber {

OverlayFindBar::OverlayFindBar(base::WeakPtr<UiOverlay> overlay)
    : overlay_(std::move(overlay)) {
  overlay_->SetFindBar(this);
}

OverlayFindBar::~OverlayFindBar() {
  if (overlay_) {
    overlay_->SetFindBar(nullptr);
  }
}

FiberUi* OverlayFindBar::ui() const {
  return overlay_ ? overlay_->ui() : nullptr;
}

void OverlayFindBar::HandleEvent(const FiberUiEvent& event) {
  if (!bar_) {
    return;
  }
  if (event.kind == FIBER_UI_CLOSE_FIND) {
    bar_->Close();
    return;
  }
  if (event.index) {
    bar_->FindNext(/*forward=*/event.index > 0);
    return;
  }
  // What an input method is composing isn't what the user is looking for yet.
  if (event.composing) {
    return;
  }
  selection_ = gfx::Range(event.selection_start, event.selection_end);
  std::u16string text = base::UTF8ToUTF16(event.text);
  if (text != text_) {
    text_ = std::move(text);
    bar_->OnTextChanged(text_);
  }
}

void OverlayFindBar::UpdateFocus() {
  const bool has_focus = HasFocus();
  if (std::exchange(had_focus_, has_focus) != has_focus && bar_) {
    bar_->OnFocusChanged(has_focus);
  }
}

void OverlayFindBar::SetBar(FiberFindBar* bar) {
  bar_ = bar;
}

void OverlayFindBar::Show(bool animate, bool focus) {
  is_shown_ = true;
  if (!ui()) {
    return;
  }
  Lib()->fiber_ui_show_find(ui(), true);
  if (focus) {
    TakeKeyboard(/*select_all=*/false);
  }
}

void OverlayFindBar::Hide(bool animate) {
  is_shown_ = false;
  if (ui()) {
    Lib()->fiber_ui_show_find(ui(), false);
  }
}

void OverlayFindBar::FocusAndSelectAll() {
  if (ui()) {
    TakeKeyboard(/*select_all=*/true);
  }
}

void OverlayFindBar::TakeKeyboard(bool select_all) {
  overlay_->Close();
  Lib()->fiber_ui_focus_find(ui(), select_all);
  overlay_->TakeFocus();
}

void OverlayFindBar::SetText(const std::u16string& text,
                             const gfx::Range& selection) {
  text_ = text;
  selection_ = selection;
  if (ui()) {
    Lib()->fiber_ui_set_find_text(ui(), base::UTF16ToUTF8(text).c_str(),
                                  selection.start(), selection.end());
  }
}

void OverlayFindBar::SetMatches(int count, int active_match) {
  if (ui()) {
    Lib()->fiber_ui_set_matches(ui(), count, active_match);
  }
}

std::u16string OverlayFindBar::GetText() const {
  return text_;
}

gfx::Range OverlayFindBar::GetSelection() const {
  return selection_;
}

bool OverlayFindBar::HasFocus() const {
  return ui() && Lib()->fiber_ui_finds(ui());
}

}  // namespace fiber
