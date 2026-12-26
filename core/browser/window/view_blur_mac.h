#ifndef FIBER_BROWSER_WINDOW_VIEW_BLUR_MAC_H_
#define FIBER_BROWSER_WINDOW_VIEW_BLUR_MAC_H_

#import <AppKit/AppKit.h>

// Blurs a view and its subviews with a filter on the view: a backdrop only
// samples inside the window, so its blur would darken toward the window's
// edges.
@interface FiberViewBlur : NSObject

- (instancetype)initWithView:(NSView*)view;

// Takes the blur to `radius` over `duration`, from wherever it is now, even
// partway there.
- (void)setRadius:(CGFloat)radius duration:(NSTimeInterval)duration;

@end

#endif  // FIBER_BROWSER_WINDOW_VIEW_BLUR_MAC_H_
