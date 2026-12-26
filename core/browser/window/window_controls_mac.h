#ifndef FIBER_BROWSER_WINDOW_WINDOW_CONTROLS_MAC_H_
#define FIBER_BROWSER_WINDOW_WINDOW_CONTROLS_MAC_H_

#import <AppKit/AppKit.h>

// The class of the frame view that AppKit has for a window with `style`, but
// for where the traffic lights are, which AppKit has no public API for. It's
// what the window returns from its (private) +frameViewClassForStyleMask:.
Class FiberFrameViewClass(Class base);

// The window's title bar, which shows while the tabs do: the traffic lights in
// glass, with a handle beside them, and the strip across the window's top that
// they're in. Dragging anywhere on it moves the window.
@interface FiberWindowControls : NSObject

- (instancetype)initWithWindow:(NSWindow*)window;

- (void)setShown:(BOOL)shown animated:(BOOL)animated;
// Whether that's a press or a move of the pointer which is for the title bar.
// One on its glass drags the window at once. Off that, a click is for what's
// under it, so it only does once the pointer moves: `click` gets the press if
// it doesn't.
- (BOOL)handleEvent:(NSEvent*)event click:(void (^)(NSEvent* event))click;
// Whether it's at the traffic lights, which AppKit has press.
- (BOOL)isOverButtons:(NSEvent*)event;

@end

#endif  // FIBER_BROWSER_WINDOW_WINDOW_CONTROLS_MAC_H_
