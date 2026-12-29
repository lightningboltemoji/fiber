#include "fiber/browser/column/page_drawn.h"

#include <utility>

#include "base/functional/bind.h"
#include "base/task/sequenced_task_runner.h"
#include "base/time/time.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"

namespace fiber {

namespace {

// From a frame sent to its drawing, about two display refreshes.
constexpr base::TimeDelta kFrameDelay = base::Milliseconds(32);

}  // namespace

void WhenPageDraws(content::WebContents* contents, base::OnceClosure drawn) {
  content::RenderFrameHost* frame = contents->GetPrimaryMainFrame();
  if (!frame->IsRenderFrameLive()) {
    return;
  }
  frame->InsertVisualStateCallback(base::BindOnce(
      [](base::OnceClosure drawn, bool succeeded) {
        if (succeeded) {
          base::SequencedTaskRunner::GetCurrentDefault()->PostDelayedTask(
              FROM_HERE, std::move(drawn), kFrameDelay);
        }
      },
      std::move(drawn)));
}

}  // namespace fiber
