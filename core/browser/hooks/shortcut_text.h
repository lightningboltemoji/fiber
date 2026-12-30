#ifndef FIBER_BROWSER_HOOKS_SHORTCUT_TEXT_H_
#define FIBER_BROWSER_HOOKS_SHORTCUT_TEXT_H_

#include <cstddef>
#include <optional>
#include <string_view>

#include "components/omnibox/browser/tailored_word_break_iterator.h"

namespace fiber {

// Where `title` has all of `text`, which is more than a word, what's left there
// of the word `text` stops in: "ght" for "pilot-li" in "Lighthouse/pilot-light".
// Null where it doesn't. `text` and `lower_title`, which is as long as `title`,
// are in lower case.
//
// Called by ExpandToFullWord() (shortcuts_backend.cc) for the text the omnibox
// completes to from then on. Chrome looks for the last word alone, and the first
// like it would make that "pilot-lighthouse". Inline, as the omnibox links apart
// from //fiber.
inline std::optional<std::u16string_view> RestOfWord(
    std::u16string_view text,
    std::u16string_view title,
    std::u16string_view lower_title) {
  TailoredWordBreakIterator words(title);
  if (!words.Init()) {
    return std::nullopt;
  }
  std::optional<size_t> text_end;
  while (words.Advance()) {
    const size_t start = words.prev();
    // Not pos(), which is past the end of a word with digits or underscores.
    const size_t end = start + words.GetString().size();
    if (text_end) {
      if (end >= *text_end) {
        return words.IsWord() ? title.substr(*text_end, end - *text_end)
                              : std::u16string_view();
      }
    } else if (start + text.size() > end &&
               lower_title.substr(start).starts_with(text)) {
      text_end = start + text.size();
    }
  }
  return std::nullopt;
}

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_SHORTCUT_TEXT_H_
