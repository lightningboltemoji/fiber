#import "fiber/browser/window/page_cards_mac.h"

#import <QuartzCore/QuartzCore.h>

#include <algorithm>

#include "base/strings/sys_string_conversions.h"
#include "fiber/browser/column/card_picture.h"

namespace {

constexpr CGFloat kShadowBlur = 20;
// How long a soft picture takes to go, for what's sharp.
constexpr CFTimeInterval kFocusTime = 0.2;

CGColorRef PlainColor() {
  static const CGColorRef color = CGColorCreateSRGB(0.133, 0.133, 0.149, 1);
  return color;
}

}  // namespace

// Of layers only, which AppKit has nothing to do for as they move.
@interface FiberPageCard : NSObject
@property(nonatomic, readonly) CALayer* layer;
- (void)show:(const fiber::PagesView::Card&)card in:(NSSize)window;
@end

// Each layer has the card's corners itself. One that clipped the others to them
// would have the window server draw them all apart first, for every frame.
@implementation FiberPageCard {
  CALayer* _picture;
  CALayer* _face;
  // One that was soft, on its way out.
  CALayer* _soft;
  CALayer* _dark;
  CALayer* _edge;
  scoped_refptr<fiber::CardPicture> _look;
  // How much of that shows.
  float _shown;
}

@synthesize layer = _layer;

- (instancetype)init {
  if ((self = [super init])) {
    _layer = [CALayer layer];
    _picture = [CALayer layer];
    _picture.masksToBounds = YES;
    _picture.backgroundColor = PlainColor();
    _face = [CALayer layer];
    _soft = [CALayer layer];
    _soft.masksToBounds = YES;
    _soft.opacity = 0;
    _dark = [CALayer layer];
    _dark.backgroundColor = NSColor.blackColor.CGColor;
    _edge = [CALayer layer];
    _edge.borderColor = NSColor.whiteColor.CGColor;
    _edge.borderWidth = 1;
    for (CALayer* layer in @[ _picture, _face, _soft, _dark, _edge ]) {
      [_layer addSublayer:layer];
    }
  }
  return self;
}

- (void)show:(const fiber::PagesView::Card&)card in:(NSSize)window {
  const FiberUiPanel& place = card.place;
  const CGRect bounds = CGRectMake(0, 0, place.width, place.height);
  _layer.frame = CGRectMake(place.x, place.y, place.width, place.height);
  _layer.opacity = place.opacity;
  for (CALayer* layer in @[ _picture, _soft, _dark, _edge ]) {
    layer.frame = bounds;
    layer.cornerRadius = place.radius;
  }
  _picture.opacity = _face.opacity = card.picture;
  _dark.opacity = card.dimming;
  _edge.opacity = card.edge;
  // Or they'd be blended in for nothing.
  _picture.hidden = _face.hidden = card.picture <= 0;
  _dark.hidden = card.dimming <= 0;
  _edge.hidden = card.edge <= 0;
  _layer.shadowOpacity = card.shadow;
  if (card.shadow > 0) {
    _layer.shadowRadius = kShadowBlur;
    _layer.shadowOffset = CGSizeZero;
    base::apple::ScopedCFTypeRef<CGPathRef> path(CGPathCreateWithRoundedRect(
        bounds, std::min<CGFloat>(place.radius, bounds.size.width / 2),
        std::min<CGFloat>(place.radius, bounds.size.height / 2), nullptr));
    _layer.shadowPath = path.get();
  }
  const bool wasSoft = _look && _look->is_soft() && _shown > 0;
  const bool isSoft = card.look && card.look->is_soft() && card.picture > 0;
  if (wasSoft && !isSoft) {
    // Over the picture or the page that it was for, as it comes into focus.
    _soft.contents = (__bridge id)_look->surface();
    CABasicAnimation* fade = [CABasicAnimation animationWithKeyPath:@"opacity"];
    fade.fromValue = @(_shown);
    fade.toValue = @0;
    fade.duration = kFocusTime;
    [_soft addAnimation:fade forKey:@"opacity"];
  }
  _shown = card.picture;
  const bool isNew = _look != card.look;
  _look = card.look;
  const fiber::CardPicture* filling = _look ? _look->filling() : nullptr;
  if (isNew) {
    _picture.contents = filling ? (__bridge id)filling->surface() : nil;
    _face.contents =
        _look && filling != _look.get() ? (__bridge id)_look->surface() : nil;
  }
  if (filling) {
    // Its top left, for a card of another shape.
    const gfx::SizeF size(place.width, place.height);
    _picture.contentsRect =
        CGRectMake(0, 0, filling->ShownWidth(size), filling->ShownHeight(size));
  }
  if (_look && !_look->size().IsEmpty() && window.height > 0) {
    // As small as the page would be, which may be only a split's side.
    const CGFloat scale = place.height / window.height;
    const CGSize face = CGSizeMake(_look->size().width() * scale,
                                   _look->size().height() * scale);
    _face.frame = CGRectMake((bounds.size.width - face.width) / 2,
                             (bounds.size.height - face.height) / 2, face.width,
                             face.height);
  }
}

@end

@implementation FiberPageCards {
  NSMutableDictionary<NSString*, FiberPageCard*>* _cards;
}

- (instancetype)initWithFrame:(NSRect)frame {
  if ((self = [super initWithFrame:frame])) {
    self.wantsLayer = YES;
    self.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    _cards = [NSMutableDictionary dictionary];
  }
  return self;
}

- (BOOL)isFlipped {
  return YES;
}

- (NSView*)hitTest:(NSPoint)point {
  return nil;
}

- (void)showCards:(const std::vector<fiber::PagesView::Card>&)cards
           behind:(BOOL)behind {
  NSMutableSet<NSString*>* gone = [NSMutableSet setWithArray:_cards.allKeys];
  CGFloat order = 0;
  for (const fiber::PagesView::Card& card : cards) {
    if (card.is_behind != static_cast<bool>(behind)) {
      continue;
    }
    NSString* key = base::SysUTF8ToNSString(card.key);
    FiberPageCard* it = _cards[key];
    if (!it) {
      it = [[FiberPageCard alloc] init];
      _cards[key] = it;
      [self.layer addSublayer:it.layer];
    }
    [gone removeObject:key];
    [it show:card in:self.bounds.size];
    it.layer.zPosition = order++;
  }
  for (NSString* key in gone) {
    [_cards[key].layer removeFromSuperlayer];
    [_cards removeObjectForKey:key];
  }
}

@end
