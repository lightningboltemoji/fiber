#include "fiber/browser/window/page_thumbnail.h"

#include <algorithm>
#include <utility>

#include "base/functional/bind.h"
#include "base/task/bind_post_task.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

namespace fiber {

namespace {

// The thumbnail's longer side, in pixels. The GPU scales it down, so it's
// only this much to read back.
constexpr int kThumbnailSize = 32;

}  // namespace

void CapturePageThumbnail(content::WebContents* web_contents,
                          PageThumbnailCallback callback) {
  content::RenderWidgetHostView* view =
      web_contents ? web_contents->GetRenderWidgetHostView() : nullptr;
  const gfx::Size size = view ? view->GetViewBounds().size() : gfx::Size();
  if (!view || !view->IsSurfaceAvailableForCopy() || size.IsEmpty()) {
    std::move(callback).Run(SkBitmap());
    return;
  }
  const float scale = static_cast<float>(kThumbnailSize) /
                      std::max(size.width(), size.height());
  view->CopyFromSurface(
      /*src_rect=*/gfx::Rect(), gfx::ScaleToCeiledSize(size, scale),
      base::TimeDelta(),
      base::BindPostTaskToCurrentDefault(base::BindOnce(
          [](PageThumbnailCallback callback,
             const content::CopyFromSurfaceResult& result) {
            std::move(callback).Run(result.has_value() ? result->bitmap
                                                       : SkBitmap());
          },
          std::move(callback))));
}

}  // namespace fiber
