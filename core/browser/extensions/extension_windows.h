#ifndef FIBER_BROWSER_EXTENSIONS_EXTENSION_WINDOWS_H_
#define FIBER_BROWSER_EXTENSIONS_EXTENSION_WINDOWS_H_

#include <memory>

#include "chrome/browser/ui/browser_window_deleter.h"

class BrowserWindow;
class BrowserWindowInterface;
class ExclusiveAccessContext;

namespace extensions {
class Extension;
}

namespace fiber {

class FiberBrowserWindow;

// Windows extensions open themselves (chrome.windows.create). On the Mac each
// is a bubble over a browser window's page (FiberExtensionWindow).

// The extension that opened `browser`: a popup whose app is an extension. Null
// for any other window.
const extensions::Extension* ExtensionOfWindow(BrowserWindowInterface* browser);

// A bubble for `browser`, one an extension opened. Null if there's no window
// for it to go over.
std::unique_ptr<BrowserWindow, BrowserWindowDeleter> CreateExtensionBubble(
    BrowserWindowInterface* browser);

// Null unless `browser` is in a bubble.
ExclusiveAccessContext* ExtensionBubbleContext(BrowserWindowInterface* browser);

// The browser window that `browser`'s bubble is over. Null for any other
// window, and once that browser window is gone.
FiberBrowserWindow* HostOfExtensionWindow(BrowserWindowInterface* browser);

}  // namespace fiber

#endif  // FIBER_BROWSER_EXTENSIONS_EXTENSION_WINDOWS_H_
