//! A swipe between pages. The one it goes to is a picture, until it shows itself; the browser has
//! the one it leaves, and moves that to where this says.

use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use rune::{
    El, GpuBudget, Image, ImageCache, ImageLimits, Pixels, Spring, SurfaceFit, Transition, el,
};

use crate::{
    rect::Rect,
    style::{place, rgba},
};

/// How far what's underneath moves over the whole swipe, of the page's width.
const PARALLAX: f32 = 0.05;
/// How dark it is while it's the most covered.
const DIM: f32 = 0.15;
const SHADOW: f32 = 0.22;
const SHADOW_BLUR: f32 = 28.;
/// Let go, it lands if it would coast past halfway in this long.
const COAST: f64 = 0.25;
/// How far back the fingers' speed is measured from, and the least that's measured over.
const SPEED_WINDOW: f64 = 0.08;
const LEAST_TIME: f64 = 0.008;
/// Of the critically damped spring that carries it on from there.
const STIFFNESS: f64 = 22.;
const FADE: f64 = 0.18;
/// Rune would otherwise keep 96 MB on the GPU, and drop what isn't drawn for more. There are only
/// ever three pages, the ones before and after and the one that's shown, so this is for three that
/// fill a 6K display.
const GPU_BUDGET: GpuBudget = GpuBudget { resident: 256 << 20, volatile: 0 };

/// What a page looks like, which its strips are JPEGs of from its top down.
pub struct Look<'a> {
    pub strips: Vec<&'a [u8]>,
    /// Of each but the last, and of all of them, in pixels.
    pub strip_height: u32,
    pub pixel_height: u32,
    pub blur: Option<Pixels>,
    /// The page's, in points.
    pub size: (f32, f32),
}

#[derive(Clone)]
struct Page {
    blur: Option<Pixels>,
    /// With where each is, down the page and how high, in points. One that isn't on the GPU yet
    /// draws nothing.
    strips: Vec<(Image, f32, f32)>,
    size: (f32, f32),
}

impl Page {
    fn new(look: Look, images: &ImageCache) -> Self {
        // It's drawn at its own size, and there are no pixels to read back.
        let limits = ImageLimits::new().with_mips(false).with_gpu_only(true);
        let Look { strip_height, pixel_height, blur, size, .. } = look;
        let scale = size.1 / pixel_height.max(1) as f32;
        let strip = |(top, jpeg): (u32, &[u8])| {
            let height = strip_height.min(pixel_height.saturating_sub(top));
            let image = images.load_with_limits(jpeg, limits);
            image.warm();
            (image, top as f32 * scale, height as f32 * scale)
        };
        let tops = (0..).step_by(strip_height.max(1) as usize);
        let strips = tops.zip(look.strips).map(strip).collect();
        Self { blur, strips, size }
    }

    fn view(&self) -> El {
        let (width, height) = self.size;
        let at = |top, height| el().absolute(0., top).size(width, height);
        let blur = self.blur.iter().map(|blur| at(0., height).pixels_fit(blur, SurfaceFit::Fill));
        let strips = self.strips.iter().map(|(image, top, height)| {
            at(*top, *height).pixels_fit(image.pixels(), SurfaceFit::Fill)
        });
        at(0., height).children(blur).children(strips)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Held,
    LetGo {
        at: f64,
        from: f64,
        speed: f64,
        lands: bool,
    },
    /// The picture's over the page it went to, which is still coming.
    Landed,
    Fading {
        since: f64,
    },
}

struct Swiping {
    back: bool,
    page: Option<Page>,
    phase: Phase,
    /// How far along it is, from 0 to 1.
    progress: f64,
}

impl Swiping {
    /// How far along `right` is, the way it's going.
    fn along(&self, right: f32) -> f64 {
        f64::from(if self.back { right } else { -right })
    }
}

pub struct Swipe {
    pub now: f64,
    /// Called on other threads, once there's more to draw: see `receive`.
    pub wake: Arc<dyn Fn() + Send + Sync>,
    has_more: Arc<AtomicBool>,
    images: Option<ImageCache>,
    before: Option<Page>,
    after: Option<Page>,
    /// Whether one landed, once it stops moving.
    pub events: VecDeque<bool>,
    swiping: Option<Swiping>,
    /// When the fingers moved lately, and how far right.
    lately: Vec<(f64, f32)>,
    /// How fast they moved right as they lifted, until they're back.
    lifted: Option<f32>,
}

impl Default for Swipe {
    fn default() -> Self {
        Self {
            now: 0.,
            wake: Arc::new(|| ()),
            has_more: Arc::default(),
            images: None,
            before: None,
            after: None,
            events: VecDeque::new(),
            swiping: None,
            lately: vec![],
            lifted: None,
        }
    }
}

impl Swipe {
    /// Of the pages that a swipe could go to next, which are then made ready to be drawn.
    pub fn set_pages(&mut self, before: Option<Look>, after: Option<Look>) {
        let images = self.images.get_or_insert_with(|| {
            ImageCache::set_gpu_budget(Some(GPU_BUDGET));
            let (wake, has_more) = (self.wake.clone(), self.has_more.clone());
            ImageCache::new(Arc::new(move || {
                has_more.store(true, Ordering::Release);
                wake();
            }))
        });
        let page = |look: Option<Look>| look.map(|look| Page::new(look, images));
        (self.before, self.after) = (page(before), page(after));
        // It began before there was one.
        let next = self.held().filter(|swiping| swiping.page.is_none()).map(|swiping| swiping.back);
        if let Some(back) = next {
            let page = if back { &self.before } else { &self.after }.clone();
            self.held().expect("it's held").page = page;
        }
    }

    /// Whether more of what's shown can be drawn than when this was last asked.
    pub fn receive(&mut self) -> bool {
        self.has_more.swap(false, Ordering::Acquire) && self.is_shown()
    }

    /// Returns whether the fingers are still there. The page may take longer to say that it has no
    /// use for them.
    pub fn begin(&mut self, back: bool) -> bool {
        let page = if back { &self.before } else { &self.after }.clone();
        self.swiping = Some(Swiping { back, page, phase: Phase::Held, progress: 0. });
        if let Some(speed) = self.lifted {
            self.let_go(speed);
        }
        self.lifted.is_none()
    }

    fn held(&mut self) -> Option<&mut Swiping> {
        self.swiping.as_mut().filter(|swiping| swiping.phase == Phase::Held)
    }

    /// Right, in widths of the page, whether or not that's a swipe. Returns whether it is.
    pub fn move_by(&mut self, by: f32) -> bool {
        if self.lifted.take().is_some() {
            self.lately.clear();
        }
        self.forget();
        self.lately.push((self.now, by));
        let Some(swiping) = self.held() else {
            return false;
        };
        swiping.progress = (swiping.progress + swiping.along(by)).clamp(0., 1.);
        true
    }

    fn forget(&mut self) {
        let now = self.now;
        self.lately.retain(|(at, _)| now - at <= SPEED_WINDOW);
    }

    /// Returns whether they had a swipe.
    pub fn lift(&mut self) -> bool {
        self.forget();
        let moved: f32 = self.lately.iter().map(|(_, by)| by).sum();
        let since = self.lately.first().map_or(0., |(at, _)| self.now - at);
        let speed = moved / since.max(LEAST_TIME) as f32;
        self.lifted = Some(speed);
        self.let_go(speed)
    }

    fn let_go(&mut self, speed: f32) -> bool {
        let at = self.now;
        let Some(swiping) = self.held() else {
            return false;
        };
        let (from, speed) = (swiping.progress, swiping.along(speed));
        let lands = from + speed * COAST > 0.5;
        swiping.phase = Phase::LetGo { at, from, speed, lands };
        true
    }

    /// The page it went to shows. One that hasn't landed goes at once.
    pub fn end(&mut self) {
        match &mut self.swiping {
            Some(swiping) if swiping.phase == Phase::Landed => {
                swiping.phase = Phase::Fading { since: self.now };
            }
            _ => self.swiping = None,
        }
    }

    pub fn is_shown(&self) -> bool {
        self.swiping.is_some()
    }

    pub fn is_moving(&self) -> bool {
        let moves = |phase| matches!(phase, Phase::LetGo { .. } | Phase::Fading { .. });
        self.swiping.as_ref().is_some_and(|swiping| moves(swiping.phase))
    }

    pub fn step(&mut self) {
        let Some(swiping) = &mut self.swiping else {
            return;
        };
        match swiping.phase {
            Phase::LetGo { at, from, speed, lands } => {
                let target = f64::from(u8::from(lands));
                let (t, off) = (self.now - at, from - target);
                let left = (off + (speed + STIFFNESS * off) * t) * (-STIFFNESS * t).exp();
                if left * off > 0. && left.abs() >= 0.001 {
                    swiping.progress = (target + left).clamp(0., 1.);
                    return;
                }
                swiping.progress = target;
                swiping.phase = Phase::Landed;
                self.events.push_back(lands);
                if !lands {
                    self.swiping = None;
                }
            }
            Phase::Fading { since } if self.now - since >= FADE => self.swiping = None,
            _ => {}
        }
    }

    /// How far right of its place the page is, in `width`s of its own.
    pub fn offset(&self) -> f32 {
        match &self.swiping {
            Some(Swiping { phase: Phase::Landed | Phase::Fading { .. }, .. }) | None => 0.,
            Some(swiping) if swiping.back => swiping.progress as f32,
            Some(swiping) => -PARALLAX * swiping.progress as f32,
        }
    }
}

/// To a whole point, where Chromium has the page draw, or what's behind that shows at its edge.
pub fn snapped(x: f32) -> f32 {
    x.round()
}

pub fn view(swipe: &Swipe, (page, radius): (Rect, f32)) -> Option<El> {
    let swiping = swipe.swiping.as_ref()?;
    let Rect { w, h, .. } = page;
    let progress = swiping.progress as f32;
    let picture = |x: f32| {
        // As the page was, at its size, though the window may have another now.
        let page = swiping.page.as_ref().map(Page::view);
        el().absolute(x, 0.).size(w, h).clip_rounded(0.).fill(rgba(0x1c1c20ff)).children(page)
    };
    let darkness =
        |alpha: f32| el().absolute(0., 0.).size(w, h).fill(rgba(0x000000ff).alpha(alpha));
    // Or it would fade in, and spring after the page, which the browser moves at once.
    let whole = place(el(), page)
        .key("swipe")
        .transition(Transition::none())
        .instant_changes()
        .motion(Spring::NONE)
        .clip_rounded(radius);
    if let Phase::Landed | Phase::Fading { .. } = swiping.phase {
        let faded = match swiping.phase {
            Phase::Fading { since } => ((swipe.now - since) / FADE) as f32,
            _ => 0.,
        };
        return Some(whole.opacity((1. - faded).clamp(0., 1.)).child(picture(0.)));
    }
    // The left of the one on top, whose shadow is on what it hasn't covered or has left.
    let edge = snapped(if swiping.back { progress * w } else { (1. - progress) * w });
    let shadow =
        el().absolute(edge, 0.).size(w, h).shadow(0., SHADOW_BLUR, rgba(0x000000ff).alpha(SHADOW));
    let beside = el().absolute(0., 0.).size(edge, h).clip_rounded(0.);
    Some(if swiping.back {
        let under = picture(-PARALLAX * w * (1. - progress));
        whole.child(beside.child(under).child(darkness(DIM * (1. - progress))).child(shadow))
    } else {
        whole.child(beside.child(darkness(DIM * progress)).child(shadow)).child(picture(edge))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f64 = 0.012;

    /// Moves along for each step of `path`, and lifts.
    fn fingers(swipe: &mut Swipe, path: &[f32]) {
        for by in path {
            swipe.now += STEP;
            swipe.move_by(-by);
        }
        swipe.now += STEP;
        swipe.lift();
    }

    /// Whether it lands, and how long that takes.
    fn settle(swipe: &mut Swipe) -> (bool, f64) {
        let start = swipe.now;
        while swipe.events.is_empty() {
            swipe.now += 0.001;
            swipe.step();
        }
        (swipe.events[0], swipe.now - start)
    }

    fn swipe(path: &[f32]) -> (bool, f64) {
        let mut swipe = Swipe::default();
        swipe.begin(false);
        fingers(&mut swipe, path);
        settle(&mut swipe)
    }

    /// Slowly to there, and still for a moment.
    fn held_at(progress: f32) -> Vec<f32> {
        [vec![progress / 40.; 40], vec![0.; 10]].concat()
    }

    #[test]
    fn lands_past_halfway_or_with_the_speed_for_it() {
        assert!(swipe(&held_at(0.6)).0 && !swipe(&held_at(0.4)).0);
        assert!(swipe(&[0.03; 5]).0 && !swipe(&[0.01; 5]).0);
        assert!(!swipe(&[held_at(0.7), vec![-0.04; 5]].concat()).0);
    }

    #[test]
    fn lands_though_the_fingers_are_gone_by_then() {
        for path in [[0.14; 2].as_slice(), &[0.05; 4]] {
            let mut swipe = Swipe::default();
            swipe.now = 5.;
            fingers(&mut swipe, path);
            swipe.now += 0.2;
            assert!(!swipe.begin(false), "they're gone");
            assert!(settle(&mut swipe).0, "{path:?}");
        }
        let mut swipe = Swipe::default();
        fingers(&mut swipe, &[0.14; 2]);
        swipe.move_by(0.01);
        assert!(swipe.begin(true), "they're back");
    }

    #[test]
    fn settles_soon() {
        for path in [held_at(0.6), held_at(0.1), vec![0.05; 5], vec![0.3; 2]] {
            let (_, took) = swipe(&path);
            assert!((0.01..0.6).contains(&took), "{path:?}: {took}");
        }
    }

    #[test]
    fn covers_the_page_until_it_shows() {
        let mut swipe = Swipe::default();
        swipe.begin(false);
        swipe.move_by(-1.);
        assert_eq!(swipe.offset(), -PARALLAX);
        swipe.now += 1.;
        swipe.lift();
        swipe.now += 1.;
        swipe.step();
        assert_eq!((swipe.events.pop_front(), swipe.offset()), (Some(true), 0.));
        assert!(swipe.is_shown() && !swipe.is_moving());
        swipe.end();
        assert!(swipe.is_moving());
        swipe.now += 2. * FADE;
        swipe.step();
        assert!(!swipe.is_shown());
    }
}
