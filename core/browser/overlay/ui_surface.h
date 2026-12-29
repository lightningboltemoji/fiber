#ifndef FIBER_BROWSER_OVERLAY_UI_SURFACE_H_
#define FIBER_BROWSER_OVERLAY_UI_SURFACE_H_

#include <memory>
#include <optional>

#include "base/time/time.h"
#include "fiber/frontend/fiber_ui.h"
#include "ui/gfx/geometry/size.h"
#include "ui/gfx/geometry/vector2d.h"
#include "ui/gfx/native_ui_types.h"

namespace fiber {

class PagesView;
class UiOverlay;

// What a UiOverlay draws in, over a window's pages: shows the UI, with glass
// under its panels, and gives it the window's input before the pages.
class UiSurface {
 public:
  // What has the keyboard.
  enum class Focus {
    // The window isn't the active one.
    kNothing,
    // The window itself, which does nothing with keys, as when the page that
    // had
    // the focus is gone.
    kWindow,
    kUi,
    // An extension's page over the UI.
    kOverPage,
    kPage,
  };

  // Both outlive it.
  static std::unique_ptr<UiSurface> Create(UiOverlay& overlay,
                                           PagesView& pages);

  virtual ~UiSurface() = default;

  // Calls UiOverlay::OnFrame() for each of the display's frames.
  virtual void StartFrames() = 0;
  virtual void StopFrames() = 0;
  // When the display asked for the one that's going on.
  virtual base::TimeTicks GetFrameTime() const = 0;

  // The window's.
  virtual gfx::NativeView GetView() const = 0;
  virtual gfx::Size GetSize() const = 0;
  virtual float GetScale() const = 0;
  // In the screen.
  virtual gfx::Vector2d GetOrigin() const = 0;

  // Whether there's a GPU to show the UI with.
  virtual bool HasGpu() = 0;
  // Null without a GPU to draw with. See fiber_ui_new().
  virtual FiberUi* MakeUi(void (*changed)(void*),
                          void (*wake)(void*),
                          void* data) = 0;
  // After fiber_ui_set_size(). Returns whether the UI can draw at that size.
  virtual bool FitUi() = 0;
  virtual bool CanDraw() const = 0;
  // Draws the UI if it has changed, and shows it with what it has under it.
  virtual FiberUiFrame Draw() = 0;
  virtual void Hide() = 0;

  virtual Focus GetFocus() const = 0;
  // For the UI.
  virtual void TakeFocus() = 0;
  // Has the input method follow the UI's text field.
  virtual void UpdateTextInput() = 0;
  // Tells screen readers of the UI, if there are any.
  virtual void UpdateAccessibility() = 0;

  // One of FIBER_UI_ARROW on, or nullopt for the page's own.
  virtual void SetCursor(std::optional<int> cursor) = 0;
  virtual bool IsMouseButtonDown() const = 0;
  // Whether what's happening now is a held key pressing again.
  virtual bool IsKeyRepeating() const = 0;
  virtual bool IsControlDown() const = 0;
  // The desktop's, 0xRRGGBB, if it has one.
  virtual std::optional<uint32_t> GetAccentColor() const = 0;
  // For a key that has nothing to do, where desktops do that.
  virtual void Beep() = 0;

  // In front of the window's pages.
  virtual void StackAtTop() = 0;
  // Shows the window again if a quit had it fade out, as the quit asks
  // something first.
  virtual void ReturnFromQuit() = 0;

  // An extension's page, over the UI in the glass it drew for it.
  virtual void AddPage(gfx::NativeView page) = 0;
  virtual void RemovePage(gfx::NativeView page) = 0;
  virtual void PlacePage(gfx::NativeView page,
                         const FiberUiPanel& panel,
                         bool shows) = 0;
  virtual bool HasFocus(gfx::NativeView page) const = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_UI_SURFACE_H_
