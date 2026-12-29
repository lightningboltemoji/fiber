#ifndef FIBER_BROWSER_DIALOGS_FIBER_PERMISSION_PROMPT_H_
#define FIBER_BROWSER_DIALOGS_FIBER_PERMISSION_PROMPT_H_

#include <memory>

#include "components/permissions/permission_prompt.h"

namespace content {
class WebContents;
}

namespace fiber {

// Asks in Chrome's words and with its choices. `web_contents` must be a tab in
// a Fiber window. Destroying the prompt takes it down without an answer.
std::unique_ptr<permissions::PermissionPrompt> ShowPermissionPrompt(
    content::WebContents* web_contents,
    permissions::PermissionPrompt::Delegate* delegate);

}  // namespace fiber

#endif  // FIBER_BROWSER_DIALOGS_FIBER_PERMISSION_PROMPT_H_
