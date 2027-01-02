# The UI

Everything the user sees is one UI for both platforms, in Rust, drawn with [Rune](https://github.com/anomalyco/rune) (`core/frontend/`). It's a library the browser loads as it starts: `libfiber_ui.so` beside the browser on Linux, `libfiber_ui.dylib` in the framework's `Libraries` on the Mac, or either from `--fiber-ui=<path>`. It has no window or event loop of its own: it draws when it's asked for a frame, says when it has something to draw or to come back for, and whether it used each input event.

## The contract

`core/frontend/fiber_ui.h` is the whole of it: C, with nothing of Chromium's in it.

- **Chrome → UI:** snapshots, whole and often: the omnibox's suggestions again as each favicon arrives, a tab's state as it loads.
- **UI → Chrome:** events, for what it asks of the browser, which `UiOverlay::HandleUiEvents()` takes.
- **Values and IDs cross, never pointers.** A tab is its stable ID, never its position, and the UI doesn't assume every tab has a live page.
- **One thread,** the one that made the UI, which is Chrome's UI thread. Only `wake` is called from others.
- **Every function is in three places:** `fiber_ui.h`, `ffi/`, and `FIBER_UI_FUNCTIONS` in `overlay/ui_library.h`. `core/frontend/tests/interface.rs` compares the first two; one missing from the third is a compile error only where it's used.
- A change to it needs the browser built again. Anything else in `core/frontend` needs only `make frontend`, and the browser has it when it next starts.

## The browser's side

`FiberBrowserWindow` decides what a window does, and drives a `WindowUI`, which `window_ui_mac.mm` and `window_ui_linux.cc` finish with the native window. That has two parts: a `PagesView`, the pages, laid out for a split, docked DevTools and a peek; and over them a `UiOverlay`, the UI, which sends what Chrome has to say, handles what the user did, and has the UI draw on the display's frames. `UiSurface` is all the overlay needs of a platform: frames, the keyboard's focus, input methods, cursors, and somewhere to put the UI's picture and an extension's page.

What Chrome asks of a window's UI goes through a small C++ interface for each part (`OmniboxUI`, `FindBarUI`, `PromptUI`, `ExtensionsUI`, `ExtensionWindowUI`, `ProfileSwitcherUI`, `TabIndex`), which the overlay implements in `overlay/overlay_*.cc`.

Some of what moves is a page, which only the browser can draw: an extension's popup or window, a peek, the page a swipe leaves, the pages in the column. The UI animates where it goes, and after each frame the browser puts the page there.

Screen readers are told of the UI by `accessibility.rs`, which picks what's worth it out of Rune's tree. It's work for each frame, so nothing's told until something asks. The checks save what's told beside each picture, as text.

## Glass

The UI is one picture over the pages, so what's behind a panel is the browser's to blur. The UI says where its panels are (`fiber_ui_panels()`). It's always dark, over any page.

- **On the Mac it's Liquid Glass:** an `NSGlassEffectView` for each panel, under the picture (`FiberGlass`). What darkens the page has to be under the glass too, or it would darken that, so the UI leaves it to the browser (`fiber_ui_shades()`), as it does the panels' own fill and border (`style::use_native_glass()`).
- **It's all in one `NSGlassEffectContainerView`,** as the window server samples what's behind once for each of those, or else for each view. Five panels in one add 1 ms to a frame on an M5 Pro, 1.8 by themselves, and 4.5 with a second view inset in each for its rim, so that's drawn. Glass that overlaps merges in a container, so a panel over another is in one over that. It's also opaque there whatever its view's opacity is, so panels that fade are in one that does (`-[FiberUiView setPanels:shades:]`).
- **Moving all the glass alike costs nothing,** but a panel that moves by itself, or has another size or radius, has AppKit lay it out again, so each view goes to the panel it fits.
- **On Linux it's Chromium's background blur**, with the UI's fill over it.
- **Glass over glass is the UI's to blur.** The browser's is under the whole picture, so a panel over another blurs what's under it itself (`OVERLAP_BLUR`), and prompts wait while something covers the window (the omnibar, the tabs, the palette or the profile switcher).

## Frames

- **The Mac's main thread never waits for the GPU.** The UI draws into a `CAMetalLayer`, whose frames show in the same transaction as the glass moves under them (but while only pages move), and the window server waits for the GPU to be done. The layer has whoever asks it for memory wait while the GPU is behind, so another thread asks (`layer.rs`), and a frame that can't be had at once comes later. On Linux `fiber_ui_frame()` does wait.
- **The Mac's window server is given longer for each frame** (`setLowLatency:`, private, on its transaction). It takes some 4 ms over one with glass, and would otherwise have to be done about 4 ms before the refresh. Drawing a frame ahead doesn't help, as it's the window server that's late and not the UI. What it animates by itself, as AppKit's fades are, doesn't get longer.
- **After 10 seconds with nothing to show, that layer's memory goes** (`UiSurfaceMac::FreeMemory()`), but never by clearing its `contents`: Core Animation keeps the layer's queue of frames there, so it would show none from then on, though the UI still draws and answers.
- **Updates that come together are worked out once** (`Host::update()`), when the next frame or anything read of the UI needs them, since Chrome's come in bursts: a tab's change is six. What's asked between them and doesn't go by the layout reads what's known already (`Host::known()`); otherwise a key that changes tabs lays everything out ten times, most of what the key takes.
- **What follows the pointer says whether it changed anything** (`style::moved()`), or each move builds the view again and draws the whole window.

## Focus

- **The UI needs something that takes focus** (a view on the Mac, a window on Linux). Borrowing the page's text input loses it again as soon as the page is focused.
- **A menu doesn't take it.** The page would hear of a blur and drop its selection, so the overlay takes the keys before they get to the page.
- **Only a click takes the keyboard from a prompt.** Chrome focuses a page as it loads and as its window is activated, so the overlay takes the focus back.

## Rune

`Cargo.toml` pins it to a commit: it has no releases, and takes issues rather than pull requests. What it does that its docs or names don't say:

- Most of it is left out by its features: its window, tools, media and image formats, but for JPEG, which the pages that a swipe goes to come as (`swipe.rs`). What one changes doesn't always show in its name: without `embedded-sans` the UI is in San Francisco rather than Inter, and typing is three times as slow. After changing them compare the checks' pictures and timings, and `make size`.
- It springs every change of place, size and color, and fades what comes and goes, unless told not to. What has to keep up with something the browser moves needs that, or it trails behind.
- But it applies what a drag's moves change at once, unless the handler asks (`tx.animated()`, as `tabs::drag::draggable()` does). Then what the pointer holds has to be told not to spring, and what changes shape while it's held is worked out for each frame from where the pointer is (`Carried`).
- It knows an element without a key by its place among its siblings. What comes after something that comes and goes needs one, or it's taken for whatever was in its place.
- Its text field scrolls only as far as the caret, so a selection can be out of sight (`Omnibar::show_part()`). It keeps shortcuts that are the browser's, such as Ctrl+W, so `Host::key()` lets it have only the ones that edit. It ignores an empty insertion, so Cut presses Backspace.
- Its colors are linear.
- Drawing into a texture is public, but not documented, and `ime_area()`, `paint_count()` and `release_surface_drawables()` are hidden from its docs.
