#include "fiber/browser/overlay/overlay_omnibox.h"

#include <cstdlib>
#include <utility>

#include "base/strings/utf_string_conversions.h"
#include "components/omnibox/browser/searchbox_utils.h"
#include "fiber/browser/omnibox/fiber_omnibox_view.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/overlay/ui_pixels.h"
#include "ui/base/window_open_disposition_utils.h"

namespace fiber {

namespace {

// The parts of a suggestion that can be selected, as FIBER_UI_ROW on.
int ToUiPart(const OmniboxPopupSelection& selection) {
  switch (selection.state) {
    case OmniboxPopupSelection::LineState::kKeywordMode:
      return FIBER_UI_KEYWORD;
    case OmniboxPopupSelection::LineState::kFocusedButtonAction:
      return FIBER_UI_ACTION + static_cast<int>(selection.action_index);
    case OmniboxPopupSelection::LineState::kFocusedButtonRemoveSuggestion:
      return FIBER_UI_REMOVE;
    default:
      return FIBER_UI_ROW;
  }
}

OmniboxPopupSelection FromUiPart(size_t line, int part) {
  using LineState = OmniboxPopupSelection::LineState;
  if (part >= FIBER_UI_ACTION) {
    return OmniboxPopupSelection(line, LineState::kFocusedButtonAction,
                                 part - FIBER_UI_ACTION);
  }
  return OmniboxPopupSelection(line, part == FIBER_UI_KEYWORD
                                         ? LineState::kKeywordMode
                                         : LineState::kNormal);
}

// Whether opening it opens a page, which the omnibar closes for. The rest
// change the suggestions.
bool OpensSomething(const OmniboxPopupSelection& selection) {
  const int part = ToUiPart(selection);
  return part != FIBER_UI_KEYWORD && part != FIBER_UI_REMOVE;
}

// What FiberUiSuggestion points to.
struct SuggestionData {
  std::string contents;
  std::string detail;
  std::string header;
  std::string keyword;
  std::vector<FiberUiTextRun> contents_runs;
  std::vector<FiberUiTextRun> detail_runs;
  std::vector<std::string> actions;
  std::vector<const char*> action_pointers;
  UiPixels favicon;
};

std::vector<FiberUiTextRun> ToRuns(const std::vector<TextRun>& runs) {
  std::vector<FiberUiTextRun> result;
  for (const TextRun& run : runs) {
    result.push_back({static_cast<uint32_t>(run.range.start()),
                      static_cast<uint32_t>(run.range.end()), run.style});
  }
  return result;
}

}  // namespace

OverlayOmnibox::OverlayOmnibox(base::WeakPtr<UiOverlay> overlay)
    : overlay_(std::move(overlay)) {
  overlay_->SetOmnibox(this);
}

OverlayOmnibox::~OverlayOmnibox() {
  if (overlay_) {
    overlay_->SetOmnibox(nullptr);
  }
}

FiberUi* OverlayOmnibox::ui() const {
  return overlay_ ? overlay_->ui() : nullptr;
}

void OverlayOmnibox::Send() {
  SetText(text_, selection_);
  SetKeywordLabel(keyword_label_);
  SetSuggestions(std::vector<Suggestion>(suggestions_));
  SetSelection(selected_);
}

void OverlayOmnibox::HandleEvent(const FiberUiEvent& event) {
  if (!view_) {
    return;
  }
  switch (event.kind) {
    case FIBER_UI_TEXT:
      text_ = base::UTF8ToUTF16(event.text);
      selection_ = gfx::Range(event.selection_start, event.selection_end);
      view_->OnTextChanged(std::u16string(text_), selection_, event.composing);
      break;
    case FIBER_UI_MOVE:
      view_->OnUpOrDownPressed(/*down=*/event.index > 0,
                               /*page=*/std::abs(event.index) > 1);
      break;
    case FIBER_UI_TAB:
      view_->OnTabPressed(/*shift=*/event.index < 0);
      break;
    case FIBER_UI_OPEN: {
      const bool opens = OpensSomething(selected_);
      view_->OpenCurrentSelection(
          searchbox::ComputeOpenDispositionFromModifiersAndLogToUma(
              event.index & FIBER_UI_SHIFT, event.index & FIBER_UI_CONTROL,
              event.index & FIBER_UI_ALT,
              /*meta=*/event.index & FIBER_UI_COMMAND));
      if (opens && overlay_) {
        overlay_->Close();
      }
      break;
    }
    case FIBER_UI_OPEN_AT: {
      const OmniboxPopupSelection selection =
          FromUiPart(event.index, event.tab);
      view_->OpenSelection(
          selection, ui::DispositionFromEventFlags(overlay_->click_flags()));
      if (OpensSomething(selection) && overlay_) {
        overlay_->Close();
      }
      break;
    }
    case FIBER_UI_CLEAR_KEYWORD:
      view_->ClearKeyword();
      break;
    case FIBER_UI_REMOVE_SUGGESTION:
      view_->RemoveSuggestion(event.index);
      break;
  }
}

void OverlayOmnibox::OnOpened() {
  if (view_) {
    view_->OnFocus();
  }
}

void OverlayOmnibox::OnClosed() {
  if (view_) {
    view_->OnBlur();
  }
}

void OverlayOmnibox::SetView(FiberOmniboxView* view) {
  view_ = view;
}

void OverlayOmnibox::Focus(bool user_initiated) {
  if (!overlay_) {
    return;
  }
  if (!overlay_->ShowsOmnibar()) {
    overlay_->ShowOmnibar(user_initiated);
  } else if (view_ && user_initiated) {
    view_->SelectAll(/*reversed=*/false);
  }
}

void OverlayOmnibox::SetText(const std::u16string& text,
                             const gfx::Range& selection) {
  text_ = text;
  selection_ = selection;
  if (ui()) {
    Lib()->fiber_ui_set_text(ui(), base::UTF16ToUTF8(text_).c_str(),
                             selection_.start(), selection_.end());
  }
}

void OverlayOmnibox::SetKeywordLabel(const std::u16string& label) {
  keyword_label_ = label;
  if (ui()) {
    Lib()->fiber_ui_set_keyword(ui(), base::UTF16ToUTF8(label).c_str());
  }
}

void OverlayOmnibox::SetSuggestions(
    const std::vector<Suggestion>& suggestions) {
  suggestions_ = suggestions;
  if (!ui()) {
    return;
  }
  std::vector<SuggestionData> data(suggestions_.size());
  std::vector<FiberUiSuggestion> list;
  for (size_t i = 0; i < suggestions_.size(); ++i) {
    const Suggestion& suggestion = suggestions_[i];
    SuggestionData& strings = data[i];
    strings.contents = base::UTF16ToUTF8(suggestion.contents);
    strings.detail = base::UTF16ToUTF8(suggestion.detail);
    strings.header = base::UTF16ToUTF8(suggestion.header);
    strings.keyword = base::UTF16ToUTF8(suggestion.keyword_label);
    strings.contents_runs = ToRuns(suggestion.contents_runs);
    strings.detail_runs = ToRuns(suggestion.detail_runs);
    strings.favicon = CopyPixels(suggestion.favicon, overlay_->scale());
    for (const std::u16string& title : suggestion.action_titles) {
      strings.actions.push_back(base::UTF16ToUTF8(title));
    }
    for (const std::string& title : strings.actions) {
      strings.action_pointers.push_back(title.c_str());
    }
    list.push_back({
        .kind = static_cast<int>(suggestion.kind),
        .contents = strings.contents.c_str(),
        .detail = strings.detail.c_str(),
        .header = strings.header.c_str(),
        .keyword = strings.keyword.c_str(),
        .contents_runs = strings.contents_runs.data(),
        .contents_run_count = strings.contents_runs.size(),
        .detail_runs = strings.detail_runs.data(),
        .detail_run_count = strings.detail_runs.size(),
        .actions = strings.action_pointers.data(),
        .action_count = strings.action_pointers.size(),
        .favicon = strings.favicon.bgra.data(),
        .favicon_size = strings.favicon.size,
        .removable = suggestion.removable,
        .hidden = suggestion.hidden,
    });
  }
  Lib()->fiber_ui_set_suggestions(ui(), list.data(), list.size());
}

void OverlayOmnibox::SetSelection(const OmniboxPopupSelection& selection) {
  selected_ = selection;
  if (ui()) {
    Lib()->fiber_ui_set_selected(
        ui(),
        selection.line == OmniboxPopupSelection::kNoMatch
            ? -1
            : static_cast<int>(selection.line),
        ToUiPart(selection));
  }
}

}  // namespace fiber
