# Fiber on Linux

Fiber builds for Linux, x64 and ARM, from the same `core/` and `patches/` as the
Mac, and runs on Wayland. It's tested on Hyprland. The UI is the same
([UI.md](UI.md)), and what the Mac has and it doesn't is [below](#not-built-yet).

The tab overlay is on Ctrl+S and the command palette on Ctrl+P, so printing is
on Ctrl+Alt+P and saving a page on Ctrl+Shift+S. Ctrl+Tab goes to the tab used
last, and Ctrl+Page Up and Page Down through them in order. Ctrl+Shift+M has the
profiles, and Ctrl+comma the settings. With no menu bar, what the Mac has there
is in the command palette.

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
- To look at it without taking anything over, run it in a headless Sway
  (`WLR_BACKENDS=headless`, `WLR_RENDER_DRM_DEVICE` the GPU's render node, and an
  `XDG_RUNTIME_DIR` of its own), with keys from `wtype` and pictures from `grim`. Give
  one `wtype` all the keys, with waits (`-s`): the first is lost if it comes as soon as
  the keyboard does.
- `scripts/remote.sh <host> <command>` runs a command on another machine, with this
  checkout's work in progress: from a Mac, `scripts/remote.sh desktop.local make build`.
  It leaves that machine on a temporary commit, off any branch. There,
  `scripts/remote.sh --pick-up` makes it `main` with uncommitted edits, to carry on, and
  `git switch main` drops it.

## Building the Mac app

`make build OUT=Release-mac` builds Fiber.app for Apple silicon, as CI does, and
`make app OUT=Release-mac` signs it too, into `dist/`, to copy to a Mac (`make dist` also
zips it, with `zip`). It needs, once:

- `target_os = ["mac"]` in `chromium/.gclient`, which `make sync` writes in a new
  checkout. Add it to an older one and sync again.
- The macOS SDK and Xcode's `version.plist`, from a Mac whose SDK is at least the
  `mac_sdk_official_version` in `chromium/src/build/config/mac/mac_sdk.gni`. They keep
  their paths within Xcode.app, from `Contents/` down, in
  `chromium/src/build/mac_files/xcode_binaries`.
- The certificate, to sign with ([below](#signing)).

The icon it uses is compiled already, in `core/branding/icon/compiled`: after changing
the icon, run `make icon-compiled` on a Mac.

After a new SDK, delete `out/Release-mac/args.gn`, which names its version.

ANGLE's own shaders are compiled as the browser runs, not ahead as on a Mac: Apple's
Metal compiler doesn't run on Linux.

### Signing

macOS ties the permissions a user gives Fiber to its bundle ID and the self-signed `fiber`
certificate, so a build signed with that one can replace another wherever either was made:
on a Mac with `codesign`, or on Linux or in CI with
[rcodesign](https://github.com/indygreg/apple-platform-rs) (`scripts/sign_app.sh`, which
fetches it and won't sign with another certificate).

| | Where the key is |
|---|---|
| A Mac | the login keychain |
| Linux | `~/.config/credstore.encrypted/fiber-signing`, sealed by `systemd-creds` |
| CI | the `production` environment's secrets, which only `main` and `v*` tags reach |

To put it on a Linux machine, export `fiber` from Keychain Access (My Certificates) as a
.p12, or use the backup, then run `make import-certificate P12=<path>` and delete the copy.
It opens only on that machine (by its TPM, if it has one) and for that user, but without
asking, over ssh too: anything running as you can read it, where a Mac's keychain asks
first. Without it, builds are signed ad hoc, and macOS asks for every permission again.

- rcodesign's requirement says `certificate root` where `codesign`'s says `certificate
  leaf`. In a self-signed certificate's chain they're the same one, so each accepts the
  other's builds.
- Nothing on Linux gives Apple's verdict on a signature. After moving to another
  rcodesign, run `codesign --verify --deep --strict` on a build of its on a Mac.

### Releases

A push to `main` or a version tag queues a build, which `scripts/fiber-ci.sh` then runs
on this machine, in a container (`scripts/ci/`). It needs podman, and `gh` logged
in as someone who can add runners to the repository. GitHub's own Linux runner then signs
and publishes it, so the key is never where a build could leave something to read it.

- Each job gets a new container and a runner registered for it alone. The checkout and
  its build stay in the podman volume `fiber-ci`, so only the first build is a cold one.
- The container can't reach the local network, Tailscale or this machine, and has none
  of its files but the SDK, read-only.
- `scripts/fiber-ci.sh bash` opens a shell in one, to look at or mend the volume.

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
- **Hyprland doesn't say how long a virtual display's refresh is**, and Chromium takes
  that for 60 Hz. A patch (`wayland_frame_manager.cc`) goes by the output's mode instead,
  so what's streamed from one, as with Sunshine, isn't held to 60 fps.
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
