# Fiber: implementation guide

A high-level map of how Fiber is built and why. The rules it follows are in
[PRINCIPLES.md](PRINCIPLES.md); detailed designs live in their own docs
([COLUMN.md](COLUMN.md), [MEDIA.md](MEDIA.md), [PALETTE.md](PALETTE.md),
[PEEK.md](PEEK.md), [SHELVES.md](SHELVES.md), [UI.md](UI.md),
[LINUX.md](LINUX.md)) and in the code, and how the demo video is made in
[DEMO.md](DEMO.md). Commands are in `README.md`.

Fiber forks Chromium's `//chrome` layer rather than embedding a web engine,
because full Chrome extension support is a hard requirement. (CEF rules that
out: extensions only work in its Chrome-style windows, which show Chrome's UI.)

## Layers

```
chrome/ content/ components/
        ▲   patches call fiber:: hooks
//fiber/browser   C++    Chrome integration, and where the UI goes in a window
        ▲
        │   fiber_ui.h
        ▼
core/frontend     Rust   everything the user sees, drawn with Rune
```

| Layer | Language | Does | Never |
|---|---|---|---|
| `browser/` | C++ (`.mm` where it calls AppKit) | Implements Chrome's interfaces (`BrowserWindow`, `LocationBar`, dialog views…), watches Chrome's models, owns Fiber's own per-profile models. | Decides what the UI does, or draws it. |
| `frontend/` | Rust | Tabs, omnibar, command palette, prompts, design system. | Knows of Chromium. |

`browser/` exists only because Chrome's extension points are C++ classes with
virtual methods. A feature usually has three parts: a C++ adapter, what
crosses `fiber_ui.h`, and Rust. Both platforms share nearly all of it; how the
two sides meet, and what each platform adds, is in [UI.md](UI.md).

`window/fiber_browser_window.cc` decides what a window does (its tabs, split,
peeks and closing), and drives `window/window_ui.h`, which has its pages and its
UI. The adapters for Chrome's own interfaces each drive an interface to their
part of the UI in the same way: `OmniboxUI`, `FindBarUI`, `PromptUI` and
`ExtensionsUI`.

Two directories sit outside the layers, each linked into the part of
Chromium it hooks and depending on nothing that part couldn't:

- `renderer/`: the few hooks Fiber puts in Blink. It can't reach the UI; the
  constants the two share note where the other side is.
- `media/`: H.264, HEVC and AAC with macOS doing all the decoding and encoding,
  and Fiber's code only parsing and passing data through. See
  [MEDIA.md](MEDIA.md).

**Menu commands go through the window** (`window/fiber_window_mac.mm`), which runs
what its responder chain doesn't handle on its `Browser`. That's how Chrome's main
menu reaches it.

## Hooking Chromium

- Edits to Chromium live in `patches/chromium/`, one patch per file, named for
  its path in `chromium/src`, and regenerated from the tree by `make patches`.
  Each change is marked `// Fiber:` (`# Fiber:` in GN) and has no logic of its
  own: it calls a `fiber::` hook, relaxes a views assumption, or points the
  build at Fiber's pieces.
- Hook where Chrome decides what exists (the factory for a views UI, the WebUI
  registration for a page) and return Fiber's implementation. Then cut Chrome's
  (its registration, the fall-through, its resources in `chrome_paks.gni`) so
  the linker drops it, and confirm with `make size`.
- Chrome's own Cocoa pieces (app delegate, main menu) stay Chrome's; Fiber
  hooks them rather than replacing them.
- Chrome's in-tab pages stay, but read as Fiber's. `url_formatter` shows
  `chrome://` as `fiber://` and reads `fiber://` back as `chrome://`, so Chrome
  and extensions only ever see `chrome://` (`branding/url_scheme.h`). Chrome's
  product logos are Fiber's mark (`hooks/resource_bundle_delegate.cc`). A page
  loads `chrome://resources` from the renderer's own copy of Chrome's
  resources, so its logos point at `chrome://theme`'s, which the browser
  serves. Their favicons are ones Fiber picks, which its UI draws in the color of the
  text (`hooks/web_ui_favicons.cc`, `icons.rs`). With no
  updater, the About page says nothing about updates.
- Fiber's defaults differ from Chrome's through `hooks/feature_overrides.cc`,
  `hooks/profile_pref_defaults.cc` and `hooks/local_state_pref_defaults.cc`,
  with the field trial testing config off (`args_shared.gni`). The goal is no
  requests to Google the user didn't ask for, and no way into what Fiber
  doesn't have.
- Commands whose UI Fiber doesn't have yet are disabled for Fiber windows in
  Chrome's own command controller (`hooks/commands.cc`), so however one comes
  (the menu, the command palette, an extension), it doesn't reach views.
- For non-views UI, upstream's experimental `WebUIBrowserWindow`
  (`chrome/browser/ui/webui_browser/`) is the reference, and its
  `IsWebUIBrowserEnabled()` checks mark code in Chrome that assumes views.

## Features

Each surface Fiber replaces, and where it lives:

| Surface | Chrome integration | UI (`frontend/src/`) |
|---|---|---|
| Browser window and load progress (a bar hanging from the top of the page in front, between its rounded corners), and the status bubble: the hovered link's URL in a glass capsule in the page's bottom-left corner, which moves to the bottom-right when the pointer comes near and shows a long URL whole once the pointer rests on its link. With the tab overlay open, the window's top is its title bar: a strip as far below the traffic lights' capsule as the capsule is from the window's top, with a handle beside it showing an open hand. Dragging anywhere on it moves the window; a click there that doesn't drag is the overlay's | `browser/window/` | `page.rs`; on the Mac also `browser/window/window_controls_mac.mm` |
| The column the pages sit in: the page moves up or down it as the user goes to another tab, drops back as it closes, and becomes a card in it as the user steps back with ⌘S. The edge of the page that a new tab was opened from shows at the top of it, and that of one opened behind at the bottom of the window. See [COLUMN.md](COLUMN.md) | `browser/column/`, `browser/window/` | `column/` |
| Tabs, in the tab overlay (⌘S): the tabs in order, in a panel at the left of the window, beside the page as a card, with the pins in rows of glass circles rising from its top (a dot under each one open in the window), and over the list the page's address (which opens the omnibar) and the extensions. In a window too small to step back from its page, the panel is as wide as the command palette's, over the dimmed page, with the address and extensions beside it. As the window resizes, everything on it moves to its new place together, on one spring, trailing a little. An open pin the pointer rests on, or that's selected while Option is held, buds a bead of glass that breaks away into the pocket at its top-right, where it and the pins around it meet, so no pin moves and the bead is on no line from one pin to another. While its tab has left the pinned page the bead is Back, whose arrow turns back as the pointer comes onto it: pressed, it takes the tab back to the pinned page where it is, the overlay staying, and spins into Close, which closes the tab. A double-click's second click doesn't press it, nor does a held Option-Return, which presses it. A row dragged up or down lifts, the others making room, and drops in its new place (a tab's in the tab strip, a shelf page's on its shelf), the list scrolling as it nears an end; dragged off the list, it shrinks into a capsule of glass that the pointer has by its icon, and over a shelf's segment or the split's spot (see Split view) folds into that icon, clear above the pointer over a segment, whose name it would cover; let go of anywhere else, it goes back to its place. Its arrow keys, Return and ⌘W move through, switch to and close the pins and tabs (see [Tabs and spaces](#tabs-and-spaces)); holding Option shows each tab's number in place of its icon, and Option and a number switch to that tab, after a moment if a longer number could start with it, or as soon as Option is let go; one picked is switched to at once, under the overlay as it closes, which plays its opening back, quicker, showing what it closed with until it's gone; the omnibar or command palette opening cuts that short. It keeps the keyboard from the rest of the window until it closes, though not from an extension's popup opened from it, so a New Tab page that becomes active under it opens the omnibar only then; a tab opened in front (⌘T, a link from another app) closes it. | `browser/window/`, `browser/pins/` | `tabs/` |
| Split view: two of the window's tabs side by side, each page rounded like the window, with a grip in the gap between them that drags to share the width differently (each keeps at least 280pt) and evens them out on a double-click. It's Chrome's split, so extensions see its `splitViewId` and session restore brings it back, its share too. Its right tab is the one the user keeps there, and its left whichever other tab is active, a pin's or a shelf page's too: a tab that becomes active, however (picked, ⌃Tab or ⌘1–⌘9, ⌘T, a link opened in front from either side, an extension, a pin), goes on the left, and as the left tab closes, the tab closing it goes to takes its place. A pin's or shelf page's tab is never on the right. In the tab overlay the right tab leaves the list for a spot like a pin beside the address (in a small window, to the right of the panel, or at the end of the row under it, after the downloads, while the address and extensions are above the panel). A row dropped on the card, or where there's none on the spot, shows on the right, beside the active tab (or the one used last, if the active one is that row), and one dropped from the left trades sides, unless the left is a pin's; a pin or a shelf page dropped there opens a copy of its page on the right, its tab's, history and all, if it's open, the pin staying as it is (also Open copy on right in their menus). The spot's tab drags back off it as a row came to it: its icon near the spot, which dims behind it, and a capsule further off. In Home's list it lifts, the others making room, and drops in that place; on a shelf's segment it goes to that shelf, or on Home's, back among the tabs. Each of these separates it from the split; dropped on the spot or anywhere else, nothing changes. Clicking into a page makes its tab the active one, and the spot's menu swaps the sides, separates the tabs or closes the right one. A page's fullscreen shows it alone | `browser/split/`, `browser/window/` | `tabs/split.rs` |
| Peeks: a link a page opens in a new tab (`target=_blank`, `window.open()` from a click) opens over it instead, in a card inset evenly from the page area over the page it came from, which shows around it blurred and a little darkened, with round glass Close and Expand buttons in the margin beside the card's top-right corner. The card grows from the pointer as the page behind blurs. Closing it (Close, a click on the page behind, ⌘W, Escape, a second one if its page used the first, the page closing itself) goes back to that page as the card goes as a snapshot; Expand makes it an ordinary tab after that page, the card growing over it. It's an ordinary tab, active while it shows, so extensions, session restore and ⇧⌘T keep it; the tab overlay shows the two as the lower tab, the peek's favicon tucked into its icon. None opens from a peek or while the window has a split, and making a split expands them. See [PEEK.md](PEEK.md) | `browser/peek/`, `hooks/new_contents.h`, `browser/window/`, `renderer/page_keys.h` | `peek.rs`, `tabs/` |
| Shelves: named lists of pages kept to come back to, in a bar of glass segments under the tab overlay's panel at its left, after Home (the window's own tabs), with a + that adds one. A shelf's list shows its pages, open ones as their tabs are and the rest dimmed; closing a page's tab keeps the page, and a trash can removes it. Rows drag onto a segment to move there. Deleting a shelf can be undone for a few seconds. While the user switches lists, the bar holds still and the list grows above it; a list longer than the panel says how many rows are past its edge. See [SHELVES.md](SHELVES.md) | `browser/pins/` | `tabs/shelves.rs`, `tabs/shelf_bar.rs` |
| Downloads, in place of Chrome's download bubble: in the tab overlay, a glass capsule under the shelves (or under the panel at its right, where that's over the page), there while the window's profile has downloads from the last day (or any in progress), as Chrome's bubble lists them (an Incognito window, its own). It says how many are in progress with a ring of how far along they are together, or that one needs review, or how many there are with the newest files' icons fanned out; as the last one finishes, the ring fills and turns into a check. Clicked, it grows up into a panel over the tabs, reaching a little past the overlay's panel to the side and below so their edges don't line up, without moving the tabs, staying as its footer, while the rest of the overlay sinks back a little and darkens behind it: each download's icon, name, progress and buttons (pause, resume, cancel, retry, show in Finder; delete one that may be harmful, or keep it where Chrome's bubble would offer to), opening the file when it's clicked and dragging out as it; Show All opens the Downloads page, and Clear takes what's finished off the list. Escape or a click off it closes it. A warning Chrome only shows for a while (an insecure download's) starts its clock when the overlay first opens over it. Every download asks where to save it (`hooks/profile_pref_defaults.cc`, the macOS save panel); Chrome's bubble and the service that feeds it don't run (`hooks/download_ui.h`) | `browser/downloads/`, `hooks/download_ui.cc` | `tabs/downloads.rs`, `tabs/download_list.rs` |
| Omnibox, as the omnibar, where Option-clicking part of the URL selects the URL up to and including it, and Shift-Option-clicking selects it and the rest, as does pressing those and the number shown under that part | `browser/omnibox/` | `omnibar/`, `panel.rs` |
| Command palette, in place of Tab Search: every tab, found by name or page text, and commands (see [PALETTE.md](PALETTE.md)) | `browser/palette/` | `palette/`, `panel.rs` |
| Find in page, a bar in the window's top-right corner | `browser/find_bar/` | `find.rs` |
| New Tab page | `browser/new_tab/` | `stand_in.rs` |
| Incognito windows: dark, like Safari's Private Browsing, with a hand in the address and a New Tab page that says what Incognito keeps | `browser/window/`, `browser/new_tab/` | `stand_in.rs`, `tabs/view.rs` |
| JavaScript dialogs | `browser/dialogs/` | `prompt/` |
| Prompts, in glass bubbles over the page, which stays usable around them: leave site, downloads on quit, extension install and removal, site permissions, form resubmission, opening another app, a site's sign-in (HTTP auth), a site's files from an earlier visit (File System Access), reopening windows after a crash (see [Sessions](#sessions)), and Chrome's `ui::DialogModel` dialogs (confirming a folder upload, File System Access's questions, Name Window, extensions' notices). A tab's shows while the tab is active, centered on a short page and a quarter of the way down a tall one; the window's own (downloads, extension notices, Name Window, reopening windows) shows over whichever tab is, ahead of the tab's. Each is a capsule with its icon at one end and its buttons at the other, growing into a rounded rectangle for fields, a list or more text; once its text runs past a few lines the buttons go under it, at the end, and beside fields they line up with them, one to a field when there are as many. Sites are named without http or https; a sign-in over HTTP says the connection isn't private. It opens from a circle around its icon as a wave like the tab overlay's runs across it. Its glass is dark over any page. It takes the keyboard as it shows, unless something over the page has it, so Return and Escape answer it (their keys show on its buttons), and gives it back when the user clicks the page. The window's own holds off the omnibar a New Tab page opens | `browser/dialogs/`, `browser/downloads/`, `browser/extensions/` | `prompt/`, `bubbles/` |
| Hold to quit (⌘Q), in place of Chrome's confirm-to-quit panel: the veil fills each window's page while the keys are held | `hooks/confirm_quit.mm`, `browser/window/fiber_window_mac.mm` | |
| Dimming under the omnibar, command palette and veil, and the tab overlay where it's over the page: black over the window, and under the tab overlay more, pooled under its glass (the panel and the pins) and blurred, and the page itself blurred in a tighter pool, so the glass sits on a dark, soft backdrop and the page fades back in toward the window's edges. The black is darker over a darker page, by how light a thumbnail of the page is, the middle counting most | `browser/window/page_thumbnail.cc`, `browser/overlay/` | `tabs/dimming.rs`, `tabs/view.rs` |
| Profile switcher, in place of Chrome's Profile Picker and avatar menu (Profiles › Switch Profile…, ⇧⌘M): the profiles turning slowly around a hub over the veiled page, making one, and making one from a Chrome profile (its bookmarks, history, passwords and cookies). Fiber's avatars stand in for Chrome's wherever Chrome draws one | `browser/profiles/`, `hooks/resource_bundle_delegate.cc` | `profiles/` |
| Page context menus | `browser/context_menu/` | `menu.rs` on Linux |
| Extensions' buttons (in the tab overlay), menu and popups. A popup is the page in glass like an extension window's, above the button it opened from (below if there's no room, or if above would cover the traffic lights and below wouldn't), over everything in the window. It closes on a click elsewhere in the window, and as the omnibar, command palette or profile switcher opens, since it would cover them. It's in the window, not a popover, because a popover's window never becomes key, and a page that isn't in the key window never has focus (no caret, `document.hasFocus()` false) | `browser/extensions/` | `tabs/extensions.rs`, `popup.rs` |
| Windows extensions open (`chrome.windows.create` popups), as bubbles over the page | `browser/extensions/fiber_extension_window.cc` | `bubbles/` |
| Swiping between pages | `browser/swipe/` | `swipe.rs` |
| Key passthrough: the active tab's page gets ⌘S, ⌘P and ⌘L (see [Keyboard shortcuts](#keyboard-shortcuts)) | `browser/window/key_passthrough.cc` | `passthrough.rs` |
| DevTools, docked at the bottom or right of the window. What goes over the page lays out as if that were the window, and the window can't be so small that they leave the page less than its least size. DevTools' dock menu offers neither left nor a window of its own (patches in `third_party/devtools-frontend`) | `hooks/devtools_dock.cc`, `browser/window/pages_view.cc` | |
| A page whose renderer crashed or was killed (Chrome's sad tab), drawn over it | `browser/window/fiber_sad_tab.cc` | `stand_in.rs` |
| Native messaging hosts, found in Chrome's folders as well as Fiber's, since apps only register them with browsers they know | `hooks/native_messaging.cc` | |
| Media codecs | `media/` | |

Where Fiber has no replacement yet:

- **Chrome's UI, kept:** DevTools windows (for what can't dock, like
  workers and extensions), web app and picture-in-picture windows. Docked
  DevTools can't move into one: a page views has shown never draws in a Fiber
  window again (`RenderWidgetHostViewMac::SetParentUiLayer()`).
- **Refused, for the page:** passkeys, security keys and Sign in with Google
  (FedCM) fail; screen sharing and an extension's screen capture are refused;
  a site asking for a USB, HID, serial or Bluetooth device, or to choose a
  saved password, gets none; quiet permission requests (Chrome's location bar
  chip) are ignored (`hooks/permission_prompt.h`, `hooks/webauthn_dialog.h`,
  and patches marked `Fiber:` in Chrome's views code).
- **Not offered:** installing a page as an app (`navigator.install()` and
  `<install>`, off in `hooks/feature_overrides.cc`, so pages don't find them);
  Save and fill on card forms;
  Task Manager, tab groups, Chrome's ways into a split (New Split Tab, and
  its toolbar button's promos, off in `hooks/feature_overrides.cc`) and side
  panels (`hooks/commands.cc`); the profile switcher at startup
  (`hooks/local_state_pref_defaults.cc`), and signing in to a profile Chrome
  locks until then (`browser/profiles/profile_picker.cc`); Chrome's sharing
  hub, leaving the Share menu (`hooks/profile_pref_defaults.cc`); Payment
  Request, digital credentials, and Cast with the Presentation API
  (`hooks/feature_overrides.cc`, with most of their code cut by patches), and
  the email verification protocol and WebAuthn's ambient sign-in (also off
  there);
  Gemini in Chrome (Glic) and its component extension, off in
  `hooks/feature_overrides.cc`, with its pages cut; contextual tasks' side
  panel and the Lens results that go to it, sharing saved passwords with
  Gemini and Search's agent, Google Wallet's offers, and extensions'
  `chrome.sidebar`, off there too.
- **Unanswered, or not shown:** offers to save an address, card or IBAN, or to
  ask for Touch ID before filling a card (`hooks/autofill_prompts.h`); the hung
  page dialog, Safety Tips and the low storage notice; infobars, Chrome's own
  or an extension's.
- **Missing:** extensions' keyboard shortcuts, site access requests,
  disabled-extension alert and side panels.
- **Still calling home:** the component updater, push messaging, autofill
  crowdsourcing and Google account checks, and the on-device models built-in
  AI downloads when a page first uses one of its APIs.

## Keyboard shortcuts

The page with focus sees a key before the main menu, except for shortcuts the
browser keeps from it, which no page can swallow, even a hung one. The window
offers each key equivalent to
`WindowUIMac::PerformReservedKeyEquivalent()` before its views see it
(where Chrome's own Mac windows reserve keys, in their `CommandDispatcher`).
While a page, DevTools or an extension window has focus, that runs the main
menu item itself for:

- Chrome's reserved commands (`IsReservedCommandOrKey()`): ⌘W, ⌘T, ⌘N, ⌘Q,
  ⇧⌘T, switching tabs (⇧⌘], ⌥⌘→ and their reverses, and ⌃Tab, which goes to the
  tab used last; see [COLUMN.md](COLUMN.md)).
- Fiber's ⌘S, ⌘P and ⌘L (Show Tabs, Command Palette, Open Location), unless
  the tab has key passthrough.

Chrome's tab-switching shortcuts that its main menu doesn't have (⇧⌘], ⌥⌘→,
⌘1–⌘9…) are hidden items in its Tab menu (`window/fiber_main_menu.mm`), since
without views only a menu item runs a shortcut.

A disabled item's shortcut still goes to the page, as does every key while a
fullscreen page holds the keyboard lock. Other shortcuts (⌘F, ⌘R…) go to the
page first and reach the menu only if it doesn't use them
(`HandleKeyboardEvent()`).

**Key passthrough** (View › Key Passthrough, or the command palette) lets the
active tab's page and its DevTools have ⌘S, ⌘P and ⌘L, for web apps that use
them, like an editor's Save and Quick Open. It belongs to the tab and ends when
the tab goes to another site (`window/key_passthrough.cc`). Meanwhile a bubble
in the page's top-right corner, where extension windows' bubbles start (they
move below it), ends it with its ×, or when Escape is held for a second, as a
ring around its keyboard fills. A tap of Escape still goes to the page.

## Tabs and spaces

Each Fiber window is one Chrome `Browser`, and the UI shows its
`TabStripModel`, with the profile's pins above it.

Closing tabs doesn't close the window: when the user closes the last one that
isn't a pin's (⌘W, or from the tab overlay or menu), a New Tab page opens in its
place. Closing a lone New Tab page shows a notice, in the window's top-right
corner, over the omnibar, that ⌘W again closes the window, pins' tabs and all;
closing it again while that's up does, though a held ⌘W's repeats don't
(`FiberBrowserWindow::WillCloseTabs()`, `notice.rs`). Otherwise only ⇧⌘W, the
close button or ⌘Q close it. A page, an extension or a drag that takes the last
tab still closes the window, as Chrome does; one that takes the last that isn't
a pin's leaves a New Tab page, a moment after Chrome has gone to a pin's tab
(`FiberBrowserWindow::KeepTab()`).

⌘T goes to the window's blank New Tab page (one that's shown nothing else), if
it has one, moved to the end as if it had just opened, rather than opening
another (`FiberBrowserWindow::ShowBlankNewTab()`). An extension's new tab is
always new.

Arc-style spaces are coming. Chrome has no concept of them, so Fiber owns a
per-profile model alongside Chrome's. It lives in `browser/`, since it has to
react to what happens inside Chrome (extensions opening tabs, session restore)
and persist with the profile. So tabs go by a stable ID,
never position, and the UI doesn't assume every tab has a live page. How
spaces map onto Chrome's `Browser` is still open.

Pins are its first part (`browser/pins/`). A pin is a URL the user keeps to
come back to, in the order they arranged it, which every window of the
profile shows whether or not it has the pin open. Shelves are its second: a
shelf page is a pin kept on a named shelf rather than among the pins, and
everything below holds for it too (see [SHELVES.md](SHELVES.md)).

- `PinStore` keeps a profile's pins (URL, title, last favicon, shelf) and
  shelves in its prefs. Incognito and Guest have none.
- A pin open in a window is a Chrome-pinned tab there, so extensions see
  `pinned: true`. `PinnedTabs` keeps each window's pinned tabs in step with
  the store: one tab per pin, in the pins' order. A tab Chrome pins (the Tab
  menu's Pin Tab, an extension) becomes a new pin's; unpinning a pin's tab
  unpins the page from every window. The tab strip can't change while it
  notifies, so reordering and unpinning wait for a posted task.
- Which pin a tab is the page of is `WebContents` user data, kept in its
  session's extra data, which patches carry through session rebuilds and
  closed-tab restore (`hooks/tab_extra_data.h`). A tab restored for a pin
  that's gone, or already open in its window, is unpinned.
- Chrome's own pinned-tab persistence (`PinnedTabService`, and pinned tabs
  reopened at startup) is cut: pins open only when clicked. A closed pin
  opens on its pinned page; ⇧⌘T brings its tab back as it was.
- The user goes to a pin and leaves it, but never passes through one
  (`pins/tab_sequence.h`). Closing a tab goes back to the one the user jumped to
  it from, a pin's too ([COLUMN.md](COLUMN.md)). Otherwise it goes, once
  Chrome's openers have had their say, to the next tab, or the one before if it
  was last, never a pin's; and from a pin's tab, to the tab used last
  (`hooks/tab_strip_selection.h`, from
  `TabStripModel::DetermineNewSelectedIndex()`). The shortcuts for the next tab
  and the one before go round the window's other tabs, and ⌘1–⌘9 count them as
  the tab overlay numbers them, leaving out the split's right tab, which stays
  where it is. ⌃Tab goes to any, a pin's or shelf page's too.
- Taking a pin's tab back to its page (the bead's Back, its menu's, ⌘W on
  the tab once it has left the page) goes back through the tab's history to
  where it was last on it, as it was left, or loads it afresh if the history
  doesn't have it (`PinnedTabs::Reset()`). ⌘W on the page, or on its way
  back to it, closes the tab; the tab overlay's ⌘W and ×s close outright.
- A window shows one of Chrome's splits (two adjacent tabs), the active tab's
  or else its first (`split/tab_split.h`). A split takes its first tab's
  pinning, so beside a pin's or shelf page's tab, the right tab is
  Chrome-pinned too, though it's no pin: it's marked as kept beside one
  (`pins/pinned_tab_data.h`, in its session too), which `PinnedTabs` doesn't
  adopt, and keeps with its pin's tab as the pins reorder. Extensions see it
  pinned while it's there. Going back to an ordinary tab, it's unpinned
  again, and one left among the pins without its split (a restore without
  it, the user separating them) goes back among the ordinary tabs. Fiber
  makes its splits
  with `RestoreSplit()`, which keeps a split's ID as its left tab changes and
  skips Chrome's views-only promo. A link opened in a split (⌘⌥-click) is one
  of them too: `Navigate()` hands it to Fiber (`DidAddSplitContents()`) in
  place of Chrome's `AddToNewSplit()`, which would pin it beside a pin's tab
  unmarked, for `PinnedTabs` to adopt as a second pin in the same split.
  Putting a tab on the left moves the right
  tab beside it, which the tab overlay doesn't list, so the list keeps the
  order the user gave it.
- Chrome's split is two particular tabs, which hides as another tab becomes
  active, and ends as its left closes. After each change to the tab strip,
  a task later, Fiber puts the right tab beside the active one, or beside
  the tab next to it for a split that ended (`PlanSplit()`); meanwhile the UI
  is sent the split as it will be, so the right page stays put
  (`FiberBrowserWindow::Settle()`). Only a click into the other page makes
  its tab active: Chrome focuses pages as tabs switch, and tells of it late.
- Both of a split's tabs are selected in Chrome, so Fiber's ⌘W counts only
  the active one, which is all Chrome closes, and Pin Tab pins only it,
  where Chrome would pin both and make two pins; the tab kept beside a pin
  becomes a pin of its own, out of the split. On a pin's tab beside another,
  it's Chrome's, which unpins both, keeping the split.
- A peek (see [PEEK.md](PEEK.md)) is a tab paired with the tab it opened
  over, its lower tab, by a token both keep in their sessions, not by their
  places (`peek/tab_peek.h`). To the user the pair is the lower tab: the tab
  overlay lists it alone, ⇧⌘] and ⌘1–⌘9 count from it, and going to it shows
  its peek again. Closing a peek goes back to its lower tab, ahead of
  Chrome's openers (`hooks/tab_strip_selection.h`); closing the lower tab from
  the overlay closes both. Whatever separates them (the lower tab gone, the
  peek pinned or moved to another window, a split) makes the peek an ordinary
  tab where it is, a task after the tab strip changes, as the split settles.
- Opening a pin's page from the omnibar (in the tab, or a new one in front) or
  from another app goes to the pin instead, bringing its tab back to the page
  if it has left it (`hooks/pin_urls.h`). Typed over a blank New Tab page,
  the page then goes, as with Chrome's Switch to Tab.
- The omnibar never takes a pin's tab off its page: from there, any other
  page opens in a new tab in front, which goes back to the pin if closed
  before another tab is switched to.
  The pin's own page, the page the tab is on (Return on its address unedited)
  and `javascript:` URLs still load in the tab (`hooks/pin_urls.h`).

## Sessions

Fiber's windows are Chrome's session: `SessionService` keeps a log of each
window's tabs (their history, scroll and form state, pins) a few seconds
behind, which session restore reads back. A log cut short loses only its last
few seconds. What Fiber decides is when to restore, so that no way of ending
Fiber loses a window (`browser/sessions/`):

- **Every launch** brings back the windows open when Fiber last quit: "On
  startup" defaults to "Continue where you left off"
  (`hooks/profile_pref_defaults.cc`). Where each was comes from its session,
  which the window tells as it moves or changes size, as Chrome's windows do
  (`WindowUIMac::OnFrameChanged()`); in fullscreen, the frame it
  returns to.
- **After a crash too.** Chrome doesn't restore after a crash, lest the
  restore crash in a loop, and asks in a views bubble. Fiber restores as after
  a quit (`HasPendingUncleanExit()` is false, `hooks/crash_restore.h`), unless
  restoring after the crash before crashed too, within a minute: then, or if
  "On startup" isn't Continue, a prompt offers to, in place of Chrome's bubble.
  Until the restore is done, or the prompt answered, Chrome keeps the session
  that crashed (`ExitTypeService`). Fiber writes the profile's prefs as it
  starts, where `ExitTypeService` has just marked the session open, so a
  crash in its first seconds counts too. Chrome's infobar about the setting
  is off.
- **A Dock click with no windows open** brings back the windows last closed,
  as relaunching would; Chrome only does for a login item (`AppController`'s
  `-applicationShouldHandleReopen:`). ⌘N opens an empty window.
- **Which tab was active.** Chrome saves it by its place, and only as it
  changes, so a move that shifts it (dragging tabs around it, pinning
  another) would restore a different tab; Fiber saves it again after each
  move (`FiberBrowserWindow::OnTabStripModelChanged()`).
- **Closed windows** are Chrome's recently closed: ⇧⌘T, History › Recently
  Closed, and the command palette (see [PALETTE.md](PALETTE.md)). Fiber keeps
  100 closed windows and tabs rather than 25 (`tab_restore_service_helper.h`).
- **Previous sessions.** Chrome keeps one, the session before, deleted once
  the next ends or history is cleared. As each ends, `CommandStorageBackend`
  hard-links its file into the profile's `Sessions/Previous/`
  (`hooks/previous_session.h`), and `PreviousSessions` reads and prunes them:
  at most 20, none a later one has all the pages of, none with only New Tab
  pages. History › Previous Sessions and the command palette list those whose
  pages aren't all open now, and reopen their windows
  (`SessionRestore::RestoreForeignSessionWindows()`). Clearing history (not
  its expiring) clears them.

[TESTING.md](TESTING.md#restoring-windows) has what to try after changing any
of it.

## Startup

Fiber's window shows before Chrome's startup is done. Chrome makes its first
browser only after loading local state, the profile and its services, which
on the main thread takes most of startup; its window then goes on screen at
the main loop's first idle, later still.

- **The startup window** (`hooks/startup_window.mm`). As soon as the process
  holds the process singleton (so it's the browser, not a launch handing its
  URLs to a running one), `ShowStartupWindow()` shows a Fiber window where a
  normal window was last moved or resized to, with only the New Tab page's
  mark on its page,
  since that's usually what it turns out to be. The first normal,
  non-Incognito browser takes the window over rather than making one
  (`WindowUIMac::Open()`), and tells it what to show from then
  on, but the page, and the omnibar the browser opens over a New Tab page,
  don't show until AppKit has finished launching. Until then the New Tab page
  may be about to go: a link from another app is an Apple event, which
  arrives as AppKit finishes launching, and AppController then opens it in the
  New Tab page's place. Chrome starts up on the main thread, so keys typed
  meanwhile wait in the event queue, and reach the omnibar, which by then has
  the keyboard. Until Chrome shows the window it counts as hidden, as Chrome's
  startup expects. If no browser has taken it by the time AppKit has finished
  launching (Incognito by policy, say), it closes.
- **Only what shows is built.** The window is made at its final size so it's
  laid out once, and the UI draws nothing until it has something to show.
- **Off the main thread.** Until the browser's threads start, the main thread
  does nearly all of startup, much of it waiting on other processes. The crash
  reporter starts on a thread of its own just after the startup window (it
  launches a handler process and waits for it to answer), and the main thread
  waits for it only before the browser's threads start: child processes
  inherit its exception port as they launch (`hooks/crash_reporter.h`). As
  `ChromeMain()` starts, another thread gets the displays from the window
  server, which `NSApplication`'s init otherwise waits for
  (`hooks/startup_prefetch.cc`).
- **Cold starts** (`hooks/startup_prefetch.cc`). Startup runs code from all
  over the framework (in all, about half its code pages), which after a
  restart comes off the disk a page at a time. The browser process reads it
  in ahead on a background thread, as soon as `ChromeMain()` starts, at a
  priority whose reads give way to the main thread's.
- **Work nothing needs.** Chrome's first policy load asks whether the Mac is
  managed, which runs `/usr/bin/profiles` on the main thread, even with no
  policy to filter; Fiber's patch only asks when there is one. Out/Release
  strips local symbols: besides their size, `atexit()` looks up its caller
  with `dladdr()`, which scans the whole symbol table, and Chrome calls it at
  startup. Fitting a window to the screen (`setFrame:`, `isZoomed`) asks the
  window server, a few milliseconds each while the app starts, so the startup
  window isn't moved to where it already is, and `Show()` doesn't force a
  display of a window that's already on screen.

To measure: a launch through LaunchServices, as from the Dock, to the window
on screen (`CGWindowListCopyWindowInfo`), warm and with the app's files
evicted from the page cache (`msync(MS_INVALIDATE)` on each). On an M3
MacBook Air, from the launch to the window: 420 ms before all this and about
230 ms after (warm), 860 ms and 290 ms (cold). A freshly built app launches
some 20 ms slower for its first few dozen launches, while macOS vets it, so
measure a build once that's passed. Instruments' System Trace inflates child
process launches (`/usr/bin/profiles` looks like 90 ms instead of 10).
`xctrace record --launch` starts the copy of Fiber that LaunchServices finds
for its bundle ID, `/Applications/Fiber.app` if there is one, not the build it
names; record `--all-processes` and start the build yourself. Chrome's startup
tracing (`--trace-startup`) only starts after `PostEarlyInitialization()`, so
everything up to the startup window shows only in Instruments.

## Build

- `core/` is symlinked into the Chromium tree as `//fiber`, and
  `scripts/build_chromium.sh` builds everything, the UI included
  (`scripts/build_frontend.sh`), behind the `Makefile`.
- `out/Release` is the build to work in (`make build`, `run`, `size`): one
  framework with DCHECKs off, which `make dist` and `make install` ship.
  `make install` keeps it current, so a change rebuilds only what it touches.
- `out/Default` (`OUT=Default`) is for debugging: a component build (its app
  only runs from there) with Chrome's DCHECKs on, which catch Fiber breaking
  Chrome's assumptions. It's rarely built, so building it usually recompiles
  most of Chromium.
- The app needs macOS 27, while Chromium's C++ keeps its own deployment target
  (`build/args.gni`).
- Fiber's version is `branding/VERSION`, shown with the Chromium release it's
  built on (`0.1.0c155.8059.12`); Chrome's internal version stays Chromium's
  (`branding/version.gni`). `branding/BRANDING` sets the product name and
  bundle ID, and `make icon` regenerates the app icon's sources.
- `.github/workflows/release.yml` publishes each push to `main` as the `tip`
  prerelease, and a `v<VERSION>` tag as that release and its Homebrew cask
  (`make release V=<VERSION>` commits the version, tags it and pushes both). A
  Linux machine of ours builds the app, when `scripts/fiber-ci.sh` is run on it
  ([LINUX.md](LINUX.md#releases)). It keeps its Chromium checkout and
  `out/Release-mac` between runs, so a build is usually a relink. GitHub's Linux runner
  then signs ([LINUX.md](LINUX.md#signing)) and publishes it.

## Upgrading

- **Chromium:** each Stable release, as `.claude/skills/upgrade-chromium`
  describes. `make sync` rebases the patches onto a new `CHROMIUM_VERSION`
  (`scripts/rebase_patches.sh`), leaving conflict markers where upstream changed
  what a patch changes.
- **macOS:** `browser/window/fiber_window_mac.mm` subclasses AppKit's private frame view to
  place the traffic lights, as Chrome does; check it on each release.

## Layout

```
CHROMIUM_VERSION     Chromium stable release we build against
Makefile             entry points (see README.md)
patches/chromium/    our edits to Chromium, one patch per file
scripts/             sync, patch, rebase, build, run, size
core/                → //fiber
  build/             GN args
  branding/          product name, version, app icon, fiber:// scheme
  browser/           C++ Chrome integration, one directory per feature
    hooks/           the functions patches call
  renderer/          hooks in Blink
  media/             Chromium's media stack on macOS's codecs
  frontend/          the UI, in Rust
demo/                the demo video: tapes, director, sites, studio (DEMO.md)
chromium/            gclient checkout, not tracked
```
