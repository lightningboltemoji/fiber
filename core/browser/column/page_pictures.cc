#include "fiber/browser/column/page_pictures.h"

#include <algorithm>
#include <optional>
#include <utility>
#include <vector>

#include "base/containers/span.h"
#include "base/functional/bind.h"
#include "base/memory/ref_counted_memory.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/string_view_util.h"
#include "base/task/bind_post_task.h"
#include "base/task/thread_pool.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "build/build_config.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"
#include "fiber/browser/column/card_picture.h"
#include "fiber/browser/new_tab/new_tab_page.h"
#include "fiber/browser/peek/peek_look.h"
#include "fiber/browser/sessions/tab_extra_data.h"
#include "third_party/skia/include/core/SkCanvas.h"
#include "third_party/skia/include/core/SkColor.h"
#include "third_party/skia/include/core/SkColorFilter.h"
#include "third_party/skia/include/core/SkImage.h"
#include "third_party/skia/include/core/SkPaint.h"
#include "third_party/skia/include/core/SkRRect.h"
#include "third_party/skia/include/core/SkSamplingOptions.h"
#include "third_party/skia/include/effects/SkImageFilters.h"
#include "ui/gfx/codec/jpeg_codec.h"
#include "ui/gfx/geometry/size.h"
#include "ui/gfx/geometry/size_conversions.h"
#include "ui/gfx/geometry/skia_conversions.h"

namespace fiber {

namespace {

// In a tab's session.
constexpr char kSoftKey[] = "fiber_soft_picture";

constexpr int kQuality = 85;
// How long a page has to draw anything, and to then draw the rest of it.
constexpr base::TimeDelta kDrawingTime = base::Seconds(15);
constexpr base::TimeDelta kSettlingTime = base::Milliseconds(400);
constexpr base::TimeDelta kCopyingTime = base::Seconds(1);

constexpr int kSmallWidth = 640;

constexpr int kBlurredWidth = 64;
constexpr float kBackdropBlur = 5;
// Enough to not see how the page is laid out.
constexpr float kSoftBlur = 2.5;
// Of the page's own light.
constexpr float kBackdropLight = 0.38;
// Of a saved one's own, for its page's title to be read over it.
constexpr float kSavedLight = 0.45;
// A little darker than a card with no picture.
constexpr SkColor kPlainBackdrop = SkColorSetRGB(0x1a, 0x1a, 0x1d);

// As sharp as a page gets under a peek, and soon blurred.
constexpr int kCoveredWidth = 320;
// A peek's page that has never drawn.
constexpr SkColor kPlainPeek = SkColorSetRGB(0x2a, 0x2a, 0x2e);

// Shared with whoever decompresses it, as a copy would take a while.
using Jpeg = scoped_refptr<base::RefCountedBytes>;

struct Taken {
  // Null, as is `small`, if it's only a saved one.
  Jpeg whole;
  Jpeg small;
  SkBitmap soft;
  SkBitmap backdrop;
  gfx::Size page;
  // `soft`, as the tab's session has it: a JPEG.
  std::string saved;
};

class PagePicture : public content::WebContentsUserData<PagePicture>,
                    public content::WebContentsObserver {
 public:
  ~PagePicture() override = default;

  void Take(float scale, base::OnceClosure done);
  const Taken& taken();
  const std::string& saved() const { return taken_.saved; }
  void Restore(std::string saved) { taken_ = {.saved = std::move(saved)}; }
  void MoveTo(PagePicture& other) { other.taken_ = std::move(taken_); }

 private:
  friend WebContentsUserData;

  explicit PagePicture(content::WebContents* contents)
      : WebContentsUserData(*contents), WebContentsObserver(contents) {}

  // content::WebContentsObserver:
  void DidFirstVisuallyNonEmptyPaint() override;

  void Copy();
  void DidCopy(const gfx::Size& page,
               const content::CopyFromSurfaceResult& result);
  void Set(Taken taken);
  void Finish();

  Taken taken_;
  float scale_ = 1;
  base::OnceClosure done_;
  // For the page to draw something, then the rest, and then for the copy.
  base::OneShotTimer wait_;
  base::WeakPtrFactory<PagePicture> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(PagePicture);

const SkSamplingOptions kSmooth(SkFilterMode::kLinear, SkMipmapMode::kLinear);

// `light` is how much of its own it has, and `less` how much is then taken off.
sk_sp<SkColorFilter> Darken(float light, float less = 0) {
  const float matrix[20] = {light, 0,     0,     0, -less,  //
                            0,     light, 0,     0, -less,  //
                            0,     0,     light, 0, -less,  //
                            0,     0,     0,     1, 0};
  return SkColorFilters::Matrix(matrix);
}

// As PagesView::Cover() has the platform do it.
sk_sp<SkColorFilter> DarkenUnderPeek() {
#if BUILDFLAG(IS_MAC)
  return Darken(1 - kCoverDimming);
#else
  return Darken(1, kCoverDimming);
#endif
}

// That wide, and then blurred.
SkBitmap Blur(const SkBitmap& picture,
              int width,
              float blur,
              sk_sp<SkColorFilter> color) {
  const int height =
      std::max(1, picture.height() * width / std::max(1, picture.width()));
  SkBitmap blurred;
  if (!blurred.tryAllocN32Pixels(width, height, /*isOpaque=*/true)) {
    return SkBitmap();
  }
  // Clamped at its edges, or they'd fade to black.
  SkPaint paint;
  paint.setImageFilter(SkImageFilters::ColorFilter(
      std::move(color),
      SkImageFilters::Blur(blur, blur, SkTileMode::kClamp, nullptr)));
  SkCanvas canvas(blurred);
  canvas.drawImageRect(picture.asImage(), SkRect::MakeWH(width, height),
                       kSmooth, &paint);
  blurred.setImmutable();
  return blurred;
}

SkBitmap Shrink(const SkBitmap& picture) {
  const int height = std::max(
      1, picture.height() * kSmallWidth / std::max(1, picture.width()));
  SkBitmap small;
  if (picture.width() <= kSmallWidth ||
      !small.tryAllocN32Pixels(kSmallWidth, height, /*isOpaque=*/true)) {
    return picture;
  }
  SkCanvas canvas(small);
  canvas.drawImageRect(picture.asImage(), SkRect::MakeWH(kSmallWidth, height),
                       kSmooth);
  return small;
}

// The two as the window has them. `behind` is the one that `peek` is over, as
// it looks there, at any size, and `page` is how large that's laid out.
SkBitmap Lay(const SkBitmap& peek,
             const SkBitmap& behind,
             const gfx::Size& page,
             const gfx::Size& size) {
  SkBitmap both;
  if (behind.drawsNothing() || page.IsEmpty() ||
      !both.tryAllocN32Pixels(size.width(), size.height(), /*isOpaque=*/true)) {
    return SkBitmap();
  }
  SkCanvas canvas(both);
  canvas.drawImageRect(behind.asImage(),
                       SkRect::MakeWH(size.width(), size.height()),
                       SkSamplingOptions(SkCubicResampler::Mitchell()));
  canvas.scale(static_cast<float>(size.width()) / page.width(),
               static_cast<float>(size.height()) / page.height());
  const SkRect card = gfx::RectToSkRect(GetPeekBounds(page));
  canvas.clipRRect(
      SkRRect::MakeRectXY(card, kPeekCornerRadius, kPeekCornerRadius),
      /*doAntiAlias=*/true);
  if (peek.drawsNothing()) {
    canvas.drawColor(kPlainPeek);
  } else {
    canvas.drawImageRect(peek.asImage(), card, kSmooth);
  }
  both.setImmutable();
  return both;
}

Taken Compress(const SkBitmap& picture, const gfx::Size& page) {
  auto encode = [](const SkBitmap& picture) {
    return base::MakeRefCounted<base::RefCountedBytes>(
        gfx::JPEGCodec::Encode(picture, kQuality)
            .value_or(std::vector<uint8_t>()));
  };
  const SkBitmap soft = Soften(picture);
  return {.whole = encode(picture),
          .small = encode(Shrink(picture)),
          .soft = soft,
          .backdrop = Blur(picture, kBlurredWidth, kBackdropBlur,
                           Darken(kBackdropLight)),
          .page = page,
          .saved = std::string(base::as_string_view(*encode(soft)))};
}

scoped_refptr<CardPicture> Decompress(Jpeg jpeg, const gfx::Size& page) {
  return CardPicture::MakeOfPage(gfx::JPEGCodec::Decode(jpeg->as_vector()),
                                 page, /*is_soft=*/false);
}

// `peek_page` is how large the peek's is laid out.
scoped_refptr<CardPicture> DecompressBoth(Jpeg jpeg,
                                          const gfx::Size& page,
                                          Jpeg peek,
                                          const gfx::Size& peek_page) {
  const SkBitmap behind = gfx::JPEGCodec::Decode(jpeg->as_vector());
  if (behind.drawsNothing() || page.IsEmpty()) {
    return nullptr;
  }
  const int width = std::min(kCoveredWidth, behind.width());
  const SkBitmap both = Lay(
      peek ? gfx::JPEGCodec::Decode(peek->as_vector()) : SkBitmap(),
      Blur(behind, width, kCoverBlur * width / page.width(), DarkenUnderPeek()),
      page, gfx::Size(behind.width(), behind.height()));
  // Either may have been taken in a window of another size.
  const bool is_current = !peek || peek_page == GetPeekBounds(page).size();
  return CardPicture::MakeOfPage(both, is_current ? page : gfx::Size(),
                                 /*is_soft=*/false);
}

const Taken& PagePicture::taken() {
  // A saved one is only decompressed once it's to be shown, as a whole
  // session's are restored at once.
  if (taken_.soft.drawsNothing() && !taken_.saved.empty()) {
    const SkBitmap soft =
        gfx::JPEGCodec::Decode(base::as_byte_span(taken_.saved));
    if (soft.drawsNothing()) {
      taken_.saved.clear();
    } else {
      taken_.soft = Blur(soft, soft.width(), /*blur=*/0, Darken(kSavedLight));
      taken_.backdrop =
          Blur(soft, soft.width(), kBackdropBlur, Darken(kBackdropLight));
    }
  }
  return taken_;
}

void PagePicture::Take(float scale, base::OnceClosure done) {
  scale_ = scale;
  // Whoever asked before is as well served by the next.
  if (done_) {
    done = std::move(done_).Then(std::move(done));
  }
  done_ = std::move(done);
  if (web_contents()->CompletedFirstVisuallyNonEmptyPaint()) {
    Copy();
  } else if (!wait_.IsRunning()) {
    wait_.Start(FROM_HERE, kDrawingTime, this, &PagePicture::Finish);
  }
}

void PagePicture::DidFirstVisuallyNonEmptyPaint() {
  if (wait_.IsRunning()) {
    wait_.Start(FROM_HERE, kSettlingTime, this, &PagePicture::Copy);
  }
}

void PagePicture::Copy() {
  content::RenderWidgetHostView* view =
      web_contents()->GetRenderWidgetHostView();
  const gfx::Size size = view ? view->GetViewBounds().size() : gfx::Size();
  if (!view || !view->IsSurfaceAvailableForCopy() || size.IsEmpty()) {
    Finish();
    return;
  }
  // One that never comes isn't waited for.
  wait_.Start(FROM_HERE, kCopyingTime, this, &PagePicture::Finish);
  view->CopyFromSurface(
      /*src_rect=*/gfx::Rect(), gfx::ScaleToCeiledSize(size, scale_),
      base::TimeDelta(),
      base::BindPostTaskToCurrentDefault(base::BindOnce(
          &PagePicture::DidCopy, weak_factory_.GetWeakPtr(), size)));
}

void PagePicture::DidCopy(const gfx::Size& page,
                          const content::CopyFromSurfaceResult& result) {
  if (!result.has_value() || result->bitmap.drawsNothing()) {
    Finish();
    return;
  }
  SkBitmap picture = result->bitmap;
  picture.setImmutable();
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::TaskPriority::USER_VISIBLE},
      base::BindOnce(&Compress, picture, page),
      base::BindOnce(&PagePicture::Set, weak_factory_.GetWeakPtr()));
}

void PagePicture::Set(Taken taken) {
  taken_ = std::move(taken);
  SaveTabExtraData(web_contents(), kSoftKey, taken_.saved);
  Finish();
}

void PagePicture::Finish() {
  wait_.Stop();
  if (done_) {
    std::move(done_).Run();
  }
}

const Taken* TakenOf(content::WebContents* contents) {
  PagePicture* page =
      contents ? PagePicture::FromWebContents(contents) : nullptr;
  return page ? &page->taken() : nullptr;
}

}  // namespace

void TakePagePicture(content::WebContents* contents,
                     float scale,
                     base::OnceClosure done) {
  // The UI draws what's in Fiber's New Tab page.
  if (IsEmptyNewTabPage(contents)) {
    std::move(done).Run();
    return;
  }
  PagePicture::CreateForWebContents(contents);
  PagePicture::FromWebContents(contents)->Take(scale, std::move(done));
}

void GetPagePicture(content::WebContents* contents,
                    content::WebContents* peek,
                    PictureSize size,
                    base::OnceCallback<void(scoped_refptr<CardPicture>)> done) {
  const Taken* page = TakenOf(contents);
  if (!page || !page->whole || !page->whole->size()) {
    std::move(done).Run(nullptr);
    return;
  }
  auto jpeg = [size](const Taken& taken) {
    return size == PictureSize::kSmall ? taken.small : taken.whole;
  };
  const Taken* over = TakenOf(peek);
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::TaskPriority::USER_BLOCKING},
      peek ? base::BindOnce(&DecompressBoth, jpeg(*page), page->page,
                            over ? jpeg(*over) : nullptr,
                            over ? over->page : gfx::Size())
           : base::BindOnce(&Decompress, jpeg(*page), page->page),
      std::move(done));
}

gfx::Size GetPicturedSize(content::WebContents* contents) {
  const Taken* page = TakenOf(contents);
  return page ? page->page : gfx::Size();
}

scoped_refptr<CardPicture> GetSoftPicture(content::WebContents* contents,
                                          content::WebContents* peek) {
  const Taken* page = TakenOf(contents);
  if (!page) {
    return nullptr;
  }
  SkBitmap soft = page->soft;
  if (peek && !soft.drawsNothing() && !IsPictureSaved(contents)) {
    const Taken* over = TakenOf(peek);
    soft = Lay(over ? over->soft : SkBitmap(),
               Blur(soft, soft.width(), /*blur=*/0, DarkenUnderPeek()),
               page->page, gfx::Size(soft.width(), soft.height()));
  }
  return CardPicture::MakeOfPage(soft, page->page, /*is_soft=*/true);
}

SkBitmap Soften(const SkBitmap& picture) {
  return Blur(picture, kBlurredWidth, kSoftBlur, Darken(1));
}

bool IsPictureSaved(content::WebContents* contents) {
  const Taken* page = TakenOf(contents);
  return page && !page->whole && !page->saved.empty();
}

SkBitmap GetPageBackdrop(content::WebContents* contents) {
  const Taken* page = TakenOf(contents);
  return page ? page->backdrop : SkBitmap();
}

SkBitmap GetPlainBackdrop() {
  SkBitmap backdrop;
  backdrop.allocN32Pixels(1, 1, /*isOpaque=*/true);
  backdrop.eraseColor(kPlainBackdrop);
  backdrop.setImmutable();
  return backdrop;
}

void MovePagePicture(content::WebContents* from, content::WebContents* to) {
  if (PagePicture* picture = PagePicture::FromWebContents(from)) {
    PagePicture::CreateForWebContents(to);
    picture->MoveTo(*PagePicture::FromWebContents(to));
  }
}

void AddPictureExtraData(content::WebContents* contents,
                         std::map<std::string, std::string>& extra_data) {
  const PagePicture* picture = PagePicture::FromWebContents(contents);
  if (picture && !picture->saved().empty()) {
    extra_data[kSoftKey] = picture->saved();
  }
}

void RestorePictureExtraData(
    content::WebContents* contents,
    const std::map<std::string, std::string>& extra_data) {
  if (auto saved = extra_data.find(kSoftKey);
      saved != extra_data.end() && !saved->second.empty()) {
    PagePicture::CreateForWebContents(contents);
    PagePicture::FromWebContents(contents)->Restore(saved->second);
  }
}

}  // namespace fiber
