#ifndef FIBER_BROWSER_OMNIBOX_OMNIBOX_UI_H_
#define FIBER_BROWSER_OMNIBOX_OMNIBOX_UI_H_

#include <cstdint>
#include <string>
#include <vector>

#include "components/omnibox/browser/omnibox_popup_selection.h"
#include "ui/gfx/image/image.h"
#include "ui/gfx/range/range.h"
#include "url/gurl.h"

namespace fiber {

class FiberOmniboxView;

// These match fiber_ui.h.
enum class SuggestionKind {
  kPage,
  kBookmark,
  kSearch,
  kSearchHistory,
  kTrendingSearch,
  kCalculator,
  kExtension,
  kAction,
  kMessage,
};

enum TextStyle : uint32_t {
  kTextStyleNone = 0,
  kTextStyleURL = 1 << 0,
  kTextStyleMatch = 1 << 1,
  kTextStyleDim = 1 << 2,
};

struct TextRun {
  gfx::Range range;
  uint32_t style = kTextStyleNone;
};

struct Suggestion {
  SuggestionKind kind = SuggestionKind::kPage;
  std::u16string contents;
  std::vector<TextRun> contents_runs;
  std::u16string detail;
  std::vector<TextRun> detail_runs;
  gfx::Image favicon;
  GURL favicon_page;
  std::u16string header;
  std::u16string keyword_label;
  std::vector<std::u16string> action_titles;
  bool removable = false;
  bool hidden = false;
};

// The command palette, as FiberOmniboxView and FiberOmniboxPopupView drive it.
class OmniboxUI {
 public:
  virtual ~OmniboxUI() = default;

  // What the user does in the palette goes to `view`, until it's set to null.
  virtual void SetView(FiberOmniboxView* view) = 0;
  virtual void Focus(bool user_initiated) = 0;
  virtual void SetText(const std::u16string& text,
                       const gfx::Range& selection) = 0;
  virtual void SetKeywordLabel(const std::u16string& label) = 0;
  virtual void SetSuggestions(const std::vector<Suggestion>& suggestions) = 0;
  virtual void SetSelection(const OmniboxPopupSelection& selection) = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_OMNIBOX_OMNIBOX_UI_H_
