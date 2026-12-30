#include "fiber/browser/window/pages_view_mac.h"

#import <QuartzCore/QuartzCore.h>

#include <algorithm>

#include "base/apple/scoped_cftyperef.h"
#include "base/functional/bind.h"
#include "base/location.h"
#include "content/public/browser/web_contents.h"
#include "fiber/browser/peek/peek_look.h"
#import "fiber/browser/window/page_cards_mac.h"
#import "fiber/browser/window/view_blur_mac.h"
#include "third_party/skia/include/utils/mac/SkCGUtils.h"

namespace {

constexpr CGFloat kVeilBlur = 24;
constexpr CFTimeInterval kBackdropFade = 0.25;
// How long after a page last moved it's there to stay.
constexpr base::TimeDelta kSettleDelay = base::Milliseconds(100);
constexpr int kNewFrames = 2;

}  // namespace

// What a page is in: where it goes, and what a peek does to it. As big as all
// of the pages, for that to be anywhere in it.
@interface FiberPagePane : NSView
- (instancetype)initWithPage:(NSView*)page;
// Its page is `size`, wherever its place is, shrunk to fit it.
- (void)place:(NSRect)place ofSize:(NSSize)size;
// The same, for as long as it's on the move: only its layer does, as AppKit
// works out where the window can be dragged by each time that a view does.
// Returns whether it has to settle() there afterwards.
- (BOOL)move:(NSRect)place ofSize:(NSSize)size;
- (void)settle;
- (void)round:(const gfx::RoundedCornersF&)corners;
- (void)slide:(CGFloat)x;
- (void)cover:(CGFloat)cover blur:(CGFloat)blur dimming:(CGFloat)dimming;
// Leaves it as it was, for wherever it goes next.
- (void)letGo;
@end

@implementation FiberPagePane {
  // Has the page's corners.
  NSView* _clip;
  NSView* _page;
  CALayer* _dimming;
  FiberViewBlur* _blur;
  // Where it shows, though its view may be where it was.
  NSRect _place;
  // For how many more frames its view moves too, as AppKit has yet to put its
  // layer where that was placed, and would do so after it had moved.
  int _newFrames;
}

- (instancetype)initWithPage:(NSView*)page {
  if ((self = [super initWithFrame:NSZeroRect])) {
    _page = page;
    self.wantsLayer = YES;
    self.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    _clip = [[NSView alloc] initWithFrame:NSZeroRect];
    _clip.wantsLayer = YES;
    _clip.layer.masksToBounds = YES;
    [self addSubview:_clip];
    // A tab moved here from the background may be hidden.
    page.hidden = NO;
    page.autoresizingMask = NSViewNotSizable;
    [_clip addSubview:page];
  }
  return self;
}

- (BOOL)isFlipped {
  return YES;
}

- (NSView*)hitTest:(NSPoint)point {
  NSView* view = [super hitTest:point];
  return view == self ? nil : view;
}

- (void)place:(NSRect)place ofSize:(NSSize)size {
  _newFrames = kNewFrames;
  [self put:place ofSize:size];
}

- (void)put:(NSRect)place ofSize:(NSSize)size {
  if (!NSEqualRects(_clip.frame, place)) {
    _clip.frame = place;
  }
  const NSRect page = {NSZeroPoint, size};
  if (!NSEqualRects(_page.frame, page)) {
    _page.frame = page;
  }
  [self showAt:place];
}

- (BOOL)move:(NSRect)place ofSize:(NSSize)size {
  // From out of sight, or to there, it's only once.
  if (!NSIntersectsRect(place, self.bounds) ||
      !NSIntersectsRect(_clip.frame, self.bounds) ||
      !NSEqualSizes(_page.frame.size, size)) {
    [self place:place ofSize:size];
    return NO;
  }
  if (_newFrames > 0) {
    --_newFrames;
    [self put:place ofSize:size];
    return NO;
  }
  [self showAt:place];
  return !NSEqualRects(place, _clip.frame);
}

- (void)settle {
  if (!NSEqualRects(_place, _clip.frame)) {
    [self put:_place ofSize:_page.frame.size];
  }
}

// As AppKit has a view's layer there. Scaled by one over it instead, the window
// server at times leaves out what's behind its corners.
- (void)showAt:(NSRect)place {
  _place = place;
  const NSSize size = _page.frame.size;
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  _clip.layer.frame = place;
  _clip.layer.sublayerTransform =
      size.width > 0 && size.height > 0
          ? CATransform3DMakeScale(NSWidth(place) / size.width,
                                   NSHeight(place) / size.height, 1)
          : CATransform3DIdentity;
  _dimming.frame = CGRect{CGPointZero, size};
  [CATransaction commit];
}

// Each is as round as the others, or square.
- (void)round:(const gfx::RoundedCornersF&)corners {
  // By the view's own coordinates, which go up.
  CACornerMask rounded = 0;
  rounded |= corners.upper_left() ? kCALayerMinXMaxYCorner : 0;
  rounded |= corners.upper_right() ? kCALayerMaxXMaxYCorner : 0;
  rounded |= corners.lower_right() ? kCALayerMaxXMinYCorner : 0;
  rounded |= corners.lower_left() ? kCALayerMinXMinYCorner : 0;
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  _clip.layer.maskedCorners = rounded;
  _clip.layer.cornerRadius =
      std::max({corners.upper_left(), corners.upper_right(),
                corners.lower_right(), corners.lower_left()});
  [CATransaction commit];
}

- (void)slide:(CGFloat)x {
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  _clip.layer.sublayerTransform = CATransform3DMakeTranslation(x, 0, 0);
  [CATransaction commit];
}

- (void)cover:(CGFloat)cover blur:(CGFloat)blur dimming:(CGFloat)dimming {
  if (cover == 0 && !_dimming) {
    return;
  }
  if (!_dimming) {
    _dimming = [CALayer layer];
    _dimming.backgroundColor = NSColor.blackColor.CGColor;
    _dimming.zPosition = 1;
    _dimming.frame = _page.frame;
    [_clip.layer addSublayer:_dimming];
    _blur = [[FiberViewBlur alloc] initWithView:_page];
  }
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  _dimming.opacity = cover * dimming;
  [CATransaction commit];
  [_blur setRadius:cover * blur duration:0];
}

- (void)letGo {
  [_blur setRadius:0 duration:0];
  if (_page.superview == _clip) {
    [_page removeFromSuperview];
  }
}

@end

// The gap between a split's pages is where none of them is, so it's this that
// has the pointer there.
@interface FiberPagesContainer : NSView
@property(nonatomic, assign) fiber::PagesViewMac* owner;
@end

@implementation FiberPagesContainer

@synthesize owner = _owner;

- (BOOL)isFlipped {
  return YES;
}

- (BOOL)wantsUpdateLayer {
  return YES;
}

- (void)updateLayer {
  // Which a New Tab page has too (new_tab_page_ui.cc).
  self.layer.backgroundColor = NSColor.windowBackgroundColor.CGColor;
}

- (void)setFrameSize:(NSSize)size {
  const BOOL changed = !NSEqualSizes(size, self.frame.size);
  [super setFrameSize:size];
  if (changed && self.owner) {
    self.owner->LayOut();
  }
}

- (void)resetCursorRects {
  if (self.owner) {
    const gfx::Rect gap = self.owner->GetSplitGap();
    if (!gap.IsEmpty()) {
      [self addCursorRect:gap.ToCGRect() cursor:NSCursor.columnResizeCursor];
    }
  }
}

- (CGFloat)xOf:(NSEvent*)event {
  return [self convertPoint:event.locationInWindow fromView:nil].x;
}

- (void)mouseDown:(NSEvent*)event {
  const NSPoint at = [self convertPoint:event.locationInWindow fromView:nil];
  if (self.owner && NSPointInRect(at, self.owner->GetSplitGap().ToCGRect())) {
    self.owner->PressSplitGap(at.x, event.clickCount == 2);
  }
}

- (void)mouseDragged:(NSEvent*)event {
  if (self.owner) {
    self.owner->DragSplitGap([self xOf:event]);
  }
}

- (void)mouseUp:(NSEvent*)event {
  if (self.owner) {
    self.owner->ReleaseSplitGap();
  }
}

@end

namespace fiber {

PagesViewMac::PagesViewMac(Delegate* delegate, NSView* parent)
    : PagesView(delegate),
      container_([[FiberPagesContainer alloc] initWithFrame:parent.bounds]),
      blur_([[FiberViewBlur alloc] initWithView:container_]),
      settles_(
          FROM_HERE,
          kSettleDelay,
          base::BindRepeating(&PagesViewMac::Settle, base::Unretained(this))) {
  container_.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
  container_.wantsLayer = YES;
  container_.layer.masksToBounds = YES;
  SetRoundsCorners(true);
  container_.owner = this;
  [parent addSubview:container_];
  cards_behind_ = [[FiberPageCards alloc] initWithFrame:container_.bounds];
  cards_ = [[FiberPageCards alloc] initWithFrame:container_.bounds];
  [container_ addSubview:cards_behind_];
  [container_ addSubview:cards_];
  // The pages are between them, wherever AppKit has those.
  cards_behind_.layer.zPosition = -1;
  cards_.layer.zPosition = 1;
}

PagesViewMac::~PagesViewMac() {
  container_.owner = nullptr;
  for (auto& [contents, pane] : panes_) {
    [pane letGo];
  }
  [container_ removeFromSuperview];
}

NSView* PagesViewMac::view() const {
  return container_;
}

void PagesViewMac::SetRoundsCorners(bool rounds) {
  container_.layer.cornerRadius = rounds ? kCornerRadius : 0;
}

void PagesViewMac::SetBlur(float amount) {
  if (!has_veil_) {
    [blur_ setRadius:amount * kVeilBlur duration:0];
  }
}

void PagesViewMac::SetVeil(CGFloat amount, NSTimeInterval duration) {
  has_veil_ = amount > 0;
  [blur_ setRadius:amount * kVeilBlur duration:duration];
}

gfx::Size PagesViewMac::GetSize() const {
  return gfx::Size(NSSizeToCGSize(container_.bounds.size));
}

FiberPagePane* PagesViewMac::PaneFor(content::WebContents* contents) const {
  auto pane = panes_.find(contents);
  return pane != panes_.end() ? pane->second : nil;
}

void PagesViewMac::ShowPages() {
  const std::vector<Page> shown = pages();
  std::vector<FiberPagePane*> left;
  std::erase_if(panes_, [&](const auto& entry) {
    if (std::ranges::contains(shown, entry.first, [](const Page& page) {
          return static_cast<const void*>(page.contents.get());
        })) {
      return false;
    }
    left.push_back(entry.second);
    return true;
  });
  for (FiberPagePane* pane : left) {
    [pane letGo];
    [pane removeFromSuperview];
  }
  auto show = [&](bool in_front, bool devtools) {
    for (const Page& page : shown) {
      if (shown != pages()) {
        return;
      }
      const bool is_in_front = page.leaves ||
                               page.place == Page::Place::kPeek ||
                               page.place == Page::Place::kFront;
      if (is_in_front != in_front ||
          (page.place == Page::Place::kDevTools) != devtools) {
        continue;
      }
      FiberPagePane* pane = PaneFor(page.contents);
      if (!pane) {
        // Taking it from another window, or putting it in one, is what tells
        // the tab whether it's visible.
        pane = [[FiberPagePane alloc]
            initWithPage:page.contents->GetNativeView().GetNativeNSView()];
        pane.frame = container_.bounds;
        panes_[page.contents.get()] = pane;
      }
      pane.hidden = IsHidden(page.contents);
      // Moving a view that's in its place already would take its focus.
      if (container_.subviews.lastObject != pane &&
          (!pane.superview || in_front)) {
        [container_ addSubview:pane
                    positioned:devtools ? NSWindowBelow : NSWindowAbove
                    relativeTo:nil];
      }
    }
  };
  show(/*in_front=*/false, /*devtools=*/true);
  show(/*in_front=*/false, /*devtools=*/false);
  show(/*in_front=*/true, /*devtools=*/false);
}

void PagesViewMac::PlacePage(content::WebContents* contents,
                             const gfx::Rect& bounds) {
  [PaneFor(contents) place:bounds.ToCGRect() ofSize:bounds.size().ToCGSize()];
  [container_.window invalidateCursorRectsForView:container_];
}

void PagesViewMac::Transform(content::WebContents* contents,
                             const FiberUiPanel* card) {
  FiberPagePane* pane = PaneFor(contents);
  const gfx::Rect bounds = BoundsOf(contents);
  const NSRect place =
      card ? NSMakeRect(card->x, card->y, card->width, card->height)
           : bounds.ToCGRect();
  const NSSize size = bounds.size().ToCGSize();
  if (!card) {
    [pane place:place ofSize:size];
  } else if ([pane move:place ofSize:size]) {
    settles_.Reset();
  }
  pane.alphaValue = card ? card->opacity : 1;
}

float PagesViewMac::RadiusAt(Page::Place place) const {
  switch (place) {
    case Page::Place::kPeek:
      return kPeekCornerRadius;
    case Page::Place::kLeft:
    case Page::Place::kRight:
      return kCornerRadius;
    default:
      return 0;
  }
}

void PagesViewMac::SetBackdrop(const SkBitmap& picture) {
  CALayer* last = backdrop_;
  backdrop_ = nil;
  if (picture.drawsNothing()) {
    [last removeFromSuperlayer];
    return;
  }
  base::apple::ScopedCFTypeRef<CGImageRef> image(SkCreateCGImageRef(picture));
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  backdrop_ = [CALayer layer];
  backdrop_.contents = (__bridge id)image.get();
  backdrop_.frame = container_.layer.bounds;
  backdrop_.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
  // Behind the pages, which are AppKit's to put in order.
  backdrop_.zPosition = -2;
  [container_.layer addSublayer:backdrop_];
  [CATransaction commit];
  if (last) {
    CABasicAnimation* fade = [CABasicAnimation animationWithKeyPath:@"opacity"];
    fade.fromValue = @0;
    fade.toValue = @1;
    fade.duration = kBackdropFade;
    [CATransaction begin];
    [CATransaction setCompletionBlock:^{
      [last removeFromSuperlayer];
    }];
    [backdrop_ addAnimation:fade forKey:@"opacity"];
    [CATransaction commit];
  }
}

void PagesViewMac::ShowCards(const std::vector<Card>& cards) {
  [CATransaction begin];
  [CATransaction setDisableActions:YES];
  [cards_behind_ showCards:cards behind:YES];
  [cards_ showCards:cards behind:NO];
  [CATransaction commit];
}

void PagesViewMac::Settle() {
  for (auto& [contents, pane] : panes_) {
    [pane settle];
  }
}

void PagesViewMac::Round(content::WebContents* contents, const float* radius) {
  [PaneFor(contents)
      round:CornersOf(contents, radius ? *radius : RadiusOf(contents))];
}

void PagesViewMac::Slide(content::WebContents* contents, float x) {
  [PaneFor(contents) slide:x];
}

void PagesViewMac::Cover(content::WebContents* contents, float cover) {
  [PaneFor(contents) cover:cover blur:kCoverBlur dimming:kCoverDimming];
}

}  // namespace fiber
