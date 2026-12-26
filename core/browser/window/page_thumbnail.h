#ifndef FIBER_BROWSER_WINDOW_PAGE_THUMBNAIL_H_
#define FIBER_BROWSER_WINDOW_PAGE_THUMBNAIL_H_

#include "base/functional/callback.h"
#include "third_party/skia/include/core/SkBitmap.h"

namespace content {
class WebContents;
}

namespace fiber {

// A small image of what `web_contents`' page shows now, or an empty one if it
// hasn't drawn. The window dims itself by how light the page is.
using PageThumbnailCallback = base::OnceCallback<void(const SkBitmap&)>;
void CapturePageThumbnail(content::WebContents* web_contents,
                          PageThumbnailCallback callback);

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_PAGE_THUMBNAIL_H_
