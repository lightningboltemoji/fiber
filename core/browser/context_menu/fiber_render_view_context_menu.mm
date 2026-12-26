#include "fiber/browser/context_menu/fiber_render_view_context_menu.h"

#import <AppKit/AppKit.h>

#include "base/apple/owned_objc.h"
#import "base/mac/scoped_sending_event.h"
#include "base/memory/raw_ptr.h"
#include "base/strings/sys_string_conversions.h"
#include "base/task/current_thread.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/context_menu/context_menu_mac.h"
#include "fiber/browser/context_menu/menu_items.h"
#include "fiber/browser/context_menu/page_menu_items.h"
#include "fiber/browser/hooks/context_menu_factory.h"
#include "ui/base/cocoa/menu_utils.h"
#include "ui/events/event_utils.h"

// Forwards what the user does with the menu to its FiberRenderViewContextMenu.
@interface FiberRenderViewContextMenuActions
    : NSObject <FiberContextMenuDelegate>
- (instancetype)initWithOwner:(fiber::FiberRenderViewContextMenu*)owner;
- (void)detachOwner;
@end

@implementation FiberRenderViewContextMenuActions {
  raw_ptr<fiber::FiberRenderViewContextMenu> _owner;
}

- (instancetype)initWithOwner:(fiber::FiberRenderViewContextMenu*)owner {
  if ((self = [super init])) {
    _owner = owner;
  }
  return self;
}

- (void)detachOwner {
  _owner = nullptr;
}

- (void)contextMenuWillOpen {
  if (_owner) {
    _owner->OnMenuWillOpen();
  }
}

- (void)contextMenuDidClose {
  if (_owner) {
    _owner->OnMenuDidClose();
  }
}

- (void)contextMenuDidSelectItem:(int)itemID {
  if (_owner) {
    _owner->OnItemSelected(itemID);
  }
}

@end

namespace fiber {

FiberRenderViewContextMenu::FiberRenderViewContextMenu(
    content::RenderFrameHost& render_frame_host,
    const content::ContextMenuParams& params,
    bool is_paste_enabled,
    bool is_paste_and_match_style_enabled)
    : RenderViewContextMenuMac(render_frame_host,
                               params,
                               is_paste_enabled,
                               is_paste_and_match_style_enabled),
      actions_([[FiberRenderViewContextMenuActions alloc] initWithOwner:this]) {
}

FiberRenderViewContextMenu::~FiberRenderViewContextMenu() {
  [actions_ detachOwner];
  // Closes the menu if this goes while it's open (its tab closed, say).
  [menu_ cancel];
}

void FiberRenderViewContextMenu::Show() {
  content::RenderWidgetHostView* view =
      source_web_contents_->GetTopLevelRenderWidgetHostView();
  if (!view) {
    return;
  }
  items_ = std::make_unique<MenuItems>(&menu_model_, &IsInPageMenu);
  if (items_->items().empty()) {
    return;
  }
  menu_ = [[FiberContextMenu alloc] initWithItems:items_->items()
                                         delegate:actions_];

  // At the click, as Chrome's own menu is; `params_` is in the page's top-level
  // view, flipped.
  NSView* parent_view = view->GetNativeView().GetNativeNSView();
  NSPoint position =
      NSMakePoint(params_.x, NSHeight(parent_view.bounds) - params_.y);
  position = [parent_view convertPoint:position toView:nil];
  NSEvent* event = ui::EventForPositioningContextMenuRelativeToWindow(
      position, parent_view.window);

  // Shown at the renderer's request, not from a user event, so this sets up
  // what AppKit's event tracking otherwise would: Chrome's tasks keep running,
  // and a window closing meanwhile waits until the event is done.
  base::CurrentThread::ScopedAllowApplicationTasksInNativeNestedLoop allow;
  base::mac::ScopedSendingEvent sending_event;
  // The menu can outlive this (see OnItemSelected()), so it's held here.
  FiberContextMenu* menu = menu_;
  [menu popUpWithEvent:event inView:parent_view];
}

void FiberRenderViewContextMenu::OnMenuWillOpen() {
  menu_model_.MenuWillShow();
}

void FiberRenderViewContextMenu::OnMenuDidClose() {
  // Tells Chrome's menu it closed, after any item chosen has run.
  menu_model_.MenuWillClose();
}

void FiberRenderViewContextMenu::OnItemSelected(int item_id) {
  // May delete this, for example by closing the tab.
  items_->Activate(item_id, ui::EventFlagsFromNative(
                                base::apple::OwnedNSEvent(NSApp.currentEvent)));
}

void FiberRenderViewContextMenu::CancelToolkitMenu() {
  [menu_ cancel];
}

void FiberRenderViewContextMenu::UpdateToolkitMenuItem(
    int command_id,
    bool enabled,
    bool hidden,
    const std::u16string& title) {
  const std::optional<int> item_id =
      items_ ? items_->FindCommand(command_id) : std::nullopt;
  if (item_id) {
    [menu_ updateItem:*item_id
                title:base::SysUTF16ToNSString(title)
              enabled:enabled
               hidden:hidden];
  }
}

std::unique_ptr<ContextMenuBase> CreateContextMenu(
    content::WebContents* web_contents,
    content::RenderFrameHost& render_frame_host,
    const content::ContextMenuParams& params,
    bool is_paste_enabled,
    bool is_paste_and_match_style_enabled) {
  if (!HasPageMenu(web_contents)) {
    return nullptr;
  }
  return std::make_unique<FiberRenderViewContextMenu>(
      render_frame_host, params, is_paste_enabled,
      is_paste_and_match_style_enabled);
}

}  // namespace fiber
