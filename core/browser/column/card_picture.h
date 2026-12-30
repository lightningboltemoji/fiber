#ifndef FIBER_BROWSER_COLUMN_CARD_PICTURE_H_
#define FIBER_BROWSER_COLUMN_CARD_PICTURE_H_

#include "base/memory/ref_counted.h"
#include "build/build_config.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/geometry/size.h"
#include "ui/gfx/geometry/size_f.h"

#if BUILDFLAG(IS_MAC)
#include "ui/gfx/mac/io_surface.h"
#else
#include "ui/gfx/image/image_skia.h"
#endif

namespace fiber {

// A picture for a card, in what the platform's compositor draws from as it is,
// so that showing one takes no time. It's made on any thread, better not the
// UI's: a page's is megabytes.
class CardPicture : public base::RefCountedThreadSafe<CardPicture> {
 public:
  // Null for an empty bitmap. It fills its card, unless it has a size of its
  // own, in the middle of a plain one.
  static scoped_refptr<CardPicture> Make(const SkBitmap& bitmap,
                                         const gfx::SizeF& size = {});
  // Of a page that was laid out as large as `page`. A soft one is too blurred
  // to tell by, and so is right for the page at any size.
  static scoped_refptr<CardPicture> MakeOfPage(const SkBitmap& bitmap,
                                               const gfx::Size& page,
                                               bool is_soft);
  // With a size of its own, in the middle of `behind`, if that isn't null.
  static scoped_refptr<CardPicture> MakeOver(scoped_refptr<CardPicture> behind,
                                             const SkBitmap& bitmap,
                                             const gfx::SizeF& size);
  CardPicture(const CardPicture&) = delete;
  CardPicture& operator=(const CardPicture&) = delete;

  // Empty for one that fills its card.
  const gfx::SizeF& size() const { return size_; }
  // What fills the card: this, or what's behind it, which may be null.
  const CardPicture* filling() const {
    return size_.IsEmpty() ? this : behind_.get();
  }
  const gfx::Size& page() const { return page_; }
  bool is_soft() const { return is_soft_; }
  // What it takes, as it's ready to be drawn.
  size_t bytes() const { return bytes_; }
  // How much of it, across and down, fills a card that big without stretching,
  // unless it's soft.
  float ShownWidth(const gfx::SizeF& card) const;
  float ShownHeight(const gfx::SizeF& card) const;

#if BUILDFLAG(IS_MAC)
  IOSurfaceRef surface() const { return surface_.get(); }
#else
  const gfx::ImageSkia& image() const { return image_; }
#endif

 private:
  friend class base::RefCountedThreadSafe<CardPicture>;

  CardPicture();
  ~CardPicture();

  gfx::SizeF size_;
  scoped_refptr<CardPicture> behind_;
  gfx::Size page_;
  bool is_soft_ = false;
  // Its width by its height.
  float shape_ = 1;
  size_t bytes_ = 0;
#if BUILDFLAG(IS_MAC)
  gfx::ScopedIOSurface surface_;
#else
  gfx::ImageSkia image_;
#endif
};

}  // namespace fiber

#endif  // FIBER_BROWSER_COLUMN_CARD_PICTURE_H_
