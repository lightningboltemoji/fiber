#include "fiber/browser/column/page_pictures.h"

#include <algorithm>
#include <optional>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/memory/weak_ptr.h"
#include "base/task/bind_post_task.h"
#include "base/task/thread_pool.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_user_data.h"
#include "third_party/skia/include/core/SkCanvas.h"
#include "third_party/skia/include/core/SkColorFilter.h"
#include "third_party/skia/include/core/SkImage.h"
#include "third_party/skia/include/core/SkPaint.h"
#include "third_party/skia/include/core/SkSamplingOptions.h"
#include "third_party/skia/include/effects/SkImageFilters.h"
#include "ui/gfx/codec/jpeg_codec.h"
#include "ui/gfx/geometry/size.h"

namespace fiber {

namespace {

constexpr int kQuality = 85;

constexpr int kBackdropWidth = 64;
constexpr float kBackdropBlur = 5;
// Of the page's own light.
constexpr float kBackdropLight = 0.38;

struct Taken {
  std::vector<uint8_t> jpeg;
  SkBitmap backdrop;
};

class PagePicture : public content::WebContentsUserData<PagePicture> {
 public:
  ~PagePicture() override = default;

  void Set(Taken taken) { taken_ = std::move(taken); }
  const Taken& taken() const { return taken_; }
  base::WeakPtr<PagePicture> GetWeakPtr() { return weak_factory_.GetWeakPtr(); }

 private:
  friend WebContentsUserData;

  explicit PagePicture(content::WebContents* contents)
      : WebContentsUserData(*contents) {}

  Taken taken_;
  base::WeakPtrFactory<PagePicture> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(PagePicture);

SkBitmap MakeBackdrop(const SkBitmap& picture) {
  const int height = std::max(
      1, picture.height() * kBackdropWidth / std::max(1, picture.width()));
  SkBitmap backdrop;
  if (!backdrop.tryAllocN32Pixels(kBackdropWidth, height, /*isOpaque=*/true)) {
    return SkBitmap();
  }
  // Clamped at its edges, or they'd fade to black.
  SkPaint paint;
  paint.setImageFilter(SkImageFilters::Blur(kBackdropBlur, kBackdropBlur,
                                            SkTileMode::kClamp, nullptr));
  const float dark[20] = {kBackdropLight,
                          0,
                          0,
                          0,
                          0,
                          0,
                          kBackdropLight,
                          0,
                          0,
                          0,
                          0,
                          0,
                          kBackdropLight,
                          0,
                          0,
                          0,
                          0,
                          0,
                          1,
                          0};
  paint.setColorFilter(SkColorFilters::Matrix(dark));
  SkCanvas canvas(backdrop);
  canvas.drawImageRect(
      picture.asImage(), SkRect::MakeWH(kBackdropWidth, height),
      SkSamplingOptions(SkFilterMode::kLinear, SkMipmapMode::kLinear), &paint);
  backdrop.setImmutable();
  return backdrop;
}

Taken Compress(const SkBitmap& picture) {
  return {.jpeg = gfx::JPEGCodec::Encode(picture, kQuality)
                      .value_or(std::vector<uint8_t>()),
          .backdrop = MakeBackdrop(picture)};
}

SkBitmap Decompress(const std::vector<uint8_t>& jpeg) {
  SkBitmap picture = gfx::JPEGCodec::Decode(jpeg);
  picture.setImmutable();
  return picture;
}

}  // namespace

void TakePagePicture(content::WebContents* contents, base::OnceClosure taken) {
  content::RenderWidgetHostView* view =
      contents ? contents->GetRenderWidgetHostView() : nullptr;
  const gfx::Size size = view ? view->GetViewBounds().size() : gfx::Size();
  if (!view || !view->IsSurfaceAvailableForCopy() || size.IsEmpty()) {
    return;
  }
  PagePicture::CreateForWebContents(contents);
  // In points, which is sharp enough for a card.
  view->CopyFromSurface(
      /*src_rect=*/gfx::Rect(), size, base::TimeDelta(),
      base::BindPostTaskToCurrentDefault(base::BindOnce(
          [](base::WeakPtr<PagePicture> page, base::OnceClosure taken,
             const content::CopyFromSurfaceResult& result) {
            if (!page || !result.has_value() || result->bitmap.drawsNothing()) {
              return;
            }
            SkBitmap picture = result->bitmap;
            picture.setImmutable();
            base::ThreadPool::PostTaskAndReplyWithResult(
                FROM_HERE, {base::TaskPriority::USER_VISIBLE},
                base::BindOnce(&Compress, picture),
                base::BindOnce(&PagePicture::Set, page).Then(std::move(taken)));
          },
          PagePicture::FromWebContents(contents)->GetWeakPtr(),
          std::move(taken))));
}

void GetPagePicture(content::WebContents* contents,
                    base::OnceCallback<void(const SkBitmap&)> done) {
  const PagePicture* page =
      contents ? PagePicture::FromWebContents(contents) : nullptr;
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE, {base::TaskPriority::USER_BLOCKING},
      base::BindOnce(&Decompress,
                     page ? page->taken().jpeg : std::vector<uint8_t>()),
      base::BindOnce([](base::OnceCallback<void(const SkBitmap&)> done,
                        SkBitmap picture) { std::move(done).Run(picture); },
                     std::move(done)));
}

SkBitmap GetPageBackdrop(content::WebContents* contents) {
  const PagePicture* page =
      contents ? PagePicture::FromWebContents(contents) : nullptr;
  return page ? page->taken().backdrop : SkBitmap();
}

}  // namespace fiber
