#include "fiber/browser/dialogs/tab_prompt.h"

#include <utility>

#include "base/functional/bind.h"
#include "base/memory/ptr_util.h"
#include "base/task/sequenced_task_runner.h"
#include "content/public/browser/navigation_handle.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "net/base/registry_controlled_domains/registry_controlled_domain.h"
#include "ui/display/types/display_constants.h"

namespace fiber {

// static
std::unique_ptr<TabPrompt> TabPrompt::Show(content::WebContents* web_contents,
                                           const PromptContent& content,
                                           Prompt::Callback callback) {
  auto tab_prompt =
      base::WrapUnique(new TabPrompt(web_contents, std::move(callback)));
  tab_prompt->prompt_ = Prompt::ShowForTab(
      web_contents, content,
      base::BindOnce(&TabPrompt::OnEnded, base::Unretained(tab_prompt.get())));
  base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&TabPrompt::DropFullscreen,
                                tab_prompt->weak_factory_.GetWeakPtr()));
  return tab_prompt;
}

TabPrompt::TabPrompt(content::WebContents* web_contents,
                     Prompt::Callback callback)
    : content::WebContentsObserver(web_contents),
      callback_(std::move(callback)),
      document_(web_contents->GetPrimaryMainFrame()->GetWeakDocumentPtr()) {}

TabPrompt::~TabPrompt() = default;

void TabPrompt::DidFinishNavigation(
    content::NavigationHandle* navigation_handle) {
  // As web_modal::WebContentsModalDialogManager closes Chrome's, but for the
  // navigation that committed its page: a sign-in prompt shows as that
  // finishes, which this hears about too.
  if (!navigation_handle->IsInPrimaryMainFrame() ||
      !navigation_handle->HasCommitted() ||
      navigation_handle->GetRenderFrameHost() ==
          document_.AsRenderFrameHostIfValid() ||
      net::registry_controlled_domains::SameDomainOrHost(
          navigation_handle->GetPreviousPrimaryMainFrameURL(),
          navigation_handle->GetURL(),
          net::registry_controlled_domains::INCLUDE_PRIVATE_REGISTRIES)) {
    return;
  }
  EndUnanswered();
}

void TabPrompt::WebContentsDestroyed() {
  EndUnanswered();
}

void TabPrompt::DropFullscreen() {
  if (!web_contents() || !callback_) {
    return;
  }
  base::WeakPtr<TabPrompt> weak_this = weak_factory_.GetWeakPtr();
  std::optional<base::ScopedClosureRunner> block =
      web_contents()->ForSecurityDropFullscreen(display::kInvalidDisplayId);
  if (weak_this) {
    fullscreen_block_ = std::move(block);
  }
}

void TabPrompt::OnEnded(std::optional<int> button_id) {
  fullscreen_block_.reset();
  if (callback_) {
    std::move(callback_).Run(button_id);
  }
}

void TabPrompt::EndUnanswered() {
  Observe(nullptr);
  prompt_.reset();
  OnEnded(std::nullopt);
}

}  // namespace fiber
