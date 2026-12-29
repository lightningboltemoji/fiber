#ifndef FIBER_BROWSER_OVERLAY_OVERLAY_EXTENSIONS_H_
#define FIBER_BROWSER_OVERLAY_OVERLAY_EXTENSIONS_H_

#include <memory>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "fiber/browser/extensions/extensions_ui.h"
#include "fiber/browser/overlay/overlay_page.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

struct FiberUiEvent;

namespace fiber {

class UiOverlay;

class OverlayPopup : public ExtensionPopupUI, public OverlayPage {
 public:
  OverlayPopup(base::WeakPtr<UiOverlay> overlay,
               const std::string& extension_id,
               gfx::NativeView page,
               base::OnceClosure closed);
  OverlayPopup(const OverlayPopup&) = delete;
  OverlayPopup& operator=(const OverlayPopup&) = delete;
  ~OverlayPopup() override;

  const std::string& extension_id() const { return extension_id_; }
  // Has its owner close it, as when the user presses something else.
  void CloseByUser();

  // OverlayPage:
  void Place() override;

  // ExtensionPopupUI:
  void SetContentSize(const gfx::Size& size) override;
  void Show() override;

 private:
  void Send();

  const std::string extension_id_;
  const gfx::NativeView page_;
  base::OnceClosure closed_;
  gfx::Size size_;
  bool is_shown_ = false;
};

// The extensions in a UiOverlay, which it may outlive.
class OverlayExtensions : public ExtensionsUI {
 public:
  explicit OverlayExtensions(base::WeakPtr<UiOverlay> overlay);
  OverlayExtensions(const OverlayExtensions&) = delete;
  OverlayExtensions& operator=(const OverlayExtensions&) = delete;
  ~OverlayExtensions() override;

  // FIBER_UI_RUN_EXTENSION to FIBER_UI_MANAGE_EXTENSIONS.
  void HandleEvent(const FiberUiEvent& event);
  // Gives the UI the extensions, once there is one.
  void Send();

  // ExtensionsUI:
  void SetToolbar(FiberExtensionsToolbar* toolbar) override;
  void SetExtensions(const std::vector<ExtensionState>& extensions,
                     const std::vector<std::string>& pinned_ids) override;
  void ToggleMenu() override;
  void CloseMenu() override;
  void ShowMenuFor(const std::string& id) override;
  std::unique_ptr<ExtensionPopupUI> CreatePopup(
      const std::string& id,
      content::WebContents* page,
      base::OnceClosure closed) override;

 private:
  void ShowMenuAt(const std::string& id, const gfx::Point& in_window);

  const base::WeakPtr<UiOverlay> overlay_;
  raw_ptr<FiberExtensionsToolbar> toolbar_ = nullptr;
  std::vector<ExtensionState> extensions_;
  std::vector<std::string> pinned_ids_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_OVERLAY_EXTENSIONS_H_
