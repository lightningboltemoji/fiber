# Fiber on Linux

Fiber builds for Linux, x64 and ARM, from the same `core/` and `patches/` as the
Mac, and runs on Wayland. It's tested on Hyprland. The UI is the same
([UI.md](UI.md)), and what the Mac has and it doesn't is [below](#not-built-yet).

The tab overlay is on Ctrl+S and the command palette on Ctrl+P, so printing is on
Ctrl+Alt+P and saving a page on Ctrl+Shift+S. Ctrl+Shift+M has the profiles, and
Ctrl+comma the settings. With no menu bar, what the Mac has there is in the command
palette.

## How it differs

- The window (`window/window_ui_linux.cc`) is a `views::Widget` that only holds the
  pages, which the window manager decorates. Its shortcuts are in
  `window_shortcuts_linux.cc`.
- `overlay/ui_surface_linux.cc` puts the UI in a window over them, with a blur the
  shape of each panel under the UI's texture.
- `overlay/overlay_text_input.cc` is the UI's text field for input methods, and
  `overlay/overlay_accessibility.cc` mirrors the UI beside the pages as views'
  virtual ones, once Chromium has accessibility on.
- Patches turn Fiber's hooks on with `BUILDFLAG(IS_MAC) || BUILDFLAG(IS_LINUX)`,
  unless a hook is about the Mac itself.

## Working on it

On Linux, `make sync`, `make build` and `make run` work as they do on the Mac, with
`rustup` for the UI. `OUT=Release-arm64` builds for ARM.

- `make install` puts it under `~/.local`, with its launcher entry, or under
  `PREFIX`; `make dist` archives the same (`scripts/package_linux.sh`). Installed, it
  keeps its profile in `~/.config/fiber`.
- `make test-linux` drives the built browser with Hyprland's keys and a virtual
  mouse, and saves pictures to `tests/linux/out`. `ONLY="prompts find"` runs only
  those parts, each a `go_` in `tests/linux/fiber.py`. It takes over the keyboard and
  mouse, so look at `hyprctl clients` first if someone may be using them. What the
  desktop hasn't got, or shouldn't have changed, has a stand-in beside it: fingers,
  an input method, a screen reader, and the portal's settings.
- `scripts/remote.sh <host> <command>` runs a command on another machine, with this
  checkout's work in progress: from a Mac, `scripts/remote.sh desktop.local make build`.

## Not built yet

| | What happens instead |
|---|---|
| Passwords and cookies of a Chrome profile whose key is in a keyring | an import leaves them out |
| Fiber's own avatars, which are SF Symbols | Chrome's |
| Hardware decoding of H.264 and HEVC | they're decoded on the CPU |
| Drawing without the browser's main thread waiting for the GPU, as the Mac does | `fiber_ui_frame()` waits, which on a Radeon iGPU is most of 21 ms a frame |
| A UI library without what it doesn't use of Rune | it has all of it: the Mac's features in `Cargo.toml` haven't been tried |

Only tried with stand-ins from `tests/linux/`: touchpads, input methods and screen
readers, which the desktop has none of. Never looked at: HDR. The ARM build has
never been run: qemu-user crashes on the desktop's kernel before it gets to any
program.

## What shaped it

- **Both sides have to use the same GPU**, so Chromium tells the UI which it's on.
- **The overlay goes in the widget's window, not the root.** A child of the root is
  activated in the widget's place when it's focused.
- **Chromium says when a swipe starts, and no more.** Its `OverscrollController`
  ends one as the page moves out from under the pointer, and doesn't hear fingers
  lift that had come to rest, and the speed it gives counts the pause before they
  moved. The overlay sees every scroll before the page does, so it follows them from
  there, and `swipe.rs` measures them.
- **Pages scroll 12 times as far as the fingers**, where GTK's apps do 2.5 times.
  That's Chromium's default; `--enable-features=WaylandUnscaledTouchpadScrolling`
  has it scroll as they do. What follows the fingers does already (`FINGERS`).
- **A window can only ask to come forward**, as when the palette picks a tab in
  another. Hyprland marks it urgent, unless `misc:focus_on_activate` is on.
- **H.264, HEVC and AAC need ffmpeg 6 to 9 installed**, which Fiber loads rather than
  ships ([MEDIA.md](MEDIA.md)).
- **No GTK or Qt**: file dialogs and printing come from the desktop's portal, and so
  do dark mode, contrast and reduced motion (`hooks/desktop_settings_linux.cc`),
  which Chromium only asks a toolkit for. Reduced motion is also GNOME's
  `enable-animations`, as few portals have it yet.
- **To the desktop it's all "fiber"**: windows, `fiber.desktop`, notifications,
  media players and the systemd scope, by patches to where Chromium names itself.
  `CHROME_DESKTOP` overrides it.
- **Tooltips are Chromium's, styled** (`overlay/overlay_tooltip.cc`). The UI's
  would be under an extension's popup, and end at the window's edge.
