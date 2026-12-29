# Fiber's entry points: the Chromium checkout and builds (scripts/ does the work), the UI on its
# own, and the app bundle for /Applications. See .agents/IMPLEMENTATION.md for how it all fits, and
# .agents/LINUX.md for Linux.

APP_NAME := $(shell sed -n 's/^PRODUCT_FULLNAME=//p' core/branding/BRANDING)
OUT      ?= Release
SRC      := chromium/src

.PHONY: sync patches build run size frontend frontend-check frontend-preview test-linux test-mac \
        icon icon-compiled app sign zip dist install uninstall clean print-version \
        print-bundle-version import-certificate release \
        demo demo-take demo-render demo-studio

# --- Chromium and its builds ---------------------------------------------------------------------
# `build` builds out/Release, the app `make app` packages: a change recompiles what it touches and
# relinks in seconds. OUT=Default is for debugging, with DCHECKs on (scripts/build_chromium.sh).
# Rebases the patches onto a new CHROMIUM_VERSION (scripts/rebase_patches.sh).
sync:
	scripts/sync_chromium.sh

# Regenerates patches/chromium/ from your edits in chromium/src.
patches:
	scripts/update_patches.sh

build:
	scripts/build_chromium.sh $(OUT)

# Against the dev profile in chromium/dev-profile. `make run URL=…` opens a page.
run:
	OUT=$(OUT) scripts/run.sh $(URL)

# What Chrome's layer and the UI cost, by source directory, and how much the linker strips
# (scripts/size.py).
# Run it before and after a change and it reports what moved. `make size PATHS=…` adds directories.
# It relinks under autoninja's Python: /usr/bin/python3 is an xcrun shim that sets LIBRARY_PATH, and
# the link's -fatal_warnings makes a missing /usr/local/lib an error.
size:
	PATH="$(CURDIR)/depot_tools/python-bin:$$PATH" scripts/size.py --out $(OUT) $(PATHS)

# --- The UI --------------------------------------------------------------------------------------
# core/frontend, in Rust. `build` includes it; `frontend` alone is enough after changing only that,
# and the browser loads it when it next starts. `frontend-check` tests the UI without a browser and
# saves pictures to core/frontend/out, and `frontend-preview` opens it in a window by itself.
frontend:
	scripts/build_frontend.sh $(OUT)

frontend-check:
	cd core/frontend && cargo test --features check && cargo run --features check --bin check

frontend-preview:
	cd core/frontend && cargo run --features preview --bin preview

# Drives the built browser on Hyprland (tests/linux/fiber.py), or only parts of that: `make
# test-linux ONLY="prompts find"`.
test-linux:
	PYTHONPATH=tests python3 tests/linux/fiber.py $(ONLY)

# Drives the built app in a Tart VM (tests/mac/fiber.py; see .agents/TESTING.md), or only parts of
# that: `make test-mac VM=<name> ONLY="prompts tabs"`.
test-mac:
	OUT=$(OUT) tests/mac/vm.sh "$(VM)" $(ONLY)

# --- The app icon --------------------------------------------------------------------------------
# Regenerates the icon's sources in core/branding/icon, and core/frontend's mark.rs. The
# build compiles the icon into the app (//fiber/branding:app_icon). uv installs the generator's
# dependencies from its inline script metadata.
icon:
	uv run core/branding/icon/build.py

# On a Mac: compiles the icon into core/branding/icon/compiled, for builds of the Mac app on Linux,
# which has no actool. Run it after `icon`.
icon-compiled:
	python3 core/branding/compile_icon.py --output-dir core/branding/icon/compiled \
		--minimum-deployment-target \
		$(shell sed -n 's/^mac_min_system_version = "\(.*\)"/\1/p' core/build/args.gni) \
		--depfile /dev/null core/branding/icon/AppIcon.icon core/branding/icon/Assets.xcassets

# --- The demo video ------------------------------------------------------------------------------
# The director plays demo/tapes/$(TAPE).tape on out/Release's app (APP=… for another) and records
# the take into demo/takes/$(TAPE); the studio cuts takes into demo/studio/out/$(CUT).webm. A take
# takes over the mouse and keyboard while it records. See .agents/DEMO.md.
TAPE     ?= readme
CUT      ?= $(TAPE)
DIRECTOR := demo/director/.build/release/director

demo: demo-take demo-render

demo-take:
	swift build -c release --package-path demo/director
	$(DIRECTOR) demo/tapes/$(TAPE).tape $(if $(APP),--app $(APP))

# Renders near lossless, then encodes that as AV1 at the best quality GitHub's upload limit allows.
demo-render:
	cd demo/studio && npm ci --silent && \
		npx remotion render src/index.ts $(CUT) out/$(CUT)-master.mp4 && \
		./encode.sh out/$(CUT)-master.mp4 out/$(CUT).webm

# Previews and scrubs the cuts in a browser, to tune the camera.
demo-studio:
	cd demo/studio && npm ci --silent && npx remotion studio src/index.ts

# --- Version -------------------------------------------------------------------------------------
# Fiber's version is core/branding/VERSION, and its release's tag v<VERSION>: `make release V=0.2.0`
# sets one, tags it and pushes both (scripts/release.sh). The app shows it with the Chromium release
# it's built on, 0.1.0c155.8059.12 (core/branding/version.gni), and archives are named for that, read
# from the bundle. A build that isn't the release's tag adds its commit.
FIBER_VERSION  := $(shell cat core/branding/VERSION)
RELEASE_TAG    := $(shell git describe --tags --match 'v$(FIBER_VERSION)' --dirty 2>/dev/null)
COMMIT         := $(shell git describe --always --dirty --exclude '*' 2>/dev/null)
VERSION_SUFFIX := $(if $(filter v$(FIBER_VERSION),$(RELEASE_TAG)),,-$(COMMIT))
BUNDLE_VERSION  = python3 -c 'import plistlib, sys; \
                  print(plistlib.load(sys.stdin.buffer)["CFBundleShortVersionString"])' \
                  < $(BUNDLE)/Contents/Info.plist

print-version:
	@echo $(FIBER_VERSION)

release:
	scripts/release.sh "$(V)"

DIST := dist
HOST := $(shell uname)

# Keeps the certificate Fiber.app is signed with on this Linux machine (scripts/sign_app.sh). On a
# Mac, it goes in the login keychain.
import-certificate:
	scripts/sign_app.sh --import "$(P12)"

ifeq ($(HOST)$(filter %-mac,$(OUT)),Linux)
# --- Fiber for Linux -----------------------------------------------------------------------------
# A folder laid out like /usr/local that runs from anywhere (scripts/package_linux.sh), and where
# `install` copies it: `make install PREFIX=/usr/local`. OUT=Release-arm64 is for ARM. The installed
# browser keeps its profile in ~/.config/fiber, separate from the dev profile.
ARCH      := $(if $(filter %-arm64,$(OUT)),arm64,$(if $(filter aarch64,$(shell uname -m)),arm64,x64))
VERSION   := $(FIBER_VERSION)c$(subst .0.,.,$(shell cat CHROMIUM_VERSION))$(VERSION_SUFFIX)
BUNDLE    := $(DIST)/fiber-$(VERSION)-linux-$(ARCH)
PREFIX    ?= $(HOME)/.local
INSTALLED := $(PREFIX)/lib/fiber

app:
	scripts/build_chromium.sh $(OUT)
	scripts/package_linux.sh $(OUT) $(BUNDLE)
	@echo "built $(BUNDLE)"

zip:
	tar -C $(DIST) --owner=0 --group=0 -I 'zstd -T0 -19' -cf $(BUNDLE).tar.zst $(notdir $(BUNDLE))
	sha256sum $(BUNDLE).tar.zst

# Refuses while the installed copy is running, as on the Mac.
install: app
	@if pgrep -f "^$(INSTALLED)/fiber" >/dev/null; then \
		echo "$(APP_NAME) is running from $(INSTALLED); quit it first" >&2; exit 1; fi
	rm -rf $(INSTALLED)
	mkdir -p $(PREFIX)
	cp -r $(BUNDLE)/. $(PREFIX)
	sed -i 's|^Exec=fiber|Exec=$(PREFIX)/bin/fiber|' $(PREFIX)/share/applications/fiber.desktop
	-update-desktop-database -q $(PREFIX)/share/applications
	@echo "installed $(INSTALLED)"

uninstall:
	rm -rf $(INSTALLED) $(PREFIX)/bin/fiber $(PREFIX)/share/applications/fiber.desktop \
		$(PREFIX)/share/icons/hicolor/*/apps/fiber.png
else
# --- Fiber.app -----------------------------------------------------------------------------------
# On a Mac, or on Linux with OUT=Release-mac. The bundle comes from the Release build: one framework,
# so the app runs anywhere, with DCHECKs off (scripts/build_chromium.sh).
BUNDLE    := $(DIST)/$(APP_NAME).app
INSTALLED := /Applications/$(APP_NAME).app

# CI's tip build sets this, for an archive whose URL doesn't change.
ZIP_NAME ?= $(APP_NAME)-$$($(BUNDLE_VERSION))$(VERSION_SUFFIX).zip

# Signed as a whole, because with only the linker's signatures (no bundle ID), macOS's Local Network
# privacy blocks the app from the local network even after the user allows it.
#
# The certificate is the self-signed `fiber`, so TCC grants survive a rebuild (ad hoc, the fallback,
# loses them every time), and builds from a Mac, Linux and CI share them. A Mac has it in the login
# keychain, Linux sealed to the machine (`import-certificate`), and CI in the `production`
# environment's secrets. Its p12 is backed up outside the repo; a new certificate means every user
# grants again. It doesn't stop the Keychain asking once per build for "Fiber Safe Storage": that
# needs a Team ID, which only a Developer ID has. No hardened runtime: Chromium needs per-helper
# entitlements under it, and without a Developer ID there's nothing to notarize.
# TODO: sign for distribution (Developer ID, chrome/installer/mac/sign_chrome.py).
#
# Copies and archives keep the bundle's symlinks, and on a Mac its xattrs, which plain `cp -r` and
# `zip -r` don't.
ifeq ($(HOST),Linux)
RELEASE := $(OUT)
COPY    := cp -a
SIGN    := scripts/sign_app.sh
ARCHIVE  = (cd $(DIST) && zip -qry "$(CURDIR)/$$zip" $(notdir $(BUNDLE)))
SHA256  := sha256sum

install uninstall:
	@echo "error: $(APP_NAME).app installs on a Mac" >&2; exit 1
else
# By hash, since codesign matches a name as a substring.
ifeq ($(origin CODESIGN_IDENTITY),undefined)
  FIBER_CERT        := $(shell security find-identity -p codesigning 2>/dev/null | awk '/"fiber"/ { print $$2; exit }')
  CODESIGN_IDENTITY := $(or $(FIBER_CERT),-)
endif
RELEASE := Release
COPY    := ditto
SIGN     = codesign --force --deep --timestamp=none --sign "$(CODESIGN_IDENTITY)"
ARCHIVE  = ditto -c -k --keepParent $(BUNDLE) "$$zip"
SHA256  := shasum -a 256

# Refuses while the installed copy is running, since it loads files from the bundle it's replacing.
# The installed app keeps its profile in ~/Library/Application Support/$(APP_NAME), separate from
# the dev profile.
install: app
	@if pgrep -qf "^$(INSTALLED)/Contents/MacOS/"; then \
		echo "$(APP_NAME) is running from /Applications; quit it first" >&2; exit 1; fi
	rm -rf $(INSTALLED)
	ditto $(BUNDLE) $(INSTALLED)
	@echo "installed $(INSTALLED)"

uninstall:
	rm -rf $(INSTALLED)
endif

app:
	scripts/build_chromium.sh $(RELEASE)
	rm -rf $(BUNDLE)
	mkdir -p $(DIST)
	$(COPY) $(SRC)/out/$(RELEASE)/$(APP_NAME).app $(BUNDLE)
	$(MAKE) sign

# On its own for CI, which builds the bundle in another job.
sign:
	$(SIGN) $(BUNDLE)
	@echo "signed $(BUNDLE), version $$($(BUNDLE_VERSION))"

print-bundle-version:
	@$(BUNDLE_VERSION)

zip:
	@zip="$(DIST)/$(ZIP_NAME)" && \
	rm -f "$$zip" && \
	$(ARCHIVE) && \
	$(SHA256) "$$zip"
endif

dist: app zip

# Leaves chromium/src/out alone: rebuilding it takes hours. Delete an out dir by hand if needed.
clean:
	rm -rf $(DIST) core/frontend/target
