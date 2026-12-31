#ifndef FIBER_BROWSER_COLUMN_CARD_PICTURES_H_
#define FIBER_BROWSER_COLUMN_CARD_PICTURES_H_

#include <cstdint>
#include <map>
#include <set>
#include <string>
#include <vector>

#include "base/containers/span.h"
#include "base/functional/callback.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "base/timer/timer.h"
#include "fiber/browser/column/page_pictures.h"
#include "ui/gfx/image/image.h"

namespace content {
class WebContents;
}

namespace fiber {

class CardPicture;

// The pictures that a window's cards show now, or may next. A whole one is as
// sharp as the page, and tens of megabytes once it can be drawn, so that's only
// for those that are about to. More have a small one, for when the user goes
// past them quicker than that.
class CardPictures {
 public:
  // The page of a tab's peek, which its picture has over its own, or null.
  using PeekOf = base::RepeatingCallback<content::WebContents*(int32_t tab)>;

  // `changed` runs once there's a picture that there wasn't.
  CardPictures(PeekOf peek_of, base::RepeatingClosure changed);
  CardPictures(const CardPictures&) = delete;
  CardPictures& operator=(const CardPictures&) = delete;
  ~CardPictures();

  // Gets the pictures of these tabs ready, and lets go of the others'. The
  // first of them are the ones to have whole.
  void SetNear(base::span<const int32_t> tabs);
  // Of a page that's now laid out as large as `page`. It's a soft one until
  // there's one of it like that, and null for a tab without any.
  scoped_refptr<CardPicture> Get(int32_t tab, const gfx::Size& page);
  // Whether that's from before the tab was restored (see IsPictureSaved()).
  bool IsSaved(int32_t tab) const;
  // The tab's page has been taken a picture of, or its peek's, or it has
  // another peek, or none.
  void Refresh(int32_t tab);
  // For a page that there's no picture of, or only a saved one, `behind`: its
  // icon and title, or if it has neither, as it's gone, those it last had.
  // `key` is as the card's, and the page is `width` wide.
  scoped_refptr<CardPicture> GetFace(const std::string& key,
                                     const std::u16string& title,
                                     const gfx::Image& icon,
                                     int width,
                                     float scale,
                                     scoped_refptr<CardPicture> behind);

 private:
  struct Face {
    std::string key;
    std::u16string title;
    gfx::Image icon;
    int width;
    scoped_refptr<CardPicture> behind;
    scoped_refptr<CardPicture> picture;
  };

  using Pictures = std::map<int32_t, scoped_refptr<CardPicture>>;

  bool IsNear(int32_t tab, PictureSize size) const;
  size_t MostWhole() const;
  void FindWhole();
  // Those that aren't near any more.
  void LetGo();
  void Find(int32_t tab, PictureSize size);
  void DidFind(int32_t tab,
               PictureSize size,
               scoped_refptr<CardPicture> picture);

  const PeekOf peek_of_;
  const base::RepeatingClosure changed_;
  std::vector<int32_t> near_;
  Pictures whole_;
  Pictures small_;
  Pictures soft_;
  // The last few, latest first.
  std::vector<Face> faces_;
  // Those that are being made ready.
  std::set<int32_t> finding_;
  // What the last whole one took.
  size_t whole_bytes_ = 0;
  base::OneShotTimer passes_;
  base::WeakPtrFactory<CardPictures> weak_factory_{this};
};

}  // namespace fiber

#endif  // FIBER_BROWSER_COLUMN_CARD_PICTURES_H_
