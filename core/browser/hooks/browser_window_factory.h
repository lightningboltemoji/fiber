#ifndef FIBER_BROWSER_HOOKS_BROWSER_WINDOW_FACTORY_H_
#define FIBER_BROWSER_HOOKS_BROWSER_WINDOW_FACTORY_H_

#include <memory>

#include "chrome/browser/ui/browser_window_deleter.h"
#include "ui/gfx/native_ui_types.h"

class BrowserWindow;
class BrowserWindowInterface;
class ExclusiveAccessContext;

namespace content {
class WebContents;
}

namespace fiber {

// Called from BrowserWindow::CreateBrowserWindow(). Null for browser types
// Fiber doesn't handle, which get Chrome's own window.
std::unique_ptr<BrowserWindow, BrowserWindowDeleter> CreateBrowserWindow(
    BrowserWindowInterface* browser);

// Called from BrowserWindowFeatures::InitPostWindowConstruction(). Null unless
// `browser`'s window is Fiber's.
std::unique_ptr<ExclusiveAccessContext> CreateExclusiveAccessContext(
    BrowserWindowInterface* browser);

// For Chrome's factories whose views UI needs a views window to attach to.
// `web_contents` may be null.
bool IsInFiberWindow(content::WebContents* web_contents);
// `window` may be null.
bool IsFiberWindow(gfx::NativeWindow window);
// Whether `browser`'s window is Fiber's: a browser window, or an extension's
// window as a bubble over one.
bool IsFiberBrowser(BrowserWindowInterface* browser);
bool IsExtensionWindowBubble(BrowserWindowInterface* browser);

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_BROWSER_WINDOW_FACTORY_H_
