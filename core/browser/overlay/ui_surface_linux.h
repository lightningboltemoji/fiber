#ifndef FIBER_BROWSER_OVERLAY_UI_SURFACE_LINUX_H_
#define FIBER_BROWSER_OVERLAY_UI_SURFACE_LINUX_H_

#include <memory>
#include <optional>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/raw_ref.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "base/time/time.h"
#include "components/viz/common/gpu/context_lost_observer.h"
#include "components/viz/common/gpu/raster_context_provider.h"
#include "fiber/browser/overlay/ui_surface.h"
#include "ui/aura/client/focus_change_observer.h"
#include "ui/base/cursor/cursor.h"
#include "ui/compositor/compositor_animation_observer.h"
#include "ui/events/event_handler.h"

namespace aura {
class Window;
}

namespace gpu {
class ClientSharedImage;
struct SyncToken;
}  // namespace gpu

namespace ui {
class LayerSolidColor;
class LayerWithExternalTexture;
}  // namespace ui

namespace views {
class View;
}

namespace fiber {

class OverlayAccessibility;
class OverlayTextInput;

// Composites the UI's buffers with the window's pages, which are blurred under
// its panels.
class UiSurfaceLinux : public UiSurface,
                       public ui::EventHandler,
                       public ui::CompositorAnimationObserver,
                       public viz::ContextLostObserver,
                       public aura::client::FocusChangeObserver {
 public:
  // `contents` has the pages in it.
  UiSurfaceLinux(UiOverlay& overlay, views::View* contents);
  UiSurfaceLinux(const UiSurfaceLinux&) = delete;
  UiSurfaceLinux& operator=(const UiSurfaceLinux&) = delete;
  ~UiSurfaceLinux() override;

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
  void Beep() override {}
  void StackAtTop() override;
  void ReturnFromQuit() override {}
  void AddPage(gfx::NativeView page) override;
  void RemovePage(gfx::NativeView page) override;
  void PlacePage(gfx::NativeView page,
                 const FiberUiPanel& panel,
                 bool shows) override;
  bool HasFocus(gfx::NativeView page) const override;

 private:
  class BlurPool;
  struct Buffer {
    scoped_refptr<gpu::ClientSharedImage> image;
    bool in_use = false;
  };

  void ShowBuffer(size_t index);
  void ReleaseBuffer(int generation,
                     size_t index,
                     const gpu::SyncToken& sync_token,
                     bool is_lost);
  // Fits the blur to the panels, and around the tabs.
  void PlacePanels();
  // What it is for that window to have the focus.
  Focus FocusFor(const aura::Window* window) const;
  bool IsOverPage(const aura::Window* window) const;

  // ui::EventHandler:
  void OnMouseEvent(ui::MouseEvent* event) override;
  void OnScrollEvent(ui::ScrollEvent* event) override;
  void OnKeyEvent(ui::KeyEvent* event) override;

  // viz::ContextLostObserver:
  void OnContextLost() override;

  // ui::CompositorAnimationObserver:
  void OnAnimationStep(base::TimeTicks timestamp) override;
  void OnCompositingShuttingDown(ui::Compositor* compositor) override;

  // aura::client::FocusChangeObserver:
  void OnWindowFocused(aura::Window* gained, aura::Window* lost) override;

  const raw_ref<UiOverlay> overlay_;
  // The window with the pages in it. As a child of the root window instead,
  // this would be activated in its place.
  const raw_ptr<aura::Window> parent_;
  // Has the focus while the UI does, and shows the layers.
  std::unique_ptr<aura::Window> window_;
  // The extensions' pages, over it.
  std::vector<raw_ptr<aura::Window>> pages_;
  // The page's, while the UI's shows.
  std::optional<ui::Cursor> page_cursor_;

  std::unique_ptr<OverlayAccessibility> accessibility_;
  const std::unique_ptr<OverlayTextInput> text_input_;

  std::unique_ptr<BlurPool> blur_pool_;
  // One for each panel, and maybe more, hidden, from when there were more.
  std::vector<std::unique_ptr<ui::LayerSolidColor>> blurs_;
  std::unique_ptr<ui::LayerWithExternalTexture> texture_;
  // The buffers'.
  gfx::Size size_;
  // What `buffers_` were shared through, which goes with the GPU process.
  scoped_refptr<viz::RasterContextProvider> context_;
  std::vector<Buffer> buffers_;
  // Which allocation `buffers_` is, since a released buffer may be older.
  int generation_ = 0;
  bool running_ = false;
  bool is_key_repeating_ = false;
  bool is_control_down_ = false;
  base::TimeTicks frame_time_;

  base::WeakPtrFactory<UiSurfaceLinux> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OVERLAY_UI_SURFACE_LINUX_H_
