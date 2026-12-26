#include "fiber/browser/sessions/restore_prompt.h"

#include <memory>
#include <optional>
#include <utility>

#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "build/build_config.h"
#include "fiber/browser/dialogs/prompt.h"

namespace fiber {

namespace {

enum ButtonID {
  kNotNow,
  kReopen,
};

PromptContent ContentForPrompt(bool is_loop) {
  return {
      .topic = PromptTopic::kRestore,
      .title = is_loop ? u"Fiber quit while reopening your windows"
                       : u"Fiber quit unexpectedly",
#if BUILDFLAG(IS_MAC)
      .message =
          u"Reopen your windows now, or later from History › Previous "
          u"Sessions.",
#endif
      .buttons =
          {
              {kNotNow, u"Not Now", PromptButton::Role::kCancel},
              {kReopen, u"Reopen Windows", PromptButton::Role::kDefault},
          },
  };
}

// Owns itself until it's answered.
class RestorePrompt {
 public:
  RestorePrompt(gfx::NativeWindow window,
                bool is_loop,
                base::OnceCallback<void(bool)> callback)
      : callback_(std::move(callback)),
        prompt_(Prompt::Show(
            window,
            ContentForPrompt(is_loop),
            base::BindOnce(&RestorePrompt::OnEnded, base::Unretained(this)))) {}

 private:
  // Deletes this.
  void OnEnded(std::optional<int> button_id) {
    std::unique_ptr<RestorePrompt> self(this);
    std::move(callback_).Run(button_id == kReopen);
  }

  base::OnceCallback<void(bool)> callback_;
  std::unique_ptr<Prompt> prompt_;
};

}  // namespace

void ShowRestorePrompt(gfx::NativeWindow window,
                       bool is_loop,
                       base::OnceCallback<void(bool)> callback) {
  new RestorePrompt(window, is_loop, std::move(callback));
}

}  // namespace fiber
