#include "fiber/browser/context_menu/context_menu_mac.h"

#include <map>
#include <string_view>

#include "base/strings/sys_string_conversions.h"
#include "fiber/browser/context_menu/menu_items.h"
#include "fiber/browser/context_menu/page_menu_items.h"

@implementation FiberContextMenu {
  __weak id<FiberContextMenuDelegate> _delegate;
  NSMenu* _menu;
  std::map<int, NSMenuItem*> _items;
  BOOL _isOpen;
}

- (instancetype)initWithItems:(const std::vector<fiber::MenuItem>&)items
                     delegate:(id<FiberContextMenuDelegate>)delegate {
  if ((self = [super init])) {
    _delegate = delegate;
    _menu = [self menuWithItems:items];
    _menu.delegate = self;
  }
  return self;
}

- (NSMenu*)menuWithItems:(const std::vector<fiber::MenuItem>&)items {
  NSMenu* menu = [[NSMenu alloc] init];
  // They're enabled as the browser says, not by AppKit's validation.
  menu.autoenablesItems = NO;
  for (const fiber::MenuItem& item : items) {
    if (item.kind == fiber::MenuItem::Kind::kSeparator) {
      [menu addItem:[NSMenuItem separatorItem]];
      continue;
    }
    NSMenuItem* menuItem =
        [[NSMenuItem alloc] initWithTitle:base::SysUTF16ToNSString(item.title)
                                   action:nil
                            keyEquivalent:@""];
    menuItem.enabled = item.enabled;
    menuItem.state =
        item.checked ? NSControlStateValueOn : NSControlStateValueOff;
    const std::string_view symbol = fiber::PageMenuSymbol(item.command_id);
    if (!symbol.empty()) {
      menuItem.image =
          [NSImage imageWithSystemSymbolName:base::SysUTF8ToNSString(symbol)
                    accessibilityDescription:nil];
    }
    if (item.kind == fiber::MenuItem::Kind::kSubmenu) {
      menuItem.submenu = [self menuWithItems:item.submenu];
    } else {
      menuItem.tag = item.id;
      menuItem.target = self;
      menuItem.action = @selector(choose:);
    }
    _items[item.id] = menuItem;
    [menu addItem:menuItem];
  }
  return menu;
}

- (void)popUpWithEvent:(NSEvent*)event inView:(NSView*)view {
  [NSMenu popUpContextMenu:_menu withEvent:event forView:view];
}

- (void)updateItem:(int)itemID
             title:(NSString*)title
           enabled:(BOOL)enabled
            hidden:(BOOL)hidden {
  auto item = _items.find(itemID);
  if (item != _items.end()) {
    item->second.title = title;
    item->second.enabled = enabled;
    item->second.hidden = hidden;
  }
}

- (void)cancel {
  [_menu cancelTracking];
}

- (void)choose:(NSMenuItem*)sender {
  [_delegate contextMenuDidSelectItem:static_cast<int>(sender.tag)];
}

// MARK: NSMenuDelegate

- (void)menuWillOpen:(NSMenu*)menu {
  _isOpen = YES;
  [_delegate contextMenuWillOpen];
}

- (void)menuDidClose:(NSMenu*)menu {
  if (_isOpen) {
    _isOpen = NO;
    [_delegate contextMenuDidClose];
  }
}

@end
