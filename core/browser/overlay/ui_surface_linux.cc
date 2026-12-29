#include "fiber/browser/overlay/ui_surface_linux.h"

#include <algorithm>
#include <array>
#include <utility>

#include "base/compiler_specific.h"
#include "base/containers/span.h"
#include "base/files/scoped_file.h"
#include "base/functional/bind.h"
#include "base/logging.h"
#include "cc/paint/paint_filter.h"
#include "cc/paint/paint_flags.h"
#include "components/viz/common/resources/transferable_resource.h"
#include "content/public/browser/context_factory.h"
#include "content/public/browser/gpu_data_manager.h"
#include "fiber/browser/overlay/overlay_accessibility.h"
#include "fiber/browser/overlay/overlay_text_input.h"
#include "fiber/browser/overlay/ui_library.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/window/pages_view_linux.h"
#include "gpu/command_buffer/client/client_shared_image.h"
#include "gpu/command_buffer/client/shared_image_interface.h"
#include "gpu/command_buffer/common/shared_image_usage.h"
#include "gpu/config/gpu_info.h"
#include "ui/aura/client/cursor_client.h"
#include "ui/aura/client/focus_client.h"
#include "ui/aura/env.h"
#include "ui/aura/window.h"
#include "ui/aura/window_tree_host.h"
#include "ui/base/cursor/mojom/cursor_type.mojom-shared.h"
#include "ui/base/ime/input_method.h"
#include "ui/compositor/compositor.h"
#include "ui/compositor/layer.h"
#include "ui/compositor/layer_delegate.h"
#include "ui/compositor/layer_solid_color.h"
#include "ui/compositor/layer_textured.h"
#include "ui/compositor/layer_with_external_texture.h"
#include "ui/compositor/paint_recorder.h"
#include "ui/events/event.h"
#include "ui/gfx/canvas.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/geometry/rounded_corners_f.h"
#include "ui/gfx/geometry/size_conversions.h"
#include "ui/gfx/gpu_memory_buffer_handle.h"
#include "ui/views/view.h"
#include "ui/views/widget/widget.h"

namespace fiber {

namespace {

// One on screen, one the display compositor may still be reading, one to draw.
constexpr size_t kBuffers = 3;
constexpr float kBlurSigma = 24;
constexpr size_t kMaxPanels = 64;

// Null while there's no GPU process.
scoped_refptr<viz::RasterContextProvider> GpuContext() {
  return content::GetContextFactory()->SharedMainThreadRasterContextProvider();
}

}  // namespace

// Blurs what's under it, within a shape whose edge fades out.
class UiSurfaceLinux::BlurPool : public ui::LayerDelegate {
 public:
  explicit BlurPool(ui::Layer* parent) {
    mask_.SetFillsBoundsOpaquely(false);
    mask_.set_delegate(this);
    blur_.SetColor(SkColors::kTransparent);
    blur_.SetFillsBoundsOpaquely(false);
    blur_.SetBackgroundBlur(kBlurSigma);
    blur_.SetMaskLayer(&mask_);
    blur_.SetVisible(false);
    parent->Add(&blur_);
  }
  BlurPool(const BlurPool&) = delete;
  BlurPool& operator=(const BlurPool&) = delete;
  ~BlurPool() override { mask_.set_delegate(nullptr); }

  void Hide() { blur_.SetVisible(false); }

  void Place(const FiberUiShade& pool) {
    blur_.SetVisible(true);
    blur_.SetOpacity(pool.opacity);
    // Only as large as its edge reaches.
    gfx::RectF shape(pool.rect.x, pool.rect.y, pool.rect.width,
                     pool.rect.height);
    gfx::RectF reach = shape;
    reach.Outset(pool.blur * 1.5f);
    const gfx::Rect bounds = gfx::ToEnclosingRect(reach);
    blur_.SetBounds(bounds);
    mask_.SetBounds(gfx::Rect(bounds.size()));
    shape.Offset(-bounds.OffsetFromOrigin());
    if (shape != shape_ || pool.radius != radius_ || pool.blur != edge_) {
      shape_ = shape;
      radius_ = pool.radius;
      edge_ = pool.blur;
      mask_.SchedulePaint(gfx::Rect(bounds.size()));
    }
  }

 private:
  // ui::LayerDelegate:
  void OnPaintLayer(const ui::PaintContext& context) override {
    ui::PaintRecorder recorder(context, mask_.size());
    cc::PaintFlags flags;
    flags.setAntiAlias(true);
    flags.setColor(SkColors::kBlack);
    flags.setImageFilter(sk_make_sp<cc::BlurPaintFilter>(
        edge_ / 2, edge_ / 2, SkTileMode::kDecal, nullptr));
    recorder.canvas()->DrawRoundRect(shape_, radius_, flags);
  }
  void OnDeviceScaleFactorChanged(float old_scale, float new_scale) override {}

  // In the mask.
  gfx::RectF shape_;
  float radius_ = 0;
  float edge_ = 0;
  ui::LayerTextured mask_;
  ui::LayerSolidColor blur_;
};

// static
std::unique_ptr<UiSurface> UiSurface::Create(UiOverlay& overlay,
                                             PagesView& pages) {
  return std::make_unique<UiSurfaceLinux>(overlay,
                                          static_cast<PagesViewLinux*>(&pages));
}

UiSurfaceLinux::UiSurfaceLinux(UiOverlay& overlay, views::View* contents)
    : overlay_(overlay),
      parent_(contents->GetWidget()->GetNativeWindow()),
      window_(std::make_unique<aura::Window>(nullptr)),
      text_input_(std::make_unique<OverlayTextInput>(overlay, parent_)),
      texture_(std::make_unique<ui::LayerWithExternalTexture>()) {
  set_check_active_duration(false);
  texture_->SetFillsBoundsOpaquely(false);

  window_->set_owned_by_parent(false);
  window_->Init(ui::LAYER_NOT_DRAWN);
  window_->SetName("UiOverlay");
  // The mouse goes to the page, unless OnMouseEvent() takes it first.
  window_->SetEventTargetingPolicy(aura::EventTargetingPolicy::kNone);
  blur_pool_ = std::make_unique<BlurPool>(window_->layer());
  window_->layer()->Add(texture_.get());
  parent_->AddChild(window_.get());
  window_->Show();

  parent_->AddPreTargetHandler(this, ui::EventTarget::Priority::kSystem);
  aura::client::GetFocusClient(parent_)->AddObserver(this);
  accessibility_ = std::make_unique<OverlayAccessibility>(
      contents,
      base::BindRepeating(&UiOverlay::PressNode, overlay.GetWeakPtr()));
}

UiSurfaceLinux::~UiSurfaceLinux() {
  StopFrames();
  if (context_) {
    context_->RemoveObserver(this);
  }
  if (ui::InputMethod* input = parent_->GetHost()->GetInputMethod()) {
    input->DetachTextInputClient(text_input_.get());
  }
  if (auto* focus = aura::client::GetFocusClient(parent_)) {
    focus->RemoveObserver(this);
  }
  parent_->RemovePreTargetHandler(this);
}

void UiSurfaceLinux::StartFrames() {
  if (!running_) {
    running_ = true;
    parent_->GetHost()->compositor()->AddAnimationObserver(this);
  }
}

void UiSurfaceLinux::StopFrames() {
  if (running_) {
    running_ = false;
    parent_->GetHost()->compositor()->RemoveAnimationObserver(this);
  }
}

base::TimeTicks UiSurfaceLinux::GetFrameTime() const {
  return frame_time_;
}

void UiSurfaceLinux::OnAnimationStep(base::TimeTicks timestamp) {
  frame_time_ = timestamp;
  overlay_->OnFrame();
}

void UiSurfaceLinux::OnCompositingShuttingDown(ui::Compositor* compositor) {
  // The host no longer has it.
  if (std::exchange(running_, false)) {
    compositor->RemoveAnimationObserver(this);
  }
}

gfx::NativeView UiSurfaceLinux::GetView() const {
  return parent_;
}

gfx::Size UiSurfaceLinux::GetSize() const {
  return parent_->bounds().size();
}

float UiSurfaceLinux::GetScale() const {
  return parent_->GetHost()->device_scale_factor();
}

gfx::Vector2d UiSurfaceLinux::GetOrigin() const {
  return parent_->GetBoundsInScreen().OffsetFromOrigin();
}

bool UiSurfaceLinux::HasGpu() {
  return GpuContext() != nullptr;
}

FiberUi* UiSurfaceLinux::MakeUi(void (*changed)(void*),
                                 void (*wake)(void*),
                                 void* data) {
  // Known since HasGpu() connected to the GPU process.
  const auto gpu =
      content::GpuDataManager::GetInstance()->GetGPUInfo().active_gpu();
  const gfx::Size size = GetSize();
  return Lib()->fiber_ui_new(size.width(), size.height(), GetScale(),
                             gpu.vendor_id, gpu.device_id, changed, wake,
                             data);
}

bool UiSurfaceLinux::FitUi() {
  size_ = GetSize();
  window_->SetBounds(gfx::Rect(size_));
  texture_->SetBounds(gfx::Rect(size_));
  ++generation_;
  buffers_.clear();
  if (context_) {
    context_->RemoveObserver(this);
  }
  context_ = GpuContext();
  if (!context_) {
    return false;
  }
  context_->AddObserver(this);
  gpu::SharedImageInterface* images = context_->SharedImageInterface();
  const gfx::Size size = gfx::ScaleToRoundedSize(size_, GetScale());
  const gpu::SharedImageInfo info(
      viz::SinglePlaneFormat::kBGRA_8888, size, gfx::ColorSpace::CreateSRGB(),
      gpu::SHARED_IMAGE_USAGE_DISPLAY_READ, "FiberUi");
  for (size_t i = 0; i < kBuffers; ++i) {
    FiberUiBuffer buffer;
    if (!Lib()->fiber_ui_add_buffer(overlay_->ui(), &buffer)) {
      break;
    }
    gfx::NativePixmapHandle pixmap;
    pixmap.modifier = buffer.modifier;
    pixmap.planes.emplace_back(buffer.stride, buffer.offset,
                               uint64_t{buffer.stride} * size.height(),
                               base::ScopedFD(buffer.fd));
    auto image = images->CreateSharedImage(
        info, gfx::GpuMemoryBufferHandle(std::move(pixmap)));
    if (!image) {
      LOG(ERROR) << "fiber: Chromium can't use the buffer";
      break;
    }
    buffers_.push_back({std::move(image)});
  }
  if (buffers_.size() != kBuffers) {
    buffers_.clear();
  }
  return !buffers_.empty();
}

bool UiSurfaceLinux::CanDraw() const {
  return !buffers_.empty();
}

FiberUiFrame UiSurfaceLinux::Draw() {
  auto buffer = std::ranges::find(buffers_, false, &Buffer::in_use);
  if (buffer == buffers_.end()) {
    return FIBER_UI_WAITS;
  }
  const size_t index = buffer - buffers_.begin();
  // About one of the display's after it asked for this.
  const float rate = parent_->GetHost()->compositor()->refresh_rate();
  const base::TimeTicks shows = frame_time_ + base::Seconds(1 / rate);
  const FiberUiFrame frame = Lib()->fiber_ui_frame(
      overlay_->ui(), index, (shows - base::TimeTicks::Now()).InSecondsF());
  if (frame == FIBER_UI_DREW) {
    ShowBuffer(index);
  }
  return frame;
}

void UiSurfaceLinux::ShowBuffer(size_t index) {
  Buffer& buffer = buffers_[index];
  buffer.in_use = true;
  texture_->SetTransferableResource(
      viz::TransferableResource::Make(
          buffer.image, viz::TransferableResource::ResourceSource::kUI,
          buffer.image->creation_sync_token()),
      base::BindOnce(&UiSurfaceLinux::ReleaseBuffer, weak_factory_.GetWeakPtr(),
                     generation_, index),
      size_);
  texture_->SetVisible(true);
  texture_->SchedulePaint(gfx::Rect(size_));
  PlacePanels();
}

void UiSurfaceLinux::Hide() {
  texture_->SetVisible(false);
}

void UiSurfaceLinux::ReleaseBuffer(int generation,
                                   size_t index,
                                   const gpu::SyncToken& sync_token,
                                   bool is_lost) {
  if (generation == generation_ && index < buffers_.size()) {
    buffers_[index].in_use = false;
    buffers_[index].image->UpdateDestructionSyncToken(sync_token);
  }
}

void UiSurfaceLinux::OnContextLost() {
  context_->RemoveObserver(this);
  context_ = nullptr;
  ++generation_;
  buffers_.clear();
  // Without its buffer it would be white.
  Hide();
  overlay_->StartFrames();
}

void UiSurfaceLinux::PlacePanels() {
  FiberUiShade pool;
  if (Lib()->fiber_ui_blur_pool(overlay_->ui(), &pool)) {
    blur_pool_->Place(pool);
  } else {
    blur_pool_->Hide();
  }

  std::array<FiberUiPanel, kMaxPanels> panels;
  const size_t count =
      Lib()->fiber_ui_panels(overlay_->ui(), panels.data(), panels.size());
  while (blurs_.size() < count) {
    auto blur = std::make_unique<ui::LayerSolidColor>();
    blur->SetColor(SkColors::kTransparent);
    blur->SetFillsBoundsOpaquely(false);
    blur->SetBackgroundBlur(kBlurSigma);
    window_->layer()->Add(blur.get());
    window_->layer()->StackBelow(blur.get(), texture_.get());
    blurs_.push_back(std::move(blur));
  }
  for (size_t i = 0; i < blurs_.size(); ++i) {
    blurs_[i]->SetVisible(i < count);
    if (i < count) {
      const FiberUiPanel& panel = panels[i];
      blurs_[i]->SetBounds(gfx::ToEnclosedRect(
          gfx::RectF(panel.x, panel.y, panel.width, panel.height)));
      blurs_[i]->SetRoundedCornerRadius(gfx::RoundedCornersF(panel.radius));
      blurs_[i]->SetOpacity(panel.opacity);
    }
  }
}

bool UiSurfaceLinux::IsOverPage(const aura::Window* window) const {
  return std::ranges::any_of(
      pages_, [window](aura::Window* page) { return page->Contains(window); });
}

UiSurface::Focus UiSurfaceLinux::FocusFor(const aura::Window* window) const {
  return !window                   ? Focus::kNothing
         : window == window_.get() ? Focus::kUi
         : window == parent_       ? Focus::kWindow
         : IsOverPage(window)      ? Focus::kOverPage
                                   : Focus::kPage;
}

UiSurface::Focus UiSurfaceLinux::GetFocus() const {
  auto* client = aura::client::GetFocusClient(parent_);
  return FocusFor(client ? client->GetFocusedWindow() : nullptr);
}

void UiSurfaceLinux::TakeFocus() {
  window_->Focus();
}

void UiSurfaceLinux::OnWindowFocused(aura::Window* gained, aura::Window* lost) {
  ui::InputMethod* input = parent_->GetHost()->GetInputMethod();
  if (gained == window_.get()) {
    input->SetFocusedTextInputClient(text_input_.get());
  } else if (lost == window_.get()) {
    input->DetachTextInputClient(text_input_.get());
  }
  overlay_->OnFocusChanged(FocusFor(gained), FocusFor(lost));
}

void UiSurfaceLinux::UpdateTextInput() {
  text_input_->Update();
  if (window_->HasFocus()) {
    parent_->GetHost()->GetInputMethod()->OnCaretBoundsChanged(
        text_input_.get());
  }
}

void UiSurfaceLinux::UpdateAccessibility() {
  if (OverlayAccessibility::IsOn()) {
    const FiberUiNode* nodes;
    const size_t count = Lib()->fiber_ui_nodes(overlay_->ui(), &nodes);
    // SAFETY: There are `count` of them, until fiber_ui_nodes() is next called.
    accessibility_->Update(UNSAFE_BUFFERS(base::span(nodes, count)),
                           window_->HasFocus());
  }
}

void UiSurfaceLinux::SetCursor(std::optional<int> cursor) {
  auto* client = aura::client::GetCursorClient(window_->GetRootWindow());
  if (!client) {
    return;
  }
  if (!cursor) {
    if (page_cursor_) {
      client->SetCursor(*std::exchange(page_cursor_, std::nullopt));
    }
    return;
  }
  if (!page_cursor_) {
    page_cursor_ = client->GetCursor();
  }
  switch (*cursor) {
    case FIBER_UI_HAND:
      client->SetCursor(ui::mojom::CursorType::kHand);
      break;
    case FIBER_UI_I_BEAM:
      client->SetCursor(ui::mojom::CursorType::kIBeam);
      break;
    default:
      client->SetCursor(ui::mojom::CursorType::kPointer);
      break;
  }
}

bool UiSurfaceLinux::IsMouseButtonDown() const {
  return aura::Env::GetInstance()->IsMouseButtonDown();
}

std::optional<uint32_t> UiSurfaceLinux::GetAccentColor() const {
  return std::nullopt;
}

void UiSurfaceLinux::StackAtTop() {
  parent_->StackChildAtTop(window_.get());
  for (aura::Window* page : pages_) {
    parent_->StackChildAtTop(page);
  }
}

void UiSurfaceLinux::AddPage(gfx::NativeView page) {
  page->Hide();
  parent_->AddChild(page);
  parent_->StackChildAtTop(page);
  pages_.push_back(page);
}

void UiSurfaceLinux::RemovePage(gfx::NativeView page) {
  std::erase(pages_, page);
  page->Hide();
  if (page->parent()) {
    page->parent()->RemoveChild(page);
  }
}

void UiSurfaceLinux::PlacePage(gfx::NativeView page,
                               const FiberUiPanel& panel,
                               bool shows) {
  page->SetBounds(gfx::ToRoundedRect(
      gfx::RectF(panel.x, panel.y, panel.width, panel.height)));
  page->layer()->SetRoundedCornerRadius(gfx::RoundedCornersF(panel.radius));
  page->layer()->SetOpacity(panel.opacity);
  if (page->TargetVisibility() != shows) {
    if (shows) {
      page->Show();
    } else {
      page->Hide();
    }
  }
}

bool UiSurfaceLinux::HasFocus(gfx::NativeView page) const {
  auto* client = aura::client::GetFocusClient(parent_);
  return client && page->Contains(client->GetFocusedWindow());
}

void UiSurfaceLinux::OnMouseEvent(ui::MouseEvent* event) {
  overlay_->OnMouseEvent(
      *event, IsOverPage(static_cast<aura::Window*>(event->target())));
}

void UiSurfaceLinux::OnScrollEvent(ui::ScrollEvent* event) {
  overlay_->OnScrollEvent(
      *event, IsOverPage(static_cast<aura::Window*>(event->target())));
}

bool UiSurfaceLinux::IsKeyRepeating() const {
  return is_key_repeating_;
}

bool UiSurfaceLinux::IsControlDown() const {
  return is_control_down_;
}

void UiSurfaceLinux::OnKeyEvent(ui::KeyEvent* event) {
  is_key_repeating_ = event->is_repeat();
  // Its own press and release have the flag as it was before.
  is_control_down_ = event->key_code() == ui::VKEY_CONTROL
                         ? event->type() == ui::EventType::kKeyPressed
                         : event->IsControlDown();
  overlay_->OnKeyEvent(*event);
}

}  // namespace fiber
