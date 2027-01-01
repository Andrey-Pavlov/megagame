//! Picking up a live grenade and throwing it away again, or trying to. The fuse
//! burns on all the time, a hand has to reach it first, and shaking hands drop it.

use crate::{folk::{Shout, UP}, world::World};
use mechanics::{chance::Chance, flight::GRAVITY, math::sin_cos, space::{v3, Turn, V3}, tactics::throw_angle};

/// How far somebody can bend down for it (m).
pub(crate) const REACH: f64 = 1.45;
/// Seconds to get hold of it and to swing the arm, for a fresh person without load.
const GRAB: f64 = 0.45;
const SWING: f64 = 0.30;

#[derive(Clone, Copy, Debug)]
pub struct Toss {
    /// The grenade, as a loose body.
    pub body: usize,
    pub left: f64,
    /// It is in the hand now.
    pub held: bool,
    pub hand: usize,
}

impl World {
    /// The burning grenade within reach of this one, and the seconds it has left.
    pub fn live_grenade(&self, at: V3, reach: f64) -> Option<(usize, f64)> {
        self.fuses.iter().filter(|f| !self.folk.all.iter().any(|o| o.toss.is_some_and(|t| t.body == f.body)))
            .map(|f| ((self.loose.bodies[f.body].at - at).length(), f))
            .filter(|f| f.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, f)| (f.body, f.ends.saturating_sub(self.time) as f64 * 1e-6))
    }

    /// Seconds this one needs from now until the grenade leaves the hand.
    pub(crate) fn toss_time(&self, who: usize) -> f64 {
        (GRAB + SWING) * self.folk.all[who].heavy()
    }

    /// Tries to pick it up. False: nothing in reach, or no hand for it.
    pub(crate) fn start_toss(&mut self, who: usize) -> bool {
        let f = &self.folk.all[who];
        if f.toss.is_some() {
            return true;
        }
        // The hand that does not hold the grip, if it works.
        let Some(hand) = [1 - f.hand, f.hand].into_iter().find(|&k| f.holds(k)) else { return false };
        if !f.vitals.awake || f.limp || f.resolve.broken.is_some() {
            return false;
        }
        let Some((body, _)) = self.live_grenade(f.body.feet, REACH) else { return false };
        let left = GRAB * f.heavy();
        let f = &mut self.folk.all[who];
        (f.busy, f.aids) = (None, None);
        f.toss = Some(Toss { body, left, held: false, hand });
        true
    }

    pub(crate) fn toss_on(&mut self, who: usize, dt: f64) {
        let Some(mut t) = self.folk.all[who].toss else { return };
        let f = &self.folk.all[who];
        let gone = !self.fuses.iter().any(|x| x.body == t.body);
        let able = f.vitals.awake && !f.limp && f.holds(t.hand);
        let at = self.loose.bodies[t.body].at;
        if gone || !able || !t.held && (at - f.body.feet).length() > REACH + 0.5 {
            if t.held && !gone {
                // It falls out of the hand.
                self.loose.bodies[t.body].release();
            }
            self.folk.all[who].toss = None;
            return;
        }
        t.left -= dt;
        let arm = 5 + t.hand;
        let palm = self.on_body(who, arm, self.folk.plan.parts[arm].end);
        if t.held {
            let b = &mut self.loose.bodies[t.body];
            b.lead(palm, Turn::NONE, dt);
        }
        if t.left > 0.0 {
            self.folk.all[who].toss = Some(t);
            return;
        }
        let mut luck = Chance::new(self.time ^ (who as u64) << 30 ^ 0x70);
        if !t.held {
            let f = &self.folk.all[who];
            if luck.next() < 0.04 * f.vitals.shaking() * f.unsettled() {
                // Slipped: try again.
                let b = &mut self.loose.bodies[t.body];
                b.push(b.at, v3(luck.bell(), 0.8, luck.bell()) * (0.5 * b.mass));
                t.left = GRAB * f.heavy();
            } else {
                (t.held, t.left) = (true, SWING * f.heavy());
                let b = &mut self.loose.bodies[t.body];
                b.led = true;
                b.wake();
            }
            self.folk.all[who].toss = Some(t);
            return;
        }
        self.folk.all[who].toss = None;
        let speed = if who == 0 { self.player_throw() } else { self.aim_throw(who, self.way_out(who)) };
        let hand = self.folk.all[who].body.feet + UP * (1.75 - 0.5 * self.folk.all[who].low) + speed.unit() * 0.35;
        let b = &mut self.loose.bodies[t.body];
        b.led = false;
        b.put(hand, speed, speed.unit().cross(UP).unit() * -9.0);
        b.wake();
        if who > 0 {
            self.say(who, Shout::Throwing);
        }
    }

    /// How fast the player throws now: by where they look and what is left in the arm.
    pub(crate) fn player_throw(&mut self) -> V3 {
        let v = self.view();
        let strong = self.folk.all.first().map_or(1.0, |f| f.throws());
        (v.look + v3(0.0, 0.22, 0.0)).unit() * (self.grenade.throw * strong) + self.player.body.speed
    }

    /// Throws so that it lands there, as far as the arm is strong enough.
    pub(crate) fn aim_throw(&self, who: usize, goal: V3) -> V3 {
        let f = &self.folk.all[who];
        let mut luck = Chance::new(self.time.wrapping_mul(7) ^ (who as u64) << 44);
        let to = goal - f.body.feet;
        let far = (to.x * to.x + to.z * to.z).sqrt().max(0.5);
        let most = self.grenade.throw * f.throws();
        // It rolls on a little, so it is thrown short.
        let reach = far * 0.88;
        let up = throw_angle(most, reach, -1.4, GRAVITY).unwrap_or(0.75).max(0.35);
        let (s, c) = sin_cos(up);
        let need = (GRAVITY * reach * reach / (2.0 * c * c * (reach * s / c + 1.4))).max(1.0).sqrt();
        let way = v3(to.x / far, 0.0, to.z / far);
        let miss = self.folk.kinds[f.kind].skill.aim * 6.0;
        let way = (way + v3(-way.z, 0.0, way.x) * (miss * luck.bell())).unit();
        (way * c + UP * s) * (need.min(most) * (1.0 + miss * 0.5 * luck.bell()))
    }

    /// Where to throw something that is about to go off: at the enemy if nothing is in the
    /// way, else the nearest open direction without comrades.
    fn way_out(&self, who: usize) -> V3 {
        let f = &self.folk.all[who];
        let me = f.body.feet;
        let to = f.mind.aim_at - me;
        let far = (to.x * to.x + to.z * to.z).sqrt().max(0.1);
        let way = v3(to.x / far, 0.0, to.z / far);
        let goal = |a: f64, far: f64| {
            let (s, c) = sin_cos(a);
            me + v3(way.x * c - way.z * s, 0.0, way.x * s + way.z * c) * far
        };
        for a in [0.0, 0.4, -0.4, 0.8, -0.8, 1.3, -1.3, 1.9, -1.9, 2.5, -2.5, 3.1] {
            let to = goal(a, far.max(12.0));
            let friends = self.folk.all.iter().enumerate().any(|(i, o)| i != who && o.side == f.side && o.vitals.awake && (o.body.feet - to).length() < 7.0);
            let eye = me + UP * (1.75 - 0.5 * f.low);
            let up = ((to - eye).unit() + UP * 0.6).unit();
            if !friends && self.look_past(eye, up, 7.0, who as u32 + 1).is_none() {
                return to;
            }
        }
        goal(0.0, far.max(12.0))
    }

    /// A grenade lies near an enemy of the player: is there time to throw it back?
    /// Gives where it lies.
    pub(crate) fn dares_toss(&self, who: usize, luck: f64) -> Option<V3> {
        let f = &self.folk.all[who];
        let (body, left) = self.live_grenade(f.body.feet, 3.5)?;
        let at = self.loose.bodies[body].at;
        let b = &self.loose.bodies[body];
        let far = ((at - f.body.feet).length() - REACH * 0.7).max(0.0);
        // Nobody knows how long the fuse is. They guess, and may be wrong.
        let guess = left * (0.7 + 0.6 * luck);
        let bold = 0.15 + 0.6 * self.folk.kinds[f.kind].skill.cunning;
        let time = far / (4.0 * f.going.quick()) + self.toss_time(who);
        (luck * 3.7 % 1.0 < bold && time < guess && b.speed.length() < 3.0 && (f.holds(0) || f.holds(1)) && f.vitals.can_stand()).then_some(at)
    }
}
