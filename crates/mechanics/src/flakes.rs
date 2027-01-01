//! Light bits that break off: flakes of plaster and concrete, shards of glass.
//! The whole flight of each one is worked out once, when it breaks off: a few arcs
//! with a bounce between them, and the place where it stays. After that it costs
//! nothing, however many there are. They do not feel each other.

use crate::{chance::Chance, math::{angle_of, PI}, space::{v3, Turn, V3, ZERO}};

/// A bit that just broke off.
#[derive(Clone, Copy, Debug)]
pub struct Chunk {
    pub at: V3,
    /// Sides of it; y is the thin one before it is turned.
    pub size: V3,
    pub turn: Turn,
    pub speed: V3,
    pub stuff: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Arc {
    /// Seconds after it broke off.
    pub begins: f64,
    pub at: V3,
    pub speed: V3,
}

#[derive(Clone, Debug)]
pub struct Flake {
    pub chunk: Chunk,
    /// Seconds of the world's time.
    pub began: f64,
    pub arcs: Vec<Arc>,
    pub ends: f64,
    /// Turns evenly, and lies flat in the end.
    pub spin: V3,
    /// What it lies on, if that can move or break.
    pub on: Option<u32>,
}

/// What a way from one point to another runs into.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    /// Share of the way.
    pub part: f64,
    pub normal: V3,
    pub on: Option<u32>,
    /// Nothing can stay lying on it.
    pub shakes: bool,
}

#[derive(Default)]
pub struct Flakes {
    /// Never more than `most`; then the oldest places are used again.
    pub all: Vec<Flake>,
    next: usize,
    /// New ones, and old ones (with their place) that fly again.
    waiting: std::collections::VecDeque<(Option<usize>, Chunk)>,
    /// How many ever waited: gives each one a number.
    counted: usize,
    /// Places that are new since somebody last asked.
    pub fresh: Vec<usize>,
}

const MOST: usize = 480;
const LATE: usize = 120;
const BOUNCE: f64 = 0.28;
const RUB: f64 = 0.55;
const LONGEST: f64 = 5.0;
/// How much of its box a flake fills.
pub const FILLS: f64 = 0.7;

impl Chunk {
    /// A bit that fills about this box, before the turn `placed`, with this volume.
    pub fn of(middle: V3, size: V3, volume: f64, placed: Turn) -> Chunk {
        let (mut side, mut turn) = (size, placed);
        // The thinnest side becomes y.
        let quarter = PI / 2.0;
        if size.x < size.y && size.x <= size.z {
            (side, turn) = (v3(size.y, size.x, size.z), Turn::about(V3::axis(2), quarter).then(placed));
        } else if size.z < size.y {
            (side, turn) = (v3(size.x, size.z, size.y), Turn::about(V3::axis(0), quarter).then(placed));
        }
        // A slanted bit has a box that is much too big for it.
        let fill = (volume / (FILLS * side.x * side.y * side.z).max(1e-12)).min(1.0).sqrt();
        side.x *= fill;
        side.z *= fill;
        Chunk { at: middle, size: side, turn, speed: ZERO, stuff: 0 }
    }

    /// Breaks it into flat flakes no bigger than `volume` each, at most `count`.
    pub fn split(self, volume: f64, count: usize, luck: &mut Chance) -> Vec<Chunk> {
        let mut all = vec![self];
        while all.len() < count {
            let i = (0..all.len()).fold(0, |b, i| if all[i].bulk() > all[b].bulk() { i } else { b });
            if all[i].bulk() <= volume {
                break;
            }
            let c = all[i];
            let a = c.size.array();
            // Across its longest side, and thick ones into layers.
            let k = if a[1] * 2.2 > a[0].max(a[2]) { 1 } else if a[0] > a[2] { 0 } else { 2 };
            let cut = 0.3 + 0.4 * luck.next();
            let way = c.turn.table().of(V3::axis(k)) * a[k];
            let part = |from: f64, to: f64| {
                let mut s = a;
                s[k] *= to - from;
                Chunk { at: c.at + way * ((from + to) * 0.5 - 0.5), size: V3::from_array(s), ..c }
            };
            all[i] = part(0.0, cut);
            all.push(part(cut, 1.0));
        }
        all
    }

    pub fn bulk(&self) -> f64 {
        FILLS * self.size.x * self.size.y * self.size.z
    }
}

impl Flake {
    pub fn fly(chunk: Chunk, began: f64, gravity: f64, hits: impl Fn(V3, V3) -> Option<Stop>, luck: &mut Chance) -> Flake {
        let fall = v3(0.0, -gravity, 0.0);
        let (mut at, mut speed, mut t) = (chunk.at, chunk.speed, 0.0);
        let mut arcs = vec![Arc { begins: 0.0, at, speed }];
        let (mut on, mut up) = (None, V3::axis(1));
        while t < LONGEST {
            // Short ways while it is quick, longer ones when slow.
            let h = (0.45 / speed.length().max(3.0)).min(0.07);
            let to = at + speed * h + fall * (0.5 * h * h);
            let Some(s) = hits(at, to) else {
                (at, speed, t) = (to, speed + fall * h, t + h);
                continue;
            };
            t += h * s.part;
            at = at + (to - at) * s.part + s.normal * (0.5 * chunk.size.y + 0.001);
            speed += fall * (h * s.part);
            let into = speed.dot(s.normal).min(0.0);
            let along = speed - s.normal * into;
            speed = along * (1.0 - RUB) - s.normal * (into * BOUNCE);
            let flat = s.normal.y > 0.6;
            if flat && !s.shakes && (speed.length() < 0.7 || arcs.len() > 3) {
                (on, up) = (s.on, s.normal);
                break;
            }
            if arcs.len() > 9 {
                break;
            }
            arcs.push(Arc { begins: t, at, speed });
        }
        // Lying flat, turned any way round: one even spin that ends like that.
        let side = crate::space::side(up);
        let level = if (up - V3::axis(1)).length() < 1e-9 { Turn::NONE } else {
            let axis = V3::axis(1).cross(up);
            Turn::about(axis.unit(), angle_of(axis.length(), up.y))
        };
        let goal = Turn::about(V3::axis(1), luck.next() * 2.0 * PI).then(level);
        let way = Turn { w: chunk.turn.w, v: -chunk.turn.v }.then(goal);
        let (axis, angle) = if way.v.length() > 0.02 { (way.v.unit(), 2.0 * angle_of(way.v.length(), way.w)) } else { (side, 0.0) };
        let whole = (t * (3.0 + 5.0 * luck.next()) / (2.0 * PI) * (1.0 + chunk.speed.length() * 0.1)).round() * 2.0 * PI;
        let spin = axis * ((angle + whole) / t.max(1e-3));
        arcs.push(Arc { begins: t, at, speed: ZERO });
        Flake { chunk, began, arcs, ends: t, spin, on }
    }

    /// Where it is this many seconds after it broke off.
    pub fn place(&self, t: f64, gravity: f64) -> (V3, Turn) {
        let t = t.clamp(0.0, self.ends);
        let a = self.arcs.iter().rev().find(|a| a.begins <= t).unwrap();
        let s = t - a.begins;
        let at = a.at + a.speed * s - v3(0.0, if s > 0.0 { 0.5 * gravity * s * s } else { 0.0 }, 0.0);
        (at, self.chunk.turn.then(Turn::about(self.spin, self.spin.length() * t)))
    }
}

impl Flakes {
    /// The answer is a number for `push`.
    pub fn add(&mut self, c: Chunk) -> Option<usize> {
        // When too much comes at once, the rest is left out.
        (self.waiting.len() < LATE).then(|| {
            self.waiting.push_back((None, c));
            self.counted += 1;
            self.counted - 1
        })
    }

    /// More speed for one that did not fly off yet.
    pub fn push(&mut self, number: usize, speed: V3) {
        let n = self.waiting.len();
        if let Some(w) = (number + n).checked_sub(self.counted).and_then(|i| self.waiting.get_mut(i)) {
            w.1.speed += speed;
        }
    }

    /// One that lies still flies again: what it lay on went away, or a blast threw
    /// it. It keeps its place in the list.
    pub fn stir(&mut self, i: usize, speed: V3, gravity: f64) {
        let f = &mut self.all[i];
        let (at, turn) = f.place(f.ends, gravity);
        f.on = None;
        self.counted += 1;
        self.waiting.push_back((Some(i), Chunk { at, turn, speed, ..f.chunk }));
    }

    /// Lets a few of the waiting ones fly.
    pub fn launch(&mut self, count: usize, now: f64, gravity: f64, hits: impl Fn(V3, V3) -> Option<Stop>, luck: &mut Chance) {
        for _ in 0..count {
            let Some((place, c)) = self.waiting.pop_front() else { return };
            let f = Flake::fly(c, now, gravity, &hits, luck);
            let i = place.unwrap_or_else(|| {
                let i = if self.all.len() < MOST { self.all.len() } else { self.next };
                self.next = (i + 1) % MOST;
                i
            });
            if i == self.all.len() { self.all.push(f) } else { self.all[i] = f }
            self.fresh.push(i);
        }
    }

    pub fn idle(&self) -> bool {
        self.waiting.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flake thrown over the edge of a table lands on the floor below, lies flat
    /// there, and takes as long as the school formula says for the first fall.
    #[test]
    fn a_flake_falls_bounces_and_lies_flat() {
        let floor = |a: V3, b: V3| (b.y < 0.0).then(|| Stop { part: (a.y / (a.y - b.y)).clamp(0.0, 1.0), normal: V3::axis(1), on: None, shakes: false });
        let c = Chunk { speed: v3(2.0, 0.0, 0.0), ..Chunk::of(v3(0.0, 1.0, 0.0), v3(0.004, 0.05, 0.04), 5e-6, Turn::NONE) };
        let f = Flake::fly(c, 0.0, 9.81, floor, &mut Chance::new(3));
        assert!((f.arcs[1].begins - (2.0f64 / 9.81).sqrt()).abs() < 0.005, "{:?}", f.arcs);
        let (at, turn) = f.place(99.0, 9.81);
        assert!(at.y < 0.01 && at.x > 0.9 && f.ends < 2.0, "{at:?}");
        assert!(turn.table().of(V3::axis(1)).y > 0.999, "{turn:?}");
    }

    /// A lump broken into flakes keeps its volume, and its flakes are flat.
    #[test]
    fn a_lump_splits_into_flat_flakes() {
        let lump = Chunk::of(ZERO, v3(0.1, 0.1, 0.1), 1e-3 * FILLS, Turn::NONE);
        let all = lump.split(4e-5, 40, &mut Chance::new(1));
        let sum: f64 = all.iter().map(Chunk::bulk).sum();
        assert!(all.len() > 12 && (sum - lump.bulk()).abs() < 1e-9);
        assert!(all.iter().filter(|c| c.size.y * 1.8 < c.size.x.max(c.size.z)).count() * 10 > all.len() * 7);
    }
}
