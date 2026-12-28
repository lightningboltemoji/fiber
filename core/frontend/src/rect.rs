#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn inset(self, across: f32, down: f32) -> Self {
        let (w, h) = (self.w - 2. * across, self.h - 2. * down);
        Self { x: self.x + across, y: self.y + down, w, h }
    }

    /// `share` of the way from it to `other`.
    pub fn mix(self, other: Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Self {
            x: mix(self.x, other.x),
            y: mix(self.y, other.y),
            w: mix(self.w, other.w),
            h: mix(self.h, other.h),
        }
    }

    pub fn contains(self, (x, y): (f32, f32)) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    pub fn intersects(self, other: Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// How far its nearest point is from `(x, y)`.
    pub fn distance(self, x: f32, y: f32) -> f32 {
        let across = (self.x - x).max(x - self.right()).max(0.);
        across.hypot((self.y - y).max(y - self.bottom()).max(0.))
    }
}
