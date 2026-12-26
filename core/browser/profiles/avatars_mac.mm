#import <AppKit/AppKit.h>

#include <array>

#include "base/apple/foundation_util.h"
#include "base/memory/ref_counted_memory.h"
#include "fiber/browser/hooks/built_in_icons.h"

namespace fiber {

namespace {

// An avatar is a symbol on a colored disc, by Chrome's numbering for its own
// (profile_avatar_icon_util.h): 26 is the placeholder, and those after it are
// what a profile can pick.
constexpr size_t kPlaceholder = 26;

struct Avatar {
  NSString* symbol;
  NSColor* color;
  const char16_t* label;
};

Avatar AvatarAt(size_t index) {
  const auto avatars = std::to_array<Avatar>({
      {@"person.fill", NSColor.systemGrayColor, u"Person"},
      {@"cat.fill", NSColor.systemOrangeColor, u"Cat"},
      {@"dog.fill", NSColor.systemBrownColor, u"Dog"},
      {@"hare.fill", NSColor.systemPinkColor, u"Rabbit"},
      {@"tortoise.fill", NSColor.systemGreenColor, u"Turtle"},
      {@"bird.fill", NSColor.systemTealColor, u"Bird"},
      {@"fish.fill", NSColor.systemBlueColor, u"Fish"},
      {@"ladybug.fill", NSColor.systemRedColor, u"Ladybug"},
      {@"pawprint.fill", NSColor.systemIndigoColor, u"Paw Print"},
      {@"leaf.fill", NSColor.systemMintColor, u"Leaf"},
      {@"tree.fill", NSColor.systemGreenColor, u"Tree"},
      {@"camera.macro", NSColor.systemPurpleColor, u"Flower"},
      {@"sun.max.fill", NSColor.systemOrangeColor, u"Sun"},
      {@"moon.fill", NSColor.systemIndigoColor, u"Moon"},
      {@"star.fill", NSColor.systemYellowColor, u"Star"},
      {@"bolt.fill", NSColor.systemPurpleColor, u"Lightning"},
      {@"flame.fill", NSColor.systemRedColor, u"Flame"},
      {@"drop.fill", NSColor.systemCyanColor, u"Drop"},
      {@"snowflake", NSColor.systemTealColor, u"Snowflake"},
      {@"heart.fill", NSColor.systemPinkColor, u"Heart"},
      {@"music.note", NSColor.systemRedColor, u"Music"},
      {@"gamecontroller.fill", NSColor.systemPurpleColor, u"Game Controller"},
      {@"paintpalette.fill", NSColor.systemOrangeColor, u"Palette"},
      {@"book.fill", NSColor.systemBrownColor, u"Book"},
      {@"cup.and.saucer.fill", NSColor.systemBrownColor, u"Coffee"},
      {@"airplane", NSColor.systemBlueColor, u"Airplane"},
      {@"briefcase.fill", NSColor.systemGrayColor, u"Briefcase"},
      {@"house.fill", NSColor.systemGreenColor, u"House"},
      {@"graduationcap.fill", NSColor.systemIndigoColor, u"Graduation Cap"},
      {@"globe.americas.fill", NSColor.systemBlueColor, u"Globe"},
  });
  const size_t at = index - kPlaceholder;
  return index >= kPlaceholder && at < avatars.size() ? avatars[at]
                                                      : avatars[0];
}

void Draw(const Avatar& avatar, NSRect rect) {
  NSGradient* gradient = [[NSGradient alloc]
      initWithStartingColor:[avatar.color
                                blendedColorWithFraction:0.25
                                                 ofColor:NSColor.whiteColor]
                endingColor:[avatar.color
                                blendedColorWithFraction:0.2
                                                 ofColor:NSColor.blackColor]];
  [gradient drawInBezierPath:[NSBezierPath bezierPathWithOvalInRect:rect]
                       angle:-90];
  NSImageSymbolConfiguration* look = [[NSImageSymbolConfiguration
      configurationWithPointSize:NSHeight(rect) * 0.44
                          weight:NSFontWeightSemibold]
      configurationByApplyingConfiguration:[NSImageSymbolConfiguration
                                               configurationWithPaletteColors:@[
                                                 NSColor.whiteColor
                                               ]]];
  NSImage* symbol = [[NSImage imageWithSystemSymbolName:avatar.symbol
                               accessibilityDescription:nil]
      imageWithSymbolConfiguration:look];
  const NSSize size = symbol.size;
  [symbol drawInRect:NSMakeRect(NSMidX(rect) - size.width / 2,
                                NSMidY(rect) - size.height / 2, size.width,
                                size.height)];
}

}  // namespace

scoped_refptr<base::RefCountedMemory> BuiltInAvatar(size_t index, int pixels) {
  NSBitmapImageRep* bitmap =
      [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:nullptr
                                              pixelsWide:pixels
                                              pixelsHigh:pixels
                                           bitsPerSample:8
                                         samplesPerPixel:4
                                                hasAlpha:YES
                                                isPlanar:NO
                                          colorSpaceName:NSDeviceRGBColorSpace
                                             bytesPerRow:0
                                            bitsPerPixel:0];
  [NSGraphicsContext saveGraphicsState];
  NSGraphicsContext.currentContext =
      [NSGraphicsContext graphicsContextWithBitmapImageRep:bitmap];
  Draw(AvatarAt(index), NSMakeRect(0, 0, pixels, pixels));
  [NSGraphicsContext restoreGraphicsState];
  return base::MakeRefCounted<base::RefCountedBytes>(base::apple::NSDataToSpan(
      [bitmap representationUsingType:NSBitmapImageFileTypePNG
                           properties:@{}]));
}

std::u16string BuiltInAvatarLabel(size_t index) {
  return AvatarAt(index).label;
}

}  // namespace fiber
