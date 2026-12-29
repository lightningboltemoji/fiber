#ifndef FIBER_BROWSER_HOOKS_STARTUP_WINDOW_H_
#define FIBER_BROWSER_HOOKS_STARTUP_WINDOW_H_

// Included from C++ (ChromeMainDelegate) and Objective-C++ (WindowUIMac).
#if defined(__OBJC__)
#import <Foundation/Foundation.h>

@class FiberWindow;
#endif

namespace fiber {

// Shows the first browser window as soon as this process knows it's the
// browser, before Chrome has loaded the profile and made the browser: a Fiber
// window where a normal one was last moved or resized to, with a New Tab page's
// mark. The first normal, non-Incognito browser takes it over
// (TakeStartupWindow()), but what it shows stays covered until AppKit has
// finished launching: only then does a link from another app take the New Tab
// page's place. If none has taken it by then (Incognito by policy, say), it
// closes.
//
// Called by ChromeMainDelegate::PostEarlyInitialization(), once the process
// singleton is held.
void ShowStartupWindow();

#if defined(__OBJC__)
// The startup window, for the first normal browser; nil if there isn't one
// (any more).
FiberWindow* TakeStartupWindow();

// The next startup's window shows at `frame`, where a normal browser window
// was last moved or resized to.
void RememberStartupWindowFrame(NSRect frame);
#endif

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_STARTUP_WINDOW_H_
