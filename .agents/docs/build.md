# Builds and releases

The `Makefile` is the entry point and `scripts/` does the work. `scripts/build_chromium.sh` links `core/` into the Chromium tree as `//fiber`, applies what changed in `patches/chromium/`, builds the browser with GN and siso, and then the UI with Cargo (`scripts/build_frontend.sh`), which the browser loads as it starts.

- **`out/Release`** is the build to work in (`make build`, `run`, `size`): one framework, so the app runs anywhere, with DCHECKs off and local symbols stripped, and optimized as Chrome's releases are, with ThinLTO and Google's PGO profiles (`core/build/args_release.gni`). `make app`, `dist` and `install` package it, so what's tested is what's installed. That makes a change take about a minute to relink, which is the price of having one build rather than a fast one and a shipped one. Its `args.gn` is rewritten by each build, so change the config in `core/build/` or the script.
- **`out/Default`** (`OUT=Default`) is for debugging: a component build, whose app runs only from there, with DCHECKs on, which catch Fiber breaking Chrome's assumptions. It's rarely built, so building it usually recompiles most of Chromium.
- **On Linux**, the same commands build for Linux, `OUT=Release-arm64` for ARM, and `OUT=Release-mac` the Mac's app. `make install` puts it under `~/.local`, with its launcher entry, or under `PREFIX`.
- **macOS 27** is the least the app and its UI run on, while Chromium's C++ keeps its own deployment target, since raising it would turn up deprecations all over Chromium (`core/build/args.gni`).
- **Branding:** `core/branding/BRANDING` sets the product name and bundle ID; `make icon` regenerates the icon's sources and the mark the UI and the Mac's startup window draw (`mark.rs`, `mark.h`), and `make icon-compiled`, on a Mac, the icon that builds on Linux use, which has no `actool`.
- **Version:** Fiber's is `core/branding/VERSION`, which the app shows with the Chromium release it's built on, as `<VERSION>c<major>.<build>.<patch>`. Chrome's internal version stays Chromium's, which the User-Agent, extensions and profiles rely on (`core/branding/version.gni`).
- **Profiles:** `make run` uses a dev profile in `chromium/dev-profile`; the installed browser keeps its own in `~/Library/Application Support/Fiber`, or `~/.config/fiber`.

## The Mac's app, on Linux

`make build OUT=Release-mac` builds Fiber.app for Apple silicon, as CI does, and `make app OUT=Release-mac` signs it too, into `dist/`. It needs, once:

- `target_os = ["mac"]` in `chromium/.gclient`, which `make sync` writes in a new checkout. Add it to an older one and sync again.
- The macOS SDK and Xcode's `version.plist`, from a Mac whose SDK is at least the `mac_sdk_official_version` in `chromium/src/build/config/mac/mac_sdk.gni`. They keep their paths within Xcode.app, from `Contents/` down, in `chromium/src/build/mac_files/xcode_binaries`.

ANGLE's own shaders are then compiled as the browser runs, not ahead as on a Mac: Apple's Metal compiler doesn't run on Linux.

## Signing

macOS ties the permissions a user gives Fiber to its bundle ID and the self-signed `fiber` certificate, so a build signed with that one can replace another wherever either was made: with `codesign` on a Mac, or [rcodesign](https://github.com/indygreg/apple-platform-rs) on Linux and in CI (`scripts/sign_app.sh`, which won't sign with another certificate). The Makefile says why it's signed as it is. Without the key, builds are signed ad hoc, and macOS asks for every permission again.

- The key is in a Mac's login keychain; on Linux sealed to the machine and user by `systemd-creds`, where anything running as that user can read it; and in CI the `production` environment's secrets, which only `main` and `v*` tags reach. `make import-certificate P12=<path>` puts it on a Linux machine, from a .p12 exported from Keychain Access; delete the copy after.
- rcodesign's requirement says `certificate root` where `codesign`'s says `certificate leaf`. In a self-signed certificate's chain they're the same one, so each accepts the other's builds.
- Nothing on Linux gives Apple's verdict on a signature. After moving to another rcodesign, run `codesign --verify --deep --strict` on a build of its on a Mac.

## Release

`.github/workflows/release.yml` publishes each push to `main` as the `tip` prerelease, and a `v<VERSION>` tag as that release and its Homebrew cask. `make release V=<VERSION>` commits the version, tags it and pushes both.

- A push only queues a build. It runs when `scripts/fiber-ci.sh` is run on a Linux machine of ours, in a container (`scripts/ci/`); GitHub's own Linux runner then signs and publishes it, so the key is never where a build could leave something to read it. `scripts/fiber-ci.sh bash` opens a shell in the container.
- Each job gets a new container, which can't reach the local network and has none of the machine's files but the SDK, and a runner registered for it alone. The checkout and `out/Release-mac` stay in the podman volume `fiber-ci`, so a build is usually a relink; a new `CHROMIUM_VERSION`, or a patch to a widely included header, rebuilds most of Chromium, which takes hours.
- The repository is public and the runner a real machine, so no workflow runs on `pull_request`.
