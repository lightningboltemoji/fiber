#ifndef FIBER_BROWSER_COLUMN_PAGE_PICTURES_H_
#define FIBER_BROWSER_COLUMN_PAGE_PICTURES_H_

#include <map>
#include <string>

#include "base/functional/callback.h"
#include "base/memory/scoped_refptr.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/geometry/size.h"

namespace content {
class WebContents;
}

namespace fiber {

class CardPicture;

// What each tab's page looked like when the user last saw it, for its card in
// the column. They're kept compressed, or a window full of tabs would take
// hundreds of megabytes, and go with their tabs. All that's ever written to
// disk is the soft one, in the tab's session: too blurred to read anything in,
// and a kilobyte or so.

// Takes one of the page as it is now, or if it has yet to draw anything, as
// it's still loading, once it has. Then runs `done`, whether it could or not.
// It's to stay in a window until then, though not in sight: on the Mac it
// doesn't draw anywhere else. `scale` is how many pixels a point of it has.
void TakePagePicture(content::WebContents* contents,
                     float scale,
                     base::OnceClosure done);

// A small one is soon ready and takes little, for a card that's passing.
enum class PictureSize { kSmall, kWhole };

// Runs `done` later with the tab's, or with null if it has none. With a `peek`
// over it, which may be null, it's of the two as the window has them.
void GetPagePicture(content::WebContents* contents,
                    content::WebContents* peek,
                    PictureSize size,
                    base::OnceCallback<void(scoped_refptr<CardPicture>)> done);

// How large the page was laid out as the tab's was taken. Empty without one.
gfx::Size GetPicturedSize(content::WebContents* contents);

// Of a whole page's picture, tiny and blurred. Takes a while for a large one.
SkBitmap Soften(const SkBitmap& picture);

// The tab's, softened, which is ready at once. Null without one. If that's all
// that its session had of it (IsPictureSaved()), it's darker, as the page's
// icon and title go over it.
scoped_refptr<CardPicture> GetSoftPicture(content::WebContents* contents,
                                          content::WebContents* peek);

// Whether the tab's picture is from before it was restored, as the user hasn't
// been to it since.
bool IsPictureSaved(content::WebContents* contents);

// The tab's, tiny, blurred and dark, to go behind the cards. Empty without one.
SkBitmap GetPageBackdrop(content::WebContents* contents);
// What's there for a page with no picture.
SkBitmap GetPlainBackdrop();

// Has `to` take over the picture, as it does the tab.
void MovePagePicture(content::WebContents* from, content::WebContents* to);

// For the tab's session and closed-tab history (see hooks/tab_extra_data.h).
void AddPictureExtraData(content::WebContents* contents,
                         std::map<std::string, std::string>& extra_data);
void RestorePictureExtraData(
    content::WebContents* contents,
    const std::map<std::string, std::string>& extra_data);

}  // namespace fiber

#endif  // FIBER_BROWSER_COLUMN_PAGE_PICTURES_H_
