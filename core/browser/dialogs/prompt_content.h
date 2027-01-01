#ifndef FIBER_BROWSER_DIALOGS_PROMPT_CONTENT_H_
#define FIBER_BROWSER_DIALOGS_PROMPT_CONTENT_H_

#include <string>
#include <vector>

#include "ui/gfx/image/image.h"

namespace fiber {

struct PromptButton {
  enum class Role {
    // Tinted; Return presses it.
    kDefault,
    // Tinted, but only a click presses it, and not until the prompt has been up
    // a moment: for what a page could trick the user into accepting (adding an
    // extension, say), as Chrome guards its own dialogs' buttons.
    kConfirm,
    // Escape presses it. Without one, Escape dismisses the prompt.
    kCancel,
    kOther,
  };

  // Identifies the button to the prompt's owner.
  int id;
  std::u16string title;
  Role role;
};

// A line in a prompt's list (one of the things an extension asks to do, say),
// or one of its choices, with any detail under it.
struct PromptListItem {
  std::u16string text;
  // May run to several lines.
  std::u16string detail;
};

// A text field, named by its placeholder.
struct PromptField {
  // For what may fill it in. A password's hides what's typed.
  enum class Kind { kText, kUsername, kPassword };

  std::u16string placeholder;
  // What it holds at first.
  std::u16string text;
  Kind kind = Kind::kText;
};

// What a prompt is about, which its icon shows unless it has an image of its
// own.
enum class PromptTopic {
  kGeneral,
  kLocation,
  kCamera,
  kMicrophone,
  kNotifications,
  kClipboard,
  kFiles,
  kDownloads,
  // Opening another app, or links of a kind, with a site.
  kOpenApp,
  kSignIn,
  // Leaving a page that may lose what was typed into it.
  kLeave,
  kExtension,
  // Devices on the user's local network.
  kLocalNetwork,
  kMidi,
  // Placing windows across the user's displays.
  kWindows,
  // A site embedded in another using what it saved about the user.
  kStorageAccess,
  kKeyboardLock,
  kPointerLock,
  // Virtual and augmented reality, and hand tracking.
  kSpatial,
  // Windows from before Fiber quit unexpectedly.
  kRestore,
};

// What a prompt says: from the top, a title with a line over it and a message
// under it, a list, choices, a checkbox, text fields, and the buttons, beside
// an icon. What's empty isn't there.
struct PromptContent {
  // What the prompt is about, like an extension's icon. Without one, `topic`'s.
  gfx::Image icon;
  PromptTopic topic = PromptTopic::kGeneral;
  // Over the title, smaller: who's asking, say.
  std::u16string eyebrow;
  std::u16string title;
  // May run to several lines, and paragraphs.
  std::u16string message;
  // Over the list, like "It can:".
  std::u16string list_heading;
  std::vector<PromptListItem> list_items;
  // To choose one of, starting with the first.
  std::vector<PromptListItem> choices;
  // The first takes the keyboard focus, and Return in any presses the default
  // button.
  std::vector<PromptField> fields;
  // Starts unchecked.
  std::u16string checkbox_title;
  // Whether it lists downloads (Prompt::SetDownloads()), with ways to pause and
  // cancel them, and says how many are left in place of `message`.
  bool lists_downloads = false;
  // In order, left to right.
  std::vector<PromptButton> buttons;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_DIALOGS_PROMPT_CONTENT_H_
