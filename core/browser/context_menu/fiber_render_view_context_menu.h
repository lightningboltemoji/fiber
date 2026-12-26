#ifndef FIBER_BROWSER_CONTEXT_MENU_FIBER_RENDER_VIEW_CONTEXT_MENU_H_
#define FIBER_BROWSER_CONTEXT_MENU_FIBER_RENDER_VIEW_CONTEXT_MENU_H_

#import <Foundation/Foundation.h>

#include <memory>
#include <string>

#include "chrome/browser/ui/cocoa/renderer_context_menu/render_view_context_menu_mac.h"

@class FiberRenderViewContextMenuActions;
@class FiberContextMenu;

namespace fiber {

class MenuItems;

// A page's context menu in a Fiber window: Chrome's menu (what's in it, and
// what each item does, extensions' items included), with the items Fiber
// shows, in a native menu (FiberContextMenu).
class FiberRenderViewContextMenu : public RenderViewContextMenuMac {
 public:
  FiberRenderViewContextMenu(content::RenderFrameHost& render_frame_host,
                             const content::ContextMenuParams& params,
                             bool is_paste_enabled,
                             bool is_paste_and_match_style_enabled);
  FiberRenderViewContextMenu(const FiberRenderViewContextMenu&) = delete;
  FiberRenderViewContextMenu& operator=(const FiberRenderViewContextMenu&) =
      delete;
  ~FiberRenderViewContextMenu() override;

  // Called by the menu's actions.
  void OnMenuWillOpen();
  void OnMenuDidClose();
  // May delete this.
  void OnItemSelected(int item_id);

  // RenderViewContextMenuBase:
  void Show() override;

 protected:
  // RenderViewContextMenuMac:
  void CancelToolkitMenu() override;
  void UpdateToolkitMenuItem(int command_id,
                             bool enabled,
                             bool hidden,
                             const std::u16string& title) override;

 private:
  std::unique_ptr<MenuItems> items_;
  FiberRenderViewContextMenuActions* __strong actions_;
  FiberContextMenu* __strong menu_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_CONTEXT_MENU_FIBER_RENDER_VIEW_CONTEXT_MENU_H_
