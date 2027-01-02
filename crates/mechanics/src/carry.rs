//! Something long and heavy held against a moving body: a rifle at the shoulder, a pole,
//! a hose. It rests against one spot of the body, has a weight of its own ahead of that
//! spot, and only the arms bring it back in line. So every step shakes it, and it comes
//! round a little later than the eyes do. Together with `recoil` for the kicks.

use crate::recoil::Hold;
use crate::space::{V3, ZERO};

/// How the arms keep the tool steady.
#[derive(Clone, Copy, Debug)]
pub struct Arms {
    /// How strong they are against healthy and rested ones: 1 is normal.
    pub firm: f64,
    /// The share of every jolt that they take away before it reaches the tool, 0 to 1.
    pub steady: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Carry {
    /// Where the tool rests, and how fast that moves (world).
    at: V3,
    speed: V3,
    begun: bool,
    /// The spot on the body, a moment ago, with its speed.
    spot: V3,
    moves: V3,
    /// Where the eyes looked a moment ago.
    look: (f64, f64),
    /// How far the tool points above and to the right of where it should (radians).
    off: (f64, f64),
    rate: (f64, f64),
}

/// How far ahead of the spot the weight of the tool is, as a share of a metre.
const AHEAD: f64 = 0.33;
/// Shoulder and cheek hold the end of the tool (radians per second).
const PRESSED: f64 = 55.0;
/// The hands turn the tool after the eyes.
const TURNS: f64 = 24.0;

/// The short way round.
fn turned(a: f64) -> f64 {
    a - 2.0 * crate::math::PI * (a / (2.0 * crate::math::PI)).round()
}

impl Carry {
    /// `spot`: where the body holds the tool now. `up`, `right`: across the tool.
    /// `look`: where it should point, as yaw (positive is left) and pitch. Small steps only.
    pub fn step(&mut self, h: &Hold, arms: &Arms, spot: V3, (up, right): (V3, V3), look: (f64, f64), dt: f64) {
        if !self.begun || (spot - self.spot).length() > 0.5 {
            *self = Carry { at: spot, spot, look, begun: true, ..*self };
            (self.speed, self.moves) = (ZERO, ZERO);
            return;
        }
        // The body under the tool speeds up and slows down with every step.
        let moves = self.moves + ((spot - self.spot) * (1.0 / dt) - self.moves) * (dt / (dt + 0.012));
        let jolt = (moves - self.moves) * (1.0 / dt);
        let size = jolt.length();
        let jolt = if size > 60.0 { jolt * (60.0 / size) } else { jolt };
        (self.spot, self.moves) = (spot, moves);
        let w = PRESSED;
        self.speed += ((spot - self.at) * (w * w) + (moves - self.speed) * (2.0 * 0.8 * w)) * dt;
        self.at += self.speed * dt;
        let far = self.at - spot;
        if far.length() > 0.06 {
            self.at = spot + far.unit() * 0.06;
        }
        // The weight ahead of the shoulder stays behind when the shoulder goes up.
        let lever = h.mass * AHEAD / h.inertia * (1.0 - arms.steady);
        let (by, bp) = (turned(look.0 - self.look.0), look.1 - self.look.1);
        self.look = look;
        // The eyes went on, the tool is still where it was.
        self.off.0 -= bp;
        self.off.1 += by;
        let w = TURNS * arms.firm.clamp(0.2, 1.5).sqrt();
        let pull = |off: f64, rate: f64| -(w * w) * off - 2.0 * 0.78 * w * rate;
        self.rate.0 += (pull(self.off.0, self.rate.0) - jolt.dot(up) * lever) * dt;
        self.rate.1 += (pull(self.off.1, self.rate.1) - jolt.dot(right) * lever) * dt;
        self.off.0 = (self.off.0 + self.rate.0 * dt).clamp(-0.6, 0.6);
        self.off.1 = (self.off.1 + self.rate.1 * dt).clamp(-0.6, 0.6);
    }

    /// Put down, or the body fell: the next step starts anew.
    pub fn drop(&mut self) {
        *self = Carry::default();
    }

    /// Where the end of the tool rests, if somebody holds it.
    pub fn rest(&self) -> Option<V3> {
        self.begun.then_some(self.at)
    }

    /// How far it points above and to the right of where the eyes look now (radians).
    pub fn off(&self, look: (f64, f64)) -> (f64, f64) {
        if self.begun { (self.off.0 - (look.1 - self.look.1), self.off.1 + turned(look.0 - self.look.0)) } else { (0.0, 0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{sin_cos, PI};
    use crate::space::v3;

    const HOLD: Hold = Hold { mass: 5.0, inertia: 0.9, above: 0.045, beside: 0.01, arms: 11.0, body: 3.5, body_inertia: 6.0 };
    const ACROSS: (V3, V3) = (v3(0.0, 1.0, 0.0), v3(1.0, 0.0, 0.0));

    fn shaken(arms: &Arms, mass: f64) -> f64 {
        let (mut c, mut most) = (Carry::default(), 0.0f64);
        for ms in 0..3000 {
            let spot = v3(0.0, 1.4 + 0.03 * sin_cos(2.0 * PI * 2.8 * ms as f64 * 1e-3).0, 0.0);
            c.step(&Hold { mass, ..HOLD }, arms, spot, ACROSS, (0.0, 0.0), 1e-3);
            most = most.max(c.off((0.0, 0.0)).0.abs());
            assert!((c.rest().unwrap() - spot).length() < 0.03);
        }
        most
    }

    /// Running steps shake the muzzle, and more so with weak arms or a heavier weapon.
    #[test]
    fn steps_shake_the_tool() {
        let good = Arms { firm: 1.0, steady: 0.6 };
        let run = shaken(&good, 5.0);
        assert!((0.005..0.06).contains(&run), "{run}");
        assert!(shaken(&Arms { firm: 0.4, ..good }, 5.0) > 1.3 * run);
        assert!(shaken(&good, 9.0) > 1.3 * run);
    }

    /// After a quick turn by a quarter circle the weapon is back in line within a third of
    /// a second, and it stays exactly in line while nobody moves.
    #[test]
    fn the_tool_follows_the_eyes() {
        let mut c = Carry::default();
        let good = Arms { firm: 1.0, steady: 0.6 };
        let mut late = 0.0f64;
        for ms in 0..1000 {
            let yaw = (ms as f64 / 100.0).min(1.0) * 0.5 * PI;
            c.step(&HOLD, &good, ZERO, ACROSS, (yaw, 0.0), 1e-3);
            late = late.max(c.off((yaw, 0.0)).1);
            assert!(ms < 430 || c.off((yaw, 0.0)).1.abs() < 0.02, "{ms}: {:?}", c.off((yaw, 0.0)));
        }
        assert!(late > 0.1, "{late}");
        assert!(c.off((0.5 * PI, 0.0)).1.abs() < 1e-4);
    }
}
