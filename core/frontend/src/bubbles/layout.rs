//! Where extension windows' bubbles go, and the panels beside them.

use crate::rect::Rect;

pub const DIAMETER: f32 = 44.;
const RADIUS: f32 = DIAMETER / 2.;
/// How far the close button's end of the open capsule is past the icon's.
pub const CLOSE_OFFSET: f32 = 32.;
/// Of bubbles and panels, from the window's edges.
pub const MARGIN: f32 = 16.;
/// Of a new bubble, below where the find bar goes.
const FIRST_TOP: f32 = 64.;
const SPACING: f32 = 12.;

type Point = (f32, f32);

fn circle((x, y): Point) -> Rect {
    Rect { x: x - RADIUS, y: y - RADIUS, w: DIAMETER, h: DIAMETER }
}

/// Where a bubble is, by how far it is from the window's nearest edges, so that it keeps to them as
/// the window resizes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Anchor {
    from_right: bool,
    from_bottom: bool,
    x: f32,
    y: f32,
}

impl Anchor {
    pub fn new((x, y): Point, (width, height): Point) -> Self {
        let (from_right, from_bottom) = (x > width / 2., y > height / 2.);
        Self {
            from_right,
            from_bottom,
            x: if from_right { width - x } else { x },
            y: if from_bottom { height - y } else { y },
        }
    }

    /// Within the window.
    pub fn center(self, (width, height): Point) -> Point {
        let x = if self.from_right { width - self.x } else { self.x };
        let y = if self.from_bottom { height - self.y } else { self.y };
        let inset = MARGIN + RADIUS;
        (x.min(width - inset).max(inset), y.min(height - inset).max(inset))
    }
}

/// Down the right edge from the top, past the bubbles at `centers` and what they keep clear of.
pub fn free_spot(centers: &[Point], obstacles: &[Rect], (width, height): Point) -> Point {
    let x = width - MARGIN - RADIUS;
    let step = DIAMETER + CLOSE_OFFSET + SPACING;
    let is_free = |y: &f32| {
        let is_near = |center: &Point| circle(*center).inset(-SPACING, -SPACING).contains((x, *y));
        !centers.iter().any(is_near) && !obstacles.iter().any(|it| it.intersects(circle((x, *y))))
    };
    let spots = || {
        (0..)
            .map(|index| FIRST_TOP + RADIUS + index as f32 * step)
            .take_while(|y| y + MARGIN < height)
    };
    let last = || spots().last().unwrap_or(FIRST_TOP + RADIUS);
    (x, spots().find(is_free).unwrap_or_else(last))
}

/// The centers of those in the way of `obstacles` move down below them, and those then in the way of
/// a moved one below that.
pub fn clear(centers: &[Point], obstacles: &[Rect]) -> Vec<Point> {
    let mut obstacles = obstacles.to_vec();
    let mut result = centers.to_vec();
    let mut order: Vec<usize> = (0..centers.len()).collect();
    order.sort_by(|a, b| centers[*a].1.total_cmp(&centers[*b].1));
    for index in order {
        let mut center = centers[index];
        while let Some(hit) = {
            let around = circle(center).inset(-SPACING, -SPACING);
            obstacles.iter().find(|obstacle| obstacle.intersects(around))
        } {
            center.1 = hit.bottom() + SPACING + RADIUS;
        }
        if center != centers[index] {
            obstacles.push(circle(center));
            result[index] = center;
        }
    }
    result
}

/// Beside `bubble`, toward the middle of `bounds`: level with its top in the upper half and its
/// bottom in the lower, within `bounds`, and shrunk to the room there (down to `least`, past which
/// it overlaps the bubble).
pub fn panel(size: Point, bubble: Rect, bounds: Rect, gap: f32, least: f32) -> Rect {
    let to_left = bubble.x + bubble.w / 2. > bounds.x + bounds.w / 2.;
    let room =
        if to_left { bubble.x - gap - bounds.x } else { bounds.right() - bubble.right() - gap };
    let w = size.0.min(room).max(size.0.min(least)).min(bounds.w);
    let h = size.1.min(bounds.h);
    let x = if to_left { bubble.x - gap - w } else { bubble.right() + gap };
    let is_upper = bubble.y + bubble.h / 2. < bounds.y + bounds.h / 2.;
    let y = if is_upper { bubble.y } else { bubble.bottom() - h };
    Rect {
        x: x.min(bounds.right() - w).max(bounds.x),
        y: y.min(bounds.bottom() - h).max(bounds.y),
        w,
        h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Rect = Rect { x: 0., y: 0., w: 1000., h: 800. };

    fn at(x: f32, y: f32) -> Rect {
        Rect { x, y, w: DIAMETER, h: DIAMETER }
    }

    fn beside(bubble: Rect, bounds: Rect) -> Rect {
        panel((400., 500.), bubble, bounds, 8., 200.)
    }

    #[test]
    fn opens_toward_the_middle() {
        let panel = |x, y| beside(at(x, y), PAGE);
        let rect = |x, y| Rect { x, y, w: 400., h: 500. };
        assert_eq!(panel(940., 20.), rect(532., 20.), "hangs down to the left");
        assert_eq!(panel(940., 736.), rect(532., 280.), "rises to the left");
        assert_eq!(panel(16., 20.), rect(68., 20.), "hangs down to the right");
        assert_eq!(panel(16., 736.), rect(68., 280.), "rises to the right");
        assert_eq!(panel(940., 350.).bottom(), PAGE.bottom(), "slides to stay in the window");
    }

    #[test]
    fn shrinks_to_the_room_beside() {
        assert_eq!(beside(at(492., 20.), PAGE).w, 400.);
        assert_eq!(beside(at(300., 20.), PAGE).x, 352.);
        let narrow = beside(at(300., 20.), Rect { w: 600., ..PAGE });
        assert_eq!((narrow.x, narrow.w), (0., 292.));
        let overlapping = beside(at(158., 20.), Rect { w: 360., ..PAGE });
        assert_eq!((overlapping.w, overlapping.right()), (200., 360.));
        let tiny = Rect { w: 180., h: 120., ..PAGE };
        assert_eq!(beside(at(130., 10.), tiny), tiny);
    }

    #[test]
    fn keeps_clear() {
        let find = Rect { x: 664., y: 72., w: 320., h: 40. };
        let moved = clear(&[(962., 174.), (962., 86.)], &[find]);
        assert_eq!(moved, [(962., 202.), (962., 146.)], "and pushes the next one");
        let capsule = Rect { x: 940., y: 64., w: 44., h: 76. };
        assert_eq!(clear(&[(962., 86.)], &[find, capsule]), [(962., 174.)], "of each in turn");
        // Two of them over each other, as the user left them.
        let others = [(38., 86.), (962., 400.), (500., 500.), (510., 500.)];
        assert_eq!(clear(&others, &[find]), others);
    }

    #[test]
    fn new_ones_go_down_the_right_edge() {
        let window = (1000., 800.);
        assert_eq!(free_spot(&[], &[], window), (962., 86.));
        assert_eq!(free_spot(&[(962., 86.)], &[], window), (962., 174.));
        let far = Anchor::new((962., 174.), window).center((500., 400.));
        assert_eq!(far, (462., 174.), "and keep to it");
    }
}
