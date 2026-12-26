#ifndef FIBER_BROWSER_SESSIONS_RESTORE_PROMPT_H_
#define FIBER_BROWSER_SESSIONS_RESTORE_PROMPT_H_

#include "base/functional/callback_forward.h"
#include "ui/gfx/native_ui_types.h"

namespace fiber {

// Offers, over `window`, to reopen the windows of the session that crashed.
// `is_loop` if it crashed restoring ones that had crashed before. Runs
// `callback` with whether to.
void ShowRestorePrompt(gfx::NativeWindow window,
                       bool is_loop,
                       base::OnceCallback<void(bool)> callback);

}  // namespace fiber

#endif  // FIBER_BROWSER_SESSIONS_RESTORE_PROMPT_H_
