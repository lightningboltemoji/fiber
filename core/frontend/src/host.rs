//! Runs the UI with no window: the embedder gives it input and textures to draw into.

use std::time::Instant;

use rune::{
    Env, GesturePhase, Gpu, Ime, Key, KeyEvent, Mods, PhysicalInput, Runtime, WheelEvent,
    render::{Instance, Offscreen, Renderer},
    wgpu,
};

use crate::{
    accessibility, bubbles,
    column::edge,
    find, menu, notice,
    omnibar::{self, PartsPlace, utf8_offset},
    page::{self, Page},
    palette, panel, passthrough,
    peek::{self, Frame},
    popup, profiles, prompt,
    rect::Rect,
    stand_in, style,
    tabs::{
        self, Item,
        extensions::{EXTENSIONS_KEY, EXTENSIONS_MENU_KEY, MENU_RADIUS},
        layout::{self, BEAD, CAPSULE, PANEL_RADIUS, PIN},
    },
    ui::{Along, Ui, view},
};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// What follows fingers on a touchpad moves this much of what the browser has them scroll. AppKit
/// has it as it should be. On Linux it's 12 times what they move, and this has it be 2.5 times that,
/// as GTK's apps scroll.
pub const FINGERS: f32 = if cfg!(target_os = "macos") { 1. } else { 2.5 / 12. };

/// Updates that come together, as Chrome's do, are worked out once.
const BURST: f64 = 0.004;

/// Black over the page.
pub struct Shade {
    pub rect: [f32; 4],
    pub radius: f32,
    /// How wide its edge is, as a shadow's.
    pub blur: f32,
    pub opacity: f32,
}

/// What came of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drawn {
    /// Everything is as it was.
    Same,
    /// Only the pages have moved, and the UI is as it was last drawn.
    Moved,
    Drew,
}

pub struct Host {
    pub rt: Runtime<Ui>,
    pub gpu: Gpu,
    renderer: Renderer,
    /// The time that everything goes by: of the frame that's being worked out, when it will show, as
    /// that's when it's seen. What happens before the next one happens then too.
    clock: f64,
    is_in_frame: bool,
    /// Of that, how far Rune has been brought.
    last: f64,
    /// Rune's count of what it has painted, as of the last frame, or none to draw it anyway.
    drawn: Option<u64>,
    scale: f32,
    /// Whether an update hasn't been worked out yet.
    stale: bool,
    /// Called once there's something to draw, after there wasn't.
    pub on_change: Box<dyn Fn()>,
    /// Called with `next_wake()` after anything that leaves nothing to draw.
    pub on_wait: Box<dyn Fn(Option<f64>)>,
    has_told: bool,
    /// What it draws that goes by where the pages are, and whether that has changed since.
    along: Along,
    is_behind: bool,
    /// Whether the pages have moved since the browser last put them where they are.
    has_moved: bool,
    /// Whether what's stale is only for the next frame to work out.
    waits: bool,
    /// What was painted before the pointer last moved.
    before_move: Vec<Instance>,
    dragging: bool,
    is_alt_held: bool,
    started: Instant,
    /// The keys and corner radii of the panels that were last drawn, which may be on their way out.
    glass: Vec<(String, f32)>,
}

impl Host {
    pub fn new(gpu: Gpu, size: (f32, f32), scale: f32) -> Self {
        let mut rt = Runtime::new(Ui::default(), view, size, Env::new(true, scale));
        rt.set_transparent(true);
        rt.on_key = Some(Ui::key);
        rt.state.tabs.set_size(size);
        rt.state.size = size;
        let renderer = Renderer::new(&gpu.device, FORMAT);
        let mut this = Self {
            rt,
            gpu,
            renderer,
            clock: 0.,
            is_in_frame: false,
            last: 0.,
            drawn: None,
            scale,
            stale: false,
            on_change: Box::new(|| ()),
            on_wait: Box::new(|_| ()),
            has_told: false,
            along: Along::default(),
            is_behind: false,
            has_moved: false,
            waits: false,
            before_move: vec![],
            dragging: false,
            is_alt_held: false,
            started: Instant::now(),
            glass: vec![],
        };
        this.step();
        this
    }

    pub fn has_lost_gpu(&self) -> bool {
        self.gpu.device.is_lost()
    }

    pub fn set_gpu(&mut self, gpu: Gpu) {
        self.renderer = Renderer::new(&gpu.device, FORMAT);
        self.rt.core_mut().invalidate_text_atlas();
        self.gpu = gpu;
        self.drawn = None;
    }

    pub fn set_accent(&mut self, rgb: u32) {
        if style::set_accent(rgb) {
            self.update(|_| ());
        }
    }

    /// Whether the user would rather that things didn't move.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        if self.rt.system_reduced_motion() != reduced {
            self.rt.set_system_reduced_motion(reduced);
            self.update(|ui| {
                (ui.profiles.still, ui.tabs.still) = (reduced, reduced);
                (ui.column.still, ui.back.still) = (reduced, reduced);
                ui.edge.still = reduced;
            });
        }
    }

    /// Brings the UI's clock up to now, so that what happens next starts now.
    fn advance(&mut self) {
        self.catch_up();
        self.set_clock();
        let dt = self.clock - std::mem::replace(&mut self.last, self.clock);
        let profiles = &mut self.rt.state.profiles;
        if profiles.is_shown() {
            profiles.step();
            self.rt.invalidate();
        }
        let passthrough = &mut self.rt.state.passthrough;
        let moves = passthrough.is_moving();
        passthrough.step();
        if moves {
            self.rt.invalidate();
        }
        if self.rt.state.swipe.is_moving() {
            self.rt.state.swipe.step();
            self.rt.invalidate();
        }
        self.move_along();
        if self.rt.state.tabs.reshapes {
            self.rt.state.tabs.step_carried();
            self.rt.invalidate();
        }
        self.rt.frame(dt);
    }

    /// Moves the pages on. Mostly nothing that the UI draws goes with them, or else that's behind.
    fn move_along(&mut self) {
        // It may end here, between two frames.
        self.has_moved |= self.moves_pages();
        let ui = &mut self.rt.state;
        ui.column.step();
        ui.back.move_on();
        let along = ui.along();
        if std::mem::replace(&mut self.along, along) != along {
            self.rt.invalidate();
            self.is_behind = true;
        }
    }

    fn moves_pages(&self) -> bool {
        self.rt.state.column.is_moving() || self.rt.state.back.is_moving()
    }

    /// Whether the pages are on their way without anything that the UI draws going with them.
    pub fn moves_apart(&self) -> bool {
        let ui = &self.rt.state;
        let moves = ui.back.is_shown() || ui.column.is_away();
        moves && !ui.along().is_on_page() && !ui.back.is_on_the_way()
    }

    /// Before each frame, whether there's anything to draw in it. Returns whether the pages move.
    pub fn move_pages(&mut self) -> bool {
        self.catch_up();
        if self.moves_pages() {
            self.set_clock();
            self.move_along();
        }
        std::mem::take(&mut self.has_moved)
    }

    /// `ahead` is how long it is, in seconds, until what's drawn next shows.
    pub fn begin_frame(&mut self, ahead: f64) {
        self.clock = self.clock.max(self.elapsed() + ahead);
        self.is_in_frame = true;
    }

    pub fn end_frame(&mut self) {
        self.is_in_frame = false;
    }

    fn elapsed(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn set_clock(&mut self) {
        if !self.is_in_frame {
            self.clock = self.clock.max(self.elapsed());
        }
        let now = self.clock;
        let ui = &mut self.rt.state;
        (ui.tabs.now, ui.page.now, ui.prompts.now) = (now, now, now);
        (ui.notices.now, ui.peek.now, ui.profiles.now) = (now, now, now);
        (ui.passthrough.now, ui.swipe.now) = (now, now);
        (ui.column.now, ui.back.now, ui.edge.now) = (now, now, now);
    }

    /// For what the user did, which it knows before it's worked out how that looks.
    pub fn events(&mut self) -> &mut Ui {
        if !self.waits {
            self.catch_up();
        }
        &mut self.rt.state
    }

    /// As the last updates have it, for what doesn't go by how that's laid out. The browser asks
    /// between one and the next, and it would be laid out for each.
    pub fn known(&mut self) -> &mut Ui {
        if self.stale {
            self.rt.state.settle();
        }
        &mut self.rt.state
    }

    /// Works out what the last updates come to, for what's read of the UI after them.
    pub fn catch_up(&mut self) {
        if self.stale {
            self.step();
        }
    }

    fn step(&mut self) {
        self.work_out();
        self.tell_if_changed();
    }

    fn work_out(&mut self) {
        self.waits = false;
        if self.rt.state.settle() | std::mem::take(&mut self.stale) {
            self.rt.invalidate();
        }
        self.rt.frame(0.);
        // Rune has only now told of what the pointer did.
        if self.rt.state.settle() {
            self.rt.invalidate();
            self.rt.frame(0.);
        }
        if self.rt.state.omnibar.finish_selecting() {
            self.rt.invalidate();
            self.rt.frame(0.);
        }
        self.rt.state.omnibar.tell_text();
        self.rt.state.find.tell_text();
        self.rt.state.menu.tell_closed();
        if self.rt.state.palette.search() {
            self.rt.invalidate();
            self.rt.frame(0.);
        }
        self.rt.state.tabs.measure();
        self.place_parts();
    }

    fn tell_if_changed(&mut self) {
        if self.is_drawn() && !self.moves_pages() && !self.has_moved {
            (self.on_wait)(self.next_wake(false));
        } else {
            self.tell_change();
        }
    }

    /// Whether what's painted is what was last drawn, and stays so.
    fn is_drawn(&self) -> bool {
        self.drawn == Some(self.rt.paint_count()) && !self.rt.animating()
    }

    fn tell_change(&mut self) {
        if !std::mem::replace(&mut self.has_told, true) {
            (self.on_change)();
        }
    }

    /// Finds where the omnibar's text is by its caret, which is only known once it's drawn.
    fn place_parts(&mut self) {
        let omnibar = &self.rt.state.omnibar;
        let find = || {
            let ([caret, ..], field) = (self.rt.ime_area()?, self.rect(omnibar::FIELD_KEY)?);
            let before = &omnibar.field.text[..omnibar.field.focus];
            Some(PartsPlace { text_x: caret - omnibar::text_width(before), field })
        };
        let place = (self.is_alt_held && omnibar.open).then(find).flatten();
        if self.rt.state.omnibar.parts != place {
            self.rt.state.omnibar.parts = place;
            self.rt.invalidate();
            self.rt.frame(0.);
        }
    }

    pub fn update(&mut self, update: impl FnOnce(&mut Ui)) {
        if !self.stale || self.elapsed() - self.last > BURST {
            self.advance();
        }
        update(&mut self.rt.state);
        self.stale = true;
        self.tell_change();
    }

    /// For what comes too often to draw unless `update` says it changes how the page's part looks.
    pub fn update_page(&mut self, update: impl FnOnce(&mut Page) -> bool) {
        self.set_clock();
        if update(&mut self.rt.state.page) {
            self.update(|_| ());
        } else {
            (self.on_wait)(self.next_wake(false));
        }
    }

    /// As it closes: the host sends no pointer while nothing's open.
    pub fn forget_pointer(&mut self) {
        self.dragging = false;
        self.rt.cancel_pointer();
        self.rt.pointer_leave();
        self.stale = true;
        self.tell_change();
    }

    pub fn set_size(&mut self, size: (f32, f32), scale: f32) {
        self.rt.set_viewport(size, scale);
        self.scale = scale;
        self.rt.state.tabs.set_size(size);
        if std::mem::replace(&mut self.rt.state.size, size) != size {
            // It was going by where the pages were.
            self.rt.state.column.stop();
        }
        self.rt.invalidate();
        self.step();
        self.drawn = None;
    }

    /// Whether there's anything new to draw.
    pub fn has_changed(&mut self) -> bool {
        self.catch_up();
        let Ui { profiles, passthrough, swipe, tabs, .. } = &self.rt.state;
        let moves =
            profiles.is_moving() || passthrough.is_moving() || swipe.is_moving() || tabs.reshapes;
        self.has_told = !self.is_drawn() || moves || self.is_behind;
        self.has_told
    }

    /// Draws into `target` if anything changed.
    pub fn frame(&mut self, target: &Offscreen) -> Drawn {
        let moves = self.move_pages();
        if self.has_changed() {
            self.draw(target);
            Drawn::Drew
        } else if moves {
            Drawn::Moved
        } else {
            Drawn::Same
        }
    }

    /// Works out the next frame, for `drawn_width` to be of that.
    pub fn prepare(&mut self) {
        self.advance();
    }

    /// How much of the window, from its left, there's anything drawn in. With the window back from
    /// its page that's only the list, and a layer as big as the window would be slow to show.
    pub fn drawn_width(&self) -> f32 {
        let ui = &self.rt.state;
        let narrow = layout::NARROW.min(ui.size.0);
        let is_seen = |it: &&Instance| it.fill[3] > 0. || it.border[3] > 0.;
        let reach = |it: &Instance| it.damage_quad_bounds().map_or(0., |(_, _, right, _)| right);
        let drawn = self.rt.instances().iter().filter(is_seen).map(reach).fold(0., f32::max);
        // What's scaled isn't where its bounds say.
        let is_scaled = ui.along().is_on_page();
        if is_scaled || drawn > narrow * self.scale { ui.size.0 } else { narrow }
    }

    pub fn draw(&mut self, target: &Offscreen) {
        self.advance();
        self.drawn = Some(self.rt.paint_count());
        self.is_behind = false;
        let Gpu { device, queue, .. } = &self.gpu;
        self.renderer.render_runtime_to_offscreen(device, queue, target, &mut self.rt);
    }

    pub fn wait(&self) {
        if let Err(error) = self.gpu.device.poll(wgpu::PollType::wait_indefinitely()) {
            eprintln!("fiber_ui: waiting for the GPU: {error:?}");
        }
    }

    /// Runs what's due. `next_wake` is when it next has to be called, if nothing else happens.
    pub fn tick(&mut self) {
        if self.rt.state.palette.receive() {
            self.update(|_| ());
        }
        if self.next_wake(false).is_none_or(|wait| wait > 0.) {
            return;
        }
        self.advance();
        self.rt.state.tabs.tick();
        self.rt.state.page.tick();
        self.rt.state.prompts.tick();
        self.rt.state.notices.tick();
        self.rt.state.peek.tick();
        self.rt.state.back.tick();
        self.rt.state.edge.tick();
        if let Some(((x, y), by)) = self.rt.state.tabs.scroll_for_drag() {
            let mut event = WheelEvent::default();
            (event.x, event.y, event.dy, event.precise) = (x, y, -by, true);
            self.rt.wheel_event(event);
            self.step();
            self.rt.state.tabs.drag_again();
        }
        self.rt.invalidate();
        self.step();
    }

    /// In seconds from now. While frames are drawn, Rune's own is theirs.
    pub fn next_wake(&self, drawing: bool) -> Option<f64> {
        let now = self.elapsed();
        let Ui { tabs, page, prompts, notices, peek, back, edge, .. } = &self.rt.state;
        let ours = [
            tabs.due(),
            tabs.scroll_due(),
            page.due(),
            prompts.due(),
            notices.due(),
            peek.due(),
            back.due(),
            edge.due(),
        ];
        let ours = ours.into_iter().flatten().min_by(f64::total_cmp).map(|due| due - now);
        let since_frame = now - self.last;
        let rune = self.rt.wake_deadline().filter(|_| !drawing);
        let rune = rune.map(|due| due - self.rt.clock() - since_frame);
        [ours, rune].into_iter().flatten().min_by(f64::total_cmp).map(|wait| wait.max(0.))
    }

    /// The panels the page is blurred under, as they were last drawn: each one's place, corner
    /// radius and opacity.
    pub fn glass(&mut self) -> Vec<([f32; 4], f32, f32)> {
        let tabs = &self.rt.state.tabs;
        let keys = tabs.pins.iter().map(|pin| (tabs::key(&Item::Pin(pin.id.clone())), PIN / 2.));
        let keys = keys.chain(tabs.bead.iter().map(|id| (tabs::bead_key(id), BEAD / 2.))).chain([
            (omnibar::KEY.into(), panel::CORNER_RADIUS),
            (palette::KEY.into(), panel::CORNER_RADIUS),
            (find::KEY.into(), find::RADIUS),
            (notice::AGAIN_KEY.into(), notice::RADIUS),
            ("tab-panel".into(), PANEL_RADIUS),
            ("address".into(), CAPSULE / 2.),
            (tabs::BAR_KEY.into(), CAPSULE / 2.),
            (tabs::BUTTON_KEY.into(), CAPSULE / 2.),
            (tabs::SPOT_KEY.into(), CAPSULE / 2.),
            (tabs::DOWNLOADS_KEY.into(), tabs::downloads_radius(tabs)),
            (EXTENSIONS_KEY.into(), CAPSULE / 2.),
            (EXTENSIONS_MENU_KEY.into(), MENU_RADIUS),
            (popup::KEY.into(), popup::RADIUS),
            (peek::CLOSE_KEY.into(), CAPSULE / 2.),
            (peek::EXPAND_KEY.into(), CAPSULE / 2.),
            (profiles::VEIL_KEY.into(), 0.),
            (passthrough::KEY.into(), passthrough::RADIUS),
        ]);
        let menus = self.rt.state.menu.panel_keys().map(|key| (key, menu::RADIUS));
        let status = page::STATUS_KEYS.map(|key| (key.into(), page::STATUS / 2.));
        let prompts = self.rt.state.prompts.panel_keys().map(|key| (key, prompt::RADIUS));
        let bubbles = self.rt.state.bubbles.glass_keys();
        let dragged =
            tabs::carried_look(tabs).map(|(_, radius)| (tabs::DRAGGED_KEY.into(), radius));
        let keys = keys.chain(menus).chain(status).chain(prompts).chain(bubbles).chain(dragged);
        for (key, radius) in keys {
            match self.glass.iter_mut().find(|(known, _)| *known == key) {
                Some(glass) => glass.1 = radius,
                None => self.glass.push((key, radius)),
            }
        }
        let rt = &self.rt;
        let drawn: Vec<_> =
            self.glass.iter().map(|(key, radius)| (rt.presented(key), *radius)).collect();
        let mut drawn_keys = drawn.iter().map(|(place, _)| place.is_some());
        self.glass.retain(|_| drawn_keys.next().unwrap_or(false));
        drawn
            .into_iter()
            .filter_map(|(place, radius)| {
                let (rect, opacity) = place?;
                Some((rect, radius.min(rect[3] / 2.), opacity))
            })
            .collect()
    }

    /// What darkens the page under native glass, as it was last drawn.
    pub fn shades(&self) -> Vec<Shade> {
        if !style::has_native_glass() {
            return vec![];
        }
        let shades = [
            (panel::DIMMING_KEY, 0., 0., panel::DIMMING),
            (tabs::POOL_KEY, tabs::POOL_RADIUS, tabs::POOL_BLUR, self.rt.state.tabs.pool_opacity()),
            (profiles::VEIL_KEY, 0., 0., profiles::DIMMING),
        ];
        let shades = shades.into_iter().filter_map(|(key, radius, blur, shade)| {
            let (rect, opacity) = self.rt.presented(key)?;
            Some(Shade { rect, radius, blur, opacity: shade * opacity })
        });
        shades.collect()
    }

    /// Where the page is blurred around the tabs' glass, as it was last drawn: a shade, but of blur.
    pub fn blur_pool(&self) -> Option<Shade> {
        let ([x, y, w, h], opacity) = self.rt.presented(tabs::POOL_KEY)?;
        let inset = tabs::BLUR_INSET;
        Some(Shade {
            rect: [x + inset, y + inset, w - 2. * inset, h - 2. * inset],
            radius: tabs::POOL_RADIUS - inset,
            blur: tabs::BLUR_EDGE,
            opacity,
        })
    }

    /// The peek's card, and the page behind it, as they were last drawn.
    pub fn peek_frame(&self) -> Option<Frame> {
        self.rt.state.peek.frame(|key| self.rt.presented(key))
    }

    /// Where the page of an extension's popup goes, as its glass was last drawn, and its opacity.
    pub fn popup_page(&self) -> Option<([f32; 4], f32)> {
        let ([x, y, w, h], opacity) = self.rt.presented(popup::KEY)?;
        let rim = popup::RIM;
        Some(([x + rim, y + rim, w - 2. * rim, h - 2. * rim], opacity))
    }

    /// Where the page of an extension's window goes, and its opacity, or 0 while its panel isn't
    /// drawn.
    pub fn extension_page(&self, id: i32) -> Option<(Rect, f32)> {
        let opacity = self.rt.presented(&bubbles::panel_key(id)).map_or(0., |(_, opacity)| opacity);
        let ui = &self.rt.state;
        let (over, page) = (ui.over_page(), ui.bubbles.page(id)?);
        Some((Rect { x: over.x + page.x, y: over.y + page.y, ..page }, opacity))
    }

    pub fn rect(&self, key: &str) -> Option<[f32; 4]> {
        self.rt.presented(key).map(|(rect, _)| rect)
    }

    fn is_over(&self, key: &str, x: f32, y: f32) -> bool {
        self.rect(key).is_some_and(|[left, top, width, height]| {
            (left..left + width).contains(&x) && (top..top + height).contains(&y)
        })
    }

    /// Of a page opened behind this one.
    fn is_over_edge(&self, x: f32, y: f32) -> bool {
        let tabs = &self.rt.state.tabs.tabs;
        tabs.iter().any(|tab| self.is_over(&edge::edge_key(tab.id), x, y))
    }

    fn over_panel(&self, x: f32, y: f32) -> bool {
        let Ui { omnibar, palette, tabs, profiles, prompts, menu, peek, bubbles, .. } =
            &self.rt.state;
        let is_over_prompt =
            || prompts.shown().is_some_and(|id| self.is_over(&prompt::key(id), x, y));
        // The page under any of these gets no clicks.
        omnibar.open
            || palette.open
            || profiles.open
            || tabs.open
            || menu.is_open()
            || peek.is_around((x, y))
            || [find::KEY, stand_in::KEY, popup::KEY, passthrough::KEY]
                .iter()
                .any(|key| self.is_over(key, x, y))
            || self.is_over_edge(x, y)
            || is_over_prompt()
            || bubbles.glass_keys().any(|(key, _)| self.is_over(&key, x, y))
    }

    /// Whether the key was the UI's.
    pub fn key(&mut self, key: Key, mods: Mods) -> bool {
        // Rune's text field has more of them, such as Ctrl+W, which are the browser's.
        let edits = !matches!(key, Key::Command(c) if !matches!(c, 'a' | 'y' | 'z'));
        let Ui { tabs, profiles, .. } = &self.rt.state;
        if (!tabs.open || tabs.naming.is_some()) && !edits {
            return tabs.open || profiles.open;
        }
        if mods.alt && matches!(key, Key::Text(_)) {
            // For a character the keyboard has there, or the browser's.
            let omnibar = &self.rt.state.omnibar;
            if !(self.rt.state.tabs.open || omnibar.open && omnibar.has_numbered_parts()) {
                return false;
            }
        }
        let event = KeyEvent { key, mods };
        if self.rt.state.steps(&event) {
            // Worked out in the middle of a frame, it would hold up the next one, which has to be
            // there soon after the display asks for it.
            self.set_clock();
            self.rt.update(|ui, tx| {
                ui.key(&event, tx);
            });
            (self.stale, self.waits) = (true, true);
            self.tell_change();
            return true;
        }
        self.advance();
        self.rt.state.passed = false;
        self.rt.key(event);
        self.step();
        !self.rt.state.passed
    }

    pub fn set_alt(&mut self, held: bool) {
        self.is_alt_held = held;
        self.update(|ui| ui.tabs.set_alt(held));
    }

    /// In points, `dy` down the list for negative. Fingers have a beginning and an end, which
    /// the list coasts from; a wheel doesn't.
    pub fn scroll(&mut self, x: f32, y: f32, (_, dy): (f32, f32), phase: Option<GesturePhase>) {
        self.advance();
        if let Some(phase) = phase
            && self.is_over_edge(x, y)
        {
            self.rt.state.edge.scroll(dy, phase);
            self.rt.invalidate();
            self.step();
            return;
        }
        if self.is_over(tabs::BAR_KEY, x, y) {
            self.rt.state.tabs.scroll_bar(-dy);
            self.rt.invalidate();
            self.step();
            return;
        }
        if self.rt.state.back.has_cards_at(x) {
            if phase == Some(GesturePhase::Began) {
                self.rt.state.tabs.stop_cards();
            }
            let down = if phase.is_some() { -dy * FINGERS } else { -dy };
            self.rt.state.tabs.scroll_cards(down, phase.is_none());
            self.rt.invalidate();
            self.step();
            return;
        }
        let mut event = WheelEvent::default();
        (event.x, event.y, event.dy) = (x, y, dy);
        event.phase = phase.unwrap_or_default();
        (event.precise, event.notch) = (phase.is_some(), phase.is_none());
        self.rt.wheel_event(event);
        self.step();
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> bool {
        self.advance();
        let was_drawn = self.is_drawn();
        let commits = self.rt.core().stats.commits;
        self.before_move.clear();
        self.before_move.extend_from_slice(self.rt.instances());
        self.rt.pointer_move(x, y);
        self.work_out();
        // Rune paints again for any move over what follows the pointer, mostly to the same end.
        let is_same = was_drawn
            && commits == self.rt.core().stats.commits
            && bytemuck::cast_slice::<_, u8>(&self.before_move)
                == bytemuck::cast_slice::<_, u8>(self.rt.instances());
        if is_same && !self.rt.animating() {
            self.drawn = Some(self.rt.paint_count());
        }
        self.tell_if_changed();
        self.dragging || self.over_panel(x, y)
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> bool {
        self.press(x, y, false)
    }

    pub fn press(&mut self, x: f32, y: f32, shift: bool) -> bool {
        self.catch_up();
        let used = self.over_panel(x, y);
        if used {
            self.dragging = true;
            self.advance();
            self.leave_field(x, y);
            let selects = self.is_alt_held && self.is_over(omnibar::FIELD_KEY, x, y);
            if !selects || !self.rt.state.omnibar.select_part_at(x, shift) {
                // Which extends a field's selection.
                let held = |shift| PhysicalInput::Modifiers(Mods { shift, ..Mods::NONE });
                self.rt.physical_input(held(shift));
                self.rt.pointer_down(x, y);
                self.rt.physical_input(held(false));
            }
            self.rt.invalidate();
            self.step();
        }
        used
    }

    /// A press anywhere else keeps the name typed for a shelf.
    fn leave_field(&mut self, x: f32, y: f32) {
        if !self.is_over(tabs::FIELD_KEY, x, y) {
            self.rt.state.tabs.end_naming(true);
        }
    }

    /// Whether the field there has the keyboard, if there's a field, and one whose text can be
    /// taken.
    fn field_at(&self, x: f32, y: f32) -> Option<bool> {
        let ui = &self.rt.state;
        if ui.menu.is_open() {
            return None;
        }
        let typed_in = match ui.typed_in() {
            _ if ui.omnibar.open => Some(omnibar::FIELD_KEY.to_owned()),
            _ if ui.palette.open => Some(palette::FIELD_KEY.to_owned()),
            _ if ui.profiles.is_naming() => Some(profiles::NAME_KEY.to_owned()),
            _ if ui.tabs.open => ui.tabs.naming.as_ref().map(|_| tabs::FIELD_KEY.to_owned()),
            Some(_) if ui.finds() => Some(find::FIELD_KEY.to_owned()),
            _ => ui.prompts.field_key(),
        };
        let is_over = |key: &str| self.is_over(key, x, y);
        match typed_in {
            Some(key) if is_over(&key) => Some(true),
            _ if !ui.tabs.open && is_over(find::FIELD_KEY) => Some(false),
            _ => None,
        }
    }

    /// A press of the right button, or its release.
    pub fn right_button(&mut self, down: bool, x: f32, y: f32) -> bool {
        self.catch_up();
        let Ui { tabs, menu, .. } = &self.rt.state;
        if menu.is_open() && !tabs.open && !menu.panel_keys().any(|key| self.is_over(&key, x, y)) {
            // The page opens another there.
            self.update(|ui| ui.menu.close());
            return false;
        }
        let used = self.over_panel(x, y);
        if used {
            self.advance();
            if down && let Some(is_typed_in) = self.field_at(x, y) {
                if !is_typed_in {
                    self.rt.pointer_down(x, y);
                    self.rt.pointer_up(x, y);
                    self.step();
                }
                self.rt.state.show_field_menu((x, y));
                self.rt.invalidate();
            } else if down {
                self.leave_field(x, y);
                self.rt.secondary_down(x, y);
            } else {
                self.rt.secondary_up(x, y);
            }
            self.step();
        }
        used
    }

    pub fn pointer_up(&mut self, x: f32, y: f32) -> bool {
        let used = std::mem::take(&mut self.dragging);
        if used {
            self.advance();
            self.rt.pointer_up(x, y);
            self.step();
        }
        used
    }

    /// The browser's, at a press of the right button on the page.
    pub fn show_menu(&mut self, (x, y): (f32, f32), entries: Vec<menu::Entry>) {
        self.catch_up();
        // Rune only hears of presses on the UI, and after one of a key it would have the first
        // item selected already.
        if !self.over_panel(x, y) {
            self.rt.pointer_down(x, y);
            self.rt.pointer_up(x, y);
        }
        self.update(|ui| ui.menu.show_browsers((x, y), entries));
    }

    /// On a touchpad, as far as Chromium has them scroll.
    pub fn fingers_moved(&mut self, x: f32) {
        self.set_clock();
        let ui = &mut self.rt.state;
        if ui.swipe.move_by(x * FINGERS / ui.page.place().0.w.max(1.)) {
            self.update(|_| ());
        }
    }

    pub fn fingers_lifted(&mut self) {
        self.set_clock();
        if self.rt.state.swipe.lift() {
            self.update(|_| ());
        }
    }

    /// What screen readers are told.
    pub fn accessibility(&self) -> Vec<accessibility::Node> {
        accessibility::nodes(&self.rt.accessibility_tree())
    }

    /// `selection` is in UTF-16 units of `text`.
    pub fn compose(&mut self, text: &str, selection: (usize, usize)) {
        self.catch_up();
        let at = |utf16| utf8_offset(text, utf16);
        let selection = (at(selection.0), at(selection.1));
        self.rt.ime(Ime::Preedit(text.into(), Some(selection), vec![]));
        self.step();
    }

    pub fn commit(&mut self, text: &str) {
        self.catch_up();
        let Ui { prompts, profiles, .. } = &self.rt.state;
        if prompts.is_typing_password() || (profiles.open && !profiles.is_naming()) {
            // Rune's password fields only take keys, as does what has no field.
            self.key(Key::Text(text.into()), Mods::NONE);
            return;
        }
        self.rt.ime(Ime::Commit(text.into()));
        self.step();
    }
}
