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

// In the middle of the screen, at a default size, if `frame` is empty. The
// startup window (see hooks/startup_window.h) has no owner until a browser
// takes it.
+ (FiberWindow*)windowWithFrame:(NSRect)frame incognito:(BOOL)incognito;

// How high its title bar is, if it has one of its own (FiberPopupWindow).
+ (CGFloat)titleBarHeight;

// Nil as it goes.
@property(nonatomic, assign) fiber::WindowUIMac* owner;

// Has a New Tab page's mark over what's in it, until -showPage.
- (void)holdPage;
- (void)showPage;

// Its least size is that much more, and it grows if it's less.
- (void)setRoomForDevTools:(NSSize)devtools;

// Fades it back in if a quit faded it out.
- (void)returnFromQuit;

// Blurs and darkens the window, all the way for 1, over `duration`, from
// wherever that is now.
- (void)setVeil:(CGFloat)amount duration:(NSTimeInterval)duration;

@end

// A popup's, whose address bar (see address_bar.h) is its title bar, with the
// traffic lights where AppKit has them.
@interface FiberPopupWindow : FiberWindow
@end

#endif  // FIBER_BROWSER_WINDOW_FIBER_WINDOW_MAC_H_
