//! What makes the player quicker than the others: a sense for danger just ahead,
//! a dodge, and a body that slides into cover and leans out of it.

use crate::{brain::gap, folk::UP, scene::BulletId, world::{Fate, World, TICK}};
use mechanics::{math::sin_cos, space::{v3, V3}, tactics::passes};

/// Joules that go through skin.
const HURTS: f64 = 20.0;
/// How far ahead the sense reaches (seconds), and how close something must pass.
const AHEAD: f64 = 0.35;
const CLOSE: f64 = 0.45;
/// Cover further than this is not run to (m).
const REACH: f64 = 14.0;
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
    /// For a fuse: 1 when a hand can reach it.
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
        let mine = self.folk.all.first().and_then(|f| f.toss).filter(|t| t.held).map(|t| t.body);
        for f in self.fuses.iter().filter(|f| Some(f.body) != mine) {
            let at = self.loose.bodies[f.body].at;
            let far = (at - chest).length();
            if far < 8.0 {
                found.push(Danger { what: Threat::Fuse(f.body), at, time: f.ends.saturating_sub(self.time) as f64 * 1e-6, miss: far, joules: f64::from((at - me.body.feet).length() < crate::toss::REACH) });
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
            Threat::Fuse(_) if d.time < 0.35 => 6.0,
            // Time to think about a live grenade at one's feet.
            Threat::Fuse(b) => if d.miss < 4.0 && self.loose.bodies[b].speed.length() < 5.0 { 2.5 } else { 1.0 },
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
        (p.cover, p.run_to, p.home) = (None, None, None);
    }

    /// Runs to cover where the player points: at the near side of what the view rests on,
    /// or else the first thing along the view that hides from what lies beyond. The way
    /// goes around obstacles. Any key for walking ends that, the same key again too, and
    /// after arriving the player is free.
    pub(crate) fn take_cover(&mut self) {
        let before = self.player.run_to.take();
        if self.folk.map.walls.is_empty() {
            return;
        }
        let Some((spot, way)) = self.cover_ahead() else {
            self.player.none_there = self.time + 1500 * TICK;
            return;
        };
        if before.is_some_and(|b| (b.at[0] - spot.at[0]).abs() + (b.at[1] - spot.at[1]).abs() < 1.0) {
            return;
        }
        (self.player.run_to, self.player.run_way) = (Some(spot), way);
    }

    /// The cover that the player points at, and the corners of the way there.
    fn cover_ahead(&self) -> Option<(crate::brain::Spot, Vec<[f64; 2]>)> {
        let p = &self.player;
        let (sy, cy) = sin_cos(p.yaw);
        let (feet, me) = (p.body.feet, [p.body.feet.x, p.body.feet.z]);
        let v = self.view();
        let aimed = v3(v.target.x - feet.x, 0.0, v.target.z - feet.z);
        // Looking down at the road in front says where, looking into the distance does not.
        let aimed = Some(-(aimed.x * sy + aimed.z * cy)).filter(|a| *a < REACH + 2.0);
        let map = &self.folk.map;
        let n = (REACH / map.cell) as i32 + 4;
        let mut list: Vec<(f64, usize)> = vec![];
        for dz in -n..=n {
            for dx in -n..=n {
                let Some(i) = map.at(me[0] + dx as f64 * map.cell, me[1] + dz as f64 * map.cell).filter(|&i| map.free(i)) else { continue };
                // Only what has something high enough right in front of it.
                let m = map.middle(i);
                if ![0.35, 0.7].iter().any(|d| map.at(m[0] - sy * d, m[1] - cy * d).is_some_and(|j| self.folk.tall[j] > 0.7)) {
                    continue;
                }
                let (ex, ez) = (m[0] - me[0], m[1] - me[1]);
                let (along, beside) = (-(ex * sy + ez * cy), (ex * cy - ez * sy).abs());
                if along < -0.6 || along > REACH || beside > 1.2 + 0.6 * along.max(0.0) {
                    continue;
                }
                list.push((2.0 * beside + match aimed { Some(a) => (along - a).abs(), None => 0.6 * along.abs() }, i));
            }
        }
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut tried: Vec<[f64; 2]> = vec![];
        for (_, i) in list.into_iter().take(160) {
            let m = map.middle(i);
            let Some((spot, _)) = self.behind(v3(m[0], feet.y, m[1]), p.yaw, None) else { continue };
            // Right beside one that can't be reached is no better.
            if tried.iter().any(|t| (t[0] - m[0]).abs() + (t[1] - m[1]).abs() < 0.8) {
                continue;
            }
            if map.open(me, m) {
                return Some((spot, vec![m]));
            }
            let way = map.way(me, m, |j| if map.free(j) { 0.0 } else { 500.0 });
            if let Some(w) = way.filter(|w| !w.is_empty()) {
                let mut last = me;
                let long = w.iter().map(|q| { let d = gap(*q, last); last = *q; d }).sum::<f64>();
                if long < 1.7 * REACH && w.windows(2).all(|q| map.open(q[0], q[1])) {
                    return Some((spot, w));
                }
            }
            tried.push(m);
            if tried.len() > 6 {
                break;
            }
        }
        None
    }

    /// Cover without a mode. Next to something low or beside an edge, whoever goes
    /// slowly makes himself as small as it needs. Aiming brings the weapon over or
    /// around it, just far enough, and letting go brings it back. Walking keys
    /// always win. Gives where the body goes, if not where the keys say, and how
    /// low it is.
    pub(crate) fn covered(&mut self, dt: f64) -> Option<(Option<V3>, f64)> {
        let p = &self.player;
        let feet = p.body.feet;
        let here = [feet.x, feet.z];
        let keys = p.ahead.abs() + p.side.abs() > 0.1;
        let b = &mut self.folk.all.first_mut()?.blind;
        (b.to, b.leans) = (None, 0.0);
        let p = &self.player;
        let to = |at: [f64; 2], most: f64| {
            let wish = v3(at[0] - feet.x, 0.0, at[1] - feet.z);
            (wish.unit() * (wish.length() * 9.0).min(most), wish.length())
        };
        if let Some(s) = p.run_to {
            while self.player.run_way.first().is_some_and(|q| (q[0] - feet.x).powi(2) + (q[1] - feet.z).powi(2) < 0.09) {
                self.player.run_way.remove(0);
            }
            let p = &self.player;
            // Brakes in time: a body at full speed slides on for more than a metre.
            let far = gap(s.at, here);
            let (wish, _) = to(*p.run_way.first().unwrap_or(&s.at), (9.0 * far).sqrt().min(5.5));
            // Who can't get on gives up after a while.
            self.player.slow = if p.body.speed.length() < 0.3 { self.player.slow + dt } else { 0.0 };
            let p = &self.player;
            if !keys && (far > 0.12 || p.body.speed.length() > 0.7) && p.slow < 1.0 && p.down < 0.3 && p.going.climb.is_none() {
                return Some((Some(wish), 0.0));
            }
            self.player.run_to = None;
        }
        let p = &self.player;
        let busy = p.sprint && keys || p.down > 0.3 || p.prone || p.going.climb.is_some() || !p.body.grounded || self.time < p.dodging;
        let side = self.folk.all.first()?.side;
        let danger = self.folk.all.iter().any(|f| f.side != side && f.vitals.awake && (f.body.feet - feet).length() < 70.0);
        if busy || !danger {
            (self.player.cover, self.player.home, self.player.slow, self.player.lair) = (None, None, 0.0, None);
            return None;
        }
        let (sy, cy) = sin_cos(p.yaw);
        let threat = |at: [f64; 2]| [at[0] - sy * 6.0, at[1] - cy * 6.0];
        // Shooting without aiming is done blindly: only hands and weapon come out.
        let fires = p.trigger || p.fresh;
        let me = &mut self.folk.all[0];
        if fires {
            me.blind.until = self.time + crate::blind::LINGERS;
        }
        let blind = !p.aim && self.time < me.blind.until && me.armed;
        let out = p.aim || blind;
        if keys {
            self.player.home = None;
        }
        // Along a wall it stays low; anywhere else it stands up and goes.
        let p = &self.player;
        let next = if keys {
            let l = (p.ahead * p.ahead + p.side * p.side).sqrt().max(1.0);
            let (a, s) = (p.ahead / l, p.side / l);
            [here[0] + (-sy * a + cy * s) * 0.4, here[1] + (-cy * a - sy * s) * 0.4]
        } else {
            p.home.unwrap_or(here)
        };
        let slow = p.slow + dt;
        let was = p.cover.is_some();
        // The real shapes first. Looking that closely forty times a second is enough.
        let (turn, held, fresh) = (p.yaw, p.cover, self.time < p.nook.0);
        let nook = if fresh { p.nook.1 } else { self.behind(v3(next[0], feet.y, next[1]), turn, held) };
        if !fresh {
            self.player.nook = (self.time + 24 * TICK, nook);
        }
        let wall = nook.map_or_else(|| self.wall_at(next), |n| n.1);
        let spot = nook.map(|n| n.0).or_else(|| if wall > 0.7 { self.hides(next, threat(next)) } else { None });
        let Some(spot) = spot else {
            (self.player.cover, self.player.home) = (None, None);
            // Looking around does not make anybody stand up behind a low wall.
            let p = &mut self.player;
            // The first step away does.
            p.lair = p.lair.filter(|l| gap(l.0, here) < if keys { 0.2 } else { 0.45 });
            let Some((_, low)) = p.lair else {
                p.slow = 0.0;
                return None;
            };
            p.slow = 0.0;
            return Some((None, if out { low.min(0.9) } else { low }));
        };
        self.player.slow = slow;
        // Who walks past something does not duck: only who stops, or was hidden.
        if keys && !was || slow < 0.2 && !out {
            return self.player.lair.filter(|l| gap(l.0, here) < if keys { 0.2 } else { 0.45 }).map(|l| (None, l.1));
        }
        self.player.cover = Some(spot);
        // How low the head must be to hide, and the shoulder to shoot over it.
        let hidden = ((1.0 - (wall - 0.10) / 1.78) / 0.32).clamp(0.0, 1.7);
        let over = ((1.0 - (wall + 0.16) / 1.43) / 0.32).clamp(0.0, 1.7);
        let low = if wall > 1.72 { 0.0 } else { hidden };
        self.player.lair = Some((here, low));
        if blind {
            if let Some(body) = self.hold_blind(0, feet, self.player.yaw, self.player.low, &spot, wall).filter(|b| !keys || spot.over || b.length() < 0.25) {
                // Arms too short: the body moves a little, and back again afterwards.
                self.player.home.get_or_insert(here);
                return Some((if keys { None } else { Some(to([here[0] + body.x, here[1] + body.z], 1.5).0) }, low));
            }
        }
        if out {
            if keys || spot.over {
                return Some((None, if spot.over { over } else { 0.0 }));
            }
            let home = *self.player.home.get_or_insert(here);
            // Only as far as it needs for the barrel to get past the edge.
            let yaw = self.player.yaw;
            let right = v3(cy, 0.0, -sy);
            let at = match self.edge_beside(v3(home[0], feet.y, home[1]), yaw, &spot, 1.40) {
                Some((way, far)) => {
                    // Bending over to that side does a part of it, and the legs stay behind.
                    let aside = right.dot(way);
                    self.folk.all[0].blind.leans = aside.signum();
                    let far = (far + 0.12 - 0.17 * aside - crate::blind::LEAN).max(0.0);
                    [home[0] + way.x * far, home[1] + way.z * far]
                }
                None => spot.out,
            };
            return Some((Some(to(at, 3.2).0), 0.0));
        }
        let Some(home) = self.player.home else { return Some((None, low)) };
        let (wish, far) = to(home, 3.2);
        if far < 0.05 {
            self.player.home = None;
        }
        Some((Some(wish), low))
    }

    /// For the screen: 0 in the open, 1 in cover, 2 on the way there, 3 nothing that way.
    pub fn sheltered(&self) -> u8 {
        let p = &self.player;
        if p.run_to.is_some() { 2 } else if p.cover.is_some() { 1 } else if self.time < p.none_there { 3 } else { 0 }
    }

    /// The side on which the player would lean out of cover: true is left.
    pub(crate) fn open_side(&self) -> Option<bool> {
        let s = self.player.cover.filter(|s| !s.over)?;
        let (sy, cy) = sin_cos(self.player.yaw);
        Some((s.out[0] - s.at[0]) * cy - (s.out[1] - s.at[1]) * sy < 0.0)
    }
}
