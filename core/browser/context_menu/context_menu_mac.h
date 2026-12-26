#ifndef FIBER_BROWSER_CONTEXT_MENU_CONTEXT_MENU_MAC_H_
#define FIBER_BROWSER_CONTEXT_MENU_CONTEXT_MENU_MAC_H_

#import <AppKit/AppKit.h>

#include <vector>

namespace fiber {
struct MenuItem;
}

@protocol FiberContextMenuDelegate
- (void)contextMenuWillOpen;
- (void)contextMenuDidClose;
- (void)contextMenuDidSelectItem:(int)itemID;
@end

// A page's context menu: a native one, popped up where the user clicked. AppKit
// adds what it adds to any text view's (Services, AutoFill) for the view that
// it pops up in.
@interface FiberContextMenu : NSObject <NSMenuDelegate>

- (instancetype)initWithItems:(const std::vector<fiber::MenuItem>&)items
                     delegate:(id<FiberContextMenuDelegate>)delegate;
- (void)popUpWithEvent:(NSEvent*)event inView:(NSView*)view;
- (void)updateItem:(int)itemID
             title:(NSString*)title
           enabled:(BOOL)enabled
            hidden:(BOOL)hidden;
- (void)cancel;

@end

#endif  // FIBER_BROWSER_CONTEXT_MENU_CONTEXT_MENU_MAC_H_
