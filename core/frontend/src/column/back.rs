//! Stepping back from the page, which becomes a card in the column, of the row that's selected in
//! the list beside it. In a window with no room for one, the card is all of the window, and fades
//! into what's behind it. The browser has the active tab's page, and that of the row the user rests
//! on; the rest are pictures. With a split, the cards are of its left side only, and its right page
//! stays beside the one it's at.

use std::collections::VecDeque;

use rune::{Color, El, Spring, Transition, el};

use super::{GAP, Placed, RADIUS, Sheet, Way, mix, throw};
use crate::{
    rect::Rect,
    style::place,
    tabs::{
        Item, Row, Tabs, key,
        layout::{self, CARD_GAP},
        title_of,
    },
    track::Track,
    ui::Ui,
};

const STEP: Spring = Spring::new(0.42, 0.);
const ROLL: Spring = Spring::new(0.38, 0.);
/// How far it can be from the card it's going to, in cards, as others are picked on its way.
const MOST_ROLLED: f32 = 1.5;
/// How dark the cards above and below are.
const DIMMING: f32 = 0.5;
/// How long the user rests on a row before its page itself shows.
const REST: f64 = 0.35;
const MOMENT: f64 = 0.03;
/// How much of the way to the left of the middle a card is gone by.
const GONE: f32 = 0.6;
/// How much of the way to the next card is as good as there.
const NEARLY: f32 = 0.15;
/// How long a picture stays over a page that hasn't drawn, and how long it takes to go.
const COVER: f64 = 0.6;
const UNCOVER: f64 = 0.12;
/// How far a card whose tab closed drops back, and for how long.
const DROPPED: f32 = 0.86;
const DROP: f64 = 0.22;
const NEXT: usize = 6;
/// How bright a card's edge is, for one as dark as what's behind it.
const EDGE: f32 = 0.1;
/// With no room for a card, how small the page gets as it goes, and how far back it starts to and
/// is gone. A key that's only tapped doesn't get to where it starts.
const FADED: f32 = 0.96;
const FADES: (f32, f32) = (0.2, 0.9);

#[derive(Clone)]
struct Card {
    item: Item,
    tab: Option<i32>,
    title: String,
}

impl Card {
    fn of(row: &Row) -> Self {
        Self {
            item: row.item.clone(),
            tab: row.tab.map(|tab| tab.id),
            title: title_of(row.title()).into(),
        }
    }

    fn is_pin(&self) -> bool {
        matches!(self.item, Item::Pin(_))
    }
}

struct Aside {
    pins: Vec<Card>,
    at: usize,
    across: f32,
}

/// A card that's in sight.
struct Seen<'a> {
    card: &'a Card,
    /// Whether it's the one it's at.
    is_shown: bool,
    rect: Rect,
}

struct Dropped {
    card: Card,
    from: Rect,
    since: f64,
}

/// What's over the page that was picked, until that has drawn.
#[derive(Clone, Copy)]
struct Cover {
    /// None if it's only being opened.
    tab: Option<i32>,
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
    /// Between a split's pages, in the window. Empty without one.
    gap: Rect,
    /// Whether the split's right page is the active tab's.
    is_right_active: bool,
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
    /// How far across it still is from the pin it's at, and the pin it left with those over and
    /// under that, which all go across together.
    slide: Track,
    aside: Option<Aside>,
    /// The list they're of.
    listed: Option<String>,
    dropped: Option<Dropped>,
    active: Option<i32>,
    /// The other tab whose page the browser was asked for, and whether that has drawn.
    asked: Option<i32>,
    is_drawn: bool,
    cover: Option<Cover>,
    /// The tab it's on, and since when.
    rests: (Option<i32>, f64),
}

impl Default for Back {
    fn default() -> Self {
        Self {
            now: 0.,
            still: false,
            events: VecDeque::new(),
            size: (0., 0.),
            gap: Rect::default(),
            is_right_active: false,
            is_back: false,
            step: Track::at(STEP, 0.),
            is_gentle: false,
            is_new: false,
            cards: vec![],
            at: 0,
            roll: Track::at(ROLL, 0.),
            rolls: None,
            left: None,
            slide: Track::at(ROLL, 0.),
            aside: None,
            listed: None,
            dropped: None,
            active: None,
            asked: None,
            is_drawn: false,
            cover: None,
            rests: (None, 0.),
        }
    }
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0., 1.);
    share * share * (3. - 2. * share)
}

impl Back {
    /// How far back it is, from 0 to 1.
    pub fn share(&self) -> f32 {
        let share = self.step.sample(self.now).0.clamp(0., 1.);
        // As slow to begin with as a relaxed tap of the key is long.
        if self.is_gentle { share.powi(3) } else { share }
    }

    fn has_card(&self) -> bool {
        layout::card(self.size).is_some()
    }

    /// How much there is of the cards, which with no room for them is less the further back it is.
    pub fn presence(&self) -> f32 {
        if self.has_card() { 1. } else { 1. - smooth(FADES.0, FADES.1, self.share()) }
    }

    /// How far the page's left edge has come.
    pub fn edge(&self) -> f32 {
        mix(0., self.card_rect().x, self.share())
    }

    /// Whether it's between the page and all the way back from it, as the sidebar moves too then.
    pub fn is_on_the_way(&self) -> bool {
        (0.0..1.).contains(&self.share()) && self.is_shown()
    }

    /// Whether any of it shows.
    pub fn is_shown(&self) -> bool {
        self.is_back || self.share() > 0.
    }

    pub fn is_moving(&self) -> bool {
        let moves = [self.step, self.roll, self.slide].into_iter().any(Track::is_moving);
        moves || self.dropped.is_some() || self.cover.is_some()
    }

    /// As a frame is drawn.
    pub fn move_on(&mut self) {
        let now = self.now;
        if std::mem::take(&mut self.is_new) {
            self.step.restart(now);
            self.roll.restart(now);
            self.slide.restart(now);
        }
        if self.still || self.step.is_near(now, 0.001) {
            self.step.finish();
        }
        if self.still || self.roll.is_near(now, 0.5) {
            self.roll.finish();
            (self.rolls, self.left) = (None, None);
        }
        if self.still || self.slide.is_near(now, 0.5) {
            self.slide.finish();
            self.aside = None;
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

    fn forget(&mut self) {
        self.cards.clear();
        (self.at, self.asked, self.is_drawn, self.is_gentle) = (0, None, false, false);
    }

    /// Keeps up with the tabs, and the gap between a split's pages. Returns whether that changed
    /// anything.
    pub fn follow(&mut self, tabs: &mut Tabs, gap: Rect) -> bool {
        (self.size, self.gap) = (tabs.size, gap);
        self.is_right_active = tabs.split.is_some_and(|split| tabs.active == Some(split.right));
        tabs.remember_pin();
        if !tabs.open {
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
        let of_active = tabs.active.and_then(|active| tabs.item_of(active));
        self.active = of_active.and_then(|item| tabs.tab_of(&item));
        if let (Some(asked), Some(split)) = (self.asked, tabs.split)
            && (asked == split.left || asked == split.right)
        {
            // It's on the active tab's card, and the browser no longer has it for one of its own.
            (self.asked, self.is_drawn) = (None, false);
        }
        let (cards, at) = cards_of(tabs, tabs.on_card().as_ref());
        self.go(cards, at, tabs) || steps
    }

    /// Whether scrolling there is of the cards.
    pub fn has_cards_at(&self, x: f32) -> bool {
        self.is_back && self.has_card() && x >= self.card_rect().x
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
            // The pins are all over the list.
            None if left.is_pin() => true,
            None => at >= from,
        };
        match self.way_from(&left, tabs) {
            Some(way) if way.is_sideways() => self.slide_to(before, from, way),
            Some(way) => self.roll_to(left, there, way == Way::Down, is_gone),
            None => self.roll_to(left, there, is_down, is_gone),
        }
        true
    }

    /// If that's a pin, and so is the one it's at.
    fn way_from(&self, left: &Card, tabs: &Tabs) -> Option<Way> {
        let to = tabs.pin_at(&self.cards.get(self.at)?.item)?;
        Some(tabs.way_between_pins(tabs.pin_at(&left.item)?, to))
    }

    /// Along the row of pins, from the one at `from` of `cards`.
    fn slide_to(&mut self, cards: Vec<Card>, from: usize, way: Way) {
        if self.still {
            return;
        }
        let across = if way == Way::Right { -1. } else { 1. };
        let pitch = self.pitch_across();
        let by = mix(throw(self.size.0).min(pitch), pitch, smooth(0.1, 0.7, self.share()));
        let slid = self.slide.sample(self.now).0;
        let most = MOST_ROLLED * pitch;
        let to = (slid - across * by).clamp(-most, most);
        self.slide.push(self.now, 0., to - slid);
        let pins = cards.into_iter().take_while(Card::is_pin).collect();
        self.aside = Some(Aside { pins, at: from, across });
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
        (self.left, self.aside) = (None, None);
        if is_gone {
            let from = self.slot(0.);
            self.dropped = Some(Dropped { card: left, from, since: self.now });
        } else if there.is_none() || there != self.at.checked_add_signed(back as isize) {
            self.left = Some((left, back));
        }
        let rolled = self.roll.sample(self.now).0;
        let most = MOST_ROLLED * pitch;
        let to = (rolled - back as f32 * by).clamp(-most, most);
        self.roll.push(self.now, 0., to - rolled);
    }

    /// On the row that was picked, or else back on the page it left.
    fn land(&mut self, tabs: &Tabs, picked: Option<Item>) {
        // With none of the cards in sight, what it passes would only be seen as it comes back.
        let is_unseen = self.presence() == 0.;
        let shown = self.cards.get(self.at);
        if shown.is_some_and(|card| picked.as_ref() == Some(&card.item)) {
            let is_there = shown.is_some_and(|card| {
                card.tab.is_some() && (card.tab == self.active || self.is_drawn_as_asked(card.tab))
            });
            if !is_there {
                let tab = shown.and_then(|card| card.tab);
                self.cover = Some(Cover { tab, since: self.now, drawn: None });
            }
        } else if let Some(item) = tabs.active.and_then(|active| tabs.item_of(active)) {
            let left = shown.cloned();
            let there = self.cards.iter().position(|card| card.item == item);
            let (before, from) = (self.cards.clone(), self.at);
            let is_down = there.map_or(matches!(item, Item::Tab(_)), |there| there > from);
            match there {
                Some(there) => self.at = there,
                None => (self.cards, self.at) = cards_of(tabs, Some(&item)),
            }
            if let Some(left) = left.filter(|left| left.item != item && !is_unseen) {
                match self.way_from(&left, tabs) {
                    Some(way) if way.is_sideways() => self.slide_to(before, from, way),
                    Some(way) => self.roll_to(left, there.map(|_| from), way == Way::Down, false),
                    None => self.roll_to(left, there.map(|_| from), is_down, false),
                }
            }
        }
        if is_unseen {
            self.roll.finish();
            self.slide.finish();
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
        let is_its = |cover: &&mut Cover| cover.tab.is_none_or(|it| it == tab);
        if let Some(cover) = self.cover.as_mut().filter(is_its).filter(|it| it.drawn.is_none()) {
            cover.drawn = Some(self.now);
        }
    }

    /// Up to `most` tabs whose pictures are to be ready, the sharpest for the first: that of the
    /// card it's at, the one it left, those that may show next, and then the rest from the nearest
    /// on. And how many of them are of cards that are in sight, or would be with another key.
    pub fn near(&self, tabs: &Tabs, most: usize) -> (Vec<i32>, usize) {
        if !self.is_shown() {
            return (vec![], 0);
        }
        let shown = self.cards.get(self.at).and_then(|card| card.tab);
        let left = self.left.as_ref().and_then(|(card, _)| card.tab);
        let aside = self.aside.as_ref().and_then(|aside| aside.pins.get(aside.at)?.tab);
        let away = |by: usize| {
            let either = [self.at.checked_add(by), self.at.checked_sub(by)].into_iter().flatten();
            either.filter_map(|index| self.cards.get(index)?.tab)
        };
        let pin = self.cards.get(self.at).and_then(|card| tabs.pin_at(&card.item));
        let either_side = pin.into_iter().flat_map(|pin| [pin.checked_add(1), pin.checked_sub(1)]);
        let either_side = either_side.flatten().filter_map(|pin| tabs.pins.get(pin)?.tab);
        let dropped = self.dropped.as_ref().and_then(|dropped| dropped.card.tab);
        // Those next to come may be anywhere in the list.
        let next = tabs.held_tabs().take(NEXT);
        let first = shown.into_iter().chain(left).chain(aside).chain(dropped);
        let first = first.chain(away(1)).chain(either_side).chain(away(2));
        let mut all: Vec<i32> = vec![];
        let mut add = |tab| {
            if all.len() < most && !all.contains(&tab) {
                all.push(tab);
            }
            all.len()
        };
        let in_sight = first.map(&mut add).last().filter(|_| self.has_card()).unwrap_or(0);
        next.chain((3..self.cards.len()).flat_map(away)).for_each(|tab| {
            add(tab);
        });
        (all, in_sight)
    }

    /// The tab whose page is behind it all, blurred, or `Some(None)` for a page that isn't open.
    /// None is for the last one to stay, while others pass.
    pub fn backdrop(&self) -> Option<Option<i32>> {
        let is_there = self.is_shown()
            && self.roll.is_near(self.now, self.pitch() * NEARLY)
            && self.slide.is_near(self.now, self.pitch_across() * NEARLY);
        let shown = is_there.then(|| self.cards.get(self.at)).flatten();
        shown.map(|card| card.tab)
    }

    fn rested(&self) -> Option<i32> {
        let tab = self.cards.get(self.at).filter(|_| self.is_back && self.has_card())?.tab?;
        (Some(tab) != self.active && Some(tab) != self.asked).then_some(tab)
    }

    /// When `tick` next has something to do.
    pub fn due(&self) -> Option<f64> {
        let tab = self.rested()?;
        Some(match self.rests.0 == Some(tab) {
            true if self.rolls_or_slides() => (self.rests.1 + REST).max(self.now + MOMENT),
            true => self.rests.1 + REST,
            false => self.now,
        })
    }

    /// Has the page of a row that the user rests on show.
    pub fn tick(&mut self) {
        let Some(tab) = self.rested() else {
            return;
        };
        if self.rests.0 != Some(tab) {
            self.rests = (Some(tab), self.now);
        } else if self.now >= self.rests.1 + REST && !self.rolls_or_slides() {
            // Putting a page in the window takes about a frame, which would be seen until then.
            (self.asked, self.is_drawn) = (Some(tab), false);
            self.events.push_back(tab);
        }
    }

    fn card_rect(&self) -> Rect {
        let (w, h) = self.size;
        let faded = || {
            let (across, down) = (w * (1. - FADED) / 2., h * (1. - FADED) / 2.);
            Rect { x: 0., y: 0., w, h }.inset(across, down)
        };
        layout::card(self.size).unwrap_or_else(faded)
    }

    /// How wide a card is, of the window's width.
    pub fn card_share(&self) -> f32 {
        self.card_rect().w / self.size.0.max(1.)
    }

    /// From a card to the next, now.
    fn pitch(&self) -> f32 {
        self.card_height() + mix(GAP, CARD_GAP, self.share())
    }

    /// From a pin's card to that of the next in its row.
    fn pitch_across(&self) -> f32 {
        self.left_side(self.middle()).w + mix(GAP, CARD_GAP, self.share())
    }

    fn has_split(&self) -> bool {
        self.gap.w > 0.
    }

    /// The part of a card that's its own tab's, which with a split is the left.
    fn left_side(&self, card: Rect) -> Rect {
        let share = if self.has_split() { self.gap.x / self.size.0.max(1.) } else { 1. };
        Rect { w: card.w * share, ..card }
    }

    /// And the part that's the split's right page's.
    fn right_side(&self, card: Rect) -> Rect {
        let from = card.w * self.gap.right() / self.size.0.max(1.);
        Rect { x: card.x + from, w: card.w - from, ..card }
    }

    fn rolls_or_slides(&self) -> bool {
        self.roll.is_moving() || self.slide.is_moving()
    }

    fn card_height(&self) -> f32 {
        mix(self.size.1, self.card_rect().h, self.share())
    }

    /// Where the card that it's at ends up, as far back as it is.
    fn middle(&self) -> Rect {
        let (share, card) = (self.share(), self.card_rect());
        // All of it by the one share, or it would sway as it shrinks.
        let (x, w) = (mix(0., card.x, share), mix(self.size.0, card.w, share));
        Rect { x, y: mix(0., card.y, share), w, h: self.card_height() }
    }

    /// Where the card that many after the one it's at is, but for how far the pins are across.
    fn slot(&self, places: f32) -> Rect {
        let middle = self.middle();
        let rolls = match self.rolls {
            Some(true) => places >= 0.,
            Some(false) => places <= 0.,
            None => true,
        };
        let roll = if rolls { self.roll.sample(self.now).0 } else { 0. };
        // The way that's left shrinks with what it's on.
        Rect { y: middle.y + places * self.pitch() + roll, ..middle }
    }

    /// The cards in sight. The pins go across together, over a list that stays.
    fn seen(&self) -> Vec<Seen<'_>> {
        if self.presence() == 0. {
            return vec![];
        }
        let place = |index: usize, at: usize| index as i32 - at as i32;
        let left = self.left.as_ref().map(|(card, place)| (card, *place));
        let is_taken = |card: &Card, place: i32| {
            left.is_some_and(|(left, taken)| taken == place || left.item == card.item)
        };
        let cards = self.cards.iter().enumerate();
        let cards = cards.map(|(index, card)| (card, place(index, self.at)));
        let cards = cards.filter(|(card, place)| !is_taken(card, *place)).chain(left);
        let aside = self.aside.iter().flat_map(|aside| {
            let pins = aside.pins.iter().enumerate();
            pins.map(|(index, card)| (card, place(index, aside.at), aside.across))
        });
        let (slid, pitch) = (self.slide.sample(self.now).0, self.pitch_across());
        let seen = |(card, place, across): (_, i32, f32)| {
            let slot = self.slot(place as f32);
            let slid = if Card::is_pin(card) { slid } else { 0. };
            let rect = Rect { x: slot.x + across * pitch + slid, ..slot };
            Seen { card, is_shown: place == 0 && across == 0., rect }
        };
        let (w, h) = self.size;
        let is_seen = |Seen { rect, .. }: &Seen| {
            rect.bottom() > 0. && rect.y < h && rect.right() > 0. && rect.x < w
        };
        cards
            .map(|(card, place)| (card, place, 0.))
            .chain(aside)
            .map(seen)
            .filter(is_seen)
            .collect()
    }

    /// How far a card is from the middle, in cards.
    fn away(&self, rect: Rect) -> f32 {
        let middle = self.middle();
        let down = (rect.y - middle.y) / self.pitch();
        down.abs().max(((rect.x - middle.x) / self.pitch_across()).abs())
    }

    /// Whether the card is going across under a split's right page. Pages are over what's behind
    /// them, but not in any order themselves, so it's a picture for as long as that takes.
    fn goes_under(&self, card: &Card) -> bool {
        self.has_split() && card.is_pin() && self.slide.is_moving()
    }

    /// How much of a card there shows. Going across, it's gone by the time that it would be all
    /// under the sidebar, which it would show through, or past a split's right page.
    pub fn opacity(&self, rect: Rect) -> f32 {
        let left = (self.middle().x - rect.x) / self.pitch_across();
        let under = if self.has_split() { left.abs() } else { left };
        (1. - smooth(0., GONE, under)) * self.presence()
    }

    fn radius(&self) -> f32 {
        RADIUS * (self.share() * 12.).min(1.)
    }

    /// Where the browser puts all that the window shows of the active tab, and of the one that the
    /// user rests on, if they're in sight, but for a split's right page.
    pub fn places(&self) -> Option<[Option<Placed>; 2]> {
        if !self.is_shown() {
            return None;
        }
        let seen = self.seen();
        let placed = |seen: &Seen| Placed { rect: seen.rect, radius: self.radius() };
        let seen = || seen.iter().filter(|seen| !self.goes_under(seen.card));
        let of = |tab: Option<i32>| seen().find(|seen| seen.card.tab == tab).map(placed);
        // Landing, it's what was picked, which may only be open now.
        let active = match self.is_back {
            true => self.active.and_then(|active| of(Some(active))),
            false => seen().find(|seen| seen.is_shown).map(placed),
        };
        // The page that was asked for may be of the card it left, which is seen going.
        let landed = self.cards.get(self.at).filter(|_| !self.is_back).and_then(|card| card.tab);
        let shown = if self.is_back { self.active } else { landed };
        let asked = self.asked.filter(|tab| Some(*tab) != shown);
        Some([active, asked.and_then(|tab| of(Some(tab)))])
    }

    /// And where all of the window would be for a split's right page to be where that goes, which is
    /// beside whichever card it's at.
    pub fn split_place(&self) -> Option<Placed> {
        let is_there = self.is_shown() && self.has_split();
        is_there.then(|| Placed { rect: self.middle(), radius: self.radius() })
    }

    /// Where what's on the active tab's page goes, and how much smaller than it is.
    pub fn page_place(&self) -> Option<(Rect, f32)> {
        self.side_place(self.is_right_active)
    }

    /// The same for what's on the split's other page.
    pub fn beside_place(&self) -> Option<(Rect, f32)> {
        self.side_place(!self.is_right_active)
    }

    fn side_place(&self, is_right: bool) -> Option<(Rect, f32)> {
        let placed = match self.split_place().filter(|_| is_right) {
            Some(placed) => placed,
            None => self.places()?[0]?,
        };
        Some((placed.rect, placed.rect.w / self.size.0.max(1.)))
    }

    /// And how much of it shows.
    pub fn page_opacity(&self) -> f32 {
        self.opacity_at(self.page_place())
    }

    pub fn beside_opacity(&self) -> f32 {
        self.opacity_at(self.beside_place())
    }

    fn opacity_at(&self, place: Option<(Rect, f32)>) -> f32 {
        match place {
            Some((rect, _)) => self.opacity(rect),
            None if self.is_shown() => 0.,
            None => 1.,
        }
    }

    /// How dark that is, away from the middle.
    pub fn page_dimming(&self) -> f32 {
        self.page_place().map_or(0., |(rect, _)| self.dimming(self.away(rect)))
    }

    fn dimming(&self, away: f32) -> f32 {
        DIMMING * away.min(1.) * smooth(0., 0.5, self.share())
    }

    /// Whether the browser has the card's page, and it can be seen.
    fn is_live(&self, card: &Card, is_shown: bool) -> bool {
        if self.goes_under(card) {
            return false;
        }
        if !self.is_back && is_shown {
            return self.cover.is_none();
        }
        let is_active = self.is_back && card.tab == self.active;
        card.tab.is_some() && (is_active || self.is_drawn_as_asked(card.tab))
    }
}

/// The list's, and before them the pins, as those come before all the tabs: one that's shown, or
/// else the one that's over the list, with those over and under it. And which of them `shown` is.
fn cards_of(tabs: &Tabs, shown: Option<&Item>) -> (Vec<Card>, usize) {
    let rows = tabs.rows();
    let mut cards: Vec<Card> = rows.iter().map(Card::of).collect();
    let is_listed = cards.iter().any(|card| Some(&card.item) == shown);
    let pin = shown.and_then(|item| tabs.pin_at(item));
    let over = match pin.or_else(|| tabs.pin_over_list().filter(|_| is_listed)) {
        Some(pin) => tabs.pins_in_column(pin),
        None if is_listed => vec![],
        None => shown.cloned().into_iter().collect(),
    };
    let over: Vec<Card> =
        over.iter().filter_map(|item| tabs.row_of(item)).map(|row| Card::of(&row)).collect();
    cards.splice(0..0, over);
    let at = cards.iter().position(|card| Some(&card.item) == shown).unwrap_or(0);
    (cards, at)
}

/// The cards, for the browser: pictures of those whose pages it doesn't show, and what's over those
/// that it does.
pub fn sheets(back: &Back) -> Vec<Sheet> {
    if !back.is_shown() {
        return vec![];
    }
    let share = back.share();
    let dropped = back.dropped.as_ref().map(|Dropped { card, from, since }| {
        let gone = ((back.now - since) / DROP).clamp(0., 1.) as f32;
        let gone = 1. - (1. - gone) * (1. - gone);
        let from = back.left_side(*from);
        let (w, h) = (from.w * mix(1., DROPPED, gone), from.h * mix(1., DROPPED, gone));
        let rect = Rect { x: from.x + (from.w - w) / 2., y: from.y + (from.h - h) / 2., w, h };
        Sheet {
            tab: card.tab,
            opacity: (1. - gone) * back.presence(),
            picture: 1.,
            dimming: DIMMING * gone,
            is_behind: true,
            ..Sheet::new(format!("dropped-{}", key(&card.item)), Placed { rect, radius: RADIUS })
        }
    });
    let cards = back.seen().into_iter().map(|Seen { card, is_shown, rect }| {
        let is_behind = back.goes_under(card);
        let uncovered = match back.cover.and_then(|cover| cover.drawn) {
            Some(drawn) if is_shown && !is_behind => {
                ((back.now - drawn) / UNCOVER).clamp(0., 1.) as f32
            }
            _ => 0.,
        };
        Sheet {
            tab: card.tab,
            picture: if back.is_live(card, is_shown) { 0. } else { 1. - uncovered },
            dimming: back.dimming(back.away(rect)),
            edge: EDGE * share,
            opacity: back.opacity(rect),
            is_behind,
            ..Sheet::new(
                key(&card.item),
                Placed { rect: back.left_side(rect), radius: back.radius() },
            )
        }
    });
    let right = back.split_place().filter(|_| back.presence() > 0.).map(|placed| Sheet {
        edge: EDGE * share,
        opacity: back.presence(),
        ..Sheet::new("split", Placed { rect: back.right_side(placed.rect), ..placed })
    });
    dropped.into_iter().chain(cards).chain(right).collect()
}

/// What the pointer has of the cards, over what closes the tabs: each goes to its page, and a
/// split's right one to that of the card it's beside. They're where the cards are going, as the UI
/// doesn't draw again while those roll.
pub fn targets(back: &Back) -> Vec<El> {
    if !back.is_back || !back.has_card() {
        return vec![];
    }
    let (card, pitch) = (back.card_rect(), back.card_rect().h + CARD_GAP);
    let near = back.at.saturating_sub(1)..(back.at + 2).min(back.cards.len());
    near.map(|index| {
        let (it, places) = (&back.cards[index], index as f32 - back.at as f32);
        let item = it.item.clone();
        let rect = if index == back.at { card } else { back.left_side(card) };
        place(el(), Rect { y: card.y + places * pitch, ..rect })
            .key(format!("target-{}", key(&it.item)))
            .label(it.title.as_str())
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
