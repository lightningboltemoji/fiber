#ifndef FIBER_BROWSER_OVERLAY_UI_SURFACE_MAC_H_
#define FIBER_BROWSER_OVERLAY_UI_SURFACE_MAC_H_

#import <AppKit/AppKit.h>

#include <memory>
#include <optional>
#include <vector>

#include "base/memory/raw_ref.h"
#include "base/timer/timer.h"
#include "fiber/browser/overlay/ui_surface.h"
#include "ui/base/cocoa/secure_password_input.h"
#include "ui/events/event_constants.h"

@class FiberUiSurfaceBridge;
@class FiberUiView;

namespace fiber {

class PagesViewMac;

// Shows the UI in a FiberUiView over the window's pages. The window tells it of
// its events and its first responder.
class UiSurfaceMac : public UiSurface {
 public:
  UiSurfaceMac(UiOverlay& overlay, PagesViewMac& pages);
  UiSurfaceMac(const UiSurfaceMac&) = delete;
  UiSurfaceMac& operator=(const UiSurfaceMac&) = delete;
  ~UiSurfaceMac() override;

  // Whether the UI used the event, which then goes nowhere else.
  bool HandleEvent(NSEvent* event);
  // Whether that's over a page over the UI.
  bool IsOverPage(NSEvent* event) const;
  // A key equivalent, before the main menu.
  bool HandleKeyEquivalent(NSEvent* event);
  // The window has a new first responder, or another window has the keyboard.
  void UpdateFocus();

  // Called by the view, through its bridge.
  UiOverlay& overlay() const { return *overlay_; }
  // Says apart whether the UI used the key, and whether nothing else may.
  ui::EventResult HandleKey(NSEvent* event);
  void TellAccessibility();

  // UiSurface:
  void StartFrames() override;
  void StopFrames() override;
  base::TimeTicks GetFrameTime() const override;
  gfx::NativeView GetView() const override;
  gfx::Size GetSize() const override;
  float GetScale() const override;
  gfx::Vector2d GetOrigin() const override;
  bool HasGpu() override;
  FiberUi* MakeUi(void (*changed)(void*),
                  void (*wake)(void*),
                  void* data) override;
  bool FitUi() override;
  bool CanDraw() const override;
  FiberUiFrame Draw() override;
  void Hide() override;
  Focus GetFocus() const override;
  void TakeFocus() override;
  void UpdateTextInput() override;
  void UpdateAccessibility() override;
  void SetCursor(std::optional<int> cursor) override;
  bool IsMouseButtonDown() const override;
  bool IsKeyRepeating() const override;
  bool IsControlDown() const override;
  std::optional<uint32_t> GetAccentColor() const override;
  void Beep() override;
  void StackAtTop() override {}
  void ReturnFromQuit() override;
  void AddPage(gfx::NativeView page) override;
  void RemovePage(gfx::NativeView page) override;
  void PlacePage(gfx::NativeView page,
                 const FiberUiPanel& panel,
                 bool shows) override;
  bool HasFocus(gfx::NativeView page) const override;

 private:
  NSWindow* window() const;
  // In front of the others there, or nil.
  NSView* OverPageAt(NSEvent* event) const;
  NSView* OverPageWithFocus() const;
  // Puts the glass and what darkens the page where the UI last drew them.
  void PlaceUnderlay();
  void FreeMemory();

  const raw_ref<UiOverlay> overlay_;
  const raw_ref<PagesViewMac> pages_;
  FiberUiSurfaceBridge* __strong bridge_;
  FiberUiView* __strong view_;
  // The extensions' pages, over it.
  std::vector<NSView * __strong> over_pages_;
  // Until its memory goes, once it has shown nothing for a while.
  base::OneShotTimer idle_timer_;
  // The one that last had the focus, though its view may be gone.
  NSView* __weak focused_page_;
  Focus focus_ = Focus::kNothing;
  // Whether a press began on an extension's page, which has it to its end.
  bool page_has_press_ = false;
  // Whether the UI's cursor shows, not one of the pages'.
  bool has_cursor_ = false;
  // Whether what coasts after fingers lift is the UI's.
  bool coasts_ = false;
  // Whether the left button's press began with Control held, as a right one's.
  bool is_control_click_ = false;
  // Keeps other apps from hearing a password typed.
  std::optional<ui::ScopedPasswordInputEnabler> secure_input_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_UI_SURFACE_MAC_H_
