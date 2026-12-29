#ifndef FIBER_BROWSER_WINDOW_PAGE_CARDS_LINUX_H_
#define FIBER_BROWSER_WINDOW_PAGE_CARDS_LINUX_H_

#include <map>
#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "fiber/browser/window/pages_view.h"
#include "ui/base/metadata/metadata_header_macros.h"
#include "ui/views/view.h"

namespace fiber {

// The cards that go over a window's pages, or under them. The pointer goes
// through it.
class PageCardsLinux : public views::View {
  METADATA_HEADER(PageCardsLinux, views::View)

 public:
  explicit PageCardsLinux(bool is_behind);
  PageCardsLinux(const PageCardsLinux&) = delete;
  PageCardsLinux& operator=(const PageCardsLinux&) = delete;
  ~PageCardsLinux() override;

  void ShowCards(const std::vector<PagesView::Card>& cards);

 private:
  class Card;

  const bool is_behind_;
  std::map<std::string, raw_ptr<Card>> cards_;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_PAGE_CARDS_LINUX_H_
