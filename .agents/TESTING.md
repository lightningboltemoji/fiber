# Testing

## Hard stops

The installed Fiber usually runs alongside a build, often frontmost, under the same name.

- **No synthetic input on the host.** `osascript` keystrokes and posted events go to the frontmost app, so ⌘S, ⌘T or Escape land in the installed Fiber or the user's terminal. Send real input only in a VM, or drive a build through a temporary hook in its code, removed afterwards.
- **`make test-linux`, `make demo` and `make demo-take`** take over the mouse and keyboard of the desktop they run on: run them only when asked, and look at `hyprctl clients` first if someone may be using it.
- **Only your own process.** Find a build's windows by its PID (`kCGWindowOwnerPID`), and kill only that PID.
- **A throwaway profile** (`--user-data-dir`) for every run. Ask before running a build on the real profile.
- **One build per out directory.** Never start a build in an out directory while one is running there.

## Automated

| Command | What it runs |
| --- | --- |
| `make frontend-check` | The UI without a browser: its unit tests (the palette's ranking, that `ffi/` matches `fiber_ui.h`), then the checks, which drive it as Chromium would |
| `make test-mac VM=<name>` | `out/Release`'s app in a Tart VM, with its keys and mouse, checked by what accessibility and Chrome say of it |
| `make test-linux` | The built browser on Hyprland, likewise |
| `make size` | What Chrome's code and the UI cost by directory and what the linker strips; run before and after a change, it reports what moved |
| `tests/media/runner.py <page>` | The media tests, in a built Fiber; `tests/media/README.md` says how |

How it looks is checked by eye, in the pictures these save (`core/frontend/out`, `tests/mac/out`, `tests/linux/out`) or the app.

- `make test-mac` and `make test-linux` take `ONLY="prompts tabs"` for some of their parts, each a `go_` in `tests/mac/fiber.py` and `tests/linux/fiber.py`. Both use the same pages (`tests/web_pages.py`).
- The Mac's reads the UI as VoiceOver would, which has a window that isn't on screen too, so also take a picture of what matters.

## The UI by itself

- `make frontend-check` saves a picture of each state, with what a screen reader is told of it beside it. On the Mac it draws the panels' own fill, where the browser has Liquid Glass. It ends with how long a key and a frame take, with 60 tabs. Its parts run at once: in `core/frontend`, `cargo run --features check --bin check shelves` runs one, and `GPU=<name>` picks one of several GPUs.
- `make frontend-preview` opens the UI in a window, or runs Rune's tools: `cargo run --features preview --bin preview -- --scene tabs --settle --snap a.png --tree a.json`.
- `make frontend` puts a change to the UI in a browser that's built, or `--fiber-ui=<path>` runs another library.

## The app

`make build`, then run `out/Release` on a throwaway profile. On the Mac:

    chromium/src/out/Release/Fiber.app/Contents/MacOS/Fiber --user-data-dir=<temp dir> \
      --no-first-run --no-default-browser-check --use-mock-keychain [--incognito] [url]

- GUI launches need the Bash sandbox off. Started from a shell, the app borrows the terminal's macOS permissions (Local Network, camera); `open -n -a <app> --args …` gives it its own.
- Its window can open behind others, and a covered window's pages are hidden: pass `--disable-backgrounding-occluded-windows` when a check needs them. Take its largest window, since Chrome also owns a hidden 500×500 one and several 39pt-high ones, and capture again a few seconds later before concluding anything: an overlay can show after the first.
- **With a hook:** a temporary hook in `WindowUIMac`'s constructor, gated on a `FIBER_TEST_*` environment variable, which runs a Chrome command with `chrome::ExecuteCommand()`. Light appearance is `NSApp.appearance` there, since Chrome opens the `YES` of `-NSRequiresAquaSystemAppearance YES` as a URL.
- **Shortcuts as a page gets them:** from the hook, after `NSApp.activate()`, send an `NSEvent(cgEvent:)` made from `CGEvent(keyboardEventSource:virtualKey:keyDown:)` through `NSApp.sendEvent(_:)`. AppKit's menu search matches an `NSEvent.keyEvent` ⌘S to ⇧⌘S's item. A local page that writes the keys it gets into its title shows what reached it.
- **Scrolling as a page gets it:** from the hook, `NSEvent`s made from `CGEventCreateScrollWheelEvent2()`, with the scroll and momentum phases set. Give them to the page's `RenderWidgetHostViewCocoa` by `-scrollWheel:`, as a flick's coasting never reaches the page through `NSApp.sendEvent(_:)`. A `requestAnimationFrame()` loop that notes `scrollY` shows how evenly it moves.
- **Without a hook:** with `--remote-debugging-port`, DevTools reads state (`/json`, `Runtime.evaluate`), navigates (`Page.navigate`, which leaves Back disabled) and clicks as a user does (`Input.dispatchMouseEvent` through `Target.attachToTarget` with `flatten`), which a link needs to open a peek. Its `Input.dispatchKeyEvent` reaches the page and `PreHandleKeyboardEvent()`, but a key the page leaves never reaches `HandleKeyboardEvent()`.
- **Accessibility** presses menu items and prompt buttons by the build's PID (`AXPress`; set `AXMain`, `AXRaise` and `activate()` first, since many items are enabled only while its window is key, and put the frontmost app back after). The build's Dock item, found by its `AXURL`, is a Dock click. macOS's "quit unexpectedly" dialog after a crash belongs to `UserNotificationCenter`; press its Ignore the same way.

## In a Mac VM

A Tart VM, driven with the `tart-vm` skill, where keystrokes and clicks are safe. `make test-mac` gets in over ssh, as `<name>.tart`, and needs the skill's `drive` there. Glass differs between macOS releases, so check it on the oldest Fiber supports.

- Launch with `drive launch` or `open -n -a`, or clicks don't bring the app forward.
- Dark appearance is `SLSSetAppearanceThemeLegacy` from SkyLight; `defaults write -g AppleInterfaceStyle` doesn't reach the window server.
- **An app's web login** needs a build that's signed (`make app`), since macOS goes by its entitlements, and made the VM's default browser, as the only copy LaunchServices has registered. Any small app that starts an `ASWebAuthenticationSession` will do. macOS runs one login at a time, so one left open holds up the next, and says what it does with each in `log show --predicate 'subsystem == "com.apple.Safari" AND category == "AuthenticationSession"'`. Try it with Fiber running and not.
- To try a fix without a build, inject the same hook as a dylib with `open --env DYLD_INSERT_LIBRARIES=…`.

## On Linux

To look at a build without taking a desktop over, run it in a headless Sway (`WLR_BACKENDS=headless`, `WLR_RENDER_DRM_DEVICE` the GPU's render node, and an `XDG_RUNTIME_DIR` of its own), with keys from `wtype` and pictures from `grim`. Give one `wtype` all the keys, with waits (`-s`): the first is lost if it comes as soon as the keyboard does.

`make test-linux` stands in for what the desktop hasn't got, or shouldn't have changed: fingers, an input method, a screen reader, and the portal's settings.

## Restoring windows

What to try after changing how Fiber restores windows, on a throwaway profile with two windows of real pages (the second from running the build again with `--new-window` and a URL). `kill -INT` quits cleanly, as ⌘Q does; `kill -TERM` is how macOS ends it at logout; `kill -9` leaves what a crash does. Neither `performClose:` nor the close button closes a window while the build is in the background, so a hook does.

| Do | Then |
| --- | --- |
| Quit, or `kill -TERM`, and relaunch | Both windows back, on the same tabs |
| `kill -9`, and relaunch | Both back, with no prompt |
| `kill -9` again within a minute, and relaunch | Nothing restored, and a prompt, "Fiber quit while reopening your windows", whose Reopen Windows brings them back |
| Close one window, quit, relaunch | Only the other back; the closed one in the palette ("closed window") |
| Close both, then click the build's Dock item | The one closed last back |
| Relaunch a few times with different tabs | History › Previous Sessions lists the earlier sessions, not the one open now, and reopens one's windows; so does the palette ("previous session") |
| Clear browsing history | No previous sessions |
| Quit and relaunch with a peek open over a tab | The peek back over that tab, active, the page behind it drawn and blurred |
| Close a peek's tab from the tab overlay, then ⇧⌘T twice | The tab, then the peek over it |

`make size` shows whether Chrome's crash bubble (`session_crashed_bubble_view.cc`) is still linked: nothing should reach it.

## Measuring

- **Startup, on the Mac:** a launch through LaunchServices, as from the Dock, to the window on screen (`CGWindowListCopyWindowInfo`), warm and with the app's files evicted from the page cache (`msync(MS_INVALIDATE)` on each). A fresh build launches some 20 ms slower for its first few dozen launches while macOS vets it. `xctrace record --launch` starts whichever copy LaunchServices finds for the bundle ID, so record `--all-processes` and start the build yourself. System Trace inflates child process launches, and Chrome's `--trace-startup` starts only after `PostEarlyInitialization()`, so what comes before the startup window shows only in Instruments.
- **Typing lag:** keys that don't show at once mean the main thread is busy. Use a throwaway profile whose `History`, `Favicons` and `Bookmarks` are filled in with SQLite and JSON while the build isn't running (100k+ URLs, a favicon per host, since favicons arriving drive most of the omnibar's updates), and a hook that sends a key every 80 ms and logs how late each is handled, beside a 4 ms timer whose gaps are stalls. `xcrun xctrace record --template 'Time Profiler' --attach <pid>`, then sum the main thread's samples by frame from `xctrace export`'s `time-profile` table.
- **Frames:** `--fiber-frame-log=<path>` adds a line for each time something moves: how many frames, how many the display went without or may have, the most one took and how much of that was the platform's, and what else the browser did meanwhile. Take pictures of the screen some other time, as they hold it up. On the Mac, `open -a Fiber --args --fiber-frame-log=/tmp/frames`.
- **What the display is shown, on the Mac:** `xcrun xctrace record --instrument Display --all-processes` has the time of each frame it got, in the `display-surface-swap` table that `xctrace export` gives. A screen recording doesn't keep up with 120 a second at 5K. Try an app that only moves a layer first: with an M5 Pro on a Studio Display XDR at 120 Hz, macOS holds about 1% of its frames for a second refresh in a window that covers the others, and 10 to 25% in a small one (FB26176612), but next to none on the MacBook's own display. The window has to be in front, or what's over it counts as the build's.
- **What the window server does with a frame, on the Mac:** a frame that reaches the display less than 3.5 to 4 ms before a refresh waits for the next, which leaves the window server some 3.5 ms for it, and after one is late it often holds every other. One from a transaction with `setLowLatency:` has until under 1 ms before. So what makes it quicker may not show until it's under that. Add `--instrument GPU` for its passes, in `metal-gpu-intervals`: count them, as how long they take goes by the GPU's clock. Run the builds in turn, several times each, since the same one varies by 5 points. Frames held as a spring comes to rest aren't seen, so weigh each by how far things would have moved.
- **What holds frames up, on the Mac:** `sample <pid> 8 1` while it happens has AppKit's own work too, which nothing of Fiber's can time. The names of Fiber's functions are in `Fiber Framework.unstripped` in the out directory, at the address less the framework's.
- **What the display is shown, on Linux:** `make test-linux ONLY=motion` records a strip of it with each frame's time, and says how evenly an edge there moves, which is what 120 a second can still get wrong.
- **Going through the tabs:** the check `arrows` goes up and down 10, 60 and 300 of them at 5K. Time it optimized, on the machine that matters: a fast desktop GPU hides what a laptop doesn't. Something else that keeps the GPU busy, such as a loop of compute shaders, shows what waits for it.
- **A window that shows for a frame or two:** screen recordings miss it, and show nothing when another process draws the content. Poll `CGWindowListCopyWindowInfo` every ~0.5 ms from a small Swift tool, logging windows as they come and go; it catches 12 ms ones. For one of Fiber's own, a probe in the build polls `NSApp.windows` on a 1 ms timer and swizzles `-[NSWindow orderWindow:relativeTo:]` to log the stack. Some show only on the real profile launched through LaunchServices: ask first.
