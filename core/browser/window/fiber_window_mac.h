#ifndef FIBER_BROWSER_WINDOW_FIBER_WINDOW_MAC_H_
#define FIBER_BROWSER_WINDOW_FIBER_WINDOW_MAC_H_

#import <AppKit/AppKit.h>

namespace fiber {
class WindowUIMac;
}

// A browser window: pages from edge to edge, with the traffic lights over them
// while its tabs show. It gives its events, shortcuts and the main menu's items
// to its owner.
@interface FiberWindow : NSWindow <NSWindowDelegate>

// Where Chrome puts one if `frame` is empty. In place of a browser's, the
// startup window (see hooks/startup_window.h) has no owner until it's taken.
+ (FiberWindow*)windowWithFrame:(NSRect)frame incognito:(BOOL)incognito;

// Nil as it goes.
@property(nonatomic, assign) fiber::WindowUIMac* owner;

// Has a New Tab page's mark over what's in it, until -showPage.
- (void)holdPage;
- (void)showPage;

// Its least size is that much more, and it grows if it's less.
- (void)setRoomForDevTools:(NSSize)devtools;

// Fades it back in if a quit faded it out.
- (void)returnFromQuit;

// Blurs and darkens the window as it waits on the user, all the way for 1, over
// `duration`, from wherever that is now.
- (void)setVeil:(CGFloat)amount duration:(NSTimeInterval)duration;

@end

#endif  // FIBER_BROWSER_WINDOW_FIBER_WINDOW_MAC_H_
