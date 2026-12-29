# Keyboard

The page with focus sees a key first, except for the shortcuts the browser keeps from it, which no page can swallow, even a hung one:

- Chrome's reserved commands (`IsReservedCommandOrKey()`): ⌘W, ⌘T, ⌘N, ⌘Q, ⇧⌘T and switching tabs (⌃Tab, which goes to the tab used last; ⇧⌘], ⌥⌘→ and their reverses, which go through them in order).
- Fiber's ⌘S, ⌘P and ⌘L (Show Tabs, Command Palette, Open Location), unless the tab has key passthrough.

Everything else (⌘F, ⌘R…) goes to the page first and does something only if the page doesn't use it (`HandleKeyboardEvent()`). A disabled command's shortcut goes to the page. Print always uses the system's panel.

## On the Mac

- The window offers each key equivalent to `WindowUIMac::PerformReservedKeyEquivalent()` before its views see it, where Chrome's own Mac windows reserve keys in their `CommandDispatcher`. While a page, DevTools or an extension window has focus, that runs the main menu item itself. A fullscreen page that holds the keyboard lock gets every key.
- Without views only a menu item runs a shortcut, so Chrome's tab-switching shortcuts that its main menu lacks (⇧⌘], ⌥⌘→, ⌘1–⌘9…) are hidden items in its Tab menu (`fiber_main_menu.mm`).
- Menu commands go through the window (`fiber_window_mac.mm`), which runs what its responder chain doesn't handle on its `Browser`. That's how Chrome's main menu reaches it.
- With ⌘S and ⌘P taken, Save Page As is ⇧⌘S and Print is ⌥⌘P.

## On Linux

`WindowShortcuts` (`window_shortcuts_linux.cc`) registers Chrome's accelerator table with the window's focus manager, with Fiber's changes: Ctrl+S has the tabs and Ctrl+P the palette, so Save Page is Ctrl+Shift+S and Print is Ctrl+Alt+P, and Ctrl+comma opens the settings. Ctrl+Page Up and Page Down go through the tabs in order, and Ctrl+Shift+M has the profiles. With no menu bar, what the Mac has there is in the palette.

## Key passthrough

View › Key Passthrough, or the palette, gives the active tab's page and its DevTools ⌘S, ⌘P and ⌘L, for web apps that use them, like an editor's Save and Quick Open. It belongs to the tab and ends when the tab goes to another site (`key_passthrough.cc`). Meanwhile a bubble in the page's top-right corner ends it with its ×, or when Escape is held for a second; a tap of Escape still goes to the page.

## Escape in a peek

Escape goes to a peek's page before it closes the peek. Blink reports whether the page used it (`renderer/page_keys.h`): Blink's own use, such as closing a `<dialog>`, counts, and so does a keydown listener on its way, whether or not it calls `preventDefault()`. On Linux a listener counts only if it does, since that patch is compiled only for the Mac. One the page doesn't use closes the peek. One it does leaves the peek, and the window says another Escape closes it, as it says for ⌘W on a lone New Tab page (`notice.rs`).
