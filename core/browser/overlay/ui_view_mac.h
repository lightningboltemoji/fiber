#ifndef FIBER_BROWSER_OVERLAY_UI_VIEW_MAC_H_
#define FIBER_BROWSER_OVERLAY_UI_VIEW_MAC_H_

#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>

#include <span>

#include "fiber/frontend/fiber_ui.h"

// What the main menu does to a text field.
typedef NS_ENUM(NSInteger, FiberUiEdit) {
  FiberUiEditCopy,
  FiberUiEditCut,
  FiberUiEditPaste,
  FiberUiEditSelectAll,
  FiberUiEditUndo,
  FiberUiEditRedo,
};

// What a FiberUiView asks of its owner, whose UI it shows.
@protocol FiberUiViewDelegate
// Once for each of the display's frames, between -startFrames and -stopFrames.
- (void)uiViewWantsFrame;
- (void)uiViewDidResize;
- (void)uiViewDidChangeFocus:(BOOL)focused;
// A key the input method has no use for. Returns whether the UI does.
- (BOOL)uiViewKeyDown:(NSEvent*)event;
- (void)uiViewOptionDidChange:(BOOL)held;
- (void)uiViewControlDidRelease;
// Text from the input method: what it's composing, with the selection in it,
// and then what it settles on.
- (void)uiViewCompose:(NSString*)text selection:(NSRange)selection;
- (void)uiViewCommit:(NSString*)text;
// What's in the text field that has the keyboard, and what's selected of it. An
// empty string for a password.
- (NSString*)uiViewText:(NSRange*)selection;
- (void)uiViewSelect:(NSRange)range;
// Whether a text field has the keyboard, and where its caret is.
- (BOOL)uiViewCaret:(NSRect*)caret;
- (void)uiViewEdit:(FiberUiEdit)edit;
// As fiber_ui_key() has it.
- (void)uiViewPressKey:(const char*)key shift:(BOOL)shift;
- (void)uiViewPressNode:(uint64_t)node rightButton:(BOOL)rightButton;
// To have -updateAccessibility: called now, as something first asks for it.
- (void)uiViewWantsAccessibility;
@end

// Liquid Glass with a pronounced rim: a second layer of it inset in the first,
// so that each draws its edge and the band between them is a thick border.
@interface FiberGlassPanel : NSView
- (void)placeAt:(NSRect)frame radius:(CGFloat)radius;
@end

// Shows what a FiberUi draws, over a window's pages, blurred around the tabs:
// its shades, then Liquid Glass the shape of each of its panels, and its
// picture over that. It has the keyboard while the UI does, and tells the input
// method and VoiceOver of the UI, but gets no clicks: the window gives the UI
// those first.
@interface FiberUiView : NSView <NSTextInputClient>

- (instancetype)initWithDelegate:(id<FiberUiViewDelegate>)delegate
    NS_DESIGNATED_INITIALIZER;
- (instancetype)initWithFrame:(NSRect)frame NS_UNAVAILABLE;
- (instancetype)initWithCoder:(NSCoder*)coder NS_UNAVAILABLE;

- (void)startFrames;
- (void)stopFrames;

// What the UI draws into, hidden to begin with.
@property(nonatomic, readonly) CAMetalLayer* picture;
// When the display asked for the frame that's going on, as Core Animation has
// the time.
@property(nonatomic, readonly) CFTimeInterval frameTime;
// And when it will show it.
@property(nonatomic, readonly) CFTimeInterval frameShows;
// What's under the picture, for the glass to be over the shades.
// `blurPool` is null for none.
- (void)setPanels:(std::span<const FiberUiPanel>)panels
           shades:(std::span<const FiberUiShade>)shades
         blurPool:(const FiberUiShade*)blurPool;

// Has the input method follow the text field, if there's one, and its text kept
// from other apps for a password.
- (void)updateTextInput:(BOOL)isPassword;
// Whether a screen reader or the like has asked for the UI, and so has to hear
// how it changes.
@property(nonatomic, readonly) BOOL accessibilityAsked;
- (void)updateAccessibility:(std::span<const FiberUiNode>)nodes;

// The text of a key the UI is being given, or nil for one that types nothing.
+ (NSString*)textOfKey:(NSEvent*)event;

@end

#endif  // FIBER_BROWSER_OVERLAY_UI_VIEW_MAC_H_
