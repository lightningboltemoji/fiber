#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_TAB_INDEX_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_TAB_INDEX_H_

#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "fiber/browser/palette/tab_index.h"

struct FiberIndex;
struct FiberUi;

namespace fiber {

class UiOverlay;

// The index that the command palettes in a profile's UiOverlays search.
class OverlayTabIndex : public TabIndex {
 public:
  OverlayTabIndex();
  OverlayTabIndex(const OverlayTabIndex&) = delete;
  OverlayTabIndex& operator=(const OverlayTabIndex&) = delete;
  ~OverlayTabIndex() override;

  // Has it told of changes.
  void AddOverlay(base::WeakPtr<UiOverlay> overlay);
  void SendTo(FiberUi* ui);

  // TabIndex:
  void SetTabs(const std::vector<tabs::TabInterface*>& tabs) override;
  void SetPageText(int32_t tab_id, const std::string& text) override;
  void SetRestorables(const std::vector<Restorable>& restorables) override;

 private:
  void DidChange(bool is_text);

  // Null if the UI couldn't be loaded.
  raw_ptr<FiberIndex> index_ = nullptr;
  std::vector<base::WeakPtr<UiOverlay>> overlays_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_TAB_INDEX_H_
