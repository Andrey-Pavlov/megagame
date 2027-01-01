//! What makes the player quicker than the others: a sense for danger just ahead,
//! a dodge, and a body that slides into cover and leans out of it.

use crate::{brain::Spot, folk::UP, scene::BulletId, world::{Fate, World, TICK}};
use mechanics::{math::sin_cos, space::{v3, V3}, tactics::passes};

/// Joules that go through skin.
const HURTS: f64 = 20.0;
/// How far ahead the sense reaches (seconds), and how close something must pass.
const AHEAD: f64 = 0.35;
const CLOSE: f64 = 0.45;
pub const SENSE_TICK: u64 = 2 * TICK;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Threat {
    Bullet(BulletId),
    /// Somebody is about to pull the trigger.
    Aimed(usize),
    /// Something will go off here.
    Fuse(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Danger {
    pub what: Threat,
    pub at: V3,
    /// Seconds until it is here, and how far from the body it passes (m).
    pub time: f64,
    pub miss: f64,
    pub joules: f64,
}

impl World {
    /// Everything that is about to hurt the player, the soonest first.
    pub(crate) fn sense(&mut self) {
        let mut found = std::mem::take(&mut self.dangers);
        found.clear();
        let Some(me) = self.folk.all.first().filter(|f| f.vitals.awake && !self.senseless) else { return };
        let (feet, top) = (me.body.feet, 1.78 * (me.height() + 0.08).min(1.0));
        let chest = feet + UP * (top * 0.7);
        for &i in &self.live {
            let b = &self.bullets[i];
            if b.fate != Fate::Flying || b.by == Some(0) && !b.upset {
                continue;
            }
            let to = chest - b.t.at;
            if to.dot(b.t.speed) <= 0.0 {
                continue;
            }
            let (time, miss) = passes(b.t.at, b.t.speed, feet, top);
            if time < AHEAD && miss < CLOSE {
                let joules = self.energy(b);
                if joules > HURTS {
                    found.push(Danger { what: Threat::Bullet(BulletId(i)), at: b.t.at, time, miss, joules });
                }
            }
        }
        found.sort_by(|a, b| a.time.total_cmp(&b.time));
        found.truncate(24);
        // What a wall will stop is no danger.
        let mut looks = 0;
        found.retain(|d| {
            let Threat::Bullet(id) = d.what else { return true };
            looks += 1;
            if looks > 10 {
                return true;
            }
            let v = self.bullets[id.0].t.speed;
            let far = v.length() * d.time;
            self.scene.look(d.at, v.unit(), (far - 0.4).max(0.0)).map_or(true, |(_, s)| {
                let s = &self.scene.solids[s.0];
                let size = s.high - s.low;
                // Thin things do not stop bullets.
                size.x.min(size.y).min(size.z) < 0.05
            })
        });
        for (i, f) in self.folk.all.iter().enumerate().skip(1) {
            let soon = f.mind.shoot_at.saturating_sub(self.time) as f64 * 1e-6;
            let to = chest - f.shoulder;
            let far = to.length();
            if f.mind.fires && f.mind.target == Some(0) && f.mind.sees && soon < 0.30 && far > 0.5 {
                let miss = (to - f.barrel * to.dot(f.barrel)).length();
                if miss < 1.0 + far * 0.02 {
                    found.push(Danger { what: Threat::Aimed(i), at: f.shoulder + f.barrel * 0.6, time: soon + 0.03, miss, joules: 0.0 });
                }
            }
        }
        for f in &self.fuses {
            let at = self.loose.bodies[f.body].at;
            let far = (at - chest).length();
            if far < 8.0 {
                found.push(Danger { what: Threat::Fuse(f.body), at, time: f.ends.saturating_sub(self.time) as f64 * 1e-6, miss: far, joules: 0.0 });
            }
        }
        self.dangers = found;
    }

    /// How many times slower time should pass for the player to have a chance.
    pub fn wants_slow(&self) -> f64 {
        self.dangers.iter().map(|d| match d.what {
            // About a second for a bullet that will hit, and less for one that will not.
            Threat::Bullet(_) if d.miss < 0.30 => (0.8 / d.time.max(0.008)).clamp(2.0, 60.0),
            Threat::Bullet(_) => (0.2 / d.time.max(0.008)).clamp(1.5, 5.0),
            Threat::Aimed(_) => 3.5,
            Threat::Fuse(_) => if d.time < 0.35 { 6.0 } else { 1.0 },
        }).fold(1.0, f64::max)
    }

    /// A quick jump aside, the way the player is moving or else to the right.
    pub(crate) fn dodge(&mut self) {
        let able = self.folk.all.first().map_or(1.0, |f| f.vitals.pace());
        let p = &mut self.player;
        if self.time < p.dodge_at || !p.body.grounded || able < 0.3 || p.down > 0.5 {
            return;
        }
        let (sy, cy) = sin_cos(p.yaw);
        let way = v3(-sy, 0.0, -cy) * p.ahead + v3(cy, 0.0, -sy) * p.side;
        let way = if way.length() > 0.1 { way.unit() } else { v3(cy, 0.0, -sy) };
        p.going.leap = (way, self.time + 190 * TICK);
        p.low_rate += 5.0;
        p.dodge_at = self.time + 900 * TICK;
        p.dodging = self.time + 300 * TICK;
        p.cover = None;
    }

    /// Into the nearest place that hides from where the player looks; again: out.
    pub(crate) fn take_cover(&mut self) {
        if self.player.cover.take().is_some() || self.folk.map.walls.is_empty() {
            return;
        }
        let p = &self.player;
        let (sy, cy) = sin_cos(p.yaw);
        let me = [p.body.feet.x, p.body.feet.z];
        let threat = [me[0] - sy * 6.0, me[1] - cy * 6.0];
        let map = &self.folk.map;
        let mut list: Vec<(f64, usize)> = vec![];
        for dz in -15..=15 {
            for dx in -15..=15 {
                let Some(i) = map.at(me[0] + dx as f64 * map.cell, me[1] + dz as f64 * map.cell).filter(|&i| map.free(i)) else { continue };
                let m = map.middle(i);
                let (ex, ez) = (m[0] - me[0], m[1] - me[1]);
                // Rather ahead than behind.
                let ahead = -(ex * sy + ez * cy);
                list.push(((ex * ex + ez * ez).sqrt() - 0.35 * ahead, i));
            }
        }
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        self.player.cover = list.into_iter().take(400).filter(|&(_, i)| map.open(me, map.middle(i)))
            .find_map(|(_, i)| self.hides(map.middle(i), threat).filter(|_| map.around(i).any(|(j, _)| self.folk.tall[j] > 0.7)));
    }

    /// In cover: where the body goes and how low it is. Aiming leans out just as
    /// far as it must, and moving sideways slides along.
    pub(crate) fn covered(&mut self, dt: f64) -> Option<(V3, f64)> {
        let spot = self.player.cover?;
        let p = &self.player;
        let (sy, cy) = sin_cos(p.yaw);
        let threat = [spot.at[0] - sy * 6.0, spot.at[1] - cy * 6.0];
        if p.ahead < -0.5 && !p.aim {
            self.player.cover = None;
            return None;
        }
        let mut at = spot.at;
        if p.side.abs() > 0.3 && !p.aim {
            let next = [at[0] + cy * p.side * 2.0 * dt, at[1] - sy * p.side * 2.0 * dt];
            if self.folk.map.at(next[0], next[1]).is_some_and(|i| self.folk.map.free(i)) && !self.over_map(threat, 1.55, next, 0.75) {
                at = next;
            }
        }
        let now = self.hides(at, threat).unwrap_or(Spot { at, over: true, out: at });
        let now = Spot { at, ..now };
        self.player.cover = Some(now);
        let out = self.player.aim || self.player.trigger;
        let to = if out { now.out } else { now.at };
        let feet = self.player.body.feet;
        let wish = v3(to[0] - feet.x, 0.0, to[1] - feet.z);
        let far = wish.length();
        let wall = self.folk.map.around(self.folk.map.at(at[0], at[1])?).map(|(j, _)| self.folk.tall[j]).fold(0.0, f32::max);
        let low = if out && now.over || wall > 1.5 { 0.0 } else { 1.7 };
        Some((wish.unit() * (far * 9.0).min(5.0), low))
    }
}
