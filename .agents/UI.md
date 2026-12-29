# The UI

Everything the user sees is one UI for both platforms, in Rust, drawn with
[Rune](https://github.com/anomalyco/rune) (`core/frontend/`). What Linux has
of its own is in [LINUX.md](LINUX.md).

C++ is only for what touches Chrome's objects. What the UI decides for itself
(selection, dragging, layout, what a click means) is in Rust, and what it asks
of the browser are the events in `fiber_ui.h`.

## The library

The UI is a library the browser loads: `libfiber_ui.so` from beside itself on
Linux, `libfiber_ui.dylib` from the framework's `Libraries` on the Mac, or
either from `--fiber-ui=<path>`. `core/frontend/fiber_ui.h` is the whole
interface. It has no window or event loop of its own: it draws when it's asked for
a frame, says when it has something to draw or to come back for, and whether it
used each input event.

| `core/frontend/src/` | |
|---|---|
| `omnibar/`, `palette/`, `tabs/`, `profiles/` | what covers the window, one at a time (`Ui::show()`) |
| `column/` | where the pages are, as they go from one to another and with the tabs open ([COLUMN.md](COLUMN.md)) |
| `panel.rs`, `style.rs` | the looks they share |
| `prompt/`, `bubbles/`, `find.rs`, `menu.rs`, `notice.rs`, `passthrough.rs`, `popup.rs`, `peek.rs` | what's over the page |
| `page.rs`, `stand_in.rs` | what's on it: how far it has loaded, and what shows in its place |
| `swipe.rs` | what's beside it, in a swipe between pages |
| `ui.rs` | all of it together, and which part has the keyboard |
| `host.rs` | runs it, on any platform |
| `accessibility.rs` | what screen readers are told |
| `ffi/`, `layer.rs` (Mac), `buffer.rs` (Linux), `wake.rs` | the other side of `fiber_ui.h` |
| `check/`, `preview.rs`, `sample.rs` | runs it without a browser |

## The browser's side

`FiberBrowserWindow` decides what a window does and drives a `WindowUI`
(`window/window_ui.cc`), which `window_ui_mac.mm` and `window_ui_linux.cc`
finish with the native window. A window has two parts:

- **`PagesView`** (`window/pages_view.cc`): the pages, laid out for a split,
  docked DevTools and a peek.
- **`UiOverlay`** (`overlay/ui_overlay.cc`): the UI, over them. It sends what
  Chrome has to say, handles what the user did, and has the UI draw on the
  display's frames, from when the UI says it has changed until it's done.

`UiSurface` (`overlay/ui_surface.h`) is all the overlay needs of a platform:
frames, the keyboard's focus, input methods, cursors, and somewhere to put the
UI's picture and an extension's page. The Mac's is `ui_surface_mac.mm` with
`ui_view_mac.mm`, and Linux's `ui_surface_linux.cc`.

What Chrome asks of a window's UI goes through a small C++ interface for each
part: `OmniboxUI`, `FindBarUI`, `PromptUI`, `ExtensionsUI`, `ExtensionWindowUI`,
`ProfileSwitcherUI`, `TabIndex`. The overlay implements them in
`overlay/overlay_*.cc`.

- **Chrome → UI:** snapshots, whole and often: the omnibox's suggestions again
  as each favicon arrives, a tab's state as it loads.
- **UI → Chrome:** events, which `UiOverlay::HandleUiEvents()` takes.
- **Values and IDs cross, never pointers.** A tab is its stable ID, never its
  position.
- **Every function is in three places:** `fiber_ui.h`, `ffi/` and
  `FIBER_UI_FUNCTIONS` in `overlay/ui_library.h`. `tests/interface.rs` compares
  the first two.

Some of what moves is a page, which only the browser can draw: an extension's
popup or window (`overlay/overlay_page.cc`), a peek, and the page a swipe
leaves. The UI animates the glass or card for it, and after each frame the
browser puts the page where that is (`fiber_ui_popup()`, `fiber_ui_peek()`,
`fiber_ui_swipe()`, `fiber_ui_column()`, `fiber_ui_back()`).

Screen readers are told of the UI by `accessibility.rs`, which picks what's worth
it out of Rune's tree. The views say what's a row and which one the keys are on
(`option()`). The checks save what's told beside each picture, as text. It's
work for each frame, so nothing's told until something asks.

What a file is for, by its name: `_mac.mm` and `_linux.cc` implement the same
header for their platform, `.mm` is only the Mac's, and the rest is shared.

## Glass

The UI is one picture over the pages, and what's behind a panel is the
browser's to blur, as it has the pages. The UI says where its panels are
(`fiber_ui_panels()`).

- **On the Mac it's Liquid Glass:** an `NSGlassEffectView` for each panel, under
  the picture, with a second in it for its rim. What darkens the page has to be
  under the glass too, or it would darken that, so the UI leaves it to the
  browser (`fiber_ui_shades()`), as it does the panels' own fill and border
  (`style::use_native_glass()`). Moving one costs nothing, but another size or
  radius has AppKit lay it out again, so each view goes to the panel that it
  fits (`setPanels:`).
- **On Linux it's Chromium's background blur**, with the UI's fill over it.
- **Around the tabs, where they're over the page, that's blurred too**, in a
  shape the UI gives (`fiber_ui_blur_pool()`) whose edge fades out. Nothing
  public on the Mac blurs without a material's tint, so there it's Core
  Animation's private `CABackdropLayer` and `CAFilter`.
- **Glass over glass is Rune's to blur.** The browser's is under the whole
  picture, so a panel over another blurs what's under it itself
  (`OVERLAP_BLUR`), and prompts wait while the omnibar or the tabs are open.
- **The profiles' veil** is a panel as large as the window with no corners. The
  Mac blurs the pages for it (`window/view_blur_mac.mm`).

## Working on it

After changing only `core/frontend`, `make frontend` is enough, and the browser
has it when it next starts. It needs a rebuild only when `fiber_ui.h` changes.

- `make frontend-check` tests the UI by itself and saves pictures to
  `core/frontend/out`. Its parts run at once; `cargo run --features check --bin check
  shelves` runs one. `GPU=<name>` picks one of several GPUs.
- `make frontend-preview` opens it in a window, or runs Rune's tools:
  `cargo run --features preview --bin preview -- --scene tabs --settle --snap a.png
  --tree a.json`
- `make test-mac` and `make test-linux` drive the built browser
  ([TESTING.md](TESTING.md)).

## What shaped it

- **The browser's main thread never waits for the GPU on the Mac.** The UI draws into
  a `CAMetalLayer`, whose frames show in the same transaction as the glass moves
  under them, and the window server waits for the GPU to be done. The layer does have
  whoever asks it for memory wait while the GPU is behind, so another thread asks
  (`layer.rs`), and a frame that can't be had at once comes later.
- **After 10 seconds with nothing to show, that layer's memory goes**
  (`UiSurfaceMac::FreeMemory()`), but never by clearing its `contents`. Core Animation
  keeps the layer's queue of frames there, so it would show none from then on: glass with
  nothing on it, though the UI still draws and answers.
- **On Linux the UI allocates the buffers, not Chromium,** which only knows the
  layouts the Wayland compositor takes, and otherwise allocates one without saying
  what its layout is. Drawing into that hung a Radeon.
- **Updates that come together are worked out once** (`Host::update()`), when the next
  frame or anything read of the UI needs them. Chrome's come in bursts, such as the six
  that a tab's change is. What's asked between them and doesn't go by the layout is read
  as it's known (`Host::known()`), or a key that changes tabs has all of it laid out ten
  times, which is most of what the key takes.
- **What follows the pointer says whether it changed anything** (`style::moved()`).
  Otherwise each move would build the view again and draw all of the window.
- **The UI needs something that takes focus** (a view on the Mac, a window on
  Linux). Only borrowing the page's text input loses it again as soon as the page
  is focused.
- **A menu doesn't take the focus.** The page keeps it, or it would hear of a blur
  and drop its selection. The overlay takes the keys before they get to the page.
- **Only a click takes the keyboard from a prompt.** Chrome focuses a page as it
  loads and as its window is activated, so the overlay takes the focus back.
- **A page's context menu is the Mac's own there** (`context_menu_mac.mm`), with
  the Services and Writing Tools AppKit adds, and the UI's on Linux.
- **The Mac's traffic lights stay AppKit's** (`window_controls_mac.mm`). Hidden, not
  clear: AppKit's Close and Minimize do nothing for a button that's transparent.

Rune:

- Most of it is left out (`Cargo.toml`): its window, tools, media and image formats.
  What a feature changes doesn't always show in its name. Without `embedded-sans`, the
  UI is in San Francisco rather than Inter, and typing is three times as slow. So after
  changing them compare the checks' pictures and timings, and `make size`.
- It has no releases, takes issues rather than pull requests, and nearly all its
  commits are one person's and their agents'. `Cargo.toml` pins it.
- Drawing into a texture is public, but not in its docs, which only have a host give
  it a window. Hidden from them are `ime_area()`, for where an input method's popup
  goes, `paint_count()`, for whether there's anything new to draw, and
  `release_surface_drawables()`, for a layer's memory.
- Its colors are linear.
- It springs every change of place, size and color, and fades what comes and goes, unless
  it's told not to. What has to keep up with something the browser moves needs that, as a
  swipe's picture does with the page (`swipe::view()`), or it trails behind.
- But it applies what a drag's moves change at once, whatever springs that has, unless the
  handler asks (`tx.animated()`, as `tabs::drag::draggable()` does). Then what the pointer
  holds needs to be told not to spring. What changes shape while it's held can't be left to
  Rune, or it trails the pointer: a row held off the list is worked out for each frame from
  where the pointer is (`Carried`).
- It knows an element without a key by its place among its siblings. What comes after
  something that comes and goes needs one, or it's taken for whatever was in its place
  before, and moves from there or comes in anew.
- Its text field scrolls only as far as the caret, so a selection can be out of sight
  (`Omnibar::show_part()`).
- Its text field keeps shortcuts that are the browser's, such as Ctrl+W, so
  `Host::key()` only lets it have the ones that edit.
- It ignores an empty insertion, so Cut presses Backspace.

A key and a frame of the tab overlay, with 60 tabs at 5120x2880:

| | CPU | With the GPU |
|---|---|---|
| RTX 4090, release | 1.5 ms | 1.7 ms |
| Radeon iGPU (2 cores), release | 1.2 ms | 21 ms |
| M3, debug | 2.2 ms | 7.8 ms |

Those draw the panels' own glass, as Linux does. Most of the GPU's part is dimming the
page and the shadow around the panel, which layers of Chromium's could do. On the Mac
they're the browser's (`fiber_ui_shades()`), and the M3 takes 0.5 ms for what's left of
a window of 3456x2160, where it would take 3.7 ms.
