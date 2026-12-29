#ifndef FIBER_BROWSER_HOOKS_DESKTOP_SETTINGS_LINUX_H_
#define FIBER_BROWSER_HOOKS_DESKTOP_SETTINGS_LINUX_H_

namespace fiber {

// Has Chromium follow the desktop's dark mode, contrast and reduced motion, by
// what its portal says. Chromium leaves them to GTK and Qt, which Fiber hasn't.
// Called by ChromeBrowserMainExtraPartsViewsLinux::ToolkitInitialized().
void FollowDesktopSettings();

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_DESKTOP_SETTINGS_LINUX_H_
