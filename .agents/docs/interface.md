# Interface

The window is the page, edge to edge, with everything else a keystroke away over it. Each surface Fiber replaces has a C++ side in `core/browser/<feature>/` and a Rust side in `core/frontend/src/`. Shortcuts here are the Mac's; Linux's are in the keyboard doc.

## The window

- The page fills the window, rounded at its corners. Load progress is a bar hanging from the top of the page; the hovered link's URL is a glass capsule in the page's bottom-left corner, which moves right when the pointer comes near.
- The pages sit in a column, in the tabs' order, and move along it as the user goes from one to another.
- `window_controls_mac.mm` places the traffic lights by subclassing AppKit's private frame view, as Chrome does. Check it on each macOS release. They're hidden until the tab overlay is open, not clear: AppKit's Close and Minimize do nothing for a button that's transparent.
- DevTools docks at the bottom or right; its dock menu offers neither left nor a window of its own (patches in `third_party/devtools-frontend`). What goes over the page lays out as if the page were the window. On the Mac, the window can't be so small that DevTools leave the page less than its least size (`WindowUI::SetRoomForDevTools()`).
- Incognito windows are dark, like Safari's Private Browsing, with a New Tab page that says what Incognito keeps.
- A crashed or killed page (Chrome's sad tab) is drawn over the page (`stand_in.rs`), as the New Tab page is.

## Over the page

- **The tab overlay** (⌘S) is how tabs are seen: a glass panel at the left of the window with the tabs in order, beside the page as a card. The pins are in rows of glass circles rising from its top, the page's address and the extensions over the list, and below it the shelves, the split's spot and the downloads. It keeps the keyboard until it closes, except from an extension popup opened from it; a tab opened in front (⌘T, a link from another app) closes it. With it open, the window's top strip is a title bar that drags the window.
- **The omnibar** (⌘L) is Chrome's omnibox, in the glass panel the command palette also uses (`panel.rs`). A New Tab page opens it.
- **Prompts** are glass bubbles over the page, which stays usable around them: leaving a site (on Linux, still Chrome's views dialog), downloads on quit, extension install and removal, site permissions, form resubmission, opening another app, HTTP sign-in, choosing a client certificate, File System Access, reopening windows after a crash, JavaScript dialogs, and Chrome's `ui::DialogModel` dialogs. A tab's prompt shows while the tab is active; the window's own shows over whichever tab is, ahead of the tab's. A prompt takes the keyboard as it shows, unless something over the page has it, and gives it back when the user clicks the page.
- **Downloads** replace Chrome's download bubble, as a capsule in the tab overlay that opens into a list of what Chrome's bubble would list. Chrome's bubble and the service that feeds it don't run (`hooks/download_ui.h`), and every download asks where to save it. A warning Chrome shows only for a while starts its clock when the overlay first opens over it.
- **Extension popups** are pages in glass in the window, over everything in it, not popovers: a popover's window never becomes key, and a page outside the key window never has focus (no caret, `document.hasFocus()` false). A popup closes as the omnibar, palette or profile switcher opens, since it would cover them. Windows extensions open (`chrome.windows.create` popups) are bubbles over the page too.
- **The profile switcher** (⇧⌘M) replaces Chrome's Profile Picker and avatar menu, and can make a profile from a Chrome profile (bookmarks, history, passwords, cookies). On the Mac, Fiber's avatars stand in for Chrome's wherever Chrome draws one.
- **Hold to quit:** on the Mac, ⌘Q held fills each window's page with the veil, in place of Chrome's confirm-to-quit panel (`hooks/confirm_quit.mm`).
- **A page's context menu** is AppKit's own on the Mac, with the Services and Writing Tools it adds (`context_menu_mac.mm`), and the UI's on Linux (`menu.rs`). Fiber lists which of Chrome's items it shows (`context_menu/page_menu_items.cc`), so a new one stays out until it's added.
- Find in page, the New Tab page and swiping between pages are Fiber's too.
- **Coasting after a flick** is Fiber's on the Mac (`scroll/even_momentum.mm`): macOS sends fewer events the slower a page goes, in whole points, and Chromium moves it by those as they come. Fiber has the page glide along their curve at each refresh, by half points on a 2x display, which Chromium's reader of events drops without a patch (`hooks/scroll_fractions.h`). With fingers down, the page still goes by the events.
