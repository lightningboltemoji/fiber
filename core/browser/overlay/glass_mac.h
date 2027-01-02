#ifndef FIBER_BROWSER_OVERLAY_GLASS_MAC_H_
#define FIBER_BROWSER_OVERLAY_GLASS_MAC_H_

#import <AppKit/AppKit.h>

#include <span>

#include "fiber/frontend/fiber_ui.h"

// Liquid Glass the shape of each of some panels, with a pronounced rim. What's
// behind them is sampled once for them all, so they're about as quick to show
// as one is. None may overlap, as they'd merge.
@interface FiberGlass : NSView
// From the view's top left. Moving them all alike costs next to nothing, but
// AppKit lays out again each that moves by itself or changes its size or
// radius. Their opacity isn't used: glass that's sampled with other glass is
// always opaque, so the whole view has to fade.
- (void)setPanels:(std::span<const FiberUiPanel>)panels;
@end

#endif  // FIBER_BROWSER_OVERLAY_GLASS_MAC_H_
