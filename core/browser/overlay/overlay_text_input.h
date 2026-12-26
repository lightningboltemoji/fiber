#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_TEXT_INPUT_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_TEXT_INPUT_H_

#include <optional>
#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/raw_ref.h"
#include "base/memory/weak_ptr.h"
#include "ui/base/ime/text_input_client.h"

namespace aura {
class Window;
}

namespace ui {
class KeyEvent;
}

namespace fiber {

class UiOverlay;

// The text field with the focus in a UiOverlay, which owns this, for the input
// method and the clipboard.
class OverlayTextInput : public ui::TextInputClient {
 public:
  // `parent` is the window that the overlay is over.
  OverlayTextInput(UiOverlay& overlay, aura::Window* parent);
  OverlayTextInput(const OverlayTextInput&) = delete;
  OverlayTextInput& operator=(const OverlayTextInput&) = delete;
  ~OverlayTextInput() override;

  // Has the input method follow whether there's a field.
  void Update();

 private:
  // ui::TextInputClient:
  base::WeakPtr<ui::TextInputClient> AsWeakPtr() override;
  void SetCompositionText(const ui::CompositionText& composition) override;
  size_t ConfirmCompositionText(bool keep_selection) override;
  void ClearCompositionText() override;
  void InsertText(const std::u16string& text,
                  InsertTextCursorBehavior cursor_behavior) override;
  void InsertChar(const ui::KeyEvent& event) override;
  ui::TextInputType GetTextInputType() const override;
  ui::TextInputMode GetTextInputMode() const override;
  base::i18n::TextDirection GetTextDirection() const override;
  int GetTextInputFlags() const override;
  bool CanComposeInline() const override;
  gfx::Rect GetCaretBounds() const override;
  gfx::Rect GetSelectionBoundingBox() const override;
  bool GetCompositionCharacterBounds(size_t index,
                                     gfx::Rect* rect) const override;
  bool HasCompositionText() const override;
  FocusReason GetFocusReason() const override;
  bool GetTextRange(gfx::Range* range) const override;
  bool GetCompositionTextRange(gfx::Range* range) const override;
  bool GetEditableSelectionRange(gfx::Range* range) const override;
  bool SetEditableSelectionRange(const gfx::Range& range) override;
  bool GetTextFromRange(const gfx::Range& range,
                        std::u16string* text) const override;
  void OnInputMethodChanged() override;
  bool ChangeTextDirectionAndLayoutAlignment(
      base::i18n::TextDirection direction) override;
  void ExtendSelectionAndDelete(size_t before, size_t after) override;
  void EnsureCaretNotInRect(const gfx::Rect& rect) override;
  bool IsTextEditCommandEnabled(ui::TextEditCommand command) const override;
  void SetTextEditCommandForNextKeyEvent(ui::TextEditCommand command) override;
  ukm::SourceId GetClientSourceForMetrics() const override;
  bool ShouldDoLearning() override;
  bool SetCompositionFromExistingText(
      const gfx::Range& range,
      const std::vector<ui::ImeTextSpan>& ui_ime_text_spans) override;
  void GetActiveTextInputControlLayoutBounds(
      std::optional<gfx::Rect>* control_bounds,
      std::optional<gfx::Rect>* selection_bounds) override;

  const raw_ref<UiOverlay> overlay_;
  const raw_ptr<aura::Window> parent_;
  std::u16string composition_;
  // What the input method was last told of.
  ui::TextInputType type_ = ui::TEXT_INPUT_TYPE_NONE;

  base::WeakPtrFactory<OverlayTextInput> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_TEXT_INPUT_H_
