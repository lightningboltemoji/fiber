#ifndef FIBER_BROWSER_SCROLL_EVEN_MOMENTUM_H_
#define FIBER_BROWSER_SCROLL_EVEN_MOMENTUM_H_

#import <AppKit/AppKit.h>

// Moves a page evenly while it coasts after a flick. macOS says how far it has
// gone in whole points, and less often the slower it goes: at each refresh of a
// 120 Hz display at first, then at every second, fourth and eighth. With some
// displays it leaves out others too. A page that goes by that is seen to stop
// and start. This takes the events, and has the page glide along the curve that
// they're on.
@interface FiberEvenMomentum : NSObject

// The view that scrolls, which gets the events by -scrollWheel:.
- (instancetype)initWithView:(NSView*)view;

// Returns whether it took `event`, for the view to get what it says later.
// What it sends the view comes through here too, and isn't taken.
- (BOOL)handleEvent:(NSEvent*)event;

@end

#endif  // FIBER_BROWSER_SCROLL_EVEN_MOMENTUM_H_
