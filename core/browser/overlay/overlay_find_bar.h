#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_FIND_BAR_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_FIND_BAR_H_

#include <string>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "fiber/browser/find_bar/find_bar_ui.h"
#include "ui/gfx/range/range.h"

struct FiberUi;
struct FiberUiEvent;

namespace fiber {

class UiOverlay;

// The find bar in a UiOverlay, which it may outlive.
class OverlayFindBar : public FindBarUI {
 public:
  explicit OverlayFindBar(base::WeakPtr<UiOverlay> overlay);
  OverlayFindBar(const OverlayFindBar&) = delete;
  OverlayFindBar& operator=(const OverlayFindBar&) = delete;
  ~OverlayFindBar() override;

  bool is_shown() const { return is_shown_; }

  // FIBER_UI_FIND and FIBER_UI_CLOSE_FIND.
  void HandleEvent(const FiberUiEvent& event);
  // Tells the browser if the field has taken the keyboard or given it up.
  void UpdateFocus();

  // FindBarUI:
  void SetBar(FiberFindBar* bar) override;
  void Show(bool animate, bool focus) override;
  void Hide(bool animate) override;
  void FocusAndSelectAll() override;
  void SetText(const std::u16string& text,
               const gfx::Range& selection) override;
  void SetMatches(int count, int active_match) override;
  std::u16string GetText() const override;
  gfx::Range GetSelection() const override;
  bool HasFocus() const override;

 private:
  // Null until there's a UI, and once it's gone.
  FiberUi* ui() const;
  void TakeKeyboard(bool select_all);

  const base::WeakPtr<UiOverlay> overlay_;
  raw_ptr<FiberFindBar> bar_ = nullptr;
  bool is_shown_ = false;
  bool had_focus_ = false;
  // The field's.
  std::u16string text_;
  gfx::Range selection_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_FIND_BAR_H_
