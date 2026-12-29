#import "fiber/browser/overlay/ui_view_mac.h"

#include <algorithm>
#include <cmath>
#include <map>
#include <utility>
#include <vector>

// CAFilter's, which is private.
@interface NSObject (FiberFilter)
+ (id)filterWithType:(NSString*)type;
@end

namespace {

// How much the page is blurred around the tabs.
constexpr CGFloat kPageBlur = 24;
// Out of any window's sight.
constexpr CGFloat kAway = 100000;

// A layer of what's behind it, blurred, which its mask gives a shape. No public
// API blurs that without a material's tint, so it's what NSVisualEffectView is
// built on, or nil if there's no longer such a thing.
CALayer* MakeBackdropBlur() {
  Class backdrop = NSClassFromString(@"CABackdropLayer");
  Class filter = NSClassFromString(@"CAFilter");
  if (![backdrop isSubclassOfClass:CALayer.class] ||
      ![filter respondsToSelector:@selector(filterWithType:)]) {
    return nil;
  }
  id blur = [filter filterWithType:@"gaussianBlur"];
  if (!blur) {
    return nil;
  }
  [blur setValue:@(kPageBlur) forKey:@"inputRadius"];
  // Or it darkens toward the layer's edges.
  [blur setValue:@YES forKey:@"inputNormalizeEdges"];
  CALayer* layer = [[backdrop alloc] init];
  layer.filters = @[ blur ];
  layer.mask = [CALayer layer];
  layer.hidden = YES;
  return layer;
}

// The band of glass around a panel's own, like the one around Safari's address
// field: from the corner radius down, how wide it is.
CGFloat RimFor(CGFloat radius) {
  return radius >= 24 ? 6 : radius >= 16 ? 5 : 0;
}

NSAccessibilityRole RoleFor(FiberUiRole role) {
  switch (role) {
    case FIBER_UI_ROLE_BUTTON:
      return NSAccessibilityButtonRole;
    case FIBER_UI_ROLE_FIELD:
    case FIBER_UI_ROLE_PASSWORD:
      return NSAccessibilityTextFieldRole;
    case FIBER_UI_ROLE_CHECKBOX:
      return NSAccessibilityCheckBoxRole;
    case FIBER_UI_ROLE_LIST:
      return NSAccessibilityListRole;
    case FIBER_UI_ROLE_MENU:
      return NSAccessibilityMenuRole;
    case FIBER_UI_ROLE_MENU_ITEM:
    case FIBER_UI_ROLE_MENU_CHECK:
      return NSAccessibilityMenuItemRole;
    case FIBER_UI_ROLE_OPTION:
      return NSAccessibilityButtonRole;
    case FIBER_UI_ROLE_DIALOG:
    case FIBER_UI_ROLE_GROUP:
      return NSAccessibilityGroupRole;
    case FIBER_UI_ROLE_TEXT:
    case FIBER_UI_ROLE_STATUS:
      return NSAccessibilityStaticTextRole;
  }
}

NSString* ToString(const char* text) {
  return text ? @(text) ?: @"" : @"";
}

// A number with Option, which the UI may have a use for, or types a symbol.
bool IsNumberWithOption(NSEvent* event) {
  constexpr NSEventModifierFlags kModifiers = NSEventModifierFlagControl |
                                              NSEventModifierFlagCommand |
                                              NSEventModifierFlagOption;
  NSString* key = [event charactersByApplyingModifiers:0];
  return (event.modifierFlags & kModifiers) == NSEventModifierFlagOption &&
         key.length == 1 &&
         [NSCharacterSet.decimalDigitCharacterSet
             characterIsMember:[key characterAtIndex:0]];
}

// Control and a letter, which the system's key bindings have for editing text.
bool IsKeyBinding(NSEvent* event) {
  constexpr NSEventModifierFlags kModifiers = NSEventModifierFlagControl |
                                              NSEventModifierFlagCommand |
                                              NSEventModifierFlagOption;
  return (event.modifierFlags & kModifiers) == NSEventModifierFlagControl &&
         event.charactersIgnoringModifiers.length == 1 &&
         [NSCharacterSet.letterCharacterSet
             characterIsMember:[event.charactersIgnoringModifiers
                                   characterAtIndex:0]];
}

}  // namespace

@implementation FiberGlassPanel {
  NSGlassEffectView* _outer;
  NSGlassEffectView* _inner;
  NSView* _holder;
  // Where it shows, though its frame may be where it was.
  NSRect _place;
}

- (instancetype)init {
  if ((self = [super initWithFrame:NSZeroRect])) {
    self.wantsLayer = YES;
    _outer = [[NSGlassEffectView alloc] initWithFrame:NSZeroRect];
    _inner = [[NSGlassEffectView alloc] initWithFrame:NSZeroRect];
    _holder = [[NSView alloc] initWithFrame:NSZeroRect];
    [_holder addSubview:_inner];
    _outer.contentView = _holder;
    [self addSubview:_outer];
  }
  return self;
}

- (BOOL)isFlipped {
  return YES;
}

// Whether it can be put there without being laid out again, which is slow for
// glass.
- (BOOL)fits:(NSRect)frame radius:(CGFloat)radius {
  return NSEqualSizes(frame.size, self.frame.size) &&
         _outer.cornerRadius == radius;
}

- (CGFloat)distanceTo:(NSRect)frame {
  return std::hypot(NSMinX(frame) - NSMinX(_place),
                    NSMinY(frame) - NSMinY(_place));
}

- (void)placeAt:(NSRect)frame radius:(CGFloat)radius {
  _place = frame;
  if (![self fits:frame radius:radius]) {
    const CGFloat rim = RimFor(radius);
    // In the window, though the sidebar's comes from beyond its edge: AppKit may
    // leave out what's in no sight.
    self.frame = NSMakeRect(std::max(NSMinX(frame), 0.0), NSMinY(frame),
                            NSWidth(frame), NSHeight(frame));
    _outer.frame = self.bounds;
    _holder.frame = _outer.bounds;
    // Null for less than the rim.
    const NSRect inside = NSInsetRect(_holder.bounds, rim, rim);
    _inner.frame = NSIsEmptyRect(inside) ? NSZeroRect : inside;
    _outer.cornerRadius = radius;
    _inner.cornerRadius = std::max(radius - rim, 0.0);
    _inner.hidden = rim == 0;
  }
  // It moves what's in its layer, which AppKit has nothing to do for, and leaves
  // as it is.
  self.layer.sublayerTransform =
      CATransform3DMakeTranslation(NSMinX(frame) - NSMinX(self.frame),
                                   NSMinY(frame) - NSMinY(self.frame), 0);
}

// Hidden, it would be laid out again as it's next shown.
- (void)putAway {
  self.layer.sublayerTransform = CATransform3DMakeTranslation(-kAway, 0, 0);
}

@end

// Keeps what's in it where it is from the top as the window's height changes, as
// the picture stays until the UI next draws.
@interface FiberUnderlay : NSView
@end

@implementation FiberUnderlay

- (BOOL)isFlipped {
  return YES;
}

@end

// One of the UI's nodes, as VoiceOver has it.
@interface FiberUiElement : NSAccessibilityElement
@property(nonatomic, weak) FiberUiView* view;
@property(nonatomic) uint64_t node;
@property(nonatomic) BOOL focused;
// A text field's text, and what's selected in it.
@property(nonatomic, copy) NSString* text;
@property(nonatomic) NSRange selection;
@end

@interface FiberUiView ()
- (void)pressNode:(uint64_t)node rightButton:(BOOL)rightButton;
@end

@implementation FiberUiElement

@synthesize view = _view;
@synthesize node = _node;
@synthesize focused = _focused;
@synthesize text = _text;
@synthesize selection = _selection;

- (BOOL)accessibilityPerformPress {
  [self.view pressNode:self.node rightButton:NO];
  return YES;
}

- (BOOL)accessibilityPerformShowMenu {
  [self.view pressNode:self.node rightButton:YES];
  return YES;
}

- (BOOL)isAccessibilityFocused {
  return self.focused;
}

- (NSInteger)accessibilityNumberOfCharacters {
  return self.text.length;
}

- (NSRange)accessibilitySelectedTextRange {
  return self.selection;
}

- (NSString*)accessibilitySelectedText {
  return [self accessibilityStringForRange:self.selection];
}

- (NSRange)accessibilityVisibleCharacterRange {
  return NSMakeRange(0, self.text.length);
}

- (NSInteger)accessibilityInsertionPointLineNumber {
  return 0;
}

- (NSString*)accessibilityStringForRange:(NSRange)range {
  return NSMaxRange(range) <= self.text.length
             ? [self.text substringWithRange:range]
             : nil;
}

@end

@implementation FiberUiView {
  __weak id<FiberUiViewDelegate> _delegate;
  NSView* _shadesView;
  // Under the shades, or nil.
  CALayer* _blurPool;
  NSMutableArray<CALayer*>* _shades;
  NSView* _glass;
  NSMutableArray<FiberGlassPanel*>* _panels;
  CADisplayLink* _displayLink;
  // Composing, in the UI's text field.
  NSString* _marked;
  // Set while the input method has a key, until it says it has no use for it.
  NSEvent* _key;
  BOOL _keyIsUnused;
  BOOL _hasField;
  BOOL _isPassword;
  std::map<uint64_t, FiberUiElement*> _elements;
  NSArray<FiberUiElement*>* _roots;
  uint64_t _focusedNode;
}

@synthesize picture = _picture;
@synthesize frameTime = _frameTime;
@synthesize frameShows = _frameShows;
@synthesize accessibilityAsked = _accessibilityAsked;

- (instancetype)initWithDelegate:(id<FiberUiViewDelegate>)delegate {
  if ((self = [super initWithFrame:NSZeroRect])) {
    _delegate = delegate;
    _panels = [NSMutableArray array];
    _shades = [NSMutableArray array];
    _roots = @[];
    self.wantsLayer = YES;
    self.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    // Fiber's panels are dark over any page.
    self.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    _shadesView = [[FiberUnderlay alloc] initWithFrame:NSZeroRect];
    _shadesView.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    _shadesView.wantsLayer = YES;
    [self addSubview:_shadesView];
    if ((_blurPool = MakeBackdropBlur())) {
      [_shadesView.layer addSublayer:_blurPool];
    }
    _glass = [[FiberUnderlay alloc] initWithFrame:NSZeroRect];
    _glass.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [self addSubview:_glass];
    NSView* holder = [[NSView alloc] initWithFrame:NSZeroRect];
    holder.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    _picture = [CAMetalLayer layer];
    // With the glass under it.
    _picture.presentsWithTransaction = YES;
    _picture.contentsGravity = kCAGravityTopLeft;
    _picture.hidden = YES;
    holder.layer = _picture;
    holder.wantsLayer = YES;
    [self addSubview:holder];
  }
  return self;
}

// The window gives the UI its clicks.
- (NSView*)hitTest:(NSPoint)point {
  return nil;
}

- (void)setFrameSize:(NSSize)size {
  const BOOL changed = !NSEqualSizes(size, self.frame.size);
  [super setFrameSize:size];
  if (changed) {
    [_delegate uiViewDidResize];
  }
}

- (void)viewDidChangeBackingProperties {
  [super viewDidChangeBackingProperties];
  [_delegate uiViewDidResize];
}

// MARK: Drawing

- (void)startFrames {
  if (!_displayLink && self.window) {
    _displayLink = [self displayLinkWithTarget:self
                                      selector:@selector(displayFrame:)];
    [_displayLink addToRunLoop:NSRunLoop.mainRunLoop
                       forMode:NSRunLoopCommonModes];
  }
  // A display that can slow down does, unless it's told not to. The window may
  // have gone to another since.
  if (const float most = self.window.screen.maximumFramesPerSecond; most > 0) {
    _displayLink.preferredFrameRateRange =
        CAFrameRateRangeMake(std::min(most, 60.f), most, most);
  }
  _displayLink.paused = NO;
}

- (void)stopFrames {
  _displayLink.paused = YES;
}

- (void)viewWillMoveToWindow:(NSWindow*)window {
  [super viewWillMoveToWindow:window];
  [_displayLink invalidate];
  _displayLink = nil;
}

- (void)displayFrame:(CADisplayLink*)link {
  _frameTime = link.timestamp;
  _frameShows = link.targetTimestamp;
  [_delegate uiViewWantsFrame];
}

- (void)setPanels:(std::span<const FiberUiPanel>)panels
           shades:(std::span<const FiberUiShade>)shades
         blurPool:(const FiberUiShade*)blurPool {
  while (_panels.count < panels.size()) {
    FiberGlassPanel* panel = [[FiberGlassPanel alloc] init];
    [_glass addSubview:panel];
    [_panels addObject:panel];
  }
  // Each goes to the one that was there, or else to one that fits, as the others
  // have to be laid out again: one more, or less, among them moves them all on.
  NSMutableArray<FiberGlassPanel*>* free = [_panels mutableCopy];
  CGFloat order = 0;
  for (const FiberUiPanel& panel : panels) {
    const NSRect place =
        NSMakeRect(panel.x, panel.y, panel.width, panel.height);
    FiberGlassPanel* best = nil;
    for (FiberGlassPanel* glass in free) {
      const BOOL fits = [glass fits:place radius:panel.radius];
      const BOOL best_fits = [best fits:place radius:panel.radius];
      if (!best || (fits && !best_fits) ||
          (fits == best_fits &&
           [glass distanceTo:place] < [best distanceTo:place])) {
        best = glass;
      }
    }
    [free removeObject:best];
    [best placeAt:place radius:panel.radius];
    best.alphaValue = panel.opacity;
    best.layer.zPosition = order++;
  }
  for (FiberGlassPanel* glass in free) {
    [glass putAway];
  }
  while (_shades.count < shades.size()) {
    CALayer* shade = [CALayer layer];
    [_shadesView.layer addSublayer:shade];
    [_shades addObject:shade];
  }
  for (NSUInteger i = 0; i < _shades.count; ++i) {
    _shades[i].hidden = i >= shades.size();
    if (i < shades.size()) {
      [self placeShade:_shades[i] as:shades[i]];
    }
  }
  _blurPool.hidden = !blurPool;
  if (blurPool) {
    [self placeBlurPoolAs:*blurPool];
  }
}

// The mask fades it in and out: a layer that's see-through itself is drawn apart
// from what's behind it, and would have nothing to blur.
- (void)placeBlurPoolAs:(const FiberUiShade&)pool {
  // Only as large as its edge reaches.
  const CGFloat reach = pool.blur * 1.5;
  const FiberUiRect& rect = pool.rect;
  _blurPool.frame =
      CGRectInset(CGRectMake(rect.x, rect.y, rect.width, rect.height), -reach,
                  -reach);
  FiberUiShade mask = pool;
  mask.rect.x = mask.rect.y = reach;
  [self placeShade:_blurPool.mask as:mask];
}

- (void)placeShade:(CALayer*)layer as:(const FiberUiShade&)shade {
  layer.frame = CGRectMake(shade.rect.x, shade.rect.y, shade.rect.width,
                           shade.rect.height);
  if (shade.blur == 0) {
    layer.backgroundColor = NSColor.blackColor.CGColor;
    layer.opacity = shade.opacity;
    layer.shadowOpacity = 0;
    return;
  }
  layer.backgroundColor = nil;
  layer.opacity = 1;
  layer.shadowColor = NSColor.blackColor.CGColor;
  layer.shadowOffset = CGSizeZero;
  layer.shadowOpacity = shade.opacity;
  layer.shadowRadius = shade.blur / 2;
  const CGFloat radius =
      std::min<CGFloat>(shade.radius, NSHeight(layer.bounds) / 2);
  CGPathRef path = CGPathCreateWithRoundedRect(layer.bounds, radius, radius,
                                               /*transform=*/nullptr);
  layer.shadowPath = path;
  CGPathRelease(path);
}

// MARK: The keyboard

- (BOOL)acceptsFirstResponder {
  return YES;
}

- (BOOL)becomeFirstResponder {
  [_delegate uiViewDidChangeFocus:YES];
  return YES;
}

- (BOOL)resignFirstResponder {
  [self unmarkText];
  [_delegate uiViewDidChangeFocus:NO];
  return YES;
}

- (void)updateTextInput:(BOOL)isPassword {
  NSRect caret;
  const BOOL hasField = [_delegate uiViewCaret:&caret];
  if (hasField != _hasField) {
    _hasField = hasField;
    [self.inputContext discardMarkedText];
    _marked = nil;
  }
  if (hasField) {
    [self.inputContext invalidateCharacterCoordinates];
  }
  if (isPassword != _isPassword) {
    _isPassword = isPassword;
    // What another keyboard composes can't be seen in one.
    self.inputContext.allowedInputSourceLocales =
        isPassword ? @[ NSAllRomanInputSourcesLocaleIdentifier ] : nil;
  }
}

+ (NSString*)textOfKey:(NSEvent*)event {
  constexpr NSEventModifierFlags kNotTyping =
      NSEventModifierFlagCommand | NSEventModifierFlagControl;
  NSString* text = event.characters;
  if (event.modifierFlags & kNotTyping || text.length == 0) {
    return nil;
  }
  const unichar first = [text characterAtIndex:0];
  // Function keys are in Unicode's private use area.
  return first < ' ' || first == 0x7f || (first >= 0xF700 && first <= 0xF8FF)
             ? nil
             : text;
}

- (void)keyDown:(NSEvent*)event {
  // Escape is an input method's while it's composing, and otherwise the UI's.
  const BOOL types = _hasField && ([FiberUiView textOfKey:event] || _marked ||
                                   event.characters.length == 0);
  if (_hasField && !_marked && IsNumberWithOption(event) &&
      [_delegate uiViewKeyDown:event]) {
    return;
  }
  if (!types && !IsKeyBinding(event)) {
    if (![_delegate uiViewKeyDown:event]) {
      // It has heard of those with Command.
      [NSApp.mainMenu performKeyEquivalent:event];
    }
    return;
  }
  _key = event;
  _keyIsUnused = NO;
  const BOOL used = [self.inputContext handleEvent:event];
  _key = nil;
  if (!used || _keyIsUnused) {
    [_delegate uiViewKeyDown:event];
  }
}

- (void)flagsChanged:(NSEvent*)event {
  [_delegate uiViewOptionDidChange:(event.modifierFlags &
                                    NSEventModifierFlagOption) != 0];
  if (!(event.modifierFlags & NSEventModifierFlagControl)) {
    [_delegate uiViewControlDidRelease];
  }
  [super flagsChanged:event];
}

// MARK: The Edit menu

- (void)copy:(id)sender {
  [_delegate uiViewEdit:FiberUiEditCopy];
}

- (void)cut:(id)sender {
  [_delegate uiViewEdit:FiberUiEditCut];
}

- (void)paste:(id)sender {
  [_delegate uiViewEdit:FiberUiEditPaste];
}

- (void)selectAll:(id)sender {
  [_delegate uiViewEdit:FiberUiEditSelectAll];
}

- (void)undo:(id)sender {
  [_delegate uiViewEdit:FiberUiEditUndo];
}

- (void)redo:(id)sender {
  [_delegate uiViewEdit:FiberUiEditRedo];
}

- (BOOL)validateMenuItem:(NSMenuItem*)item {
  // The tabs have something to undo too.
  return _hasField || item.action == @selector(undo:);
}

// MARK: NSTextInputClient

- (void)insertText:(id)string replacementRange:(NSRange)range {
  NSString* text = [string isKindOfClass:[NSAttributedString class]]
                       ? [string string]
                       : string;
  if (!_marked && range.location != NSNotFound) {
    [_delegate uiViewSelect:range];
  }
  _marked = nil;
  [_delegate uiViewCommit:text];
}

- (void)doCommandBySelector:(SEL)selector {
  if (_key && IsKeyBinding(_key) && [self runKeyBinding:selector]) {
    return;
  }
  _keyIsUnused = YES;
}

- (BOOL)runKeyBinding:(SEL)selector {
  static NSDictionary<NSString*, NSString*>* const kKeys = @{
    @"moveToBeginningOfParagraph:" : @"home",
    @"moveToBeginningOfLine:" : @"home",
    @"moveToLeftEndOfLine:" : @"home",
    @"moveToEndOfParagraph:" : @"end",
    @"moveToEndOfLine:" : @"end",
    @"moveToRightEndOfLine:" : @"end",
    @"moveBackward:" : @"left",
    @"moveLeft:" : @"left",
    @"moveForward:" : @"right",
    @"moveRight:" : @"right",
    @"moveUp:" : @"up",
    @"moveDown:" : @"down",
    @"deleteBackward:" : @"backspace",
    @"deleteForward:" : @"delete",
  };
  NSString* name = NSStringFromSelector(selector);
  if (selector == @selector(deleteToEndOfParagraph:) ||
      selector == @selector(deleteToEndOfLine:)) {
    [_delegate uiViewPressKey:"end" shift:YES];
    [_delegate uiViewPressKey:"delete" shift:NO];
    return YES;
  }
  NSString* const kSelects = @"AndModifySelection:";
  const BOOL selects = [name hasSuffix:kSelects];
  if (selects) {
    name = [[name substringToIndex:name.length - kSelects.length]
        stringByAppendingString:@":"];
  }
  NSString* key = kKeys[name];
  if (!key) {
    return NO;
  }
  [_delegate uiViewPressKey:key.UTF8String shift:selects];
  return YES;
}

- (void)setMarkedText:(id)string
        selectedRange:(NSRange)selected
     replacementRange:(NSRange)range {
  NSString* text = [string isKindOfClass:[NSAttributedString class]]
                       ? [string string]
                       : string;
  _marked = text.length ? [text copy] : nil;
  [_delegate uiViewCompose:text selection:selected];
}

- (void)unmarkText {
  if (NSString* text = _marked) {
    _marked = nil;
    [_delegate uiViewCommit:text];
  }
}

- (BOOL)hasMarkedText {
  return _marked != nil;
}

- (NSRange)markedRange {
  return _marked ? NSMakeRange(0, _marked.length) : NSMakeRange(NSNotFound, 0);
}

- (NSRange)selectedRange {
  if (_marked) {
    return NSMakeRange(_marked.length, 0);
  }
  NSRange selection;
  [_delegate uiViewText:&selection];
  return selection;
}

- (NSArray<NSAttributedStringKey>*)validAttributesForMarkedText {
  return @[];
}

- (NSAttributedString*)attributedSubstringForProposedRange:(NSRange)range
                                               actualRange:
                                                   (NSRangePointer)actual {
  NSRange selection;
  NSString* text = [_delegate uiViewText:&selection];
  const NSRange within =
      NSIntersectionRange(range, NSMakeRange(0, text.length));
  if (_marked || within.length == 0) {
    return nil;
  }
  if (actual) {
    *actual = within;
  }
  return [[NSAttributedString alloc]
      initWithString:[text substringWithRange:within]];
}

- (NSUInteger)characterIndexForPoint:(NSPoint)point {
  return NSNotFound;
}

- (NSRect)firstRectForCharacterRange:(NSRange)range
                         actualRange:(NSRangePointer)actual {
  NSRect caret;
  if (![_delegate uiViewCaret:&caret]) {
    return NSZeroRect;
  }
  caret.origin.y = NSHeight(self.bounds) - NSMaxY(caret);
  return [self.window convertRectToScreen:[self convertRect:caret toView:nil]];
}

// MARK: Accessibility

- (void)pressNode:(uint64_t)node rightButton:(BOOL)rightButton {
  [_delegate uiViewPressNode:node rightButton:rightButton];
}

- (BOOL)isAccessibilityElement {
  return NO;
}

- (void)askAccessibility {
  if (!_accessibilityAsked) {
    [_delegate uiViewWantsAccessibility];
    _accessibilityAsked = YES;
  }
}

- (NSArray*)accessibilityChildren {
  [self askAccessibility];
  return _roots;
}

- (id)accessibilityFocusedUIElement {
  [self askAccessibility];
  auto focused = _elements.find(_focusedNode);
  return focused != _elements.end() ? focused->second : nil;
}

- (void)updateAccessibility:(std::span<const FiberUiNode>)nodes {
  // What asks first is about to be told all of it.
  const BOOL tells = _accessibilityAsked;
  const NSUInteger count = nodes.size();
  std::map<uint64_t, FiberUiElement*> kept;
  NSMutableArray<FiberUiElement*>* placed = [NSMutableArray array];
  NSMutableArray<FiberUiElement*>* roots = [NSMutableArray array];
  std::vector<NSMutableArray*> children(count);
  uint64_t focused = 0;
  bool changed = count != _elements.size();
  for (NSUInteger i = 0; i < count; ++i) {
    const FiberUiNode& node = nodes[i];
    auto known = _elements.find(node.id);
    FiberUiElement* element;
    if (known != _elements.end()) {
      element = known->second;
    } else {
      element = [[FiberUiElement alloc] init];
      element.view = self;
      element.node = node.id;
      changed = true;
    }
    NSString* name = ToString(node.name);
    const BOOL reads = node.role == FIBER_UI_ROLE_STATUS &&
                       ![element.accessibilityValue isEqual:name];
    element.accessibilityRole = RoleFor(node.role);
    if (node.role == FIBER_UI_ROLE_PASSWORD) {
      element.accessibilitySubrole = NSAccessibilitySecureTextFieldSubrole;
    }
    if (node.role == FIBER_UI_ROLE_TEXT || node.role == FIBER_UI_ROLE_STATUS) {
      element.accessibilityValue = name;
    } else {
      element.accessibilityLabel = name;
      element.accessibilityValue = node.role == FIBER_UI_ROLE_MENU_CHECK ||
                                           node.role == FIBER_UI_ROLE_CHECKBOX
                                       ? @(node.checked)
                                   : node.role == FIBER_UI_ROLE_FIELD
                                       ? ToString(node.value)
                                       : nil;
    }
    if (node.role == FIBER_UI_ROLE_FIELD && node.selection_start >= 0) {
      NSString* text = ToString(node.value);
      const int start = std::min(node.selection_start, node.selection_end);
      const NSRange selection = NSMakeRange(
          start, std::max(node.selection_start, node.selection_end) - start);
      const BOOL typed = ![text isEqual:element.text];
      const BOOL moved = !NSEqualRanges(selection, element.selection);
      element.text = text;
      element.selection = selection;
      if (tells && typed) {
        NSAccessibilityPostNotification(
            element, NSAccessibilityValueChangedNotification);
      }
      if (tells && (typed || moved)) {
        NSAccessibilityPostNotification(
            element, NSAccessibilitySelectedTextChangedNotification);
      }
    }
    element.accessibilitySelected = node.selected;
    const NSRect frame = NSMakeRect(
        node.rect.x, NSHeight(self.bounds) - node.rect.y - node.rect.height,
        node.rect.width, node.rect.height);
    element.accessibilityFrame =
        [self.window convertRectToScreen:[self convertRect:frame toView:nil]];
    element.focused = node.focused && self.window.firstResponder == self;
    if (element.focused) {
      focused = node.id;
    }
    if (node.parent >= 0) {
      if (!children[node.parent]) {
        children[node.parent] = [NSMutableArray array];
      }
      [children[node.parent] addObject:element];
      element.accessibilityParent = placed[node.parent];
    } else {
      [roots addObject:element];
      element.accessibilityParent = self;
    }
    [placed addObject:element];
    kept[node.id] = element;
    if (tells && reads && name.length) {
      NSAccessibilityPostNotificationWithUserInfo(
          self.window, NSAccessibilityAnnouncementRequestedNotification, @{
            NSAccessibilityAnnouncementKey : name,
            NSAccessibilityPriorityKey : @(NSAccessibilityPriorityMedium),
          });
    }
  }
  for (NSUInteger i = 0; i < count; ++i) {
    placed[i].accessibilityChildren = children[i];
  }
  _roots = roots;
  _elements = std::move(kept);
  if (tells && changed) {
    NSAccessibilityPostNotification(self,
                                    NSAccessibilityLayoutChangedNotification);
  }
  if (std::exchange(_focusedNode, focused) != focused && focused && tells) {
    NSAccessibilityPostNotification(
        _elements[focused], NSAccessibilityFocusedUIElementChangedNotification);
  }
}

@end
