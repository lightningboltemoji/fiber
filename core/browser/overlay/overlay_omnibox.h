#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_OMNIBOX_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_OMNIBOX_H_

#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "components/omnibox/browser/omnibox_popup_selection.h"
#include "fiber/browser/omnibox/omnibox_ui.h"
#include "ui/gfx/range/range.h"

struct FiberUi;
struct FiberUiEvent;

namespace fiber {

class UiOverlay;

// The omnibar in a UiOverlay, which it may outlive.
class OverlayOmnibox : public OmniboxUI {
 public:
  explicit OverlayOmnibox(base::WeakPtr<UiOverlay> overlay);
  OverlayOmnibox(const OverlayOmnibox&) = delete;
  OverlayOmnibox& operator=(const OverlayOmnibox&) = delete;
  ~OverlayOmnibox() override;

  // To a UI that's new.
  void Send();
  // Those of FiberUiEvent before FIBER_UI_SELECT_TAB, and
  // FIBER_UI_REMOVE_SUGGESTION.
  void HandleEvent(const FiberUiEvent& event);
  void OnOpened();
  void OnClosed();

  // OmniboxUI:
  void SetView(FiberOmniboxView* view) override;
  void Focus(bool user_initiated) override;
  void SetText(const std::u16string& text,
               const gfx::Range& selection) override;
  void SetKeywordLabel(const std::u16string& label) override;
  void SetSuggestions(const std::vector<Suggestion>& suggestions) override;
  void SetSelection(const OmniboxPopupSelection& selection) override;

 private:
  // Null until there's a UI, and once it's gone.
  FiberUi* ui() const;

  const base::WeakPtr<UiOverlay> overlay_;
  raw_ptr<FiberOmniboxView> view_ = nullptr;
  std::u16string text_;
  gfx::Range selection_;
  std::u16string keyword_label_;
  std::vector<Suggestion> suggestions_;
  OmniboxPopupSelection selected_{OmniboxPopupSelection::kNoMatch};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_OMNIBOX_H_
