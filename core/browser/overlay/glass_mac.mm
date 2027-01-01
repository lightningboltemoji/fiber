#import "fiber/browser/overlay/glass_mac.h"

#import <QuartzCore/QuartzCore.h>

#include <algorithm>
#include <cmath>
#include <utility>
#include <vector>

namespace {

// Out of any window's sight.
constexpr CGFloat kAway = 100000;
// Moves that differ by less are the same one, but for rounding.
constexpr CGFloat kSame = 0.01;
// What's within the rim is lighter, as more glass over that would have it. But
// that's sampled apart, and took the window server as long again.
constexpr CGFloat kFill = 0.075;
constexpr CGFloat kEdge = 0.18;
constexpr CGFloat kEdgeWidth = 0.5;

struct Pane {
  NSGlassEffectView* __strong glass;
  // The edge between its rim and what's within that.
  CALayer* __strong rim;
};

// The band around a panel's own edge, like the one around Safari's address
// field: from the corner radius down, how wide it is.
CGFloat RimFor(CGFloat radius) {
  return radius >= 24 ? 6 : radius >= 16 ? 5 : 0;
}

NSRect PlaceOf(const FiberUiPanel& panel) {
  return NSMakeRect(panel.x, panel.y, panel.width, panel.height);
}

// Whether it only has to be moved there.
bool Fits(const Pane& pane, const FiberUiPanel& panel) {
  return NSEqualSizes(pane.glass.frame.size, PlaceOf(panel).size) &&
         pane.glass.cornerRadius == panel.radius;
}

CGVector MoveTo(const FiberUiPanel& panel, const Pane& pane) {
  return CGVectorMake(panel.x - NSMinX(pane.glass.frame),
                      panel.y - NSMinY(pane.glass.frame));
}

bool IsSame(CGVector a, CGVector b) {
  return std::abs(a.dx - b.dx) < kSame && std::abs(a.dy - b.dy) < kSame;
}

}  // namespace

@interface FiberGlassHolder : NSView
@end

@implementation FiberGlassHolder

- (BOOL)isFlipped {
  return YES;
}

@end

@implementation FiberGlass {
  NSView* _holder;
  NSView* _rims;
  // In the order of the last panels, then those that none needed.
  std::vector<Pane> _panes;
  size_t _shown;
  // How far they all were from their frames, as they last showed.
  CGVector _move;
}

- (instancetype)initWithFrame:(NSRect)frame {
  if ((self = [super initWithFrame:frame])) {
    constexpr NSAutoresizingMaskOptions kFills =
        NSViewWidthSizable | NSViewHeightSizable;
    self.wantsLayer = YES;
    self.autoresizingMask = kFills;
    NSGlassEffectContainerView* container =
        [[NSGlassEffectContainerView alloc] initWithFrame:self.bounds];
    container.autoresizingMask = kFills;
    _holder = [[FiberGlassHolder alloc] initWithFrame:self.bounds];
    container.contentView = _holder;
    [self addSubview:container];
    _rims = [[FiberGlassHolder alloc] initWithFrame:self.bounds];
    _rims.autoresizingMask = kFills;
    _rims.wantsLayer = YES;
    [self addSubview:_rims];
  }
  return self;
}

- (BOOL)isFlipped {
  return YES;
}

- (void)addPane {
  CALayer* rim = [CALayer layer];
  rim.backgroundColor = [NSColor colorWithWhite:1 alpha:kFill].CGColor;
  rim.borderColor = [NSColor colorWithWhite:1 alpha:kEdge].CGColor;
  rim.borderWidth = kEdgeWidth;
  [_rims.layer addSublayer:rim];
  NSGlassEffectView* glass =
      [[NSGlassEffectView alloc] initWithFrame:NSZeroRect];
  [_holder addSubview:glass];
  _panes.push_back({glass, rim});
}

- (void)setPanels:(std::span<const FiberUiPanel>)panels {
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  if (panels.empty()) {
    // Hidden, it would be laid out again as it's next shown.
    [self moveBy:CGVectorMake(-kAway, 0)];
  } else {
    [self placePanels:panels];
  }
  [CATransaction commit];
}

- (void)placePanels:(std::span<const FiberUiPanel>)panels {
  while (_panes.size() < panels.size()) {
    [self addPane];
  }
  // As they were, they're in order. Or else each goes to one that fits, and of
  // those the nearest.
  const bool is_known =
      std::exchange(_shown, panels.size()) == panels.size() &&
      std::ranges::equal(panels, std::span(_panes).first(panels.size()),
                         [](const FiberUiPanel& panel, const Pane& pane) {
                           return Fits(pane, panel);
                         });
  for (size_t i = 0; i < panels.size() && !is_known; ++i) {
    auto cost = [&](const Pane& pane) {
      const CGVector move = MoveTo(panels[i], pane);
      return std::pair(!Fits(pane, panels[i]),
                       std::hypot(move.dx - _move.dx, move.dy - _move.dy));
    };
    std::swap(_panes[i], *std::ranges::min_element(_panes.begin() + i,
                                                   _panes.end(), {}, cost));
  }
  const CGVector move = [self moveOfMost:panels];
  for (size_t i = 0; i < panels.size(); ++i) {
    const Pane& pane = _panes[i];
    if (!Fits(pane, panels[i]) || !IsSame(MoveTo(panels[i], pane), move)) {
      [self layOut:pane
                at:NSOffsetRect(PlaceOf(panels[i]), -move.dx, -move.dy)
            radius:panels[i].radius];
    }
    pane.glass.alphaValue = panels[i].opacity;
    pane.rim.opacity = panels[i].opacity;
    pane.glass.hidden = NO;
    pane.rim.hidden = RimFor(panels[i].radius) == 0;
  }
  for (size_t i = panels.size(); i < _panes.size(); ++i) {
    _panes[i].glass.hidden = YES;
    _panes[i].rim.hidden = YES;
  }
  _move = move;
  [self moveBy:move];
}

// What's in the layer, as AppKit sets a view's own transform itself. Each can't
// be moved like this, as the container has the glass in layers of its own.
- (void)moveBy:(CGVector)move {
  self.layer.sublayerTransform =
      CATransform3DMakeTranslation(move.dx, move.dy, 0);
}

// What leaves the most of them where AppKit has them.
- (CGVector)moveOfMost:(std::span<const FiberUiPanel>)panels {
  CGVector best = CGVectorMake(0, 0);
  size_t most = 0;
  for (size_t i = 0; i < panels.size(); ++i) {
    if (!Fits(_panes[i], panels[i])) {
      continue;
    }
    const CGVector move = MoveTo(panels[i], _panes[i]);
    size_t count = 0;
    for (size_t j = 0; j < panels.size(); ++j) {
      count += Fits(_panes[j], panels[j]) &&
               IsSame(MoveTo(panels[j], _panes[j]), move);
    }
    if (count > most) {
      most = count;
      best = move;
    }
  }
  if (most == 0) {
    // In the window, though the tab overlay's come from beyond its edge: AppKit
    // may leave out what's in no sight.
    best.dx = std::min(std::ranges::min(panels, {}, &FiberUiPanel::x).x, 0.f);
  }
  return best;
}

- (void)layOut:(const Pane&)pane at:(NSRect)frame radius:(CGFloat)radius {
  pane.glass.frame = frame;
  pane.glass.cornerRadius = radius;
  const CGFloat rim = RimFor(radius);
  // Null for less than the rim.
  const NSRect inside = NSInsetRect(frame, rim, rim);
  pane.rim.frame = NSIsEmptyRect(inside) ? NSZeroRect : inside;
  pane.rim.cornerRadius = std::max(radius - rim, 0.0);
}

@end
