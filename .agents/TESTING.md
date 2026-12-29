# Fiber: testing

How to check a UI change by eye, and how to catch UI that shows for only a
frame or two. None of it touches the keyboard or mouse, since the installed
Fiber is usually running alongside, often frontmost.

## Never send keystrokes

`osascript` keystrokes go to the frontmost app, which is often the installed
Fiber rather than the build under test, so ⌘S, ⌘T or Esc land there. Drive the
build with a temporary hook in its code instead, and remove it afterwards.

## The UI by itself

- `make frontend-check` runs the UI without a browser, says what isn't as it
  should be, and saves a picture of each state to `core/frontend/out`, with what a
  screen reader is told of it beside it. On the Mac it draws the panels' own fill,
  where the browser has Liquid Glass.
- `make frontend-preview` opens it in a window.
- To try a change in a browser that's built, `make frontend` puts the library in it,
  or `--fiber-ui=<path>` runs another one.

## The real app

Build `out/Release` (`make build`; see [Build](IMPLEMENTATION.md#build)) and
run it on a throwaway profile:

    chromium/src/out/Release/Fiber.app/Contents/MacOS/Fiber \
      --user-data-dir=<temp dir> --no-first-run --no-default-browser-check \
      --use-mock-keychain [--incognito] [url]

- GUI launches need the Bash sandbox off.
- Started from a shell, it borrows the terminal's macOS permissions (Local
  Network, camera…). To get its own, as from the Dock, start it with
  `open -n -a <app> --args …`.
- Its window can open behind others, and macOS won't bring it forward for a
  background process. A covered window's pages are hidden: pass
  `--disable-backgrounding-occluded-windows` when a check needs them visible.
- Find its window by `kCGWindowOwnerPID`, since the installed Fiber has the
  same name, and kill only that PID. Take its largest window: Chrome also owns
  a hidden 500×500 one and several 39pt-high ones.
- Capture again a few seconds later before concluding anything: an overlay
  (the profile switcher) can show after the first capture.
- **Driving it:** in a VM ([below](#in-a-vm)), with real keys and clicks. Where that
  won't do, a temporary hook in `WindowUIMac`'s constructor, gated on a
  `FIBER_TEST_*` environment variable, which runs a Chrome command with
  `chrome::ExecuteCommand()`.
- **Driving it without a hook:** with `--remote-debugging-port`, DevTools reads
  state (`/json`, `Runtime.evaluate`) and navigates (`Page.navigate`: a script's
  navigation with no user gesture leaves Back disabled), and clicks as the
  user would (`Input.dispatchMouseEvent` at an element's center, through the
  browser's websocket and `Target.attachToTarget` with `flatten`), which a link
  needs to open a peek. Node has a WebSocket client. Its keys
  (`Input.dispatchKeyEvent`) reach the page and `PreHandleKeyboardEvent()`,
  but one the page leaves never reaches `HandleKeyboardEvent()`. The Accessibility API
  runs commands, with `AXPress` on a menu item of that PID. Many items are only
  enabled while its window is key, so set `AXMain`, `AXRaise` and `activate()`
  first, and put the frontmost app back afterward.
- **After a crash,** macOS leaves its "quit unexpectedly" dialog on screen, owned
  by `UserNotificationCenter`. Press its Ignore button the same way.
- **Shortcuts, as a page gets them:** after `NSApp.activate()` (a page only
  gets keys while its window is key), send a key event made with
  `NSEvent(cgEvent:)` from `CGEvent(keyboardEventSource:virtualKey:keyDown:)`
  through `NSApp.sendEvent(_:)`. AppKit's menu search matches an
  `NSEvent.keyEvent` Command-S to Shift-Command-S's item. A local page that
  writes the keys it gets into its title shows what reached it (`window.title`).
- **Light appearance:** a temporary `NSApp.appearance` in the same place. Don't pass
  `-NSRequiresAquaSystemAppearance YES`: Chrome opens `YES` as a URL.

## In a VM

Keystrokes are safe in a Tart VM, unlike on the host. Glass differs between macOS
releases, so if Fiber supports more than one, check it on the oldest there.

- **The browser's test:** `make test-mac VM=<name>` copies `out/Release`'s app into a
  running VM and drives it with its keys and mouse, on the same pages as Linux's. It
  saves pictures to `tests/mac/out`. `ONLY="prompts tabs"` runs only those parts, each
  a `go_` in `tests/mac/fiber.py`. It gets in over ssh, as `<name>.tart`, and needs
  `drive` there, which the `tart-vm` skill sets up. It reads the UI as VoiceOver would,
  which has a window that isn't on screen too, so also take a picture of what matters.
- **Getting in:** `tart exec <vm> bash -lc '…'` runs in its login session, so
  GUI launches and `screencapture -x` work. `tart exec -i` takes stdin, so
  `tar -cf - Fiber.app | tart exec -i <vm> tar -xf -` copies the app, and
  `tart exec <vm> cat shot.png > shot.png` brings a capture back.
- **Launching:** with `open -n -a`, or clicks don't bring the app forward.
- **Keys and clicks:** a small tool posting `CGEvent`s, built on the host with
  `-target arm64-apple-macos27.0`. The guest agent has Accessibility but not
  Automation, so `osascript` hangs on a prompt nobody sees.
- **Dark appearance:** `SLSSetAppearanceThemeLegacy` from SkyLight.
  `defaults write -g AppleInterfaceStyle` doesn't reach the window server.
- **Trying a fix without a build:** a dylib of the same hook, with
  `open --env DYLD_INSERT_LIBRARIES=…`.

## Restoring windows

What to try after changing how Fiber restores windows (see
[Sessions](IMPLEMENTATION.md#sessions)), on a throwaway profile with two
windows of real pages (a second comes from running the build again with
`--new-window` and a URL). The build quits cleanly on `kill -INT`, as on ⌘Q;
`kill -TERM` is how macOS ends it at logout or restart, and `kill -9` leaves
what a crash or power cut does.

- **Pressing things in the background:** with Accessibility allowed, an
  `AXPress` reaches a prompt's buttons and the main menu's items (History ›
  Previous Sessions) by the build's PID, and the build's Dock item, found by
  its `AXURL`, is a Dock click. That brings the build forward.
- **Closing a window:** neither AppKit's `performClose:` nor the close button
  closes it while the build is in the background. A temporary hook (see
  "Driving it" above) closes it instead.

| Do | Then |
|---|---|
| Quit, or `kill -TERM`, and relaunch | Both windows back, on the same tabs |
| `kill -9`, and relaunch | Both back, with no prompt |
| `kill -9` again within a minute, and relaunch | Nothing restored, and a prompt, "Fiber quit while reopening your windows", whose Reopen Windows brings them back |
| Close one window, quit, relaunch | Only the other back; the closed one in the command palette ("closed window") |
| Close both, then click the build's Dock item | The one closed last back |
| Relaunch a few times with different tabs | History › Previous Sessions lists the earlier sessions, not the one open now, and reopens one's windows; so does the palette ("previous session") |
| Clear browsing history | No previous sessions |
| With a peek open over a tab (a `target=_blank` link clicked), quit and relaunch | The peek back over that tab, active, the page behind it drawn and blurred |
| Close a peek's tab from the tab overlay, then ⇧⌘T twice | The tab, then the peek over it |

`make size` shows whether Chrome's crash bubble (`session_crashed_bubble_view.cc`)
is still linked: nothing should reach it.

## Measuring lag

Typed keys that don't show right away mean the main thread is busy.

- **A heavy profile:** a throwaway one whose `History`, `Favicons` and
  `Bookmarks` are filled in with SQLite and JSON while the build isn't
  running: 100k+ URLs, with a favicon per host, since favicons arriving drive
  most of the omnibar's updates.
- **Typing:** a temporary hook that sends key events on a timer (one every
  80 ms), logging how late each is handled, and a 4 ms repeating timer whose
  gaps are stalls.
- **Where the time goes:** `xcrun xctrace record --template 'Time Profiler'
  --attach <pid>`, then `xctrace export` its `time-profile` table and sum the
  main thread's samples by frame.
- **The UI's own part:** `make frontend-check` ends with how long a key and a frame
  take, with 60 tabs.
- **Frames, in the browser:** `--fiber-frame-log=<path>` adds a line for each time
  that something moves: when, how many frames, how many the display went without,
  how many were done so late that it may have, the most that one took and how much
  of that was the platform's (on the Mac), and what else the browser did
  meanwhile, by the key, though never what was typed. Take pictures of the screen some other time, as they hold it up. On
  the Mac, `open -a Fiber --args --fiber-frame-log=/tmp/frames`.
- **What holds them up, on the Mac:** `sample <pid> 8 1` while it happens says
  where the main thread was, AppKit's own work too, which nothing of ours can
  time. The names of Fiber's functions are in `Fiber Framework.unstripped` in
  the build's folder, at the address less the framework's.
- **What the display is shown, on Linux:** `tests/linux/motion.py` records a strip of
  it with each frame's time, and says how evenly an edge there moves, which is what
  120 a second can still get wrong (`ONLY=motion`).
- **Going through the tabs, by itself:** `check arrows` (in `core/frontend`, with
  `--features check`) goes up and down 10, 60 and 300 of them at 5K. Time it
  optimized, on the machine that matters: a 4090 hides what an M5 doesn't.
- **A slow GPU:** something else that keeps it busy, such as a loop of compute
  shaders, shows what waits for it. The main thread shouldn't.

## Catching a one-frame flash

Screen recordings (`screencapture -v`, 40–60 fps) can miss a window that shows
for a frame or two, and show nothing at all when another process draws its
content (an `NSRemoteView`).

- **Which window:** poll `CGWindowListCopyWindowInfo` every ~0.5 ms from a
  small Swift tool, logging every owner's windows as they come and go, with
  layer and size. It catches windows that last 12 ms.
- **Reproducing it:** some only show on the real profile (no
  `--user-data-dir`), launched through LaunchServices (`open`, as from the
  Dock). Ask before running a build on the real profile.
- **What opened it:** for one of Fiber's own windows, a temporary probe in the
  build: poll `NSApp.windows` on a 1 ms timer, and swizzle
  `-[NSWindow orderWindow:relativeTo:]` to log `Thread.callStackSymbols` for
  high-level windows, to a file.

A known cause: AppKit offers one-time-code AutoFill
(`NSAutoFillHeuristicController`) on a text field without a `contentType`, as
another process's popup. Give each field an explicit `contentType`; the
`NSAutoFillHeuristicControllerEnabled` default Chromium sets is gone as of
macOS 26.2.
