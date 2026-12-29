# Overview

Fiber is a Chromium-based browser for macOS and Linux. It forks Chrome's `//chrome` layer rather than embedding an engine, and replaces everything Chrome draws with a UI of its own: Chrome's engine, extensions and in-tab pages stay, its views go. It runs on macOS 27 and later, and on Linux under Wayland.

## Tenets

When two goals collide, these decide:

1. **Chrome is the engine and the model.** Every Fiber window is a Chrome `Browser`, so whatever in Chrome opens or manages windows and tabs (menus, links from other apps, session restore, extensions) lands in Fiber's UI.
2. **Full extension support.** It's why Fiber forks `//chrome` (CEF runs extensions only in Chrome-style windows, which show Chrome's UI), and Fiber's replacements keep working with what extensions change: their New Tab pages, the tabs and windows APIs.
3. **Replace, don't cover.** A Chrome surface Fiber replaces stops existing: it doesn't load, run or render behind Fiber's. Hook where Chrome decides what exists (a factory, a URL), not where it draws. A hidden surface leaks, because everything in Chrome that knows about it still acts on it.
4. **Replaced code leaves the binary.** Make Chrome's version unreachable, rather than hooking in ahead of it and falling through, so the linker drops it. Check with `make size`; don't assume.
5. **You never see Chromium's UI.** A surface with no replacement fails safe: it cancels or denies, never grants, never falls back to views. Chrome's in-tab pages (settings, history, downloads, extensions) are the exception, and stay.
6. **All visible UI is ours, and one UI for both platforms.** It's in Rust, drawn with Rune. A platform's own is used only where the system adds something Fiber can't, such as the Mac's traffic lights and its context menu's Services.
7. **Keep the Chromium diff small.** Patches are hooks or cuts; the logic lives in `core/`. Fiber rebases onto each Chromium Stable release.
8. **Fix the pattern, not the symptom.** If something needs a workaround to behave, question the approach before adding the workaround.

Not doing: requests to Google the user didn't ask for; code of Fiber's own that decodes or encodes a patent-pool codec (the system does that); X11, or any platform but these two.

## Shape

`core/` is symlinked into the Chromium checkout as `//fiber`, and Chromium's own files change only through `patches/chromium/`, whose edits call into it. Inside `core/`, two layers:

```
chrome/ content/ components/
        ▲  patches call fiber:: hooks
browser/    C++    implements Chrome's interfaces, watches its models, owns Fiber's per-profile models and the native window
        │
        ▼  fiber_ui.h
frontend/   Rust   everything the user sees
```

`browser/` exists because Chrome's extension points are C++ classes with virtual methods. It translates between Chrome and the UI, and decides what a window does, but not what the UI does: selection, dragging, layout and what a click means are `frontend/`'s. So a feature is usually three parts: a C++ adapter, what crosses `fiber_ui.h`, and Rust. `frontend/` knows nothing of Chromium. The browser loads it as a library, so it also runs without one, in checks and in a window of its own. Two directories sit outside the layers, each linked into the part of Chromium it hooks and depending on nothing that part couldn't: `renderer/` (Blink) and `media/` (the codecs).

Both platforms share nearly all of it. A file's name says what it's for: `_mac.mm` and `_linux.cc` implement the same header for their platform, `.mm` alone is only the Mac's, and the rest is shared.

## Map

Where each area's code is, and what to read before changing it. This is the only place code and docs are linked.

| Area | Code | Read |
| --- | --- | --- |
| Hooking Chromium: patches, hooks, cuts, defaults | `patches/chromium/`; `core/browser/hooks/`; `core/build/` | `.agents/docs/chromium.md`, `.claude/skills/upgrade-chromium/SKILL.md` |
| The UI: its contract with the browser, glass, frames, Rune | `core/frontend/`; `core/browser/overlay/`; `core/browser/window/`: `window_ui*`, `pages_view*` | `.agents/docs/ui.md` |
| Interface: the window and its surfaces | `core/browser/`; `core/frontend/src/` | `.agents/docs/interface.md` |
| The column: where pages are, and how they move | `core/browser/column/`; `core/browser/window/`: `window_ui.cc`, `pages_view*`, `page_cards*`; `core/frontend/src/`: `column/`, `tabs/held.rs`, `tabs/layout.rs` | `.agents/docs/column.md` |
| Keyboard shortcuts, key passthrough | `core/browser/window/`: `window_ui_mac.mm`, `fiber_main_menu.mm`, `window_shortcuts_linux.cc`, `key_passthrough.cc`; `core/renderer/page_keys.h` | `.agents/docs/keyboard.md` |
| Tabs: pins, shelves, splits | `core/browser/`: `pins/`, `split/`, `hooks/tab_strip_selection.h`, `hooks/pin_urls.h`; `core/frontend/src/tabs/` | `.agents/docs/tabs.md` |
| Peeks | `core/browser/peek/`; `core/browser/hooks/new_contents.h`; `core/frontend/src/peek.rs` | `.agents/docs/peek.md` |
| Sessions and restore | `core/browser/sessions/`; `core/browser/hooks/`: `crash_restore.h`, `previous_session.h`, `tab_extra_data.h` | `.agents/docs/sessions.md` |
| Startup | `core/browser/hooks/`: `startup_window.mm`, `startup_prefetch.cc`, `crash_reporter.cc` | `.agents/docs/startup.md` |
| Command palette | `core/browser/palette/`; `core/frontend/src/palette/` | `.agents/docs/palette.md` |
| Media: H.264, HEVC, AAC | `core/media/`; `patches/chromium/media-*`; `tests/media/` | `.agents/docs/media.md`, `tests/media/README.md` |
| Linux | `core/browser/**/*_linux.*`; `tests/linux/` | `.agents/docs/linux.md` |
| Tests of the UI and the app | `core/frontend/src/check/`; `core/frontend/tests/`; `tests/mac/`; `tests/linux/` | `.agents/TESTING.md` |
| Builds, signing, version, release | `Makefile`; `scripts/`; `core/build/`; `core/branding/`; `.github/workflows/release.yml` | `.agents/docs/build.md` |
| The demo video | `demo/` | `.agents/docs/demo.md` |
