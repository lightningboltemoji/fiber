#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_PAGE_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_PAGE_H_

#include "base/memory/weak_ptr.h"
#include "fiber/frontend/fiber_ui.h"
#include "ui/gfx/native_ui_types.h"

namespace fiber {

class UiOverlay;

// An extension's page over the UI in a UiOverlay, which it may outlive, in the
// glass that the UI draws for it.
class OverlayPage {
 public:
  explicit OverlayPage(base::WeakPtr<UiOverlay> overlay);
  OverlayPage(const OverlayPage&) = delete;
  OverlayPage& operator=(const OverlayPage&) = delete;
  virtual ~OverlayPage();

  bool HasFocus() const;

  // Puts it where the UI last drew the glass for it.
  virtual void Place() = 0;
  virtual void OnFocusChanged(bool has_focus) {}

 protected:
  UiOverlay* overlay() const { return overlay_.get(); }
  // In the window, but not shown yet. Null takes it out.
  void SetPage(gfx::NativeView page);
  void PlaceAt(const FiberUiPanel& panel, bool shows);

 private:
  const base::WeakPtr<UiOverlay> overlay_;
  gfx::NativeView page_ = gfx::NativeView();
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_PAGE_H_
