#ifndef FIBER_BROWSER_FIND_BAR_FIND_BAR_UI_H_
#define FIBER_BROWSER_FIND_BAR_FIND_BAR_UI_H_

#include <string>

#include "ui/gfx/range/range.h"

namespace fiber {

class FiberFindBar;

// The window's find bar, as FiberFindBar drives it.
class FindBarUI {
 public:
  virtual ~FindBarUI() = default;

  // What the user does in it goes to `bar`, which owns this, or nowhere.
  virtual void SetBar(FiberFindBar* bar) = 0;
  // If `focus`, it takes the keyboard, and what else had it closes.
  virtual void Show(bool animate, bool focus) = 0;
  // The keyboard has been moved off it first.
  virtual void Hide(bool animate) = 0;
  virtual void FocusAndSelectAll() = 0;
  // What an input method is composing stays until it's done.
  virtual void SetText(const std::u16string& text,
                       const gfx::Range& selection) = 0;
  // `count` is -1 while there's nothing to count, or until counted.
  // `active_match` is the current match, from 1, or 0 if there's none yet.
  virtual void SetMatches(int count, int active_match) = 0;
  virtual std::u16string GetText() const = 0;
  virtual gfx::Range GetSelection() const = 0;
  virtual bool HasFocus() const = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_FIND_BAR_FIND_BAR_UI_H_
