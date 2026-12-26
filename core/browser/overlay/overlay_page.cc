#include "fiber/browser/overlay/overlay_page.h"

#include <utility>

#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/overlay/ui_surface.h"

namespace fiber {

OverlayPage::OverlayPage(base::WeakPtr<UiOverlay> overlay)
    : overlay_(std::move(overlay)) {
  if (overlay_) {
    overlay_->AddPage(this);
  }
}

OverlayPage::~OverlayPage() {
  SetPage(gfx::NativeView());
  if (overlay_) {
    overlay_->RemovePage(this);
  }
}

bool OverlayPage::HasFocus() const {
  return overlay_ && page_ && overlay_->surface().HasFocus(page_);
}

void OverlayPage::SetPage(gfx::NativeView page) {
  if (page == page_ || !overlay_) {
    return;
  }
  if (page_) {
    const bool had_focus = HasFocus();
    overlay_->surface().RemovePage(page_);
    if (had_focus) {
      overlay_->TakeFocusBack();
    }
  }
  page_ = page;
  if (page_) {
    overlay_->surface().AddPage(page_);
  }
}

void OverlayPage::PlaceAt(const FiberUiPanel& panel, bool shows) {
  if (page_) {
    overlay_->surface().PlacePage(page_, panel, shows);
  }
}

}  // namespace fiber
