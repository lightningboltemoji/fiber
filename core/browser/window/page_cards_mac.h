#ifndef FIBER_BROWSER_WINDOW_PAGE_CARDS_MAC_H_
#define FIBER_BROWSER_WINDOW_PAGE_CARDS_MAC_H_

#import <AppKit/AppKit.h>

#include <vector>

#include "fiber/browser/window/pages_view.h"

// The cards that go over a window's pages, or under them. The pointer goes
// through it.
@interface FiberPageCards : NSView
- (void)showCards:(const std::vector<fiber::PagesView::Card>&)cards
           behind:(BOOL)behind;
@end

#endif  // FIBER_BROWSER_WINDOW_PAGE_CARDS_MAC_H_
