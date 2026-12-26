#ifndef FIBER_BROWSER_PALETTE_TAB_INDEX_H_
#define FIBER_BROWSER_PALETTE_TAB_INDEX_H_

#include <stddef.h>
#include <stdint.h>

#include <memory>
#include <string>
#include <vector>

#include "base/time/time.h"

namespace tabs {
class TabInterface;
}

namespace fiber {

// A window the user closed, or an earlier session, which the command palette
// can bring back.
struct Restorable {
  enum class Kind { kWindow, kSession };
  struct Page {
    std::u16string title;
    // As DisplayURL() has it.
    std::u16string url;
  };

  Restorable();
  Restorable(const Restorable&);
  Restorable& operator=(const Restorable&);
  Restorable(Restorable&&);
  Restorable& operator=(Restorable&&);
  ~Restorable();

  std::string id;
  Kind kind = Kind::kWindow;
  // When it closed or ended.
  base::Time date;
  size_t window_count = 1;
  std::vector<Page> pages;
};

// The UI's index of a profile's tabs, which the command palettes of its
// windows search.
class TabIndex {
 public:
  static std::unique_ptr<TabIndex> Create();

  virtual ~TabIndex() = default;

  virtual void SetTabs(const std::vector<tabs::TabInterface*>& tabs) = 0;
  // Of the page in tab `tab_id`. Empty once the tab has left it.
  virtual void SetPageText(int32_t tab_id, const std::string& text) = 0;
  // Most recent first.
  virtual void SetRestorables(const std::vector<Restorable>& restorables) = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_PALETTE_TAB_INDEX_H_
