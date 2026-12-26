#ifndef FIBER_BROWSER_DIALOGS_JAVASCRIPT_DIALOG_H_
#define FIBER_BROWSER_DIALOGS_JAVASCRIPT_DIALOG_H_

#include <memory>
#include <string>

#include "base/functional/callback.h"
#include "content/public/browser/javascript_dialog_manager.h"

namespace content {
class WebContents;
}

namespace fiber {

// What a page's alert(), confirm() or prompt() shows: a sheet on its window on
// the Mac, and a Prompt over the page on Linux. Destroying it takes it down.
class JavaScriptDialog {
 public:
  enum class Result {
    kAccepted,
    kCancelled,
    // Not the user's doing: its window closed, say.
    kDismissed,
  };
  // May destroy it.
  using Callback =
      base::OnceCallback<void(Result result, const std::u16string& input)>;

  // For a tab in a Fiber window.
  static std::unique_ptr<JavaScriptDialog> Show(
      content::WebContents* web_contents,
      content::JavaScriptDialogType type,
      const std::u16string& title,
      const std::u16string& message,
      const std::u16string& default_input,
      Callback callback);

  virtual ~JavaScriptDialog() = default;

  // What the user has typed so far.
  virtual std::u16string GetInput() const = 0;
};

}  // namespace fiber

#endif  // FIBER_BROWSER_DIALOGS_JAVASCRIPT_DIALOG_H_
