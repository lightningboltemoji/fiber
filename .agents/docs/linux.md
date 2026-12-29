# Linux

Fiber builds for Linux, x64 and ARM, from the same `core/` and `patches/` as the Mac, and runs on Wayland. It's tested on Hyprland.

## How it differs

- The window (`window_ui_linux.cc`) is a `views::Widget` that only holds the pages, which the window manager decorates. `ui_surface_linux.cc` puts the UI in a window over them, with a blur the shape of each panel under the UI's texture. That window goes in the widget's, not the root's: a child of the root is activated in the widget's place when it's focused.
- **The UI allocates the buffers it draws into, not Chromium,** which only knows the layouts the compositor takes, and otherwise allocates one without saying what its layout is; drawing into that hung a Radeon. Both sides have to use the same GPU, so Chromium tells the UI which it's on.
- `overlay_text_input.cc` is the UI's text field for input methods, and `overlay_accessibility.cc` mirrors the UI beside the pages as views' virtual ones, once Chromium has accessibility on.
- **No GTK or Qt.** File dialogs and printing come from the desktop's portal, and so do dark mode, contrast and reduced motion, which Chromium only asks a toolkit for (`hooks/desktop_settings_linux.cc`). Reduced motion is also GNOME's `enable-animations`, as few portals have it.
- **To the desktop it's all "fiber"**: windows, `fiber.desktop`, notifications, media players and the systemd scope, by patches to where Chromium names itself. `CHROME_DESKTOP` overrides it.
- Tooltips are Chromium's, styled (`overlay_tooltip.cc`), since the UI's would be under an extension's popup and end at the window's edge.
- H.264, HEVC and AAC need ffmpeg 6 to 9 installed, which Fiber loads rather than ships.

## What the desktop leaves out

- **Chromium says when a swipe starts, and no more.** Its `OverscrollController` ends one as the page moves out from under the pointer, doesn't hear fingers lift that had come to rest, and gives a speed that counts the pause before they moved. The overlay sees every scroll before the page does, so it follows them from there, and `swipe.rs` measures them.
- **Pages scroll 12 times as far as the fingers**, Chromium's default, where GTK's apps do 2.5 times. What follows the fingers in the UI does as GTK's do (`FINGERS` in `host.rs`).
- **Hyprland doesn't say how long a virtual display's refresh is**, and Chromium takes that for 60 Hz. A patch (`wayland_frame_manager.cc`) goes by the output's mode instead.
- **A window can only ask to come forward**, as when the palette picks a tab in another. Hyprland marks it urgent, unless `misc:focus_on_activate` is on.

## What the Mac has and Linux doesn't

- Passwords and cookies of a Chrome profile whose key is in a keyring: an import leaves them out.
- Fiber's own avatars, which are SF Symbols; Chrome's show.
- Hardware decoding of H.264 and HEVC.
- Drawing without the main thread waiting for the GPU: `fiber_ui_frame()` waits, which on a Radeon iGPU is most of 21 ms a frame.
- A UI library without what it doesn't use of Rune.
- A least window size that leaves room for the page beside docked DevTools.
- Fiber's prompt for leaving a site. `ChromeBrowserMainParts::PreProfileInit()` installs Chrome's views dialog there, for `beforeunload` and other app-modal JavaScript dialogs.
- The Share menu, which stands in for Chrome's sharing hub.
- An Escape that a peek's page listens for but doesn't cancel being the page's: it closes the peek.

Touchpads, input methods and screen readers have only been tried with stand-ins from `tests/linux/`, HDR has never been looked at, and the ARM build has never been run.

## Another machine's checkout

`scripts/remote.sh <host> <command>` runs a command on another machine with this checkout's work in progress: from a Mac, `scripts/remote.sh desktop.local make build`. It leaves that machine on a temporary commit, off any branch, and stops if that checkout has edits of its own. There, `scripts/remote.sh --pick-up` makes it `main` with uncommitted edits, to carry on, and `git switch main` drops it.
