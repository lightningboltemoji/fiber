#include "fiber/browser/overlay/overlay_text_input.h"

#include <utility>

#include "fiber/browser/overlay/ui_overlay.h"
#include "services/metrics/public/cpp/ukm_source_id.h"
#include "ui/aura/window.h"
#include "ui/aura/window_tree_host.h"
#include "ui/base/ime/composition_text.h"
#include "ui/base/ime/input_method.h"
#include "ui/base/ime/text_input_flags.h"
#include "ui/events/event.h"
#include "ui/gfx/geometry/rect.h"

namespace fiber {

OverlayTextInput::OverlayTextInput(UiOverlay& overlay, aura::Window* parent)
    : overlay_(overlay), parent_(parent) {}

OverlayTextInput::~OverlayTextInput() = default;

void OverlayTextInput::Update() {
  if (std::exchange(type_, GetTextInputType()) != type_) {
    parent_->GetHost()->GetInputMethod()->OnTextInputTypeChanged(this);
  }
}

base::WeakPtr<ui::TextInputClient> OverlayTextInput::AsWeakPtr() {
  return weak_factory_.GetWeakPtr();
}

void OverlayTextInput::SetCompositionText(
    const ui::CompositionText& composition) {
  composition_ = composition.text;
  overlay_->Compose(composition_, composition.selection);
}

size_t OverlayTextInput::ConfirmCompositionText(bool keep_selection) {
  const size_t length = composition_.size();
  if (length) {
    InsertText(std::u16string(composition_),
               InsertTextCursorBehavior::kMoveCursorAfterText);
  }
  return length;
}

void OverlayTextInput::ClearCompositionText() {
  if (HasCompositionText()) {
    InsertText(u"", InsertTextCursorBehavior::kMoveCursorAfterText);
  }
}

void OverlayTextInput::InsertText(const std::u16string& text,
                                  InsertTextCursorBehavior cursor_behavior) {
  composition_.clear();
  overlay_->InsertText(text);
}

gfx::Rect OverlayTextInput::GetCaretBounds() const {
  const std::optional<gfx::Rect> caret = overlay_->GetCaret();
  return caret ? *caret + parent_->GetBoundsInScreen().OffsetFromOrigin()
               : gfx::Rect();
}

bool OverlayTextInput::HasCompositionText() const {
  return !composition_.empty();
}

bool OverlayTextInput::CanComposeInline() const {
  return true;
}

ui::TextInputType OverlayTextInput::GetTextInputType() const {
  switch (overlay_->GetField()) {
    case UiOverlay::Field::kNone:
      return ui::TEXT_INPUT_TYPE_NONE;
    case UiOverlay::Field::kText:
      return ui::TEXT_INPUT_TYPE_TEXT;
    case UiOverlay::Field::kAddress:
      return ui::TEXT_INPUT_TYPE_URL;
    case UiOverlay::Field::kPassword:
      return ui::TEXT_INPUT_TYPE_PASSWORD;
  }
}

ui::TextInputMode OverlayTextInput::GetTextInputMode() const {
  return ui::TEXT_INPUT_MODE_DEFAULT;
}

base::i18n::TextDirection OverlayTextInput::GetTextDirection() const {
  return base::i18n::UNKNOWN_DIRECTION;
}

int OverlayTextInput::GetTextInputFlags() const {
  return ui::TEXT_INPUT_FLAG_AUTOCOMPLETE_OFF;
}

// An input method can edit only what it's composing, so the rest is left out.

void OverlayTextInput::InsertChar(const ui::KeyEvent& event) {}

gfx::Rect OverlayTextInput::GetSelectionBoundingBox() const {
  return gfx::Rect();
}

bool OverlayTextInput::GetCompositionCharacterBounds(size_t index,
                                                     gfx::Rect* rect) const {
  return false;
}

ui::TextInputClient::FocusReason OverlayTextInput::GetFocusReason() const {
  return FOCUS_REASON_OTHER;
}

bool OverlayTextInput::GetTextRange(gfx::Range* range) const {
  return false;
}

bool OverlayTextInput::GetCompositionTextRange(gfx::Range* range) const {
  return false;
}

bool OverlayTextInput::GetEditableSelectionRange(gfx::Range* range) const {
  return false;
}

bool OverlayTextInput::SetEditableSelectionRange(const gfx::Range& range) {
  return false;
}

bool OverlayTextInput::GetTextFromRange(const gfx::Range& range,
                                        std::u16string* text) const {
  return false;
}

void OverlayTextInput::OnInputMethodChanged() {}

bool OverlayTextInput::ChangeTextDirectionAndLayoutAlignment(
    base::i18n::TextDirection direction) {
  return false;
}

void OverlayTextInput::ExtendSelectionAndDelete(size_t before, size_t after) {}

void OverlayTextInput::EnsureCaretNotInRect(const gfx::Rect& rect) {}

bool OverlayTextInput::IsTextEditCommandEnabled(
    ui::TextEditCommand command) const {
  return false;
}

void OverlayTextInput::SetTextEditCommandForNextKeyEvent(
    ui::TextEditCommand command) {}

ukm::SourceId OverlayTextInput::GetClientSourceForMetrics() const {
  return ukm::kInvalidSourceId;
}

bool OverlayTextInput::ShouldDoLearning() {
  return false;
}

bool OverlayTextInput::SetCompositionFromExistingText(
    const gfx::Range& range,
    const std::vector<ui::ImeTextSpan>& ui_ime_text_spans) {
  return false;
}

void OverlayTextInput::GetActiveTextInputControlLayoutBounds(
    std::optional<gfx::Rect>* control_bounds,
    std::optional<gfx::Rect>* selection_bounds) {}

}  // namespace fiber
