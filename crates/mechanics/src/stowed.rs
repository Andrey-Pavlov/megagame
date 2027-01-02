//! Solid objects inside something that bends: crates, barrels, furniture,
//! engines, bodies. They never bend. Each one is fixed to its floor until a
//! blow is harder than its fastening. From then on it flies, bumps into walls,
//! dents or breaks them, and streaming gas drags it along.
//!
//! Sealed ones burst when the gas around them is gone.
//!
//! An object only knows the room it is in, so a thousand objects cost little.
//! For things that fall and pile up among scenery that stands still, see `loose`.

use crate::steady::twist;
use crate::shell::Shell;
use crate::space::{v3, Turn, M3, V3, ZERO};

pub const OUTSIDE: u32 = u32::MAX;
/// Metres per second at which a wall that comes closer to a machine is a blow.
const BLOW: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
pub struct Thing {
    /// What it is, for whoever draws it.
    pub kind: u16,
    pub room: u32,
    /// Half of its length, height and width.
    pub half: V3,
    pub mass: f64,
    /// Acceleration that tears it loose, in m/s2.
    pub holds: f64,
    pub at: V3,
    pub speed: V3,
    pub turn: Turn,
    pub spin: V3,
    /// While fixed: the four corners of the floor under it.
    pub floor: Option<[u32; 4]>,
    /// Sealed with gas inside: its pressure, and the difference its wall holds, in pascal.
    pub sealed: Option<(f64, f64)>,
    was: V3,
    /// Smoothed acceleration of the floor.
    shaken: V3,
}

/// A stream of gas near an object: where it goes to or comes from, kilograms
/// per second towards that place, and the width of the hole in square metres.
#[derive(Clone, Copy, Debug)]
pub struct Draught {
    pub at: V3,
    pub flow: f64,
    pub area: f64,
}

/// A plate as an object sees it, worked out once for all objects in a room.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    middle: V3,
    u: V3,
    v: V3,
    normal: V3,
    plate: u32,
    sides: [u32; 2],
    alive: bool,
}

pub fn faces(shell: &Shell, plates: &[u32], sides: &[[u32; 2]], out: &mut Vec<Face>) {
    out.clear();
    out.extend(plates.iter().map(|&p| {
        let plate = &shell.plates[p as usize];
        let c = plate.corners.map(|c| shell.joints[c as usize].at);
        let u = (c[1] + c[2] - c[0] - c[3]) * 0.5;
        let v = (c[2] + c[3] - c[0] - c[1]) * 0.5;
        Face { middle: (c[0] + c[1] + c[2] + c[3]) * 0.25, u, v, normal: u.cross(v).unit(), plate: p, sides: sides[p as usize], alive: plate.alive }
    }));
}

/// How much things bounce back from metal.
const BOUNCE: f64 = 0.2;
const RUBS: f64 = 0.3;
/// Wind force on a box, compared with a flat plate of its size.
const DRAG: f64 = 1.0;
/// Seconds over which a blow is averaged. Fastenings do not notice shorter ringing.
const SHAKE: f64 = 0.04;

impl Thing {
    /// Fixes it on a floor, given by its corners going around.
    pub fn fixed(kind: u16, room: u32, size: V3, mass: f64, holds: f64, floor: [u32; 4], shell: &mut Shell) -> Thing {
        for c in floor {
            shell.joints[c as usize].mass += mass / 4.0;
        }
        let mut t = Thing {
            kind, room, half: size * 0.5, mass, holds, at: ZERO, speed: ZERO, turn: Turn::NONE, spin: ZERO,
            floor: Some(floor), sealed: None, was: ZERO, shaken: ZERO,
        };
        t.sit(shell, floor);
        t.was = t.speed;
        t
    }

    /// Goes where its floor goes. Gives the floor's speed.
    fn sit(&mut self, shell: &Shell, floor: [u32; 4]) {
        let c = floor.map(|c| &shell.joints[c as usize]);
        let ahead = (c[1].at + c[2].at - c[0].at - c[3].at).unit();
        let side = (c[2].at + c[3].at - c[0].at - c[1].at).unit();
        let up = side.cross(ahead).unit();
        let side = ahead.cross(up);
        self.turn = turn_to(ahead, up, side);
        self.at = (c[0].at + c[1].at + c[2].at + c[3].at) * 0.25 + up * (self.half.y + 0.25);
        self.speed = (c[0].speed + c[1].speed + c[2].speed + c[3].speed) * 0.25;
    }

    /// Called right after everything has been placed and given its speed.
    pub fn settle(&mut self, shell: &Shell) {
        if let Some(f) = self.floor {
            self.sit(shell, f);
            (self.was, self.shaken) = (self.speed, ZERO);
        }
    }

    /// Walks to another floor, for things with legs. Its weight and movement
    /// leave the old floor and go to the new one.
    pub fn walk(&mut self, room: u32, floor: [u32; 4], shell: &mut Shell) {
        let Some(old) = self.floor else { return };
        if old.iter().chain(&floor).any(|c| shell.joints[*c as usize].plates == 0) {
            return;
        }
        let part = self.mass / 4.0;
        if old.iter().any(|c| shell.joints[*c as usize].mass < 2.0 * part) {
            return;
        }
        let mut moved = ZERO;
        for c in old {
            let j = &mut shell.joints[c as usize];
            j.mass -= part;
            moved += j.speed * part;
        }
        for c in floor {
            let j = &mut shell.joints[c as usize];
            j.speed = (j.speed * j.mass + moved * 0.25) * (1.0 / (j.mass + part));
            j.mass += part;
        }
        (self.room, self.floor) = (room, Some(floor));
        self.settle(shell);
    }

    /// Gets hold of a floor again, as a person does who floats about.
    pub fn stand(&mut self, floor: [u32; 4], shell: &mut Shell) {
        if self.floor.is_some() || floor.iter().any(|c| shell.joints[*c as usize].plates == 0) {
            return;
        }
        let part = self.mass / 4.0;
        for c in floor {
            let j = &mut shell.joints[c as usize];
            j.speed = (j.speed * j.mass + self.speed * part) * (1.0 / (j.mass + part));
            j.mass += part;
        }
        (self.floor, self.spin) = (Some(floor), ZERO);
        self.settle(shell);
    }

    /// Is taken off its floor and put somewhere else, such as in a vehicle.
    pub fn leave(&mut self, shell: &mut Shell, room: u32) {
        if let Some(floor) = self.floor.take() {
            for c in floor {
                let j = &mut shell.joints[c as usize];
                j.mass = (j.mass - self.mass / 4.0).max(0.5 * j.mass);
            }
        }
        self.room = room;
        self.spin = ZERO;
    }

    /// True when it has just come loose. Its weight then leaves the floor.
    pub fn hold_on(&mut self, shell: &mut Shell, dt: f64) -> bool {
        let Some(floor) = self.floor else { return false };
        let torn = floor.iter().any(|c| shell.joints[*c as usize].plates == 0);
        if !torn {
            self.sit(shell, floor);
            self.shaken += ((self.speed - self.was) * (1.0 / dt) - self.shaken) * (dt / SHAKE).min(1.0);
            self.was = self.speed;
            if self.shaken.length() < self.holds {
                return false;
            }
        }
        // Take back exactly what the corners carried for it.
        let mut moved = ZERO;
        let mut taken = 0.0;
        for c in floor {
            let least = shell.ballast[c as usize].least;
            let j = &mut shell.joints[c as usize];
            let part = if j.plates == 0 { 0.0 } else { (self.mass / 4.0).min(0.9 * j.mass).min((j.mass - least).max(0.1 * j.mass)) };
            j.mass -= part;
            taken += part;
            moved += j.speed * part;
        }
        if taken > 0.0 {
            self.speed = moved * (1.0 / taken);
            self.mass = taken;
        } else {
            // The floor flew off with the fastening, and took the weight along.
            self.mass *= 1e-3;
            self.room = OUTSIDE;
        }
        self.floor = None;
        // It leaves turning a little, as the floor under it did.
        let edge = |a: usize, b: usize| (shell.joints[floor[a] as usize], shell.joints[floor[b] as usize]);
        let (p, q) = edge(0, 2);
        let r = q.at - p.at;
        self.spin = r.cross(q.speed - p.speed) * (1.0 / r.dot(r).max(0.1));
        true
    }

    /// Bursts when the gas inside pushes harder than its wall can hold. Gives the
    /// pieces, which fly apart with the energy of the gas that was inside.
    pub fn burst(&mut self, around: f64) -> Option<[Thing; 3]> {
        let (inside, holds) = self.sealed?;
        if inside - around <= holds || self.floor.is_some() {
            return None;
        }
        let volume = 8.0 * self.half.x * self.half.y * self.half.z;
        // Half of the work of the gas ends up in the pieces.
        let speed = ((inside - around) * volume / self.mass).sqrt();
        let table = self.turn.table();
        let ways = [v3(1.0, 0.0, 0.0), v3(-0.5, 0.0, 0.75f64.sqrt()), v3(-0.5, 0.0, -(0.75f64.sqrt()))];
        Some(ways.map(|w| {
            let way = table.of(w);
            Thing {
                half: v3(self.half.x * 0.6, self.half.y, self.half.z * 0.15), mass: self.mass / 3.0, sealed: None,
                at: self.at + way * (0.5 * self.half.x), speed: self.speed + way * speed,
                spin: self.spin + table.of(V3::axis(1)).cross(way) * (speed / self.half.length()), ..*self
            }
        }))
    }

    /// Size seen from a direction, as half a thickness.
    fn reach(&self, way: V3) -> f64 {
        let t = self.turn.table().flipped();
        let w = t.of(way);
        w.x.abs() * self.half.x + w.y.abs() * self.half.y + w.z.abs() * self.half.z
    }

    /// Flies on for a moment. Streams of gas pull it along. `density` is of the
    /// gas around it and `sound` the most that gas can stream. Gives the push it got.
    pub fn fly(&mut self, draughts: &[Draught], density: f64, sound: f64, wind_base: V3, dt: f64) -> V3 {
        let mut push = ZERO;
        if density > 1e-4 && !draughts.is_empty() {
            let mut wind = ZERO;
            for d in draughts {
                let line = d.at - self.at;
                let far = line.dot(line);
                // Gas comes from all sides of the half of space before the hole.
                wind += line.unit() * (d.flow / (density * (2.0 * crate::math::PI * far + d.area)));
            }
            let strength = wind.length();
            if strength > sound {
                wind = wind * (sound / strength);
            }
            let past = wind_base + wind - self.speed;
            let h = self.half * 2.0;
            let face = (h.x * h.y + h.y * h.z + h.z * h.x) / 3.0;
            push = past * (0.5 * DRAG * density * past.length() * face);
            // Never faster than the wind itself.
            let most = past.length() * self.mass / dt;
            if push.length() > most {
                push = push * (most / push.length());
            }
            self.speed += push * (dt / self.mass);
        }
        self.at += self.speed * dt;
        self.turn = self.turn.spun(self.spin, dt);
        push * dt
    }

    /// Bumps into the plates around its room. An object that goes through a hole is in the next room from then on.
    pub fn bump(&mut self, shell: &mut Shell, faces: &[Face]) {
        let big = self.half.x + self.half.y + self.half.z + 3.0;
        for f in faces {
            let from = self.at - f.middle;
            // Far away: most plates end here.
            if from.dot(from) > big * big {
                continue;
            }
            let [front, back] = f.sides;
            let way = if front == self.room { f.normal } else { -f.normal };
            let far = from.dot(way);
            let (s, t) = (from.dot(f.u) / f.u.dot(f.u).max(1e-6), from.dot(f.v) / f.v.dot(f.v).max(1e-6));
            if s.abs() > 0.5 || t.abs() > 0.5 {
                continue;
            }
            if !f.alive {
                if far < 0.0 && far > -3.0 {
                    self.room = if front == self.room { back } else { front };
                    return;
                }
                continue;
            }
            let deep = self.reach(way) - far;
            if deep <= 0.0 || far < -2.0 {
                continue;
            }
            let corners = shell.plates[f.plate as usize].corners;
            let c = corners.map(|c| shell.joints[c as usize]);
            let share = [(0.5 - s) * (0.5 - t), (0.5 + s) * (0.5 - t), (0.5 + s) * (0.5 + t), (0.5 - s) * (0.5 + t)];
            let (mut wall, mut light) = (ZERO, 1.0 / self.mass);
            for k in 0..4 {
                wall += c[k].speed * share[k];
                light += share[k] * share[k] / c[k].mass;
            }
            let arm = way * -self.reach(way);
            let past = self.speed + self.spin.cross(arm) - wall;
            let into = -past.dot(way);
            let hit = ((1.0 + BOUNCE) * into.max(0.0) + (deep * 5.0).min(3.0) * (into > -1.0) as u8 as f64) / light;
            let slide = past + way * into;
            let rub = slide * -(RUBS * hit / slide.length().max(1e-9)).min(0.3 / light);
            let blow = way * hit + rub;
            self.speed += blow * (1.0 / self.mass);
            // The spin of a box of this size, taken as a ball.
            let size = self.half.dot(self.half) * 0.33;
            self.spin += arm.cross(rub) * (1.0 / (self.mass * size));
            let fast = self.spin.length();
            if fast > 25.0 {
                self.spin = self.spin * (25.0 / fast);
            }
            for k in 0..4 {
                let j = &mut shell.joints[corners[k] as usize];
                j.speed -= blow * (share[k] / j.mass);
            }
        }
    }

    /// Corners of a structure that may reach this object soon.
    pub fn near(&self, shell: &Shell, margin: f64) -> Vec<u32> {
        let far = self.half.length() + margin;
        let close = |p: V3| p.x.abs() < far && p.y.abs() < far && p.z.abs() < far;
        (0..shell.joints.len() as u32).filter(|i| shell.joints[*i as usize].plates > 0 && close(shell.joints[*i as usize].at - self.at)).collect()
    }

    /// A solid object does not let metal through: corners of a structure that
    /// end up inside are pushed out. Gives how hard that turns the object about its middle, if any did.
    pub fn block(&mut self, shell: &mut Shell, near: &[u32], own: bool) -> Option<V3> {
        let table = self.turn.table();
        let back = table.flipped();
        let round = self.half.length();
        let fixed = self.floor;
        let (mut any, mut turning) = (false, ZERO);
        for &i in near {
            let i = i as usize;
            if shell.joints[i].plates == 0 {
                continue;
            }
            let from = shell.joints[i].at - self.at;
            if from.x.abs() > round || from.y.abs() > round || from.z.abs() > round {
                continue;
            }
            let p = back.of(from);
            let left = self.half - v3(p.x.abs(), p.y.abs(), p.z.abs());
            if left.x <= 0.0 || left.y <= 0.0 || left.z <= 0.0 || (own && fixed.is_some_and(|f| f.contains(&(i as u32)))) {
                continue;
            }
            // Out through the nearest side.
            let (axis, deep) = [left.x, left.y, left.z].into_iter().enumerate().fold((0, f64::MAX), |a, b| if b.1 < a.1 { b } else { a });
            let way = table.of(V3::axis(axis) * p.array()[axis].signum());
            let light = 1.0 / shell.joints[i].mass + 1.0 / self.mass;
            let into = (self.speed - shell.joints[i].speed).dot(way);
            // A machine that is still bolted down may touch the walls of its own
            // room a little, as built. Only a blow counts then, or it would shake the whole ship.
            let push = if own && fixed.is_some() { 0.0 } else { (deep * 10.0).min(5.0) * (into > -1.0) as u8 as f64 };
            let into = if own && fixed.is_some() && into < BLOW { 0.0 } else { into.max(0.0) };
            let hit = (into + push) / light;
            if hit <= 0.0 {
                continue;
            }
            let j = &mut shell.joints[i];
            j.speed += way * (hit / j.mass);
            self.speed -= way * (hit / self.mass);
            turning -= from.cross(way * hit);
            any |= hit > 0.0;
        }
        any.then_some(turning)
    }

    /// Hands a change of speed, since it was `before`, and what turns it, on to the floor it is fixed to.
    pub fn lean(&self, before: V3, turning: V3, shell: &mut Shell) {
        let Some(floor) = self.floor else { return };
        let there = |c: &&u32| shell.joints[**c as usize].plates > 0;
        let heavy: f64 = floor.iter().filter(there).map(|c| shell.joints[*c as usize].mass).sum();
        let blow = (self.speed - before) * self.mass;
        let points: Vec<(V3, f64)> = floor.iter().filter(there).map(|c| (shell.joints[*c as usize].at, shell.joints[*c as usize].mass)).collect();
        let middle = points.iter().fold(ZERO, |s, p| s + p.0 * (p.1 / heavy));
        let (_, turn) = twist(&points, turning + (self.at - middle).cross(blow));
        for c in floor {
            let j = &mut shell.joints[c as usize];
            if j.plates > 0 {
                j.speed += blow * (1.0 / heavy) + turn.cross(j.at - middle);
            }
        }
    }
}

/// The rotation that turns the three axes into these directions.
fn turn_to(x: V3, y: V3, z: V3) -> Turn {
    let m = M3([v3(x.x, y.x, z.x), v3(x.y, y.y, z.y), v3(x.z, y.z, z.z)]).0;
    let (a, b, c) = (m[0].x, m[1].y, m[2].z);
    let root = |v: f64| v.max(0.0).sqrt() / 2.0;
    let (mut w, mut i, mut j, mut k) = (root(1.0 + a + b + c), root(1.0 + a - b - c), root(1.0 - a + b - c), root(1.0 - a - b + c));
    // The largest part is safe to divide by; it gives the signs of the others.
    if w >= i && w >= j && w >= k {
        i = i.copysign(m[2].y - m[1].z);
        j = j.copysign(m[0].z - m[2].x);
        k = k.copysign(m[1].x - m[0].y);
    } else if i >= j && i >= k {
        w = w.copysign(m[2].y - m[1].z);
        j = j.copysign(m[0].y + m[1].x);
        k = k.copysign(m[0].z + m[2].x);
    } else if j >= k {
        w = w.copysign(m[0].z - m[2].x);
        i = i.copysign(m[0].y + m[1].x);
        k = k.copysign(m[1].z + m[2].y);
    } else {
        w = w.copysign(m[1].x - m[0].y);
        i = i.copysign(m[0].z + m[2].x);
        j = j.copysign(m[1].z + m[2].y);
    }
    let l = (w * w + i * i + j * j + k * k).sqrt().max(1e-9);
    Turn { w: w / l, v: v3(i / l, j / l, k / l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Metal;

    /// One floor of 3 by 3 plates in the plane y = 0, room 0 above, space below.
    fn floor() -> (Shell, Vec<u32>, Vec<[u32; 2]>) {
        let mut s = Shell { rib_height: 0.25, ..Shell::default() };
        s.metals.push(Metal { name: "steel".into(), density: 7850.0, yields: 355e6, stiffness: 18e9, tears: 0.15, necks: 0.0, quickens: 0.0, shatters: false });
        for i in 0..4 {
            for k in 0..4 {
                s.add_joint(v3(i as f64 * 2.0, 0.0, k as f64 * 2.0));
            }
        }
        for i in 0..3 {
            for k in 0..3 {
                let a = i * 4 + k;
                s.add_plate([a, a + 1, a + 5, a + 4], 0, 0.02);
            }
        }
        s.finish(1e-3);
        (s, (0..9).collect(), vec![[0, OUTSIDE]; 9])
    }

    fn crate_on(s: &mut Shell) -> Thing {
        Thing::fixed(0, 0, v3(1.0, 1.0, 1.0), 200.0, 50.0, [5, 9, 10, 6], s)
    }

    /// Turning the axes into a direction and back gives the same directions.
    #[test]
    fn stands_upright_on_its_floor() {
        let (mut s, _, _) = floor();
        let t = crate_on(&mut s);
        assert!((t.at - v3(3.0, 0.75, 3.0)).length() < 1e-9, "{:?}", t.at);
        assert!((t.turn.table().of(v3(0.0, 1.0, 0.0)) - v3(0.0, 1.0, 0.0)).length() < 1e-9);
        let turned = turn_to(v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0), v3(-1.0, 0.0, 0.0));
        assert!((turned.table().of(v3(1.0, 0.0, 0.0)) - v3(0.0, 0.0, 1.0)).length() < 1e-9);
    }

    /// A soft jolt leaves a crate where it is. A hard one tears it loose, and
    /// weight and movement stay the same.
    #[test]
    fn comes_loose_from_a_hard_blow() {
        for (jolt, loose) in [(0.05, false), (8.0, true)] {
            let (mut s, _, _) = floor();
            let mut t = crate_on(&mut s);
            t.settle(&s);
            s.joints.iter_mut().for_each(|j| j.speed.x = jolt);
            let before = s.motion();
            let mut came = false;
            for _ in 0..10 {
                came |= t.hold_on(&mut s, 0.004);
            }
            assert_eq!(came, loose);
            let (m, p) = s.motion();
            let (tm, tp) = if loose { (t.mass, t.speed * t.mass) } else { (0.0, ZERO) };
            assert!((m + tm - before.0).abs() < 1e-6 && (p + tp - before.1).length() < 1e-6);
        }
    }

    /// Air that rushes out of a hole takes a light chair along quickly and a
    /// heavy machine hardly at all. Both pass through the hole into space.
    #[test]
    fn rushing_air_drags_things_out() {
        let mut speeds = vec![];
        for mass in [10.0, 5000.0] {
            let (mut s, plates, sides) = floor();
        let mut list = vec![];
            let mut t = crate_on(&mut s);
            (t.floor, t.mass, t.at) = (None, mass, v3(3.0, 3.0, 3.0));
            s.tear_off(4);
            let hole = Draught { at: v3(3.0, 0.0, 3.0), flow: 900.0, area: 4.0 };
            for _ in 0..250 {
                if t.room == 0 {
                    t.fly(&[hole], 1.0, 340.0, ZERO, 0.004);
                    faces(&s, &plates, &sides, &mut list);
                    t.bump(&mut s, &list);
                } else {
                    t.fly(&[], 0.0, 340.0, ZERO, 0.004);
                }
            }
            speeds.push((t.speed.length(), t.room));
        }
        assert!(speeds[0].0 > 40.0 && speeds[0].1 == OUTSIDE, "{speeds:?}");
        assert!(speeds[1].0 < 10.0, "{speeds:?}");
    }

    /// A sealed drum bursts when the air around it is gone, not before, and its
    /// pieces together weigh and move the same.
    #[test]
    fn sealed_drums_burst_in_a_vacuum() {
        let (mut s, _, _) = floor();
        let mut t = crate_on(&mut s);
        (t.floor, t.sealed, t.speed) = (None, Some((1e5, 0.8e5)), v3(3.0, 0.0, 0.0));
        assert!(t.burst(1e5).is_none() && t.burst(0.5e5).is_none());
        let parts = t.burst(0.0).unwrap();
        let sum = parts.iter().fold(ZERO, |p, q| p + q.speed * q.mass);
        assert!((sum - t.speed * t.mass).length() < 1e-6 * t.mass);
        assert!((parts[0].speed - t.speed).length() > 5.0);
    }

    /// A thrown object does not pass through a whole floor, and pushes it.
    #[test]
    fn hits_the_floor() {
        let (mut s, plates, sides) = floor();
        let mut list = vec![];
        let mut t = crate_on(&mut s);
        (t.floor, t.at, t.speed) = (None, v3(3.0, 3.0, 3.0), v3(0.0, -15.0, 0.0));
        s.joints.iter_mut().for_each(|j| j.mass = 500.0);
        let before = t.speed * t.mass + s.motion().1;
        for step in 0..500 {
            s.pull();
            s.go(1e-3);
            if step % 4 == 0 {
                t.fly(&[], 1.0, 340.0, ZERO, 0.004);
                faces(&s, &plates, &sides, &mut list);
                t.bump(&mut s, &list);
            }
        }
        assert!(t.room == 0 && t.at.y > s.joints[5].at.y, "{t:?}");
        assert!((t.speed * t.mass + s.motion().1 - before).length() < 1e-6 * before.length());
    }
}
