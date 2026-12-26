#include <memory>
#include <optional>
#include <string>

#include "base/functional/bind.h"
#include "base/memory/raw_ref.h"
#include "base/memory/weak_ptr.h"
#include "chrome/browser/renderer_context_menu/render_view_context_menu.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/context_menu/menu_items.h"
#include "fiber/browser/context_menu/page_menu_items.h"
#include "fiber/browser/hooks/context_menu_factory.h"
#include "fiber/browser/overlay/ui_overlay.h"
#include "fiber/browser/window/fiber_browser_window.h"
#include "fiber/browser/window/window_ui.h"
#include "ui/base/models/menu_model.h"
#include "ui/events/event_constants.h"
#include "ui/gfx/geometry/point.h"

namespace fiber {

namespace {

// A page's context menu in a Fiber window: Chrome's menu (what's in it, and
// what each item does, extensions' items included), with the items Fiber
// shows, shown by Fiber's UI.
class PageMenuLinux : public RenderViewContextMenu {
 public:
  PageMenuLinux(content::RenderFrameHost& render_frame_host,
                const content::ContextMenuParams& params,
                bool is_paste_enabled,
                bool is_paste_and_match_style_enabled);
  PageMenuLinux(const PageMenuLinux&) = delete;
  PageMenuLinux& operator=(const PageMenuLinux&) = delete;
  ~PageMenuLinux() override;

  // RenderViewContextMenuBase:
  void Show() override;

 private:
  class Toolkit;

  // May delete this.
  void OnClosed(std::optional<int> item_id);

  std::unique_ptr<MenuItems> items_;
  // The one it's open in.
  base::WeakPtr<UiOverlay> overlay_;
  base::WeakPtrFactory<PageMenuLinux> weak_factory_{this};
};

// How Chrome's menu changes one that's open.
class PageMenuLinux::Toolkit : public ToolkitDelegate {
 public:
  explicit Toolkit(PageMenuLinux* menu) : menu_(*menu) {}

  // ToolkitDelegate:
  void Init(ui::SimpleMenuModel* menu_model) override {}
  void Cancel() override {
    if (menu_->overlay_) {
      menu_->overlay_->CloseMenu();
    }
  }
  void UpdateMenuItem(int command_id,
                      bool enabled,
                      bool hidden,
                      const std::u16string& title) override {
    if (!menu_->overlay_) {
      return;
    }
    if (std::optional<int> id = menu_->items_->FindCommand(command_id)) {
      menu_->overlay_->UpdateMenuItem(*id, title, enabled, hidden);
    }
  }

 private:
  const raw_ref<PageMenuLinux> menu_;
};

PageMenuLinux::PageMenuLinux(content::RenderFrameHost& render_frame_host,
                             const content::ContextMenuParams& params,
                             bool is_paste_enabled,
                             bool is_paste_and_match_style_enabled)
    : RenderViewContextMenu(render_frame_host,
                            params,
                            is_paste_enabled,
                            is_paste_and_match_style_enabled) {
  set_toolkit_delegate(std::make_unique<Toolkit>(this));
}

PageMenuLinux::~PageMenuLinux() {
  // Closes the menu if this goes while it's open (its tab closed, say).
  if (overlay_) {
    overlay_->CloseMenu();
  }
}

void PageMenuLinux::Show() {
  FiberBrowserWindow* window =
      FiberBrowserWindow::FromWebContents(source_web_contents_);
  content::RenderWidgetHostView* view =
      source_web_contents_->GetTopLevelRenderWidgetHostView();
  if (!window || !view) {
    return;
  }
  items_ = std::make_unique<MenuItems>(&menu_model_, &IsInPageMenu);
  if (items_->items().empty()) {
    return;
  }
  menu_model_.MenuWillShow();
  // At the click: `params_` is in the page's top-level view.
  const gfx::Point at =
      view->GetViewBounds().origin() + gfx::Vector2d(params_.x, params_.y);
  UiOverlay* overlay = window->ui()->overlay();
  overlay->ShowMenu(
      items_->items(), at,
      base::BindOnce(&PageMenuLinux::OnClosed, weak_factory_.GetWeakPtr()));
  overlay_ = overlay->GetWeakPtr();
}

void PageMenuLinux::OnClosed(std::optional<int> item_id) {
  overlay_ = nullptr;
  base::WeakPtr<PageMenuLinux> weak_this = weak_factory_.GetWeakPtr();
  if (item_id) {
    // May delete this, for example by closing the tab.
    items_->Activate(*item_id, ui::EF_NONE);
  }
  if (weak_this) {
    // Tells Chrome's menu it closed, after any item chosen has run.
    menu_model_.MenuWillClose();
  }
}

}  // namespace

std::unique_ptr<ContextMenuBase> CreateContextMenu(
    content::WebContents* web_contents,
    content::RenderFrameHost& render_frame_host,
    const content::ContextMenuParams& params,
    bool is_paste_enabled,
    bool is_paste_and_match_style_enabled) {
  if (!HasPageMenu(web_contents)) {
    return nullptr;
  }
  return std::make_unique<PageMenuLinux>(render_frame_host, params,
                                         is_paste_enabled,
                                         is_paste_and_match_style_enabled);
}

}  // namespace fiber
