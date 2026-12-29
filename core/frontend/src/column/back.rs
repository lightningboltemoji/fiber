//! Stepping back from the page, which becomes a card in the column, of the row that's selected in
//! the list beside it. The browser has the active tab's page, and that of the row the user rests on;
//! the rest are pictures, which it's asked for.

use std::collections::{HashMap, HashSet, VecDeque};

use rune::{Color, El, Pixels, Spring, SurfaceFit, Transition, col, el, row, text};

use super::{GAP, Placed, RADIUS, mix, throw};
use crate::{
    rect::Rect,
    style::{ink, place, rgba, weigh},
    tabs::{
        Item, Row, TITLE, Tabs, Target, favicon, key,
        layout::{self, CARD_GAP},
        title_of,
    },
    track::Track,
    ui::Ui,
};

const STEP: Spring = Spring::new(0.42, 0.);
const ROLL: Spring = Spring::new(0.38, 0.);
const COME_BESIDE: Spring = Spring::new(0.32, 0.15);
/// How far it can be from the card it's going to, in cards, as others are picked on its way.
const MOST_ROLLED: f32 = 1.5;
/// How dark the cards above and below are.
const DIMMING: f32 = 0.5;
/// How long the user rests on a row before its page itself shows.
const REST: f64 = 0.35;
/// How long a picture stays over a page that hasn't drawn, and how long it takes to go.
const COVER: f64 = 0.6;
const UNCOVER: f64 = 0.12;
/// How far a card whose tab closed drops back, and for how long.
const DROPPED: f32 = 0.86;
const DROP: f64 = 0.22;
/// How many cards either side of the one shown have pictures ready.
const READY: usize = 2;
const NEXT: usize = 6;
const ICON: f32 = 16.;
/// How bright a card's edge is, for one as dark as what's behind it.
const EDGE: f32 = 0.1;
const BESIDE_GAP: f32 = 8.;

#[derive(Clone)]
struct Card {
    item: Item,
    tab: Option<i32>,
    title: String,
    origin: String,
    favicon: Option<Pixels>,
}

impl Card {
    fn of(row: &Row) -> Self {
        Self {
            item: row.item.clone(),
            tab: row.tab.map(|tab| tab.id),
            title: title_of(row.title()).into(),
            origin: row.url().map_or(String::new(), |(origin, _)| origin.clone()),
            favicon: row.favicon().cloned(),
        }
    }
}

struct Dropped {
    card: Card,
    from: Rect,
    since: f64,
}

/// What's over the page that was picked, until that has drawn.
#[derive(Clone, Copy)]
struct Cover {
    since: f64,
    drawn: Option<f64>,
}

pub struct Back {
    pub now: f64,
    /// For a user who would rather that things didn't move.
    pub still: bool,
    /// Tabs whose pages are to show, though they aren't active.
    pub events: VecDeque<i32>,
    size: (f32, f32),
    /// Whether it's back, or on its way there.
    is_back: bool,
    /// How far back it is, from 0 to 1.
    step: Track,
    /// Whether it starts gently, for a key that may only be tapped.
    is_gentle: bool,
    /// Whether it has yet to be drawn, from when it sets out, however long the browser takes.
    is_new: bool,
    cards: Vec<Card>,
    /// Which of them it's at, and how far down from there it still is, in points.
    at: usize,
    roll: Track,
    /// Whether only those from the one it's at on down roll, or up, as the rest are in place.
    rolls: Option<bool>,
    /// The card it left, and how many places from the one it's at, where another would be. So what
    /// it left is what's seen going, however far it went.
    left: Option<(Card, i32)>,
    /// The list they're of.
    listed: Option<String>,
    dropped: Option<Dropped>,
    /// What's held over the card, to go on the right of its page, and how far it has come.
    beside: Option<Card>,
    comes: Track,
    active: Option<i32>,
    /// The other tab whose page the browser was asked for, and whether that has drawn.
    asked: Option<i32>,
    is_drawn: bool,
    cover: Option<Cover>,
    /// The tab it's on, and since when.
    rests: (Option<i32>, f64),
    pictures: HashMap<i32, Pixels>,
    requested: HashSet<i32>,
}

impl Default for Back {
    fn default() -> Self {
        Self {
            now: 0.,
            still: false,
            events: VecDeque::new(),
            size: (0., 0.),
            is_back: false,
            step: Track::at(STEP, 0.),
            is_gentle: false,
            is_new: false,
            cards: vec![],
            at: 0,
            roll: Track::at(ROLL, 0.),
            rolls: None,
            left: None,
            listed: None,
            dropped: None,
            beside: None,
            comes: Track::at(COME_BESIDE, 0.),
            active: None,
            asked: None,
            is_drawn: false,
            cover: None,
            rests: (None, 0.),
            pictures: HashMap::new(),
            requested: HashSet::new(),
        }
    }
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0., 1.);
    share * share * (3. - 2. * share)
}

impl Back {
    /// How far back it is.
    pub fn share(&self) -> f32 {
        let share = self.step.sample(self.now).0.clamp(0., 1.);
        // As slow to begin with as a relaxed tap of the key is long.
        if self.is_gentle { share.powi(3) } else { share }
    }

    /// Whether any of it shows.
    pub fn is_shown(&self) -> bool {
        self.is_back || self.share() > 0.
    }

    pub fn is_moving(&self) -> bool {
        let moves = [self.step, self.roll, self.comes].into_iter().any(Track::is_moving);
        moves || self.dropped.is_some() || self.cover.is_some()
    }

    /// As a frame is drawn.
    pub fn move_on(&mut self) {
        let now = self.now;
        if std::mem::take(&mut self.is_new) {
            self.step.restart(now);
            self.roll.restart(now);
        }
        if self.still || self.step.is_near(now, 0.001) {
            self.step.finish();
        }
        if self.still || self.roll.is_near(now, 0.5) {
            self.roll.finish();
            (self.rolls, self.left) = (None, None);
        }
        if self.still || self.comes.is_near(now, 0.002) {
            self.comes.finish();
            if self.comes.end() == 0. {
                self.beside = None;
            }
        }
        self.dropped = self.dropped.take().filter(|it| now - it.since < DROP && !self.still);
        self.cover = self.cover.filter(|cover| match cover.drawn {
            Some(drawn) => now - drawn < UNCOVER,
            None => now - cover.since < COVER,
        });
        if !self.is_back && !self.is_moving() {
            self.forget();
        }
    }

    /// It has landed, and the pictures were only for that.
    fn forget(&mut self) {
        self.cards.clear();
        self.pictures.clear();
        self.requested.clear();
        (self.at, self.asked, self.is_drawn, self.is_gentle) = (0, None, false, false);
    }

    /// Keeps up with the tabs. Returns whether that changed anything.
    pub fn follow(&mut self, tabs: &mut Tabs) -> bool {
        self.size = tabs.size;
        if !tabs.open || layout::card(tabs.size).is_none() {
            let was_back = std::mem::take(&mut self.is_back);
            if was_back {
                let picked = tabs.picked.take();
                self.land(tabs, picked);
            }
            return was_back;
        }
        let steps = !std::mem::replace(&mut self.is_back, true);
        if steps {
            tabs.picked = None;
            self.forget();
            self.cover = None;
            self.step.steer(self.now, 1.);
            self.is_new = true;
        }
        // It's only told of the key once it's on its way, if hardly.
        self.is_gentle |= tabs.held.is_some() && self.step.sample(self.now).0 < 0.05;
        // A split's right tab is on its left's card, and a peek on that of the tab it's over.
        let of_active = tabs.active.and_then(|active| tabs.item_of(active));
        self.active = of_active.as_ref().and_then(|item| tabs.tab_of(item));
        let shown = match (&tabs.dragged, &tabs.selected) {
            // What's dragged goes beside the page that's there.
            (Some(dragged), _) => {
                let tab = if let Item::Tab(id) = dragged.item { Some(id) } else { None };
                tabs.left_of(tab).and_then(|left| tabs.item_of(left))
            }
            (None, Some(Item::Spot) | None) => of_active,
            (None, selected) => selected.clone(),
        };
        let (cards, at) = cards_of(tabs, shown.as_ref());
        self.make_room(tabs) | self.go(cards, at, tabs) || steps
    }

    /// For what's held over the card, which the browser then has there.
    fn make_room(&mut self, tabs: &Tabs) -> bool {
        let held = tabs.dragged.as_ref().filter(|dragged| dragged.to == Target::Split);
        let is_there = tabs.split.is_some_and(|split| {
            self.beside.as_ref().is_some_and(|card| card.tab == Some(split.right))
        });
        let to = if held.is_some() { 1. } else { 0. };
        if let Some(row) = held.and_then(|held| tabs.row_of(&held.item)) {
            self.beside = Some(Card::of(&row));
        } else if is_there {
            self.beside = None;
            self.comes = Track::at(COME_BESIDE, 0.);
        }
        let changes = self.comes.end() != to;
        self.comes.steer(self.now, to);
        changes
    }

    /// Whether scrolling there is of the cards.
    pub fn has_cards_at(&self, x: f32) -> bool {
        self.is_back && x >= self.card_rect().x
    }

    /// To the card at `at` of `cards`.
    fn go(&mut self, cards: Vec<Card>, at: usize, tabs: &Tabs) -> bool {
        let before = std::mem::replace(&mut self.cards, cards);
        let from = std::mem::replace(&mut self.at, at);
        let listed = std::mem::replace(&mut self.listed, tabs.listed.clone());
        let Some(left) = before.get(from).cloned() else {
            return true;
        };
        let there = self.cards.iter().position(|card| card.item == left.item);
        if there == Some(at) {
            return before.len() != self.cards.len();
        }
        let is_gone = left.tab.is_some_and(|id| tabs.tabs.iter().all(|tab| tab.id != id));
        let segment = |shelf: &Option<String>| tabs.segment_of(shelf.as_deref());
        let is_down = match there {
            Some(there) => at > there,
            None if listed != self.listed => segment(&self.listed) > segment(&listed),
            None => at >= from,
        };
        self.roll_to(left, there, is_down, is_gone);
        true
    }

    /// From the card `left`, which is now at `there`, if it's still among them.
    fn roll_to(&mut self, left: Card, there: Option<usize>, is_down: bool, is_gone: bool) {
        if self.still {
            return;
        }
        let back = if is_down { -1 } else { 1 };
        // From the page itself, it skips to the last stretch, as between any two.
        let pitch = self.pitch();
        let by = mix(throw(self.size.1).min(pitch), pitch, smooth(0.1, 0.7, self.share()));
        // Those on one side of a card that closed take its place.
        self.rolls = is_gone.then_some(is_down);
        self.left = None;
        if is_gone {
            let from = self.slot(0.);
            self.dropped = Some(Dropped { card: left, from, since: self.now });
        } else if there != self.at.checked_add_signed(back as isize) {
            self.left = Some((left, back));
        }
        let rolled = self.roll.sample(self.now).0;
        let most = MOST_ROLLED * pitch;
        let to = (rolled - back as f32 * by).clamp(-most, most);
        self.roll.push(self.now, 0., to - rolled);
    }

    /// On the row that was picked, or else back on the page it left.
    fn land(&mut self, tabs: &Tabs, picked: Option<Item>) {
        let shown = self.cards.get(self.at);
        if shown.is_some_and(|card| picked.as_ref() == Some(&card.item)) {
            let is_there = shown.is_some_and(|card| {
                card.tab.is_some() && (card.tab == self.active || self.is_drawn_as_asked(card.tab))
            });
            if !is_there {
                self.cover = Some(Cover { since: self.now, drawn: None });
            }
        } else if let Some(item) = tabs.active.and_then(|active| tabs.item_of(active)) {
            let left = shown.cloned();
            let there = self.cards.iter().position(|card| card.item == item);
            let from = self.at;
            let is_down = there.map_or(matches!(item, Item::Tab(_)), |there| there > from);
            match there {
                Some(there) => self.at = there,
                None => (self.cards, self.at) = cards_of(tabs, Some(&item)),
            }
            if let Some(left) = left.filter(|left| left.item != item) {
                self.roll_to(left, there.map(|_| from), is_down, false);
            }
        }
        self.step.steer(self.now, 0.);
    }

    fn is_drawn_as_asked(&self, tab: Option<i32>) -> bool {
        self.is_drawn && self.asked == tab
    }

    /// The browser still has the page of the tab that was active, as if this had asked for it.
    pub fn keep_page(&mut self, tab: i32) {
        (self.asked, self.is_drawn) = (Some(tab), true);
    }

    /// The tab's page has drawn, now that it's in the window.
    pub fn set_drawn(&mut self, tab: i32) {
        if self.asked == Some(tab) {
            self.is_drawn = true;
        }
        if let Some(cover) = self.cover.as_mut().filter(|cover| cover.drawn.is_none()) {
            cover.drawn = Some(self.now);
        }
    }

    pub fn set_picture(&mut self, tab: i32, picture: Option<Pixels>) {
        if let Some(picture) = picture.filter(|_| self.is_shown()) {
            self.pictures.insert(tab, picture);
        }
    }

    /// Up to `most` of the tabs that it needs pictures of, each once while it does. It lets go of
    /// the others, which are megabytes each.
    pub fn take_wanted(&mut self, tabs: &Tabs, most: usize) -> Vec<i32> {
        if !self.is_shown() {
            return vec![];
        }
        let near = self.at.saturating_sub(READY)..(self.at + READY + 1).min(self.cards.len());
        let near = near.filter_map(|index| self.cards.get(index)?.tab);
        let beside = self.beside.as_ref().and_then(|card| card.tab);
        // Those next to come may be anywhere in the list.
        let mut tabs: Vec<_> = near.chain(beside).chain(tabs.held_tabs().take(NEXT)).collect();
        let shown = self.cards.get(self.at).and_then(|card| card.tab);
        tabs.sort_by_key(|tab| Some(*tab) != shown);
        let mut kept: HashSet<i32> = tabs.iter().copied().collect();
        kept.extend(self.seen().iter().filter_map(|(card, ..)| card.tab));
        self.pictures.retain(|tab, _| kept.contains(tab));
        self.requested.retain(|tab| kept.contains(tab));
        tabs.into_iter().filter(|tab| self.requested.insert(*tab)).take(most).collect()
    }

    /// The tab whose page is behind it all, blurred.
    pub fn backdrop(&self) -> Option<i32> {
        let shown = self.is_shown().then(|| self.cards.get(self.at)).flatten();
        shown.and_then(|card| card.tab)
    }

    fn rested(&self) -> Option<i32> {
        let tab = self.cards.get(self.at).filter(|_| self.is_back)?.tab?;
        (Some(tab) != self.active && Some(tab) != self.asked).then_some(tab)
    }

    /// When `tick` next has something to do.
    pub fn due(&self) -> Option<f64> {
        let tab = self.rested()?;
        Some(if self.rests.0 == Some(tab) { self.rests.1 + REST } else { self.now })
    }

    /// Has the page of a row that the user rests on show.
    pub fn tick(&mut self) {
        let Some(tab) = self.rested() else {
            return;
        };
        if self.rests.0 != Some(tab) {
            self.rests = (Some(tab), self.now);
        } else if self.now >= self.rests.1 + REST {
            (self.asked, self.is_drawn) = (Some(tab), false);
            self.events.push_back(tab);
        }
    }

    fn card_rect(&self) -> Rect {
        let (w, h) = self.size;
        layout::card(self.size).unwrap_or(Rect { x: 0., y: 0., w, h })
    }

    /// From a card to the next, now.
    fn pitch(&self) -> f32 {
        self.card_height() + mix(GAP, CARD_GAP, self.share())
    }

    fn card_height(&self) -> f32 {
        mix(self.size.1, self.card_rect().h, self.share())
    }

    /// Where the card that many after the one it's at is.
    fn slot(&self, places: f32) -> Rect {
        let (share, card, (width, _)) = (self.share(), self.card_rect(), self.size);
        let w = mix(width, card.w, share);
        let h = self.card_height();
        // A little way back it's still in the middle.
        let x = mix((width - w) / 2., card.x, smooth(0.12, 1., share));
        let rolls = match self.rolls {
            Some(true) => places >= 0.,
            Some(false) => places <= 0.,
            None => true,
        };
        let roll = if rolls { self.roll.sample(self.now).0 } else { 0. };
        // The way that's left shrinks with what it's on.
        let y = mix(0., card.y, share) + places * self.pitch() + roll;
        Rect { x, y, w, h }
    }

    /// The cards in sight, how many places each is from the one it's at, and where that is.
    fn seen(&self) -> Vec<(&Card, i32, Rect)> {
        let place = |index: usize| index as i32 - self.at as i32;
        let left = self.left.as_ref().map(|(card, place)| (card, *place));
        let is_taken = |card: &Card, place: i32| {
            left.is_some_and(|(left, taken)| taken == place || left.item == card.item)
        };
        let cards = self.cards.iter().enumerate().map(|(index, card)| (card, place(index)));
        let is_seen = |(_, _, rect): &(_, _, Rect)| rect.bottom() > 0. && rect.y < self.size.1;
        cards
            .filter(|(card, place)| !is_taken(card, *place))
            .chain(left)
            .map(|(card, place)| (card, place, self.slot(place as f32)))
            .filter(is_seen)
            .collect()
    }

    fn radius(&self) -> f32 {
        RADIUS * (self.share() * 12.).min(1.)
    }

    /// Where the browser puts all that the window shows of the active tab, and of the one that the
    /// user rests on, if they're in sight.
    pub fn places(&self) -> Option<[Option<Placed>; 2]> {
        if !self.is_shown() {
            return None;
        }
        let seen = self.seen();
        let placed = |(_, _, rect): &(_, _, Rect)| Placed { rect: *rect, radius: self.radius() };
        let of = |tab: Option<i32>| seen.iter().find(|(card, ..)| card.tab == tab).map(placed);
        // Landing, it's what was picked, which may only be open now.
        let active = match self.is_back {
            true => self.active.and_then(|active| of(Some(active))),
            false => seen.iter().find(|(_, place, _)| *place == 0).map(placed),
        };
        // Which may be what it left, and be seen going.
        let landed = self.cards.get(self.at).filter(|_| !self.is_back).and_then(|card| card.tab);
        let shown = if self.is_back { self.active } else { landed };
        let asked = self.asked.filter(|tab| Some(*tab) != shown);
        Some([active, asked.and_then(|tab| of(Some(tab)))])
    }

    /// Where what's on the active tab's page goes, and how much smaller than it is.
    pub fn page_place(&self) -> Option<(Rect, f32)> {
        let [active, _] = self.places()?;
        let rect = active.map(|placed| placed.rect)?;
        Some((rect, rect.w / self.size.0.max(1.)))
    }

    /// How much what's by the card shows, which is of that card and goes as others pass.
    pub fn header(&self) -> f32 {
        let rolled = self.roll.sample(self.now).0.abs();
        smooth(0.6, 1., self.share()) * (1. - (rolled / 90.).min(1.))
    }

    /// Whether the browser has the card's page, and it can be seen.
    fn is_live(&self, card: &Card, place: i32) -> bool {
        if !self.is_back && place == 0 {
            return self.cover.is_none();
        }
        let is_active = self.is_back && card.tab == self.active;
        card.tab.is_some() && (is_active || self.is_drawn_as_asked(card.tab))
    }
}

/// The list's, and before them a pin that's shown, as pins come before all the tabs. And which of
/// them `shown` is.
fn cards_of(tabs: &Tabs, shown: Option<&Item>) -> (Vec<Card>, usize) {
    let rows = tabs.rows();
    let mut cards: Vec<Card> = rows.iter().map(Card::of).collect();
    if let Some(at) = cards.iter().position(|card| Some(&card.item) == shown) {
        return (cards, at);
    }
    if let Some(card) = shown.and_then(|item| tabs.row_of(item)).map(|row| Card::of(&row)) {
        cards.insert(0, card);
    }
    (cards, 0)
}

fn picture_of(back: &Back, card: &Card, rect: Rect) -> El {
    let at = |el: El| el.absolute(0., 0.).size(rect.w, rect.h);
    match card.tab.and_then(|tab| back.pictures.get(&tab)) {
        Some(pixels) => at(el()).pixels_fit(pixels, SurfaceFit::Fill),
        None => at(col()).fill(rgba(0x222226ff)).center().gap(14.).children([
            row().size(ICON, ICON).scale(2.5).child(favicon(
                card.favicon.as_ref(),
                &card.origin,
                false,
            )),
            row().pt(14.).child(
                text(card.title.as_str()).font(weigh(TITLE, 500.)).color(ink(0x99)).truncate(),
            ),
        ]),
    }
}

/// Under the list: the cards that the browser doesn't have, and what's over those that it has.
pub fn view(back: &Back) -> Option<El> {
    if !back.is_shown() {
        return None;
    }
    let share = back.share();
    let still = |el: El| el.instant_changes().motion(Spring::NONE).transition(Transition::none());
    let dark = |rect: Rect, alpha: f32| {
        el().absolute(0., 0.).size(rect.w, rect.h).fill(rgba(0x000000ff).alpha(alpha))
    };
    let dropped = back.dropped.as_ref().map(|Dropped { card, from, since }| {
        let gone = ((back.now - since) / DROP).clamp(0., 1.) as f32;
        let gone = 1. - (1. - gone) * (1. - gone);
        let (w, h) = (from.w * mix(1., DROPPED, gone), from.h * mix(1., DROPPED, gone));
        let rect = Rect { x: from.x + (from.w - w) / 2., y: from.y + (from.h - h) / 2., w, h };
        still(place(el(), rect))
            .key("card-dropped")
            .clip_rounded(RADIUS)
            .opacity(1. - gone)
            .child(picture_of(back, card, rect))
            .child(dark(rect, DIMMING * gone))
    });
    let middle = back.slot(0.).y - back.roll.sample(back.now).0;
    let cards = back.seen().into_iter().map(|(card, places, rect)| {
        let away = ((rect.y - middle) / back.pitch()).abs();
        let dimming = DIMMING * away.min(1.) * smooth(0., 0.5, share);
        let uncovered = match back.cover.and_then(|cover| cover.drawn) {
            Some(drawn) if places == 0 => ((back.now - drawn) / UNCOVER).clamp(0., 1.) as f32,
            _ => 0.,
        };
        let picture = (!back.is_live(card, places))
            .then(|| picture_of(back, card, rect).opacity(1. - uncovered));
        let edge = el()
            .absolute(0., 0.)
            .size(rect.w, rect.h)
            .radius(back.radius())
            .border(1., Color::WHITE.alpha(EDGE * share));
        still(place(el(), rect))
            .key(format!("card-{}", key(&card.item)))
            .clip_rounded(back.radius())
            .children(picture)
            .child(dark(rect, dimming))
            .child(edge)
    });
    let beside = back.beside.as_ref().map(|card| {
        let (page, comes) = (back.slot(0.), back.comes.sample(back.now).0);
        let half = Rect { w: (page.w - BESIDE_GAP) / 2., ..page };
        let x = page.w - half.w * comes;
        let held = still(place(el(), Rect { x, y: 0., ..half }))
            .clip_rounded(RADIUS)
            .shadow(0., 30., rgba(0x000000ff).alpha(0.5 * comes.clamp(0., 1.)))
            .child(picture_of(back, card, half));
        still(place(el(), page)).key("card-beside").clip_rounded(RADIUS).child(held)
    });
    let all = dropped.into_iter().chain(cards).chain(beside);
    Some(still(el().key("cards").absolute(0., 0.).size(back.size.0, back.size.1)).children(all))
}

/// What the pointer has of the cards, over what closes the tabs: each goes to its page.
pub fn targets(back: &Back) -> Vec<El> {
    if !back.is_back {
        return vec![];
    }
    back.seen()
        .into_iter()
        .map(|(card, _, rect)| {
            let item = card.item.clone();
            place(el(), rect)
                .key(format!("target-{}", key(&card.item)))
                .label(card.title.as_str())
                .fill(Color::TRANSPARENT)
                .instant_changes()
                .motion(Spring::NONE)
                .transition(Transition::none())
                .on_press(move |ui: &mut Ui| {
                    ui.tabs.show(&item);
                    ui.tabs.pick(&item);
                })
        })
        .collect()
}
