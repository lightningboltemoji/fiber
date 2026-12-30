# Peek

A link a page opens in a new tab opens over it instead, as a peek: the new page in a card over the page it came from, which shows around it blurred. Closing it goes back where the user was; expanding makes it a tab of its own. To the user the pair is one tab, the lower one.

## A real tab, active in Chrome

The peek is an ordinary tab in the window's `TabStripModel`, opened by Chrome as it would be without Fiber, with the lower tab as its opener, and it's the active tab while it shows. Fiber only pairs the two and draws them differently. So extensions see it (`tabs.onCreated`, its `openerTabId`), session restore and ⇧⌘T keep it, a page's ties to its opener (`window.opener`, `postMessage`, `window.close()`) work, and everything Chrome does to the active tab (the keyboard, find, reload, DevTools, prompts, an extension's `activeTab`) acts on the page the user sees. A page kept out of the tab strip would be invisible to extensions and to everything Chrome keys to tabs.

## Which links

- A tab's page opening a window (`target=_blank`, `window.open()`) goes through `BrowserWebContentsDelegate::AddNewContents()` with its disposition and whether a gesture made it; the omnibar, extensions and modified clicks on ordinary links come through `OpenURLFromTab()` or `Navigate()` instead. A patch there calls `hooks/new_contents.h`, which marks the new page a peek when it's a foreground tab from a gesture and its source is the active tab of a normal window with no split, and isn't a peek and has none. Chrome's `LinkOpeningFromGesture()` would need no patch, but gets only the disposition, which can't tell a page's link from the omnibar.
- ⇧⌘-click on a `target=_blank` link reaches the hook as the same foreground tab, and peeks.
- ⌥-click (⌥-Return on a focused link) asks for a peek outright, where Chrome would download. Blink makes ⌥ alone `kNavigationPolicyPeek`, only from the user's own input, which reaches the browser as `kNewPeek` and comes to `Navigate()` either way in. There `TakePeekDisposition()` makes it a foreground tab first thing, so nothing else in Chrome sees `kNewPeek`, and `WillAddPeekContents()` marks it just before it's inserted. Where it can't peek, it's a tab in front.
- Nothing peeks from a peek (its links open tabs) or while the window has a split, which would put three pages on screen; making a split expands the window's peeks first. A popup a page sizes (`window.open()` with features) stays a window.

## The pair

- Both tabs keep a shared token in `WebContents` user data, saved in their sessions and closed-tab history (`hooks/tab_extra_data.h`). The token pairs them, not their places: tabs move, and a peek can't always sit next to a pin's tab. A tab that arrives with a token (a restore, ⇧⌘T) pairs with the window's tab that shares it, if that one has no peek; otherwise it's an ordinary tab and drops the token. The lower tab keeps the token after its peek closes, so ⇧⌘T brings the peek back over it.
- Whatever separates them (the lower tab closing or leaving the window, the peek leaving it or being pinned, a split) makes the peek an ordinary tab where it is. `Peeks()` reports pairs as they'll be once settled, and `SettlePeeks()` makes them so a task after each change to the tab strip, with the split.
- Opening DevTools for a peek expands it first (`hooks/devtools_dock.h`), so they only ever dock in a page as big as the window or a split's side, and closing them leaves it a tab.
- Chrome's active tab is the peek, but the tab the user is on is the one under it. Most of `browser/` means Chrome's; what means the user's goes through `UserTab()` and `ShownTab()` in `peek/tab_peek.h`: the tab overlay's selected row and pins' dots, the shortcuts that switch tabs, activating a tab that has a peek (which shows the peek), and the window's last tab (a peek doesn't count, so closing one never leaves a New Tab page).
- Closing a tab, Chrome prefers a tab it opened, then a sibling, then its opener (`TabStripModel::DetermineNewSelectedIndex()`), which could land a closing peek on a tab it opened. So a hook ahead of Chrome's openers (`TabToReturnToAfterClosing()`) sends a peek back to its lower tab. Closing the pair's row closes the peek, then the lower tab, so ⇧⌘T brings back the lower tab, and again, the peek over it.
- Escape goes to the peek's page first, and closes the peek only if the page doesn't use it (`renderer/page_keys.h`).

## The window

`PagesView` has both pages: the lower one across the page area, blurred and darkened (`Cover()`), and the peek's in its card over it, which goes where the UI animates it (`WindowUI::PlacePeek()`). The UI draws what's around the card, and a click there, on the page behind, closes the peek. How the two look together is in `peek/peek_look.h`, since the window and their picture have to agree.

- As a peek and its lower tab trade places as the active tab, the browser sends the peeks before the new active page (`FiberBrowserWindow::OnActiveTabChanged()`), so the UI has both before either moves.
- The card goes as a snapshot the browser takes before it closes the tab (`WindowUI::WillClosePeek()`), since the page can go blank as it unloads. A page that closes itself goes without one.
- On its card in the column the pair is both pages too, as pictures laid over each other (`column/page_pictures.cc`) or, once the user rests there, live (`WindowUI::SetCardPage()`).
- A swipe between pages moves the card, not the page behind.
- Session restore hides each tab it restores in the background after the window may have shown its page, so the window shows the pages beside the active one again (`RevealPagesBeside()`), a split's too.
