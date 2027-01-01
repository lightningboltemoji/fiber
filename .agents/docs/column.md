# The column

Fiber has no tab strip, so the pages say where they are instead: they sit in one tall column, in the tabs' order, and the window looks at one of them. Switching moves along the column, ⌘S steps back from it, and closing a tab shows which way it went.

- **Up and down is tabs**, as the tab overlay lists them, with the pins and shelves' pages above them all.
- **Sideways is the pins in a row**, a grid on top of the column: up is into it and down is out, whichever pin it is. It's never both at once.
- **Toward the user is a peek**, over the page it came from. A page that closes goes the other way, into the distance.

Nothing stays on an edge of the window to show this, and there's no grid of pages, which reads slower than the list and not at all with 40 tabs.

## Moving

- **A move skips to its last stretch.** The next page starts a little way off rather than a window away, so nearly all of it is there in the first frame. Sliding the whole height tires, and is slow on a tall display.
- **Nothing waits for a move.** The page that's come has the keyboard from the first frame, and another switch midway takes over from where things are.
- **Pages never show through each other:** what's in front is opaque, since two pages of text faded together are unreadable.
- **Closing isn't switching.** A closed page drops back and darkens where it is, while the page that takes over closes over it from its own direction. ⇧⌘T plays that backward.
- **A split and a peek go as one page.** With a split only its left side moves, as the right one stays.
- Reduced motion cuts, as does a move with docked DevTools.

## Where closing goes

Closing a tab goes back to the tab the user came to it from (`column/came_from.cc`), so that closing never lands them somewhere they weren't.

- A tab remembers the tab the user jumped from: picked in the overlay or the palette, by its number, a pin, a link opened in front, ⌘T. Going one up or down doesn't count, nor does landing on a tab because another closed. So the first close returns from a detour, and more go down the list.
- Closing a page whose links were just opened behind it goes to the first of them instead. The window notes which those are itself, since by the time Chrome asks, it has given the closing tab's opener to the tabs that one opened (`TabStripModel::FixOpeners()`).
- Closing a new tab that nothing was opened in, with Escape or ⌘W, drops it: nothing for ⇧⌘T to bring back. A window's first one, and an extension's New Tab page, stay.

## Stepping back (⌘S)

The page becomes a card, with those before and after it above and below, and the list at its left.

- **The card is of the selected row,** so going down the list, by the keys, the pointer or scrolling over the cards, rolls the column up. Return, a click or ⌘S again lands on it, as it's what the user is looking at; Escape goes back to the page the window left.
- **It's the page itself,** not a picture: the active tab's, and that of a row the user rests on for a moment, which isn't made active for that. The others are pictures (`column/page_pictures.cc`), and a tab that hasn't been looked at has its icon and title on a plain card. One that hasn't been since it was restored has them over a dim blur of its page, from its session. That blur is the only picture written to disk, as nothing can be read in it. With a peek over it, a card is both pages, as that's what landing on it shows.
- **A split's right page stays beside the card,** live, and only the left sides roll, as it's there whichever of them the window lands on. So the other tabs' pages are laid out, and pictured, as large as the split's left (`PagesView::GetPageSize()`). The pins go across under it.
- **Resting on a tab from an earlier session loads it.** Its page stays in the window, out of sight, until it has drawn, even if the user goes on before that (`WindowUI::TakePicture()`): one that's in no window doesn't draw on the Mac.
- **The 64 nearest cards have a small picture ready**, so none is plain however fast they pass. The next few have one with as many pixels as the card, or it would be seen to sharpen as the page itself takes over: 40 MB each on a 5K display, so as many as fit in 160 MB, though never fewer than the one that shows and those beside it, and none are made ready while an arrow's held down (`CardPictures`).
- **No card is of a page as it was at another size**, the window's or its split's, which would be laid out differently and shift as the page took over. Pictures say how large the page was, and those of the cards in sight are taken anew, out of sight, if that has changed (`WindowUI::FreshenPictures()`). Until then the card is a blur of the page, which is right at any size.
- **Every part moves by one share of the way,** place and size alike, so each point of the page goes in a straight line. The sidebar comes in with the page as one piece, always as far from the card.
- **The keys win over a pointer that isn't moving,** as pages moving under it have the browser say that it did.
- **The address and the extensions over the list are the card's.** Using an extension with another tab's card up goes to that tab first.
- **Scrolling over the cards goes where the arrows do,** up from the list into the pins and sideways along a row of them. But it stops at the end of a row, where an arrow goes on to the next, doesn't change shelves, and never gets to the split's spot, which has no card.
- **Along the pins, only they move,** all rows together, over the first tab's card, which stays. Up from the list goes to the row right over it, in line with the pin the user was last on.
- **With no room for a card** (one under 300×220, as in a window less than 720 wide) the page itself is the card: it gets a little smaller and fades, and the list is over what's behind it. The keys, ⌘S and ⌃Tab do the same as with cards. Resting on a row loads nothing there.

## The quick switch (⌃Tab)

⌃Tab goes to the tab used last; held, more presses go further back, and letting go lands (`tabs/held.rs`). The first press switches for real, and the window starts stepping back at the same time, but so gently that a tap is over before it's more than a dip. Going on through others doesn't count as having been to them, nor does resting on a row, though Chrome has a page that shows be one that's used (`LastUsed()`). It's only held if Control is still down, which it may not be from a menu's item, or a busy page that's slow to pass the keys on. Pages moving under the pointer make up mouse events with no modifiers in them, so those say nothing of Control.

## The omnibar, and new tabs

- **The omnibar is on the page it's for**, as is what it dims, and goes wherever that does (`Ui::omnibar_place()`), but for a split's, which stays in the middle of both. ⌘S cancels what was typed. The palette is of all the window's tabs, so it stays as pages go.
- **A new tab has the end of the page it was opened from at its top**, for as long as nothing's opened in it and that one's there to go back to; a click on it does as Escape does. It's part of the new tab's page, and moves with it.
- **A tab opened behind falls** from the pointer to below the window, and the top edge of its page shows there for a moment (`column/edge.rs`). A click goes to it, and pulling it down puts it away.

## Keeping up with the display

- **What moves is the browser's.** The UI only says where the pages and the cards go (`fiber_ui_column()`, `fiber_ui_back()`, `fiber_ui_cards()`), and each is a layer the platform's compositor moves. The UI is one picture as big as the window, and drawing it again took a 5K display's whole 8 ms, so a frame where only the pages move draws nothing (`FIBER_UI_MOVED`). What the UI does draw by where they are is in `Ui::along()`.
- **Moves go by when the display shows each frame,** not by when it's worked out (`Host::begin_frame()`), or 120 frames a second look like 90. They start at their first frame, however long the browser takes to get to that.
- **Nothing big is done in the middle of one.** What a key does to the list is worked out with the next frame, and putting a page in the window, or its picture behind the cards, waits until they've stopped.
- **What's behind a live page** is a tiny, blurred, dark picture of it, stretched (`PagesView::SetBackdrop()`). It's plain behind a page with no picture. A newer one of the same page waits until the window has stepped back, as the glass is all drawn again for as long as one fades to the other.
- **A tab that closes takes its page with it,** so its picture is taken first, and the tab closes once that's there or 250 ms have gone by. Any other page that's left is live until it has gone.
- **A page is never clear.** Chromium doesn't have a visible window with no opacity, so one that's out of sight is put below the window. As a page is hidden, it mustn't have views' focus, or views gives it to the next page as Tab does, which selects what's in a field there (`PagesViewLinux::ShowPages()`).
- **The page that's landed on is in the window all along,** from its card on. Chromium drops what it has drawn of one that's taken out, or on Linux covered by another, for however short a time, and it flashes as it draws anew (`WindowUI::PlacePages()`, `PagesViewLinux::SetPages()`).
- **Views lays the pages out when it likes,** which puts each back in its place, so they're put on their cards again at once whenever that happens (`WindowUI::OnPagesPlaced()`). Left for the next frame, it's a flash.

On the Mac:

- **Pages don't wait for the UI** while only they move (`fiber_ui_moves_apart()`). What the UI draws shows in the same transaction as the panels under it, which otherwise waits for the GPU.
- **Glass and pages move by their layers, not their views' frames.** AppKit lays glass out again each time a view's frame changes (ten of them took 3.3 ms of a frame's 8.3 on an M5 Pro, where their layers take 0.06), and works out where the window can be dragged by for each page, though not in a window that isn't on screen, so a test of one doesn't show it. Glass moves by the `sublayerTransform` of the view that its container is in, as AppKit sets a view's own `transform` itself, and has the glass in layers of the container's. Pages' views go where their layers are 100 ms after they stop (`PagesViewMac::Settle()`).
- **The layer that rounds a page is the one that takes its place and size.** With one over it that scaled it, what's behind the page was at times missing at its corners. A page that's only just been placed does move by its view, for two frames, or AppKit puts its layer back.
