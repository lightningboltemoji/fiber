<p align="center">
<img width="190" height="190" alt="App icon" src="https://github.com/user-attachments/assets/522284cd-db0b-4b8c-9fd4-674fecde116a" />
</p>

# Fiber

a Chromium-based browser for macOS that maximizes content area

## Install

[Homebrew](https://brew.sh) is recommended:

```bash
brew install --cask lightningboltemoji/tap/fiber
```

or manually from the [releases page](https://github.com/lightningboltemoji/fiber/releases).

## Development

Fiber needs Xcode on the Mac, and [Rust](https://rustup.rs) for its UI on either platform.

```sh
make sync       # fetch Chromium at CHROMIUM_VERSION (~31GB), apply patches
make build      # configure out/Release and build (OUT=Default: with DCHECKs, for debugging)
make run        # launch with a dev profile in chromium/dev-profile
make size       # what Chrome's code costs by directory, what the linker strips, what moved
make frontend   # just the UI, which `make build` includes
make patches    # regenerate patches/chromium/ from edits in chromium/src
make icon       # regenerate the app icon (core/branding/icon)
make demo       # record and cut the demo video (.agents/docs/demo.md)

make frontend-check   # test the UI without a browser
make frontend-preview # the UI in a window by itself
make test-mac         # drive the built app in a Tart VM (.agents/TESTING.md)
make test-linux       # drive the built browser on Hyprland

make dist       # self-contained dist/Fiber.app from out/Release, plus a zip
make install    # the same app, into /Applications
                # on Linux, dist/fiber-*.tar.zst and ~/.local, or Fiber.app
                # with OUT=Release-mac (.agents/docs/build.md)
make release    # release main as V=0.2.0: set the version, tag it, push both
```

After editing a file under `chromium/src`, run `make patches` to regenerate `patches/chromium/`. Every build applies what changed in `patches/chromium/` first (after a pull, say), without touching edits that aren't in a patch yet. Put new code in `core/` rather than adding files to the Chromium tree.

To move to a newer Chromium, set `CHROMIUM_VERSION` and run `make sync`, which rebases the patches onto it; [`.claude/skills/upgrade-chromium`](.claude/skills/upgrade-chromium/SKILL.md) has the rest.
