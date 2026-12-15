# Fiber: testing

How to check a UI change by eye, and how to catch UI that shows for only a
frame or two. None of it touches the keyboard or mouse, since the installed
Fiber is usually running alongside, often frontmost.

## Never send keystrokes

`osascript` keystrokes go to the frontmost app, which is often the installed
Fiber rather than the build under test, so ⌘S, ⌘T or Esc land there. Drive the
build with a temporary hook in its code instead, and remove it afterwards.

## The harness

`FiberUIHarness` runs `core/ui` against a mock browser (`make harness`). Its
launch flags, which open states like the command palette or an Incognito
window, are listed at the top of `FiberUIHarness/main.swift`.

The mock stands in for `//fiber/browser` and nothing else: it calls the bridge
as `browser/` does and sends what `browser/` sends (each sample in
`MockPrompts.swift` names the builder it copies), so what the harness shows is
what the app shows. A change to the bridge lands in `browser/` and the mock
together, never in the mock alone.

1. `swift build --package-path core/ui --product FiberUIHarness`, then start
   the binary from `--show-bin-path` in the background, in a subshell
   (`(… &)`): started with a bare `&` from an agent's shell, it runs but never
   gets its windows.
2. Find its window with a small Swift script over `CGWindowListCopyWindowInfo`:
   owner name `FiberUIHarness`, layer 0. (JXA can't unwrap the window list.)
3. `screencapture -x -o -l <window ID>`. Crop with `CGImage.cropping(to:)` in
   Swift; `sips` crops from an unexpected origin. While the screen is locked,
   every capture fails ("could not create image from window").

- **Its controls:** a panel beside the window last used (View › Harness
  Controls, ⇧⌘H, if closed) sets that window's tabs and the profile's pins,
  shows any prompt the app asks, on its active tab or as the window's (also
  `--prompt KIND`), opens a tab from a link on it, in front or behind (as
  ⇧⌘- or ⌘-clicking one does), and plays animations slower. It floats
  (layer 3), so step 2 still finds only browser windows.
- **States without a flag** (omnibar open): a temporary hook after
  `NSApp.activate()` in `main.swift`, e.g. `openLocation(nil)`.
- **Keys and clicks:** from the same hook, made with `NSEvent.keyEvent` or
  `mouseEvent` and sent with the window's `sendEvent(_:)`, so they go through
  its real key bindings and hit testing. Post a click's mouse-up first
  (`NSApp.postEvent`), for a button's tracking loop to end on. Menu shortcuts
  don't reach a background app's menu; call their actions instead.
- **Light appearance:** pass `-NSRequiresAquaSystemAppearance YES`; the system
  is usually dark.
- **Hover** can't be driven from outside: the harness stays in the background
  while another app is frontmost, and SwiftUI only tracks hover in the active
  app, so even mouse events posted to its process do nothing. Set the hover
  state from a hook (a model's `hoveredID`). An inactive harness also dims
  glass buttons and drops prominent tints.
- **Animations:** `--slow-motion 10`, with `screencapture -t jpg` in a tight
  loop, about 7 fps (`CGWindowListCreateImage` is unavailable). Open what
  animates from a delayed hook, once the window has settled.
- **A resize at launch:** a window manager can resize the harness just as
  `--overlay` opens. That one jump animates things a resize by hand doesn't, so
  film it on the host: a VM's window keeps its size.
- **Vibrant text:** sample pixels with `NSBitmapImageRep` to tell it apart
  from flat gray on glass.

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
- **Driving it:** a temporary hook in `BrowserWindowController.init`, gated on
  a `FIBER_TEST_*` environment variable and the first window only. Run a
  Chrome command with
  `(actions as AnyObject).perform(Selector(("commandDispatch:")), with: item)`,
  where `item.tag` is its `IDC_` value, or a main menu item with
  `menu.performActionForItem(at:)`. For the tab overlay, a delayed
  `toggleTabOverlay()`.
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
- **Light appearance:** a temporary
  `NSApp.appearance = NSAppearance(named: .aqua)` in the same place. Don't pass
  `-NSRequiresAquaSystemAppearance YES`: Chrome opens `YES` as a URL.

## On macOS 26

Glass differs between macOS releases, so check it on the oldest one too, in a
Tart VM. Keystrokes are safe there, unlike on the host.

- **Getting in:** `tart exec <vm> bash -lc '…'` runs in its login session, so
  GUI launches and `screencapture -x` work. `tart exec -i` takes stdin, so
  `tar -cf - Fiber.app | tart exec -i <vm> tar -xf -` copies the app, and
  `tart exec <vm> cat shot.png > shot.png` brings a capture back.
- **Launching:** with `open -n -a`, or clicks don't bring the app forward.
- **The harness's `--demo-sites`** shows no pages in a VM: WebKit's snapshots
  of them come back blank there. Render the pages on the host and show them
  through a temporary hook in `DemoSites.image(for:)`.
- **Keys and clicks:** a small tool posting `CGEvent`s, built on the host with
  `-target arm64-apple-macos26.0`. The guest agent has Accessibility but not
  Automation, so `osascript` hangs on a prompt nobody sees.
- **Dark appearance:** `SLSSetAppearanceThemeLegacy` from SkyLight.
  `defaults write -g AppleInterfaceStyle` doesn't reach the window server.
- **Trying a fix without a build:** a dylib of the same hook, with
  `open --env DYLD_INSERT_LIBRARIES=…`.
- **Adaptive glass:** a window's pieces sample one at a time, seconds apart, so
  one that's still light may just not have flipped yet. Put a piece alone over
  black, and read `_adaptationDebugDescription` on an `NSGlassEffectView` for its
  `contentColorScheme`.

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
  "Driving it" above) calls its actions' `windowShouldClose()` instead.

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
- The command palette with `--tabs 300` in a release build of the harness
  (`swift build -c release`).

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
