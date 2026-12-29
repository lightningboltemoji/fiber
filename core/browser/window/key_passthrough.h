#ifndef FIBER_BROWSER_WINDOW_KEY_PASSTHROUGH_H_
#define FIBER_BROWSER_WINDOW_KEY_PASSTHROUGH_H_

namespace content {
class WebContents;
}

namespace fiber {

// Key passthrough: the tab's page and DevTools get Command-S, Command-P and
// Command-L (Control's on Linux), which Fiber otherwise keeps from them, until
// the user ends it or the tab goes to another site.
bool HasKeyPassthrough(content::WebContents* contents);
void StartKeyPassthrough(content::WebContents* contents);
void EndKeyPassthrough(content::WebContents* contents);

}  // namespace fiber

#endif  // FIBER_BROWSER_WINDOW_KEY_PASSTHROUGH_H_
