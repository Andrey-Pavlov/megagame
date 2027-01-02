//! The camera over the shoulder. It keeps clear of walls, comes closer under a
//! roof, and changes shoulders when there is no room on one side.

use crate::{folk::{ease, ease_softly, UP}, world::{World, TICK}};
use mechanics::{math::sin_cos, space::{v3, V3}};

pub const EYE_TICK: u64 = 8 * TICK;
/// Room that stays between the camera and anything else (m).
const GAP: f64 = 0.16;
/// Beside, behind and above the head: walking and aiming, outside and inside.
const PLACES: [[f64; 3]; 4] = [[0.55, 2.5, 0.2], [0.48, 0.62, 0.08], [0.40, 1.45, 0.10], [0.36, 0.55, 0.04]];
/// A ceiling lower than this above the head means inside.
const ROOF: f64 = 3.4;

#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub aside: f64,
    pub back: f64,
    pub lift: f64,
    /// 1: over the right shoulder, -1: over the left one.
    pub side: f64,
    pub left: bool,
    pub inside: bool,
    /// How quickly each of them changes: a camera has weight.
    rate: [f64; 4],
    /// Seconds for which the other shoulder would have been better.
    other: f64,
}

impl Default for Eye {
    fn default() -> Eye {
        let [aside, back, lift] = PLACES[0];
        Eye { aside, back, lift, side: 1.0, left: false, inside: false, rate: [0.0; 4], other: 0.0 }
    }
}

impl World {
    /// Metres until a wall, a ceiling or something big. People and small things
    /// do not count.
    fn clear(&self, from: V3, way: V3, most: f64) -> f64 {
        let far = most + GAP;
        let mut free = self.scene.look(from, way, far).map_or(far, |l| l.0);
        for b in self.loose.bodies.iter().filter(|b| b.alive && b.group == 0 && b.reach > 0.45) {
            let t = (b.at - from).dot(way).max(0.0);
            if t - b.reach > free || (from + way * t - b.at).length() > b.reach {
                continue;
            }
            let (a, z) = (b.to_built(from), b.to_built(from + way * far));
            for &p in &b.parts {
                let id = crate::scene::SolidId(p as usize);
                let s = &self.scene.solids[id.0];
                if s.liquid_of.is_none() {
                    for q in self.scene.pieces(id) {
                        free = q.within(a - s.at, z - s.at).map_or(free, |(f, _)| free.min(f * far));
                    }
                }
            }
        }
        (free - GAP).clamp(0.0, most)
    }

    /// Where the camera is, for somebody with the head here who looks this way.
    pub(crate) fn eye_at(&self, neck: V3, look: V3, right: V3) -> (V3, f64) {
        let e = &self.player.eye;
        let beside = neck + right * (e.aside * e.side) + UP * e.lift;
        let back = self.clear(beside, -look, e.back);
        (beside - look * back, back)
    }

    /// Moves the camera towards where it would like to be: at once away from a
    /// wall, and gently back.
    pub(crate) fn move_eye(&mut self, dt: f64) {
        let (neck, look) = (self.neck(), self.looks());
        let (sy, cy) = sin_cos(self.player.yaw);
        let right = v3(cy, 0.0, -sy);
        let mut e = self.player.eye;
        e.inside = self.clear(neck, UP, ROOF) < ROOF - 0.01;
        let [aside, back, lift] = PLACES[2 * e.inside as usize + self.player.aim as usize];
        // Which shoulder has room?
        let (r, l) = (self.clear(neck, right, 0.6), self.clear(neck, -right, 0.6));
        let (here, there) = if e.left { (l, r) } else { (r, l) };
        // In cover the camera looks over the open side.
        let open = self.open_side().filter(|&left| if left { l > 0.3 } else { r > 0.3 });
        let change = match open {
            Some(left) => e.left != left,
            // In cover it stays on its side, also while looking around.
            None => here < 0.28 && there > here + 0.15 || e.left && r > 0.55 && self.player.lair.is_none(),
        };
        // Not for something that only passes by.
        e.other = if change { e.other + dt } else { 0.0 };
        if e.other > if here < 0.28 { 0.0 } else { 0.18 } {
            (e.left, e.other) = (!e.left, 0.0);
        }
        ease(&mut e.side, &mut e.rate[0], if e.left { -1.0 } else { 1.0 }, 9.0, dt);
        let room = if e.side > 0.0 { r } else { l };
        // What is too near comes at once, everything else with a soft start and end.
        let least = |v: &mut f64, rate: &mut f64, most: f64| {
            if *v > most {
                (*v, *rate) = (most, rate.min(0.0));
            }
            *v = v.max(0.0);
        };
        ease(&mut e.aside, &mut e.rate[1], aside, 12.0, dt);
        least(&mut e.aside, &mut e.rate[1], room / e.side.abs().max(0.05));
        ease(&mut e.lift, &mut e.rate[2], lift, 12.0, dt);
        least(&mut e.lift, &mut e.rate[2], self.clear(neck, UP, 0.6));
        // The picture is as wide as a hand is long, so its edges look as well.
        let beside = neck + right * (e.aside * e.side) + UP * e.lift;
        let up = right.cross(look);
        let free = [(0.0, 0.0), (0.13, 0.08), (-0.13, 0.08), (0.13, -0.08), (-0.13, -0.08)].iter()
            .map(|&(x, y)| self.clear(beside, (-look * back.max(0.8) + right * x + up * y).unit(), back)).fold(back, f64::min);
        // Feels what comes from the sides, and is out of the way before it is there.
        let soon = [0.14f64, -0.14, 0.32, -0.32].iter().map(|&a| {
            let (s, c) = sin_cos(a);
            self.clear(beside, (-look * c + right * s).unit(), back) + 2.4 * a.abs()
        }).fold(back, f64::min);
        let nearer = soon < e.back;
        let (quick, most) = if self.player.aim { (17.0, 400.0) } else if nearer { (11.0, 200.0) } else { (7.0, 34.0) };
        ease_softly(&mut e.back, &mut e.rate[3], soon, quick, most, dt);
        least(&mut e.back, &mut e.rate[3], free);
        // Nothing may stand between the head and the camera either.
        for _ in 0..8 {
            let to = beside - look * e.back - neck;
            let far = to.length();
            if far < 0.1 || self.clear(neck, to.unit(), far) > far - 0.02 {
                break;
            }
            e.back *= 0.7;
        }
        self.player.eye = e;
    }
}
