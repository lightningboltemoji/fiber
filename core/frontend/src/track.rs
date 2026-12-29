//! A value on its way to another on a spring, for what's worked out for each frame rather than left
//! to Rune.

use rune::Spring;

#[derive(Clone, Copy, Debug)]
pub struct Track {
    spring: Spring,
    from: f32,
    speed: f32,
    to: f32,
    since: f64,
}

impl Track {
    pub fn at(spring: Spring, to: f32) -> Self {
        Self { spring, from: to, speed: 0., to, since: 0. }
    }

    /// Where it is, and how fast it moves.
    pub fn sample(self, now: f64) -> (f32, f32) {
        self.spring.sample(self.from, self.speed, self.to, (now - self.since).max(0.) as f32)
    }

    pub fn end(self) -> f32 {
        self.to
    }

    pub fn steer(&mut self, now: f64, to: f32) {
        if self.to != to {
            self.push(now, to, 0.);
        }
    }

    /// Has it go to `to` from `by` further on than it is.
    pub fn push(&mut self, now: f64, to: f32, by: f32) {
        let (from, speed) = self.sample(now);
        *self = Self { from: from + by, speed, to, since: now, ..*self };
    }

    /// Has it set out only now.
    pub fn restart(&mut self, now: f64) {
        self.since = now;
    }

    /// Until `finish`, however near it is.
    pub fn is_moving(self) -> bool {
        self.from != self.to || self.speed != 0.
    }

    /// Has it be where it's going.
    pub fn finish(&mut self) {
        *self = Self::at(self.spring, self.to);
    }

    pub fn is_near(self, now: f64, margin: f32) -> bool {
        let (at, speed) = self.sample(now);
        (at - self.to).abs() < margin && speed.abs() < 40. * margin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_on_from_where_it_is_as_fast_as_it_was() {
        let mut track = Track::at(Spring::new(0.4, 0.), 0.);
        assert!(!track.is_moving());
        track.steer(1., 100.);
        let (at, speed) = track.sample(1.1);
        assert!(at > 20. && at < 80. && speed > 0.);
        track.steer(1.1, 0.);
        let (then, still) = track.sample(1.1);
        assert!((then - at).abs() < 0.01 && (still - speed).abs() < 0.01);
        track.push(1.1, 0., 50.);
        assert!((track.sample(1.1).0 - at - 50.).abs() < 0.01);
        assert!(track.is_near(4., 0.5) && track.is_moving(), "near isn't there");
        track.finish();
        assert!(!track.is_moving() && track.sample(9.).0 == 0.);
    }
}
