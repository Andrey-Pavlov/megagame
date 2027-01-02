//! Shooting from behind something without looking: only the hands and the weapon come
//! out, over the top or around the edge. Nobody sees the sights then, and arms that are
//! stretched out hold a weapon badly. Where the edge is, is looked up in the real
//! shapes, so a wall that was shot to pieces hides less.

use crate::{brain::Spot, folk::{ease, UP}, world::World};
use mechanics::{math::sin_cos, space::{v3, V3, ZERO}};

/// Arms can hold a weapon this far from the shoulder (m), and they hold it closer to the
/// body than in a normal stance, or they would not reach the front of it.
const ARMS: f64 = 0.48;
const CLOSER: f64 = 0.24;
/// The barrel needs this much room over or beside an edge (m).
const ROOM: f64 = 0.15;
/// Cover is something this near in front, and its edge is at most this far aside (m).
const NEAR: f64 = 1.1;
const STEP: f64 = 1.0;
/// Nobody points the weapon into the cover in front of it by more than this (radians).
const INWARD: f64 = 0.01;
/// Leaning aside brings the shoulders this far out while the feet stay (m).
pub(crate) const LEAN: f64 = 0.24;
/// How far off somebody points who does not see the sights (radians).
const UNSEEN: f64 = 0.07;
/// How much of the grip on the weapon is left.
pub(crate) const LOOSE: f64 = 0.62;
/// The weapon stays out this long after the last shot (µs).
pub(crate) const LINGERS: u64 = 500_000;

/// The weapon held out of cover.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blind {
    /// Where it should be and where it is, seen from the normal place at the shoulder.
    pub to: Option<V3>,
    pub at: V3,
    rate: V3,
    pub until: u64,
    /// Leaning aside to aim past an edge: wanted, -1 is left and 1 is right.
    pub leans: f64,
    /// Out to the left (-1), to the right (1) or over the top (0).
    pub side: f64,
}

impl Blind {
    /// 1 when it is held out as far as it goes.
    pub fn share(&self) -> f64 {
        (self.at.length() / 0.35).min(1.0)
    }

    /// Out far enough to fire, or not wanted at all.
    pub fn ready(&self) -> bool {
        self.to.map_or(self.at.length() < 0.15, |t| (t - self.at).length() < 0.05)
    }
}

impl World {
    /// How high the thing is that somebody at this place hides behind (m).
    pub(crate) fn wall_at(&self, at: [f64; 2]) -> f64 {
        self.folk.map.at(at[0], at[1]).map_or(0.0, |i| self.folk.map.around(i).map(|(j, _)| self.folk.tall[j]).fold(0.0, f32::max)) as f64
    }

    /// What somebody who stands here and looks that way has in front as cover, by looking
    /// at the real shapes from breast height: something to shoot over, or an edge within
    /// a step to the left or right. Gives how high it is as well. The map has squares and
    /// misses every edge that runs at an angle to them.
    pub(crate) fn behind(&self, feet: V3, yaw: f64, was: Option<Spot>) -> Option<(Spot, f64)> {
        let (sy, cy) = sin_cos(yaw);
        let (ahead, right) = (v3(-sy, 0.0, -cy), v3(cy, 0.0, -sy));
        let blocked = |from: V3, far: f64| self.scene.look(from, ahead, far).is_some();
        if !blocked(feet + UP * 0.8, NEAR) {
            return None;
        }
        let at = [feet.x, feet.z];
        let high = (9..=18).map(|k| 0.1 * k as f64).find(|&h| !blocked(feet + UP * h, NEAR + 0.3)).unwrap_or(2.0);
        // To two centimetres: the head must not stick out.
        let high = [0.08, 0.06, 0.04, 0.02].into_iter().map(|d| high - d).find(|&h| !blocked(feet + UP * h, NEAR + 0.3)).unwrap_or(high);
        if high < 1.45 {
            return Some((Spot { at, over: true, out: at }, high));
        }
        // The side it was before stays, unless the other one is clearly nearer.
        let held = was.filter(|s| !s.over).map(|s| (s.out[0] - s.at[0]) * right.x + (s.out[1] - s.at[1]) * right.z);
        let side = |s: f64| {
            let most = self.scene.look(feet + UP * 1.4, right * s, STEP + 0.3).map_or(STEP, |l| l.0 - 0.25);
            (1..=(STEP / 0.06) as usize).map(|k| 0.06 * k as f64).take_while(|&d| d < most)
                .find(|&d| !blocked(feet + UP * 1.4 + right * (s * d), 2.5))
                .map(|d| (d - if held.is_some_and(|h| h * s > 0.0) { 0.3 } else { 0.0 }, d, s))
        };
        let (_, far, s) = [side(1.0), side(-1.0)].into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0))?;
        let out = right * (s * (far + 0.25));
        Some((Spot { at, over: false, out: [at[0] + out.x, at[1] + out.z] }, high))
    }

    /// The side on which cover ends, and how far beside the feet a barrel at this height
    /// gets past it.
    pub(crate) fn edge_beside(&self, feet: V3, yaw: f64, spot: &Spot, high: f64) -> Option<(V3, f64)> {
        let way = v3(spot.out[0] - spot.at[0], 0.0, spot.out[1] - spot.at[1]).unit();
        let (sy, cy) = sin_cos(yaw);
        let ahead = v3(-sy, 0.0, -cy);
        let from = feet + UP * high;
        let most = self.scene.look(from, way, 1.3).map_or(1.3, |l| l.0 - 0.05);
        (1..=24).map(|k| 0.05 * k as f64).take_while(|&d| d < most).find(|&d| self.scene.look(from + way * d, ahead, 2.5).is_none()).map(|d| (way, d))
    }

    /// Where the weapon goes to fire blindly from here, seen from the shoulder, and how
    /// far the whole body has to move for it.
    fn hold_out(&self, feet: V3, yaw: f64, low: f64, spot: &Spot, wall: f64) -> Option<(V3, V3)> {
        let (sy, cy) = sin_cos(yaw);
        let (ahead, right) = (v3(-sy, 0.0, -cy), v3(cy, 0.0, -sy));
        let shoulder = 1.43 * (1.0 - 0.32 * low);
        if spot.over {
            let up = (wall + ROOM - shoulder).max(0.0);
            return (up < ARMS + 0.12).then_some((UP * up - ahead * CLOSER, ZERO));
        }
        let (way, far) = self.edge_beside(feet, yaw, spot, shoulder)?;
        let far = far + ROOM - 0.17 * right.dot(way);
        Some((way * far.clamp(0.0, ARMS) - ahead * CLOSER, way * (far - ARMS).max(0.0)))
    }

    /// Brings the weapon out of cover, as far as the arms reach. None: too far. Otherwise
    /// how far the body has to move for it as well.
    pub(crate) fn hold_blind(&mut self, who: usize, feet: V3, yaw: f64, low: f64, spot: &Spot, wall: f64) -> Option<V3> {
        let (arms, body) = self.hold_out(feet, yaw, low, spot, wall)?;
        let (sy, cy) = sin_cos(yaw);
        let b = &mut self.folk.all[who].blind;
        b.side = if spot.over { 0.0 } else { arms.dot(v3(cy, 0.0, -sy)).signum() };
        b.to = Some(arms);
        Some(body)
    }

    /// The arms bring it out and back in, with the weight of the weapon.
    pub(crate) fn move_blind(&mut self, who: usize, dt: f64) {
        let f = &mut self.folk.all[who];
        let quick = 13.0 / f.heavy();
        let to = f.blind.to.unwrap_or(ZERO);
        let b = &mut f.blind;
        ease(&mut b.at.x, &mut b.rate.x, to.x, quick, dt);
        ease(&mut b.at.y, &mut b.rate.y, to.y, quick, dt);
        ease(&mut b.at.z, &mut b.rate.z, to.z, quick, dt);
        f.lean += (f.blind.leans - f.lean) * (7.0 * dt).min(1.0);
    }

    /// How far off the barrel points: up and aside (radians).
    pub(crate) fn unseen(&self, who: usize) -> (f64, f64) {
        let Some(f) = self.folk.all.get(who).filter(|f| f.blind.share() > 0.01) else { return (0.0, 0.0) };
        let t = self.time as f64 * 1e-6 + who as f64 * 3.7;
        let wave = |a: f64, b: f64| 0.8 * sin_cos(a * t).0 + 0.6 * sin_cos(b * t + 1.0).0;
        let size = UNSEEN * f.blind.share() * f.vitals.shaking().min(2.0) * f.unsettled();
        let (up, aside) = (size * 0.7 * wave(4.1, 7.3), size * wave(3.3, 6.1));
        // The hands feel the edge.
        match f.blind.side {
            0.0 => (up.max(-INWARD), aside),
            s => (up, s * (s * aside).max(-INWARD)),
        }
    }
}
