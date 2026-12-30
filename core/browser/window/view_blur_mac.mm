#import "fiber/browser/window/view_blur_mac.h"

#import <CoreImage/CoreImage.h>
#import <QuartzCore/QuartzCore.h>

namespace {

NSString* const kRadiusKeyPath = @"filters.blur.inputRadius";

}  // namespace

@implementation FiberViewBlur {
  __weak NSView* _view;
  CGFloat _radius;
  // Counts changes to the radius, so that a blur taken off after it was put
  // back leaves the filter on.
  NSInteger _generation;
}

- (instancetype)initWithView:(NSView*)view {
  if ((self = [super init])) {
    _view = view;
  }
  return self;
}

- (void)setRadius:(CGFloat)radius duration:(NSTimeInterval)duration {
  if (radius == _radius) {
    return;
  }
  _radius = radius;
  const NSInteger generation = ++_generation;
  if (radius > 0) {
    [self installFilter];
  }
  CALayer* layer = _view.layer;
  if (!layer || _view.contentFilters.count == 0) {
    return;
  }
  // Its window may have gone to another display.
  layer.rasterizationScale = _view.window.backingScaleFactor ?: 1;
  NSNumber* from =
      [layer.presentationLayer ?: layer valueForKeyPath:kRadiusKeyPath];
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  if (radius == 0) {
    [CATransaction setCompletionBlock:^{
      if (self->_generation == generation) {
        [self removeFilter];
      }
    }];
  }
  [layer setValue:@(radius) forKeyPath:kRadiusKeyPath];
  if (duration > 0) {
    CABasicAnimation* animation =
        [CABasicAnimation animationWithKeyPath:kRadiusKeyPath];
    animation.fromValue = from ?: @0;
    animation.toValue = @(radius);
    animation.duration = duration;
    animation.timingFunction =
        [CAMediaTimingFunction functionWithName:kCAMediaTimingFunctionLinear];
    [layer addAnimation:animation forKey:@"blur"];
  } else {
    [layer removeAnimationForKey:@"blur"];
  }
  [CATransaction commit];
}

- (void)installFilter {
  if (_view.contentFilters.count > 0) {
    return;
  }
  // Extends the view's edges outward, so the blur doesn't draw in the
  // transparency past them.
  CIFilter* clamp = [CIFilter filterWithName:@"CIAffineClamp"];
  [clamp setValue:[NSAffineTransform transform] forKey:kCIInputTransformKey];
  clamp.name = @"clamp";
  CIFilter* blur = [CIFilter filterWithName:@"CIGaussianBlur"];
  [blur setValue:@0 forKey:kCIInputRadiusKey];
  blur.name = @"blur";
  _view.layerUsesCoreImageFilters = YES;
  _view.contentFilters = @[ clamp, blur ];
  // Blurs it as it is, rather than where it shows: unless its edges are on
  // whole pixels there, the clamp extends the transparency past them, and
  // they'd flash as the view moves.
  _view.layer.shouldRasterize = YES;
}

// It costs an offscreen pass over the view each time that changes, so it's only
// on while there's a blur.
- (void)removeFilter {
  [_view.layer removeAnimationForKey:@"blur"];
  _view.contentFilters = @[];
  _view.layer.shouldRasterize = NO;
}

@end
