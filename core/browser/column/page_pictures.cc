#include "fiber/browser/column/page_pictures.h"

#include <algorithm>
#include <optional>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/memory/ref_counted_memory.h"
#include "base/memory/weak_ptr.h"
#include "base/task/bind_post_task.h"
#include "base/task/thread_pool.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"
#include "fiber/browser/column/card_picture.h"
#include "fiber/browser/new_tab/new_tab_page.h"
#include "third_party/skia/include/core/SkCanvas.h"
#include "third_party/skia/include/core/SkColor.h"
#include "third_party/skia/include/core/SkColorFilter.h"
#include "third_party/skia/include/core/SkImage.h"
#include "third_party/skia/include/core/SkPaint.h"
#include "third_party/skia/include/core/SkSamplingOptions.h"
#include "third_party/skia/include/effects/SkImageFilters.h"
#include "ui/gfx/codec/jpeg_codec.h"
#include "ui/gfx/geometry/size.h"
#include "ui/gfx/geometry/size_conversions.h"

namespace fiber {

namespace {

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
// A little darker than a card with no picture.
constexpr SkColor kPlainBackdrop = SkColorSetRGB(0x1a, 0x1a, 0x1d);

// Shared with whoever decompresses it, as a copy would take a while.
using Jpeg = scoped_refptr<base::RefCountedBytes>;

struct Taken {
  Jpeg whole;
  Jpeg small;
  SkBitmap soft;
  SkBitmap backdrop;
  gfx::Size page;
};

class PagePicture : public content::WebContentsUserData<PagePicture>,
                    public content::WebContentsObserver {
 public:
  ~PagePicture() override = default;

  void Take(float scale, base::OnceClosure done);
  const Taken& taken() const { return taken_; }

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
  // For the page to draw something, and then the rest.
  base::OneShotTimer wait_;
  base::WeakPtrFactory<PagePicture> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(PagePicture);

// Tiny, and with only that much of its light.
SkBitmap Blur(const SkBitmap& picture, float blur, float light) {
  const int height = std::max(
      1, picture.height() * kBlurredWidth / std::max(1, picture.width()));
  SkBitmap blurred;
  if (!blurred.tryAllocN32Pixels(kBlurredWidth, height, /*isOpaque=*/true)) {
    return SkBitmap();
  }
  // Clamped at its edges, or they'd fade to black.
  SkPaint paint;
  paint.setImageFilter(
      SkImageFilters::Blur(blur, blur, SkTileMode::kClamp, nullptr));
  const float dark[20] = {light, 0,     0,     0, 0,  //
                          0,     light, 0,     0, 0,  //
                          0,     0,     light, 0, 0,  //
                          0,     0,     0,     1, 0};
  paint.setColorFilter(SkColorFilters::Matrix(dark));
  SkCanvas canvas(blurred);
  canvas.drawImageRect(
      picture.asImage(), SkRect::MakeWH(kBlurredWidth, height),
      SkSamplingOptions(SkFilterMode::kLinear, SkMipmapMode::kLinear), &paint);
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
  canvas.drawImageRect(
      picture.asImage(), SkRect::MakeWH(kSmallWidth, height),
      SkSamplingOptions(SkFilterMode::kLinear, SkMipmapMode::kLinear));
  return small;
}

Taken Compress(const SkBitmap& picture, const gfx::Size& page) {
  auto encode = [](const SkBitmap& picture) {
    return base::MakeRefCounted<base::RefCountedBytes>(
        gfx::JPEGCodec::Encode(picture, kQuality)
            .value_or(std::vector<uint8_t>()));
  };
  return {.whole = encode(picture),
          .small = encode(Shrink(picture)),
          .soft = Blur(picture, kSoftBlur, /*light=*/1),
          .backdrop = Blur(picture, kBackdropBlur, kBackdropLight),
          .page = page};
}

scoped_refptr<CardPicture> Decompress(Jpeg jpeg, const gfx::Size& page) {
  return CardPicture::MakeOfPage(gfx::JPEGCodec::Decode(jpeg->as_vector()),
                                 page, /*is_soft=*/false);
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
  Finish();
}

void PagePicture::Finish() {
  wait_.Stop();
  if (done_) {
    std::move(done_).Run();
  }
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
                    PictureSize size,
                    base::OnceCallback<void(scoped_refptr<CardPicture>)> done) {
  const PagePicture* page =
      contents ? PagePicture::FromWebContents(contents) : nullptr;
  if (!page || !page->taken().whole || !page->taken().whole->size()) {
    std::move(done).Run(nullptr);
    return;
  }
  const Jpeg& jpeg =
      size == PictureSize::kSmall ? page->taken().small : page->taken().whole;
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::TaskPriority::USER_BLOCKING},
      base::BindOnce(&Decompress, jpeg, page->taken().page), std::move(done));
}

gfx::Size GetPicturedSize(content::WebContents* contents) {
  const PagePicture* page =
      contents ? PagePicture::FromWebContents(contents) : nullptr;
  return page ? page->taken().page : gfx::Size();
}

scoped_refptr<CardPicture> GetSoftPicture(content::WebContents* contents) {
  const PagePicture* page =
      contents ? PagePicture::FromWebContents(contents) : nullptr;
  return page ? CardPicture::MakeOfPage(page->taken().soft, page->taken().page,
                                        /*is_soft=*/true)
              : nullptr;
}

SkBitmap GetPageBackdrop(content::WebContents* contents) {
  const PagePicture* page =
      contents ? PagePicture::FromWebContents(contents) : nullptr;
  return page ? page->taken().backdrop : SkBitmap();
}

SkBitmap GetPlainBackdrop() {
  SkBitmap backdrop;
  backdrop.allocN32Pixels(1, 1, /*isOpaque=*/true);
  backdrop.eraseColor(kPlainBackdrop);
  backdrop.setImmutable();
  return backdrop;
}

}  // namespace fiber
