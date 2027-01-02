#import "fiber/browser/overlay/ui_view_mac.h"

#include <algorithm>
#include <map>
#include <utility>
#include <vector>

#import "fiber/browser/overlay/glass_mac.h"

namespace {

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

NSRect PlaceOf(const FiberUiPanel& panel) {
  return NSMakeRect(panel.x, panel.y, panel.width, panel.height);
}

bool Overlaps(const FiberUiPanel& panel,
              const std::vector<FiberUiPanel>& others) {
  return std::ranges::any_of(others, [&panel](const FiberUiPanel& other) {
    return NSIntersectsRect(PlaceOf(panel), PlaceOf(other));
  });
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
  NSMutableArray<CALayer*>* _shades;
  NSView* _glass;
  // Each over the one before.
  NSMutableArray<FiberGlass*>* _layers;
  CADisplayLink* _displayLink;
  // Composing, in the UI's text field.
  NSString* _marked;
  // The key the input method is being given, and whether it turned it down.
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
    _layers = [NSMutableArray array];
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
           shades:(std::span<const FiberUiShade>)shades {
  // All in one layer, as each costs about the same however much glass is in it,
  // but for what's over other glass, which would merge with that, and what's
  // fading, which only a whole layer can. What isn't is in the first, for it to
  // stay there as others come and go.
  struct Layer {
    float opacity;
    std::vector<FiberUiPanel> panels;
  };
  std::vector<Layer> layers = {{.opacity = 1}};
  for (const FiberUiPanel& panel : panels) {
    if (panel.opacity <= 0) {
      continue;
    }
    auto at = layers.end();
    while (at != layers.begin() && !Overlaps(panel, std::prev(at)->panels)) {
      --at;
    }
    at = std::ranges::find(at, layers.end(), panel.opacity, &Layer::opacity);
    if (at == layers.end()) {
      at = layers.insert(at, {.opacity = panel.opacity});
    }
    at->panels.push_back(panel);
  }
  while (_layers.count < layers.size()) {
    FiberGlass* layer = [[FiberGlass alloc] initWithFrame:_glass.bounds];
    [_glass addSubview:layer];
    [_layers addObject:layer];
  }
  for (NSUInteger i = 0; i < _layers.count; ++i) {
    const BOOL shows = i < layers.size();
    _layers[i].alphaValue = shows ? layers[i].opacity : 1;
    [_layers[i] setPanels:shows ? std::span(std::as_const(layers[i].panels))
                                : std::span<const FiberUiPanel>()];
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
}

- (void)placeShade:(CALayer*)layer as:(const FiberUiShade&)shade {
  layer.frame = CGRectMake(shade.rect.x, shade.rect.y, shade.rect.width,
                           shade.rect.height);
  layer.backgroundColor = NSColor.blackColor.CGColor;
  layer.cornerRadius = shade.radius;
  layer.opacity = shade.opacity;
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
