# Tabs

Each Fiber window is one Chrome `Browser`, and the UI shows its `TabStripModel` with the profile's pins above it. Pins and shelves are a per-profile model Fiber keeps beside Chrome's, in `browser/` rather than `frontend/`, since it has to react to what happens inside Chrome (extensions opening tabs, session restore) and persist with the profile.

## Closing and opening

- Closing tabs doesn't close the window. Closing the last tab that isn't a pin's leaves a New Tab page in its place, and closing a lone New Tab page shows a notice that ⌘W again closes the window, pins' tabs and all; a held ⌘W's repeats don't (`FiberBrowserWindow::WillCloseTabs()`). Otherwise only ⇧⌘W, the close button or ⌘Q close a window.
- A page, an extension or a drag that takes the last tab still closes the window, as in Chrome. One that takes the last that isn't a pin's leaves a New Tab page, a moment after Chrome has gone to a pin's tab (`KeepTab()`).
- Closing a tab goes back to the one the user jumped to it from, a pin's too (`column/came_from.h`). Otherwise it goes, once Chrome's openers have had their say, to the next tab, or the one before if it was last, never a pin's; and from a pin's tab, to the tab used last (`hooks/tab_strip_selection.h`).
- ⌘T goes to the window's blank New Tab page, if it has one, moved to the end, rather than opening another (`ShowBlankNewTab()`). An extension's new tab is always new.

## Pins

A pin is a URL the user keeps to come back to, shown in every window of the profile in the user's order, open or not.

- `PinStore` keeps a profile's pins (URL, title, last favicon, shelf) and shelves in its prefs. Incognito and Guest have none.
- A pin open in a window is a Chrome-pinned tab there, so extensions see `pinned: true`. `PinnedTabs` keeps each window's pinned tabs in step with the store, one tab per pin in the pins' order. A tab Chrome pins (Pin Tab, an extension) becomes a new pin's; unpinning a pin's tab unpins the page from every window. The tab strip can't change while it notifies, so reordering and unpinning wait for a posted task.
- Which pin a tab belongs to is `WebContents` user data, saved in its session's extra data, which patches carry through session rebuilds and closed-tab restore (`hooks/tab_extra_data.h`). A tab restored for a pin that's gone, or already open in its window, is unpinned.
- Chrome's pinned-tab persistence (`PinnedTabService`, pinned tabs reopened at startup) is cut: pins open only when clicked, a closed pin opens on its pinned page, and ⇧⌘T brings its tab back as it was.
- The user goes to a pin and leaves it, but never passes through one (`pins/tab_sequence.h`). The shortcuts for the next tab and the one before go round the other tabs, and ⌘1–⌘9 count them as the tab overlay numbers them, leaving out a split's right tab. ⌃Tab goes to any tab, a pin's too.
- Taking a pin's tab back to its page (Back, or ⌘W once it has left the page) goes back through its history to where it was last on the page, or loads the page afresh if the history doesn't have it (`PinnedTabs::Reset()`). ⌘W on the pinned page closes the tab, and the tab overlay's ⌘W and × close it outright.
- Opening a pin's page from the omnibar or another app goes to the pin instead (`hooks/pin_urls.h`). The omnibar never takes a pin's tab off its page: any other page opens in a new tab in front. The pin's own page, the tab's current page and `javascript:` URLs still load in the tab.

## Shelves

A shelf is a named list of pages kept to come back to, listed in the tab overlay beside Home, the window's own tabs. A shelf page is a pin with a `shelf_id`, and its open tab is Chrome-pinned like a pin's, so everything above holds for it; Chrome's Unpin Tab takes it off its shelf. `PinStore` keeps every pin in the order their tabs take in the tab strip: the pins, then each shelf's pages in the shelves' order.

- Closing a page's tab keeps the page. A shelf's tabs stay as ordinary tabs when it's deleted, and the browser hears of that only once it can't be undone: after five seconds, or as the overlay closes or another shelf is deleted (`tabs/shelves.rs`).
- While the user switches lists, the shelves hold still and the list grows and scrolls above them; closing a row holds the panel's top instead (`Hold` in `tabs/layout.rs`).

Not Chrome's tab groups: a saved group drops a URL as its tab closes, deletes itself with its last tab and opens all at once, where a shelf keeps each page, open or not, until it's removed. Chrome's `TabGroupSyncService` runs anyway and saves any group an extension makes, though Fiber shows no groups.

## Splits

A split is two of the window's tabs side by side. It's Chrome's split, so extensions see its `splitViewId` and session restore brings it back. Its right tab is the one the user keeps there, its left whichever other tab is active; a pin's or shelf page's tab is never on the right, though a copy of its page can be (`SplitCopyOfPin()`). It's made in the tab overlay, on the spot at the end of the shelves' row.

- Chrome's split is two particular adjacent tabs, which hides as another tab becomes active and ends as its left closes. A task after each change to the tab strip, Fiber puts the right tab beside the active one, or beside the tab next to it for a split that ended (`PlanSplit()`). Meanwhile the UI is sent the split as it will be, so the right page stays put (`FiberBrowserWindow::Settle()`).
- Fiber makes splits with `RestoreSplit()`, which keeps a split's ID as its left tab changes and skips Chrome's views-only promo. A link opened in a split (⌥⌘-click) comes to Fiber (`DidAddSplitContents()`) in place of Chrome's `AddToNewSplit()`, which would pin it, unmarked, beside a pin's tab.
- A split takes its first tab's pinning, so beside a pin's or shelf page's tab the right tab is Chrome-pinned too. It's marked as kept beside one (`pins/pinned_tab_data.h`, in its session too) so `PinnedTabs` doesn't adopt it as a pin. One left among the pins without its split goes back among the ordinary tabs.
- Both of a split's tabs are selected in Chrome, so Fiber's ⌘W counts only the active one, and Pin Tab pins only it.
- Only a click into the other page makes its tab active: Chrome focuses pages as tabs switch, and tells of it late.
