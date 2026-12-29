# Fiber: the column

Fiber has no tab strip, so nothing on screen says where a page is. The pages
do instead: they sit in one tall column, in the tabs' order, and the window
looks at one of them. Switching moves along the column, ⌘S steps back from it,
and closing a tab shows which way it went. How it fits with the rest of the
tabs is in [Tabs and spaces](IMPLEMENTATION.md#tabs-and-spaces).

## The three directions

- **Up and down is tabs**, as the tab overlay lists them. Pins and shelves'
  pages are above them all, as they come first in the tab strip.
- **Sideways is the pins in a row**, as they're a grid on top of the column: up
  is into it and down is out, wherever in it the pin is, and so is from one row
  to another. It's never both at once. Sideways is a tab's history too, in a
  swipe back or forward, but that's under the fingers, with one page over the
  other.
- **Toward the user is a peek**, over the page it came from. A page that closes
  goes the other way, into the distance.

## The rules

- **A move skips to its last stretch.** The next page starts a little way off
  rather than a window away, so nearly all of it is there in the first frame.
  Sliding the whole height tires, and is slow on a tall display.
- **Nothing waits for a move.** The page that's come has the keyboard from the
  first frame, and another switch midway takes over from where things are.
- **Pages never show through each other.** Two pages of text faded together are
  unreadable for as long as it lasts, so what's in front is opaque.
- **Closing isn't switching.** A closed page drops back and darkens where it is,
  while the page that takes over closes over it from its own direction. ⇧⌘T
  plays that backward.
- **Reduced motion cuts,** as does a move with docked DevTools.
- **A split and a peek go as one page.** With a split, only its left side moves,
  as the right one stays.

## Where closing goes

Closing a tab goes back to the tab the user came to it from. Without this it
went to the next one down, which they may not have looked at for days: half of
getting lost was being somewhere new.

- A tab remembers the tab the user jumped from: picked in the overlay or the
  palette, by its number, a pin, a link opened in front, ⌘T. Going one up or
  down doesn't count, nor does landing on a tab because another closed.
- So the first close returns from a detour, and more go down the list.
- One exception comes first: closing a page whose links were just opened behind
  it goes to the first of them. The window notes which those are itself, since
  by the time Chrome asks, it has given the closing tab's own opener to the tabs
  that one opened (`TabStripModel::FixOpeners()`).
- Closing a new tab that nothing was opened in, with Escape or ⌘W, drops it: it
  leaves no blank tab, and nothing for ⇧⌘T to bring back. A window's first one,
  and an extension's New Tab page, stay as they were.

## The omnibar

- **It's on the page it's for,** as is what it dims, and goes wherever that does. It
  used to stay in the window's middle and fade, so a new tab slid in under it, and it
  went on fading over the page that the user had gone to.
- **A new tab comes with it,** open and whole from the first frame, as its mark is and
  the end of the card at its top. Closed, that falls with it.
- **Only its page is dimmed.** One that's leaving is as bright as in any other move.
- **Stepping back, it goes as the page gets smaller,** by the same share, since the list
  has the address then. Landing on a new tab has it back the same way, and what's typed
  meanwhile goes in it.
- **⌘S is a cancel,** so what was typed goes too. An omnibar kept open on a page would
  be a surprise to whoever came back to that from another tab.
- **⌘L from there is for the page on the card,** as a click on the address is. It was
  for the one the window had left, which isn't what the user is looking at.
- **⌘T from there rolls down to the new tab's card,** and lands on it.
- **With a split it stays where it is,** in the middle of both, as only one side moves.
- **The palette isn't on a page:** it's of all the window's tabs, so it stays as they go.

## Stepping back (⌘S)

The page becomes a card, with those before and after it in the list above and
below, and the list at its left. Where a card would be under 300x220, as in a window
less than 720 wide, there's none: the page goes and the list is over what's behind it
([below](#with-no-room-for-a-card)). It goes by the card's size, as by the window's a
tall one had none at 944 wide, where it would be 524x761.

- **The card is of the selected row,** so going down the list, by the keys, the
  pointer or scrolling over the cards, rolls the column up. Return, a click or ⌘S
  again lands on it, as it's what the user is looking at, and only Escape on the
  page the window left.
- **With a peek over it, it's both pages,** whether as they are or as pictures, as that's
  what landing on it shows.
- **It's the page itself,** not a picture: the active tab's, and that of a row
  the user rests on for a moment, which isn't made active for that. The others
  are pictures. A tab that hasn't been looked at has its icon on a plain card.
- **Resting on a tab from an earlier session loads it,** and it keeps its picture
  from then on, even if the user goes on before it has drawn: the page stays in
  the window, out of sight, until it has (`WindowUI::TakePicture()`), as one that's
  in no window doesn't draw on the Mac. The 64 nearest have a small picture ready,
  so that no card is plain however fast they pass. The next few have one with as
  many pixels as the card, or it would be seen to sharpen as the page itself takes
  over: 40 MB each on a 5K display, so there are at most 160 MB of them, and none
  are made ready while an arrow's held down (`CardPictures`).
- **The sidebar comes in with the page,** from beyond the window's edge and always
  as far from the card, in one piece and with nothing in it fading. It goes the
  same way, and turns around midway. Each part coming from its own direction was too
  much on top of the page's, and had the list over the page until that was out of the
  way. Keeping it still, for the page to uncover, was the calmer other way: its rows
  were cut off by the page's edge all the way.
- **The pointer counts once it moves.** The browser only says where it is once the
  tabs are open, so the first time it does isn't a move, or ⌘S would go to
  whichever row came under it.
- **It all moves by one share.** The card's place and size are each the same share
  of the way there, so that every point of the page goes in a straight line. With
  a curve of its own for its place, the page's right side went in, out and in
  again.
- **Up from the list is back to the pin the user was last on,** in the overlay or in
  the window, or the first. Its card is over the first tab's, as what's over and
  under a card is where the keys go from there. From a higher row, that's the
  lowest row's pin under it.
- **Along the pins, only they move,** all rows of them together, over the first
  tab's card, which stays: that's what says that they're a row on top of it. The
  one that goes left is gone before it's all under the sidebar, as it would show
  between the glass, and one from there comes out of nothing likewise.
- **What it left stays beside what it goes to,** however far down the list that
  is, so what's seen going is always the page that was there.
- **The address and the extensions are over the list,** always as wide and always
  there. They were on the card, where each one that passed covered them, the
  address changed its width with every row, and the extensions went with any card
  but the active tab's. The address is that of the card, or for a pin or a
  shelf's page that isn't open, the one it opens at; pressing it goes there and
  edits it. An extension is for the card too: using one with another tab's card up
  goes to that tab first, with the tabs still open.
- **A split is made beside the list,** on the spot at the end of the shelves' row. A
  row held there has the card go to the page it would be beside, and dropped, the card
  is the two of them. Dropping it on the card itself wasn't something anyone would find,
  and showing half of the page under the other's picture meanwhile looked like a
  mistake. An icon by the address for the right tab, only once there was one, looked
  like a pin, and a row at the list's foot that said what it's for was too much to see
  each time, and in the way of a tab dragged to the end.
- **No card is of a page as it was in a window of another size.** It would be laid out
  differently, so all of it would shift as the page itself took over. So pictures say
  how large the page was, and those of the cards in sight, and one further, are taken
  anew if that isn't how large it is now (`WindowUI::FreshenPictures()`), out of sight,
  from before the window starts to step back. Until that's done, which only shows for
  someone quick, the card is a blur of the page, which is right at any size, and comes
  into focus. That's also what one is until its picture is ready.
- **What's behind a page with no picture is plain,** as a new tab, one that hasn't
  loaded and a pin that isn't open are, rather than the color of the one before.
- **The keys win over a pointer that isn't moving,** as pages that move under it
  have the browser say that it did.
- **Rows have only titles,** with the host for two of the same title. The ones
  used last are brighter, so that one list shows both what's where and what's
  recent.

### With no room for a card

It's the same view, without the cards, and the keys, ⌘S and ⌃Tab do the same. The
list used to be over the page there, dimmed and blurred, and ⌘S went back rather than
landing: which of the two it did was up to the window's width.

- **The page is a card as big as the window,** which gets a little smaller and fades
  as the window steps back from it, and the list comes by as much. What's left is
  what's behind the cards, in the color of the row's page.
- **That doesn't say which page it is,** as most are white and so gray there. The row
  and the address over the list do.
- **Resting on a row loads nothing,** as there'd be nothing to see of it.
- **It only starts to fade a fifth of the way back,** which a tap of ⌃Tab doesn't get
  to, or that would be a flicker.
- **Beside the list there's nothing to scroll,** and a click there goes back, as one
  beside the card does.

## The quick switch (⌃Tab)

⌃Tab goes to the tab used last. Held, more presses go further back, and letting
go lands. It's the same view as ⌘S, passing through.

- **It starts as the key goes down.** The first press switches for real, with
  both pages live, and the window starts stepping back at the same time, but
  gently: a tap is over before it's more than a dip. The list only shows once
  it's half way back. Nothing guesses at what the user means, as resting the
  pointer on an edge had to (there were three of those).
- Going on through others doesn't count as having been to them, so a tap after
  goes back to where the user set out from. Nor does resting on a row, though
  Chrome has a page that shows be one that's used (`LastUsed()`).
- It's only held if Control is still down, which a menu's item, or a busy page
  that's slow to pass the keys on, may not have it be.
- ⇧⌘[ and ⇧⌘] (Control-Page Up and Page Down) still go through the tabs in
  order.

## A new tab, and links opened behind

- **A new tab has the page it was opened from at its top:** the end of its card,
  with its icon and title, for as long as nothing's opened in the new tab and
  that one's there to go back to. A click on it does as Escape does.
- **That's a part of the new tab's page,** as its mark is, and goes wherever that
  does: up with it as it opens, onto its card with ⌘S, and off with it. Coming
  down by itself once the new tab was there, it looked like something else had
  happened, and with ⌘S it came and went each time. Only the dimming under the
  omnibar isn't over it, so that it can be read and clicked.
- **On its way it's a whole card,** whose round top is in the gap over the page and
  leaves the window as the page gets there. Cut off at the page's top, it looked
  unfinished, as a dark page is hardly lighter than what's behind it.
- **Stepped back, it's only an outline,** with its title as gray as the mark, or
  it was the boldest thing on an empty page. It goes from one to the other by the
  same share as the page. A new tab's page can be white, so its white title needs
  its own fill under it, and the gray one doesn't.
- **It isn't the end of the page itself.** A new tab once stopped short of its
  place, with that in sight, but the last bit of a page says nothing, and as wide
  as the window it looked like a mistake.
- **A tab opened behind falls** from the pointer to below the window, and the
  top edge of its page shows there for a moment, as it's the next one down. A
  click goes to it, from where its edge is, and pulling it down puts it away.
  The pointer holds it there, but not for long without moving, as it may have
  been left there, or have left the window that way.

## How it's built

| | Where | Does |
|---|---|---|
| `browser/` | `column/came_from.cc` | Where each tab was jumped to from, and what closing it goes to. `FiberBrowserWindow::UpdateUserTab()` tells it, and says how the pages move, once the tab strip has settled. |
| | `column/page_pictures.cc` | A picture of each tab's page as it was last seen, as big as its card, as a JPEG: some hundreds of KB, where a bitmap is tens of MB. And two tiny ones, blurred, for the card and for what's behind them all. |
| | `column/page_drawn.cc` | When a page that was just put in the window has drawn. |
| | `window/window_ui.cc` | Keeps the pages that are being left until they've gone, and puts them all where the UI has them. |
| | `column/card_pictures.cc` | The pictures of the cards that show or are near, ready to draw (`card_picture.h`). |
| | `window/pages_view.cc` | Each platform's: where a page is, the cards over and under them (`page_cards_*`), and what's behind them all. |
| `frontend/src/` | `column/mod.rs` | Going from one page to another. |
| | `column/back.rs` | Stepping back: the cards, and which pages are live. |
| | `column/edge.rs` | Pages opened behind. |
| | `ui.rs` | What's on a page, and goes with it (`Ui::omnibar_place()`). |
| | `tabs/held.rs` | The quick switch. |
| | `tabs/layout.rs` | Where the list goes, and the card, if there's room. |

- **What moves is the browser's.** The UI only says where the pages and the cards
  go (`fiber_ui_column()`, `fiber_ui_back()`, `fiber_ui_cards()`), and each is a
  layer that the platform's compositor moves. The UI is one picture as big as the
  window, and drawing it again for each frame of a move took a 5K display's 8 ms.
  So a frame where only the pages move draws nothing (`FIBER_UI_MOVED`), and
  what the UI does draw by where they are is in `Ui::along()`.
- **What's behind a live page** is the browser's too: the backdrop is a tiny,
  blurred, dark picture of the page, stretched (`PagesView::SetBackdrop()`). It's
  of the page's last picture, which is taken as the window steps back, as a page is
  left, and 300 ms after one on a card last changed (`WindowUI::LookAnew()`), as
  it's drawn or done loading.
- **A tab that closes takes its page with it,** so its picture is taken first,
  as a peek's is, and is all that can be shown of it. The tab closes once it's
  there or 250 ms have gone by. Any other page that's left is live until it has
  gone.
- **Moves go by when the display shows each frame,** not by when it's worked out
  (`Host::begin_frame()`). That's some milliseconds later after a key, say, and
  with frames shown evenly but drawn for uneven times, 120 a second look like 90.
- **And they start at their first frame,** however long the browser takes to get to
  that, or a slow one would miss most of the way.
- **Nothing big is done in the middle of one.** What a key does to the list is
  worked out with the next frame, and putting a page in the window, or its picture
  behind the cards, waits until they've stopped.
- **On the Mac, pages don't wait for the UI.** What it draws is shown in the same
  transaction as the panels under it, which then waits for the GPU, but not while
  only pages move (`fiber_ui_moves_apart()`).
- **On the Mac, glass doesn't move by its view's frame.** AppKit lays it out
  again each time, and ten of them took 3.3 ms of each frame's 8.3 on an M5 Pro,
  where their layers take 0.06. They move what's in those (`sublayerTransform`),
  as AppKit sets a view's own `transform` itself. Cards are layers with no views.
  Nor is it hidden while it's away, or it's laid out as it's next shown.
- **Nor do pages while they're moving.** Each time that a view moves, AppKit works
  out where the window can be dragged by, which was a fifth of the main thread's
  work, and it doesn't in a window that isn't on screen, so a test of one didn't
  tell. Their layers move, and 100 ms after they stop the views go there too
  (`PagesViewMac::Settle()`), for what asks where those are. It's the layer that
  rounds a page which takes its place and size, as if its view had: with one over it
  that scaled it, what's behind the page was at times missing at its corners. A page
  that's only just been placed does move by its view, for two frames, or AppKit puts
  its layer back.
- **A page is never clear.** Chromium doesn't have a visible window with no
  opacity, so one that's out of sight is put below the window.
- **As a page is hidden, it mustn't have views' focus,** or views gives it to
  the next page as Tab does, which selects what's in a field there
  (`PagesViewLinux::ShowPages()`).
- **Views lays the pages out when it likes,** which has each back in its place,
  so they're put on their cards again whenever that happens
  (`WindowUI::OnPagesPlaced()`), and a peek's on its own. Left for the next frame, that
  was in its place for one of them as the picture ⌘S takes was done, which was a flash.
- **Pages moving under the pointer make up mouse events,** with no modifiers in
  them, so those say nothing of whether Control is still held.

## What it isn't

Tried or thought through, and left out:

- **A grid of pages.** It reads slower than the list, and not at all with 40
  tabs.
- **Saying where the user has gone,** with a label or a marker, instead of
  showing it.
- **Anything that stays on an edge of the window.** There have been two gutters,
  a bar and three quick switchers, and each has gone.

## Not yet

- Pinching to step back, and out to land.
- A swipe that closes a peek's first page, sliding it off its lower page.
