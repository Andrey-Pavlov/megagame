//! Work that hands do on something that is held: a bolt, a magazine, a pump, a winch.
//! It is a row of pushes, each at its own moment. What the thing does with them (swing,
//! come back to rest) follows from its weight and from how firmly it is held: `recoil`.

/// One push. `at` is the share of the whole work, 0 to 1. `up` and `side` turn the thing
/// (newton metre seconds), `back` pushes it along its length (newton seconds).
#[derive(Clone, Copy, Debug)]
pub struct Push {
    pub at: f64,
    pub up: f64,
    pub side: f64,
    pub back: f64,
}

const fn push(at: f64, up: f64, side: f64, back: f64) -> Push {
    Push { at, up, side, back }
}

/// A bolt: handle up, back until it hits the stop, forward again, handle down.
pub const BOLT: [Push; 6] = [push(0.04, 0.10, -0.07, 0.0), push(0.14, 0.07, -0.04, -0.3), push(0.36, 0.05, 0.03, 1.9), push(0.52, -0.05, 0.0, -0.5), push(0.72, -0.06, 0.04, -1.8), push(0.86, -0.12, 0.07, 0.0)];
/// A magazine: pulled out, a new one pushed in and tapped, and the bolt let go.
pub const MAGAZINE: [Push; 5] = [push(0.10, -0.12, 0.05, 0.0), push(0.22, -0.28, 0.10, 0.0), push(0.64, 0.30, -0.08, 0.0), push(0.71, 0.26, 0.0, 0.0), push(0.92, 0.04, 0.03, -1.2)];

/// All pushes between two moments of the work, together: up, side and back.
pub fn due(work: &[Push], from: f64, to: f64) -> (f64, f64, f64) {
    work.iter().filter(|p| p.at > from && p.at <= to).fold((0.0, 0.0, 0.0), |a, p| (a.0 + p.up, a.1 + p.side, a.2 + p.back))
}

/// Where the hand is while it works a bolt: how far up the handle is turned and how far
/// back it is pulled, both 0 to 1.
pub fn handle(share: f64) -> (f64, f64) {
    let ramp = |a: f64, b: f64| ((share - a) / (b - a)).clamp(0.0, 1.0);
    (ramp(0.02, 0.14) - ramp(0.80, 0.92), ramp(0.16, 0.36) - ramp(0.50, 0.74))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recoil::{Hold, Recoil};

    /// Every push comes exactly once, however small the steps of time are.
    #[test]
    fn no_push_is_lost_or_doubled() {
        for steps in [7, 100, 1150] {
            let sum = (0..steps).map(|i| due(&BOLT, i as f64 / steps as f64, (i + 1) as f64 / steps as f64)).fold(0.0, |a, d| a + d.2.abs());
            assert!((sum - 4.5).abs() < 1e-9, "{steps}: {sum}");
        }
        assert_eq!(handle(0.0), (0.0, 0.0));
        assert_eq!(handle(0.45), (1.0, 1.0));
        assert_eq!(handle(1.0), (0.0, 0.0));
    }

    /// Working a bolt swings the rifle about half a degree, a heavier one less, and
    /// afterwards it points where it did before.
    #[test]
    fn a_bolt_swings_the_rifle() {
        let most = |inertia: f64| {
            let h = Hold { mass: 9.0, inertia, above: 0.04, beside: 0.006, arms: 9.0, body: 3.5, body_inertia: 6.0 };
            let (mut r, mut most) = (Recoil::default(), 0.0f64);
            for ms in 0..4000 {
                let (from, to) = (ms as f64 / 1200.0, (ms + 1) as f64 / 1200.0);
                let (up, side, back) = due(&BOLT, from, to);
                r.shove(&h, up, side);
                r.kick(&h, back);
                r.step(&h, if to < 1.0 { 0.55 } else { 1.0 }, 1e-3);
                most = most.max(r.tool().0.abs().max(r.tool().1.abs()));
            }
            assert!(r.tool().0.abs() < 1e-3, "it did not come back");
            most
        };
        let (light, heavy) = (most(1.4), most(2.8));
        assert!((0.004..0.03).contains(&light), "{light}");
        assert!(heavy < light, "{light} {heavy}");
    }
}
