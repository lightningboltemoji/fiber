#include "fiber/browser/hooks/devtools_dock.h"

#include "base/functional/bind.h"
#include "base/location.h"
#include "base/task/sequenced_task_runner.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/tabs/public/tab_interface.h"
#include "fiber/browser/window/fiber_browser_window.h"

namespace fiber {

void WillOpenDevTools(BrowserWindowInterface* browser,
                      content::WebContents* inspected_web_contents) {
  FiberBrowserWindow* window = FiberBrowserWindow::FromBrowser(browser);
  tabs::TabInterface* tab =
      tabs::TabInterface::MaybeGetFromContents(inspected_web_contents);
  if (window && tab) {
    // Once the tab strip is done with any change that this is part of.
    base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE,
        base::BindOnce(&FiberBrowserWindow::ExpandPeek, window->GetWeakPtr(),
                       tab->GetHandle().raw_value()));
  }
}

bool CanDockDevTools(BrowserWindowInterface* browser) {
  // Like DevtoolsUIController: browser windows, not popups.
  return FiberBrowserWindow::FromBrowser(browser) &&
         browser->GetType() == BrowserWindowInterface::Type::TYPE_NORMAL;
}

void UpdateDevTools(BrowserWindowInterface* browser,
                    content::WebContents* inspected_web_contents) {
  FiberBrowserWindow* window = FiberBrowserWindow::FromBrowser(browser);
  if (window && window->browser()->GetTabStripModel()->GetActiveWebContents() ==
                    inspected_web_contents) {
    window->UpdateDevTools();
  }
}

}  // namespace fiber
