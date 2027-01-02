//! Things that hit thin metal from outside: shells, rail shots, splinters and
//! rocks. A shot is so small that it only makes a hole; a rock pushes the metal
//! aside and may break up itself. Shells can carry a charge that goes off some
//! time after the first wall. Who owns the rooms decides what gas and people do.
//!
//! A shot goes through a plate when its movement can pay for shearing out a
//! plug. What speed is left follows Recht and Ipson (1963): it shares its
//! movement with the plug. How much a very fast shot widens its hole and how
//! many splinters a plug gives are estimates.

use crate::blast;
use crate::chance::Chance;
use crate::math::{cube_root, PI};
use crate::shell::Shell;
use crate::space::{v3, V3, ZERO};
use std::collections::HashMap;

pub const OUTSIDE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub at: V3,
    pub speed: V3,
    pub mass: f64,
    /// Width, in metres.
    pub wide: f64,
    /// Kilograms of explosive (as TNT), and seconds from the first wall until it goes off.
    pub charge: f64,
    pub fuse: f64,
    /// Seconds since the first wall, if it has met one.
    pub since: Option<f64>,
    pub room: u32,
    /// Made by a shell or a wall that broke.
    pub splinter: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Rock {
    pub at: V3,
    pub speed: V3,
    pub turn: V3,
    pub radius: f64,
    pub mass: f64,
    /// Pressure at which it breaks up, in pascal.
    pub strength: f64,
}

/// A hole in a plate: where, counted from corner 0 along its sides (0 to 1), and how wide.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub plate: u32,
    pub u: f64,
    pub v: f64,
    pub radius: f64,
    pub time: f64,
}

/// An explosion, and the room it is in.
#[derive(Clone, Copy, Debug)]
pub struct Burst {
    pub at: V3,
    pub charge: f64,
    pub room: u32,
    pub time: f64,
}

#[derive(Clone, Debug)]
pub struct Strike {
    pub shots: Vec<Shot>,
    pub rocks: Vec<Rock>,
    pub holes: Vec<Hole>,
    pub bursts: Vec<Burst>,
    /// The way of every shot inside a room during the last step: from, to, room, only a splinter.
    pub paths: Vec<(V3, V3, u32, bool)>,
    /// Something has touched the metal.
    pub touched: bool,
    chance: Chance,
    squares: HashMap<[i32; 3], Vec<u32>>,
    low: V3,
    high: V3,
    left: u32,
    time: f64,
}

const SQUARE: f64 = 4.0;
/// Steps that one sorting of the plates serves, and how far metal may move meanwhile.
const SERVES: u32 = 16;
const SPARE: f64 = 1.5;
/// Shearing strength compared with the strength at which metal starts to bend.
const SHEAR: f64 = 0.75;
/// A hole gets this much wider for every km/s.
const WIDENS: f64 = 0.35;
/// Splinters from one plug, and from one shell.
const FROM_PLUG: usize = 5;
const FROM_SHELL: usize = 48;
/// Splinters at the same time, and rocks. More would cost too much.
const MOST_SPLINTERS: usize = 700;
const MOST_ROCKS: usize = 90;
const SMALLEST_ROCK: f64 = 0.7;
/// Slower than this a shot stays where it is, m/s.
const STOPS: f64 = 40.0;
/// Speed that explosive gives to its casing (Gurney), m/s.
const GURNEY: f64 = 2440.0;
/// Speed of the gas of an explosion in a vacuum, m/s.
const GAS: f64 = 2700.0;

fn square(p: V3) -> [i32; 3] {
    [p.x, p.y, p.z].map(|v| (v / SQUARE).floor() as i32)
}

/// Where a line from p along d crosses a plate: share of the line, and place on the plate.
fn crossing(p: V3, d: V3, c: &[V3; 4]) -> Option<(f64, f64, f64)> {
    for (a, b, e, first) in [(c[0], c[1], c[2], true), (c[0], c[2], c[3], false)] {
        let (x, y) = (b - a, e - a);
        let h = d.cross(y);
        let area = x.dot(h);
        if area.abs() < 1e-12 {
            continue;
        }
        let s = p - a;
        let i = s.dot(h) / area;
        let q = s.cross(x);
        let j = d.dot(q) / area;
        let t = y.dot(q) / area;
        if i >= 0.0 && j >= 0.0 && i + j <= 1.0 && (0.0..1.0).contains(&t) {
            return Some(if first { (t, i + j, j) } else { (t, i, i + j) });
        }
    }
    None
}

impl Strike {
    pub fn new(seed: u64) -> Strike {
        Strike {
            shots: vec![], rocks: vec![], holes: vec![], bursts: vec![], paths: vec![], touched: false, chance: Chance::new(seed),
            squares: HashMap::new(), low: ZERO, high: ZERO, left: 0, time: 0.0,
        }
    }

    pub fn done(&self) -> bool {
        self.shots.is_empty() && self.rocks.is_empty()
    }

    fn any(&mut self) -> V3 {
        loop {
            let v = v3(self.chance.next() * 2.0 - 1.0, self.chance.next() * 2.0 - 1.0, self.chance.next() * 2.0 - 1.0);
            if v.dot(v) < 1.0 && v.dot(v) > 0.01 {
                return v.unit();
            }
        }
    }

    fn sort(&mut self, shell: &Shell) {
        let far = v3(1e18, 1e18, 1e18);
        (self.low, self.high) = shell.joints.iter().filter(|j| j.plates > 0).fold((far, -far), |(l, h), j| (l.min(j.at), h.max(j.at)));
        let wide = v3(SPARE, SPARE, SPARE);
        (self.low, self.high) = (self.low - wide, self.high + wide);
        self.squares.values_mut().for_each(Vec::clear);
        self.left = SERVES;
        let reach = self.rocks.iter().map(|r| r.radius).fold(0.0, f64::max);
        let near = |p: V3, more: f64| p.x > self.low.x - more && p.y > self.low.y - more && p.z > self.low.z - more
            && p.x < self.high.x + more && p.y < self.high.y + more && p.z < self.high.z + more;
        let soon = self.shots.iter().any(|s| near(s.at, s.speed.length() * 0.001 * SERVES as f64 + 2.0))
            || self.rocks.iter().any(|r| near(r.at, reach + 30.0));
        if !soon {
            return;
        }
        for (i, p) in shell.plates.iter().enumerate() {
            let c = p.corners.map(|c| shell.joints[c as usize].at);
            let (l, h) = (c[0].min(c[1]).min(c[2]).min(c[3]) - wide, c[0].max(c[1]).max(c[2]).max(c[3]) + wide);
            // A hole that has been pulled far open says nothing any more.
            if !p.alive && (h - l).length() > 14.0 {
                continue;
            }
            let (a, b) = (square(l), square(h));
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        self.squares.entry([x, y, z]).or_default().push(i as u32);
                    }
                }
            }
        }
    }

    /// Nothing flies here, but time goes on.
    pub fn wait(&mut self, dt: f64) {
        self.time += dt;
    }

    /// Moves everything on. `sides` are the rooms in front of and behind each plate.
    pub fn step(&mut self, shell: &mut Shell, sides: &[[u32; 2]], dt: f64) {
        self.paths.clear();
        self.time += dt;
        if self.done() {
            return;
        }
        if self.left == 0 {
            self.sort(shell);
        }
        self.left -= 1;
        let mut shots = std::mem::take(&mut self.shots);
        let mut fresh = vec![];
        let splinters = shots.iter().filter(|s| s.splinter).count();
        shots.retain_mut(|s| self.fly(s, shell, sides, dt, splinters, &mut fresh));
        shots.append(&mut fresh);
        self.shots = shots;
        self.roll(shell, dt);
    }

    /// One step of one shot. False when it is over.
    fn fly(&mut self, s: &mut Shot, shell: &mut Shell, sides: &[[u32; 2]], dt: f64, splinters: usize, fresh: &mut Vec<Shot>) -> bool {
        let way = s.speed * dt;
        let (from, to) = (s.at, s.at + way);
        s.at = to;
        let inside = |p: V3| p.x > self.low.x && p.y > self.low.y && p.z > self.low.z && p.x < self.high.x && p.y < self.high.y && p.z < self.high.z;
        let parts = (way.length() / 1.5).ceil().max(1.0) as usize;
        let mut plates: Vec<u32> = vec![];
        for n in 0..=parts {
            let p = from + way * (n as f64 / parts as f64);
            if inside(p) {
                plates.extend(self.squares.get(&square(p)).into_iter().flatten());
            }
        }
        if plates.is_empty() {
            // Gone for good, once it has passed the ship.
            let middle = (self.low + self.high) * 0.5;
            let past = (from - middle).dot(way) > 0.0;
            return !(past && (from - middle).length() > if s.splinter { 160.0 } else { 900.0 });
        }
        plates.sort_unstable();
        plates.dedup();
        let mut met: Vec<(f64, u32, f64, f64)> = plates.iter().filter_map(|&p| {
            let c = shell.plates[p as usize].corners.map(|c| shell.joints[c as usize].at);
            crossing(from, way, &c).map(|(t, u, v)| (t, p, u, v))
        }).collect();
        met.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut last = from;
        for (t, p, u, v) in met {
            let place = from + way * t;
            let plate = shell.plates[p as usize];
            let normal = shell.normal(&plate).unit();
            let slant = s.speed.unit().dot(normal);
            let [front, back] = sides[p as usize];
            let next = if slant < 0.0 { back } else { front };
            if s.room != OUTSIDE {
                self.paths.push((last, place, s.room, s.splinter));
            }
            last = place;
            if !plate.alive {
                s.room = next;
                continue;
            }
            self.touched = true;
            s.since.get_or_insert(0.0);
            let metal = &shell.metals[plate.metal as usize];
            let (fast, thick) = (s.speed.length(), plate.thickness / slant.abs().max(0.25));
            let wide = s.wide * (1.0 + WIDENS * fast / 1000.0);
            let work = 0.5 * PI * wide * SHEAR * metal.yields * thick * thick;
            let plug = (metal.density * PI / 4.0 * wide * wide * plate.thickness).min(0.3 * plate.mass);
            let left = fast * fast - 2.0 * work / s.mass;
            let corners = plate.corners;
            let part = [(1.0 - u) * (1.0 - v), u * (1.0 - v), u * v, (1.0 - u) * v];
            let shatters = metal.shatters;
            if left <= STOPS * STOPS {
                // It glances off, or stays in the wall and gives it all its movement.
                let glances = slant.abs() < 0.3 && fast > 2.0 * STOPS;
                let after = if glances { (s.speed - normal * (1.6 * s.speed.dot(normal))) * 0.8 } else { ZERO };
                self.give(shell, corners, part, (s.speed - after) * s.mass);
                if glances {
                    s.speed = after;
                    s.at = place + after * (dt * (1.0 - t));
                    return true;
                }
                s.speed = ZERO;
                if s.charge > 0.0 {
                    s.at = place;
                    self.burst(s, shell, fresh);
                }
                return false;
            }
            let after = s.speed.unit() * (left.sqrt() * s.mass / (s.mass + plug));
            // The plug breaks up into splinters that fly on in a cone.
            let mut kept = (s.speed - after) * s.mass;
            if plug > 0.05 && splinters + fresh.len() < MOST_SPLINTERS {
                let speed = after.length();
                for _ in 0..FROM_PLUG {
                    let v = after * (0.5 + 0.4 * self.chance.next()) + self.any() * (0.3 * speed);
                    let m = plug / FROM_PLUG as f64;
                    kept -= v * m;
                    fresh.push(Shot { at: place + s.speed.unit() * 0.02, speed: v, mass: m, wide: 0.6 * cube_root(m / metal.density) + 0.004,
                        charge: 0.0, fuse: 0.0, since: Some(0.0), room: next, splinter: true });
                }
                for c in corners {
                    let j = &mut shell.joints[c as usize];
                    j.mass -= (plug / 4.0).min(0.1 * j.mass);
                }
            }
            self.give(shell, corners, part, kept);
            self.holes.push(Hole { plate: p, u, v, radius: wide / 2.0, time: self.time });
            // A brittle plate does not survive a big hole, and no plate survives losing half of itself.
            let gone: f64 = self.holes.iter().filter(|h| h.plate == p).map(|h| PI * h.radius * h.radius).sum();
            if gone > 0.4 * plate.size || (shatters && wide > 0.05) {
                shell.tear_off(p);
            }
            s.speed = after;
            s.room = next;
            s.at = place + after * (dt * (1.0 - t));
            if s.splinter && after.length() < 2.0 * STOPS {
                self.give(shell, corners, part, after * s.mass);
                return false;
            }
        }
        if s.room != OUTSIDE {
            self.paths.push((last, s.at, s.room, s.splinter));
        }
        if let Some(since) = &mut s.since {
            *since += dt;
            if s.charge > 0.0 && *since >= s.fuse {
                self.burst(s, shell, fresh);
                return false;
            }
        }
        true
    }

    fn give(&self, shell: &mut Shell, corners: [u32; 4], part: [f64; 4], push: V3) {
        for (c, part) in corners.into_iter().zip(part) {
            let j = &mut shell.joints[c as usize];
            j.speed += push * (part / j.mass);
        }
    }

    /// The charge goes off: it shoves what is near and throws its casing around.
    fn burst(&mut self, s: &Shot, shell: &mut Shell, fresh: &mut Vec<Shot>) {
        self.bursts.push(Burst { at: s.at, charge: s.charge, room: s.room, time: self.time });
        let reach = 5.0 * cube_root(s.charge);
        let near = |p: V3| (p - s.at).length() < reach;
        for i in 0..shell.plates.len() {
            let plate = shell.plates[i];
            if !plate.alive || !near(shell.joints[plate.corners[0] as usize].at) {
                continue;
            }
            let line = shell.middle(&plate) - s.at;
            let far = line.length().max(0.3);
            let normal = shell.normal(&plate);
            // In a vacuum only the gas of the charge itself pushes.
            let hard = if s.room == OUTSIDE { s.charge * GAS / (4.0 * PI * far * far).max(1.0) } else { blast::shove(s.charge, far) };
            let push = normal * (hard * line.unit().dot(normal.unit()));
            // Faster than this, bending cannot stop the plate any more.
            let metal = &shell.metals[plate.metal as usize];
            let thrown = push.length() / plate.mass;
            let most = (2.0 * metal.yields * shell.tears_at(&plate) / metal.density).sqrt();
            for c in plate.corners {
                let j = &mut shell.joints[c as usize];
                j.speed += push * (0.25 / j.mass);
            }
            if thrown > most {
                shell.tear_off(i as u32);
            }
        }
        let case = s.mass - s.charge;
        let speed = blast::fragment_speed(s.charge, case, GURNEY);
        let first = fresh.len();
        let mut sum = ZERO;
        for _ in 0..FROM_SHELL {
            let v = self.any() * (speed * (0.8 + 0.3 * self.chance.next()));
            sum += v;
            let m = case / FROM_SHELL as f64;
            fresh.push(Shot { at: s.at, speed: s.speed + v, mass: m, wide: 0.6 * cube_root(m / 7850.0), charge: 0.0, fuse: 0.0,
                since: Some(0.0), room: s.room, splinter: true });
        }
        let extra = sum * (1.0 / FROM_SHELL as f64);
        fresh[first..].iter_mut().for_each(|f| f.speed -= extra);
    }

    /// Rocks push away the metal they touch, and are pushed back.
    fn roll(&mut self, shell: &mut Shell, dt: f64) {
        let mut rocks = std::mem::take(&mut self.rocks);
        let mut pieces = vec![];
        let many = rocks.len();
        rocks.retain_mut(|r| {
            r.at += r.speed * dt;
            let more = r.radius + 1.0;
            if r.at.x < self.low.x - more || r.at.y < self.low.y - more || r.at.z < self.low.z - more
                || r.at.x > self.high.x + more || r.at.y > self.high.y + more || r.at.z > self.high.z + more {
                let middle = (self.low + self.high) * 0.5;
                return (r.at - middle).dot(r.speed) < 0.0 || (r.at - middle).length() < 900.0;
            }
            let (a, b) = (square(r.at - v3(r.radius, r.radius, r.radius)), square(r.at + v3(r.radius, r.radius, r.radius)));
            let mut plates: Vec<u32> = vec![];
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        plates.extend(self.squares.get(&[x, y, z]).into_iter().flatten());
                    }
                }
            }
            plates.sort_unstable();
            plates.dedup();
            let mut pressed = 0.0;
            for p in plates {
                let plate = shell.plates[p as usize];
                if !plate.alive {
                    continue;
                }
                let c = plate.corners.map(|c| shell.joints[c as usize]);
                let middle = (c[0].at + c[1].at + c[2].at + c[3].at) * 0.25;
                let (u, v) = ((c[1].at + c[2].at - c[0].at - c[3].at) * 0.5, (c[2].at + c[3].at - c[0].at - c[1].at) * 0.5);
                let from = r.at - middle;
                let (x, y) = ((from.dot(u) / u.dot(u).max(1e-6)).clamp(-0.5, 0.5), (from.dot(v) / v.dot(v).max(1e-6)).clamp(-0.5, 0.5));
                let line = middle + u * x + v * y - r.at;
                let far = line.length();
                let deep = r.radius - far;
                if deep <= 0.0 || far < 1e-6 {
                    continue;
                }
                self.touched = true;
                let way = line * (1.0 / far);
                let share = [(0.5 - x) * (0.5 - y), (0.5 + x) * (0.5 - y), (0.5 + x) * (0.5 + y), (0.5 - x) * (0.5 + y)];
                let (mut wall, mut light) = (ZERO, 1.0 / r.mass);
                for k in 0..4 {
                    wall += c[k].speed * share[k];
                    light += share[k] * share[k] / c[k].mass;
                }
                let into = (r.speed - wall).dot(way);
                // Takes the speed away in a few steps and squeezes metal out of the rock.
                let hit = (0.5 * into.max(0.0) + (deep * 8.0).min(6.0) * (into > -2.0) as u8 as f64) / light;
                for k in 0..4 {
                    let j = &mut shell.joints[plate.corners[k] as usize];
                    j.speed += way * (hit * share[k] / j.mass);
                }
                r.speed -= way * (hit / r.mass);
                pressed += hit / dt;
            }
            if pressed > r.strength * PI * r.radius * r.radius && r.radius * 0.5 > SMALLEST_ROCK && many + pieces.len() < MOST_ROCKS {
                pieces.extend(self.crumble(r));
                return false;
            }
            true
        });
        rocks.append(&mut pieces);
        self.rocks = rocks;
    }

    /// Eight pieces that together weigh and move the same.
    fn crumble(&mut self, r: &Rock) -> Vec<Rock> {
        // The pressure that broke it also drives the pieces apart.
        let apart = 4.0 * (r.strength / (r.mass / (4.0 / 3.0 * PI * r.radius * r.radius * r.radius))).sqrt() * 0.25;
        let mut out: Vec<Rock> = (0..8).map(|n| {
            let corner = v3([-1.0, 1.0][n & 1], [-1.0, 1.0][n >> 1 & 1], [-1.0, 1.0][n >> 2]) * (1.0 / 3f64.sqrt());
            let odd = 0.75 + 0.5 * self.chance.next();
            Rock { at: r.at + corner * (0.55 * r.radius), speed: r.speed + corner * apart + self.any() * (0.3 * apart), turn: self.any() * 2.0,
                radius: 0.5 * r.radius * odd, mass: r.mass / 8.0 * odd * odd * odd, strength: r.strength * 1.5 }
        }).collect();
        // Weight and movement come out exactly.
        let mass: f64 = out.iter().map(|p| p.mass).sum();
        out.iter_mut().for_each(|p| p.mass *= r.mass / mass);
        let moved = out.iter().fold(ZERO, |s, p| s + p.speed * p.mass) * (1.0 / r.mass) - r.speed;
        out.iter_mut().for_each(|p| p.speed -= moved);
        out
    }

    /// Movement of all that flies, for checks.
    pub fn motion(&self) -> V3 {
        self.shots.iter().fold(ZERO, |s, p| s + p.speed * p.mass) + self.rocks.iter().fold(ZERO, |s, p| s + p.speed * p.mass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Metal;

    /// Walls of 5 by 5 steel plates, one behind the other, 4 metres apart; room n lies behind wall n.
    fn walls(count: u32, thick: f64) -> (Shell, Vec<[u32; 2]>) {
        let mut s = Shell { rib_height: 0.25, ..Shell::default() };
        s.metals.push(Metal { name: "steel".into(), density: 7850.0, yields: 355e6, stiffness: 18e9, tears: 0.06, necks: 0.5, quickens: 4000.0, shatters: false });
        let mut sides = vec![];
        for n in 0..count {
            for y in 0..6 {
                for z in 0..6 {
                    s.add_joint(v3(n as f64 * 4.0, y as f64 * 2.0 - 5.0, z as f64 * 2.0 - 5.0));
                }
            }
            for y in 0..5 {
                for z in 0..5 {
                    let a = n * 36 + y * 6 + z;
                    let p = s.add_plate([a, a + 1, a + 7, a + 6], 0, thick);
                    let before = if n == 0 { OUTSIDE } else { n - 1 };
                    let ahead = s.normal(&s.plates[p as usize]).x > 0.0;
                    sides.push(if ahead { [n, before] } else { [before, n] });
                }
            }
        }
        s.finish(1e-3);
        (s, sides)
    }

    fn shot(speed: f64, mass: f64, wide: f64) -> Shot {
        Shot { at: v3(-10.0, 0.3, 0.2), speed: v3(speed, 0.0, 0.0), mass, wide, charge: 0.0, fuse: 0.0, since: None, room: OUTSIDE, splinter: false }
    }

    fn play(k: &mut Strike, s: &mut Shell, sides: &[[u32; 2]], steps: usize) {
        for _ in 0..steps {
            k.step(s, sides, 1e-3);
            s.pull();
            s.go(1e-3);
        }
    }

    /// A fast heavy shell goes through five walls and leaves five holes; a slow
    /// light one stays in the first; no movement is made or lost.
    #[test]
    fn shells_go_through_or_stay() {
        for (speed, mass, holes) in [(800.0, 100.0, 5), (150.0, 2.0, 0)] {
            let (mut s, sides) = walls(5, 0.02);
            let mut k = Strike::new(3);
            k.shots.push(shot(speed, mass, 0.15));
            let before = k.motion() + s.motion().1;
            play(&mut k, &mut s, &sides, 100);
            assert_eq!(k.holes.iter().filter(|h| h.radius > 0.07).count(), holes);
            assert!((k.motion() + s.motion().1 - before).length() < 0.02 * before.length(), "{:?} {:?}", k.motion() + s.motion().1, before);
        }
    }

    /// A shell with a charge goes off behind the first wall, inside the first room.
    #[test]
    fn a_charge_goes_off_inside() {
        let (mut s, sides) = walls(3, 0.02);
        let mut k = Strike::new(3);
        k.shots.push(Shot { charge: 10.0, fuse: 0.002, ..shot(700.0, 80.0, 0.15) });
        play(&mut k, &mut s, &sides, 100);
        assert_eq!(k.bursts.len(), 1);
        assert_eq!(k.bursts[0].room, 0);
        assert!(k.holes.len() > 10, "splinters make holes too");
    }

    /// A rock of 4 metres breaks through a wall, loses speed and falls apart,
    /// and its pieces weigh as much as before.
    #[test]
    fn a_rock_breaks_the_wall_and_itself() {
        let (mut s, sides) = walls(2, 0.02);
        let mut k = Strike::new(3);
        k.rocks.push(Rock { at: v3(-8.0, 0.0, 0.0), speed: v3(200.0, 0.0, 0.0), turn: ZERO, radius: 2.0, mass: 1e5, strength: 3e6 });
        play(&mut k, &mut s, &sides, 90);
        assert!(!s.torn.is_empty() && k.rocks.len() > 1, "{} torn, {} rocks", s.torn.len(), k.rocks.len());
        assert!((k.rocks.iter().map(|r| r.mass).sum::<f64>() - 1e5).abs() < 1.0);
        assert!(k.rocks.iter().all(|r| r.speed.x < 200.0 + 40.0));
    }
}
