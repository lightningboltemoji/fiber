#ifndef FIBER_BROWSER_HOOKS_STARTUP_PREFETCH_H_
#define FIBER_BROWSER_HOOKS_STARTUP_PREFETCH_H_

namespace fiber {

// In the browser process, starts on other threads what its startup would
// otherwise wait on:
// - Reads the framework's code and data ahead of use, so a cold start reads it
//   from disk at full speed rather than a page at a time: Chrome's startup
//   runs code from all over the framework, and its other processes use the
//   same file. Next to nothing when it's already in memory.
// - Gets the displays from the window server, which NSApplication's init
//   otherwise waits for on the main thread.
//
// Called by ChromeMain(), first thing.
void StartPrefetching(int argc, const char** argv);

}  // namespace fiber

#endif  // FIBER_BROWSER_HOOKS_STARTUP_PREFETCH_H_
