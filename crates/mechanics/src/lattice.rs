//! Things made of real solid parts that bend as a whole and can be sliced.
//!
//! A coarse lattice of boxes carries the weight and bends. The real parts lie
//! inside the boxes and bend along. When a cut has gone all the way through a
//! box, that box becomes two, each with its own share of the parts. Corners are
//! shared only by boxes that still hang together, so a thing falls apart exactly
//! when the last connection is cut, and every piece goes on bending, falling and
//! bumping by itself. A car, a ship, a tree or a loaf of bread are all the same.

use crate::bend::{Bar, BarKind, Frame, Joint};
use crate::carve::{shared, Face, Shape};
use crate::space::{side, v3, M3, V3, ZERO};
use std::collections::BTreeMap;

/// Bars never swing faster than this (radians per second), so that light
/// corners stay calm in the fixed time step. Light areas are softer for it.
const FASTEST: f64 = 1400.0;

/// A box is out of shape when a bar is this many times too long or too short.
const STRETCHED: f64 = 1.8;

/// One solid part, or the bit of it that lies in one box. Measured in box
/// lengths: 0 to 1 is inside.
#[derive(Clone, Debug)]
pub struct Scrap {
    pub shape: Shape,
    pub stuff: u32,
    /// Which whole part it belongs to.
    pub part: u32,
}

/// A cut that is on its way through a box.
#[derive(Clone, Debug)]
pub struct Slit {
    pub from: V3,
    pub now: V3,
    /// Direction of the edge, in box lengths.
    pub edge: V3,
    /// Which edge of the blade made it.
    pub by: u8,
    /// Newton needed at each depth, and the depth of one entry in metres.
    pub force: Vec<f64>,
    pub part: f64,
    /// Up to here the blade only pushed a dent, in metres.
    pub bites: f64,
    /// How dull the edge is, as a factor for how far material is dragged along.
    pub dull: f64,
}

/// A spot where one part is fixed to another, in box lengths. It holds as long
/// as both parts still have material there.
#[derive(Clone, Copy, Debug)]
pub struct Weld {
    pub parts: (u32, u32),
    pub at: (V3, V3),
}

/// Parts closer together than this are taken to be fixed to each other (metres).
const FIXED: f64 = 0.03;

/// Material that a blade dragged along before it gave way: bent lips along a
/// cut, or a dent where the blade did not get through. Directions and limits in
/// box lengths, depth in metres.
#[derive(Clone, Copy, Debug)]
pub struct Crease {
    pub n: V3,
    pub limit: f64,
    pub way: V3,
    /// Times how far each material gives, and never deeper than this.
    pub dull: f64,
    pub deepest: f64,
    /// Which stretch of the way the blade came along here, along `way` in metres.
    pub from: f64,
    pub to: f64,
}

impl Crease {
    /// The way as the direction of a flat surface in box lengths, and how much
    /// its limit grows for each metre.
    fn way_in(&self, size: V3) -> V3 {
        by_part(self.way, size).unit()
    }

    fn way_step(&self, size: V3) -> f64 {
        over_part(self.way_in(size), size).length()
    }
}

#[derive(Clone, Debug)]
pub struct Cell {
    /// Eight corners, numbered x + 2y + 4z.
    pub joints: [u32; 8],
    pub block: u32,
    pub spot: [i32; 3],
    pub size: V3,
    /// Flat cuts. What is left is where `way · point <= limit`.
    pub sides: Vec<(V3, f64)>,
    pub scraps: Vec<Scrap>,
    pub creases: Vec<Crease>,
    pub slit: Option<Slit>,
    pub alive: bool,
    /// Torn out of its surroundings.
    pub loose: bool,
    pub mass: f64,
    /// Everything in it weighs this many times what the drawn parts weigh.
    pub heavier: f64,
    corner_mass: [f64; 8],
    pub low: V3,
    pub high: V3,
    /// Its outermost points, used to feel the ground and other things.
    pub touch: Vec<V3>,
    pub welds: Vec<Weld>,
    /// The box around each of its parts.
    pub boxes: Vec<(V3, V3)>,
    pub bars: Vec<u32>,
    /// Goes up when its shape changes.
    pub version: u32,
}

/// A fixed place in a box, with the pull it gives to each corner.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub cell: u32,
    pub share: [f64; 8],
}

#[derive(Clone, Debug, Default)]
pub struct Lattice {
    pub frame: Frame,
    pub cells: Vec<Cell>,
    /// kg per cubic metre for each material.
    pub density: Vec<f64>,
    /// Friction of each material against other things.
    pub friction: Vec<f64>,
    /// Weight turned into chips by cuts.
    pub chips: f64,
    /// Which separate piece each box belongs to, and how many there are.
    pub body: Vec<u32>,
    pub bodies: usize,
    /// Which parts of neighbouring boxes hang together, and for which versions
    /// of those boxes that was worked out.
    pub links: BTreeMap<(u32, u32), ((u32, u32, usize), Vec<(u32, u32)>)>,
    pub belongs: Vec<u32>,
}

/// Spots where two parts in one box come closer than `limit` metres, nearest first.
fn close(c: &Cell, i: usize, k: usize, limit: f64) -> Vec<(f64, Weld)> {
    let (a, b) = (&c.scraps[i], &c.scraps[k]);
    let edge = c.size.x.min(c.size.y).min(c.size.z);
    let (u, v) = (c.boxes[i], c.boxes[k]);
    let gap = |l: f64, h: f64| (l - h).max(0.0);
    let far = v3(gap(v.0.x, u.1.x).max(gap(u.0.x, v.1.x)), gap(v.0.y, u.1.y).max(gap(u.0.y, v.1.y)), gap(v.0.z, u.1.z).max(gap(u.0.z, v.1.z)));
    if far.length() * edge > limit {
        return vec![];
    }
    let mut found = vec![];
    let mut add = |p: V3, q: V3, turned: bool| {
        let d = by_part(q - p, c.size).length();
        if d <= limit {
            let at = if turned { (q, p) } else { (p, q) };
            found.push((d, Weld { parts: (a.part, b.part), at }));
        }
    };
    for p in a.shape.corners() {
        add(p, b.shape.nearest(p).unwrap_or(p), false);
    }
    for p in b.shape.corners() {
        add(p, a.shape.nearest(p).unwrap_or(p), true);
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

pub fn shares(p: V3) -> [f64; 8] {
    std::array::from_fn(|n| {
        let one = |on: usize, v: f64| if on == 1 { v } else { 1.0 - v };
        one(n & 1, p.x) * one(n >> 1 & 1, p.y) * one(n >> 2, p.z)
    })
}

fn by_part(a: V3, b: V3) -> V3 {
    v3(a.x * b.x, a.y * b.y, a.z * b.z)
}

fn over_part(a: V3, b: V3) -> V3 {
    v3(a.x / b.x, a.y / b.y, a.z / b.z)
}

impl Cell {
    pub fn holds(&self, p: V3) -> bool {
        self.sides.iter().all(|(n, l)| n.dot(p) <= *l)
    }

    /// The box around everything that belongs to it, at least the lattice box.
    pub fn reach(&self) -> (V3, V3) {
        (self.low.min(ZERO), self.high.max(v3(1.0, 1.0, 1.0)))
    }

    /// Which stretch of a line (as shares of the way) runs through this box.
    pub fn crossing(&self, a: V3, b: V3) -> Option<(f64, f64)> {
        let (low, high) = self.reach();
        let (mut from, mut to) = (0.0f64, 1.0f64);
        let mut clip = |da: f64, db: f64| {
            // Inside is below zero.
            if da > 0.0 && db > 0.0 {
                from = 2.0;
            } else if da > 0.0 {
                from = from.max(da / (da - db));
            } else if db > 0.0 {
                to = to.min(da / (da - db));
            }
        };
        for i in 0..3 {
            let (a, b, l, h) = (a.array()[i], b.array()[i], low.array()[i], high.array()[i]);
            clip(l - a, l - b);
            clip(a - h, b - h);
        }
        for (n, l) in &self.sides {
            clip(n.dot(a) - l, n.dot(b) - l);
        }
        (from < to).then_some((from, to))
    }

    /// Works out weight, outline and touching points from the parts.
    fn weigh(&mut self, density: &[f64]) {
        let room = self.size.x * self.size.y * self.size.z;
        self.corner_mass = [0.0; 8];
        self.mass = 0.0;
        let far = v3(1e9, 1e9, 1e9);
        (self.low, self.high) = (far, -far);
        self.boxes.clear();
        for s in &self.scraps {
            let (volume, middle, _) = s.shape.measure();
            let m = volume * room * density[s.stuff as usize] * self.heavier;
            self.mass += m;
            let inside = middle.max(ZERO).min(v3(1.0, 1.0, 1.0));
            for (c, w) in self.corner_mass.iter_mut().zip(shares(inside)) {
                // Partly spread out evenly, so that no corner is without weight.
                *c += m * (0.6 * w + 0.4 / 8.0);
            }
            let (l, h) = s.shape.bounds();
            self.boxes.push((l, h));
            self.low = self.low.min(l);
            self.high = self.high.max(h);
        }
        self.touch.clear();
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1i32 {
                    if x == 0 && y == 0 && z == 0 {
                        continue;
                    }
                    let way = v3(x as f64, y as f64, z as f64);
                    let mut best = (f64::MIN, ZERO);
                    for p in self.scraps.iter().flat_map(|s| s.shape.points()) {
                        let d = way.dot(by_part(p, self.size));
                        if d > best.0 + 1e-9 {
                            best = (d, p);
                        }
                    }
                    let p = best.1;
                    if !self.touch.iter().any(|q| by_part(*q - p, self.size).length() < 0.02) {
                        self.touch.push(p);
                    }
                }
            }
        }
        self.version += 1;
    }

    /// The cut so far as a flat surface: direction and limit in box lengths.
    pub fn slit_plane(&self) -> Option<(V3, f64)> {
        let s = self.slit.as_ref()?;
        let n = s.edge.cross(s.now - s.from).unit();
        (n != ZERO).then(|| (n, n.dot(s.from)))
    }

    /// Metres in the resting shape for one unit of `limit` of this surface.
    pub fn metres(&self, n: V3) -> f64 {
        1.0 / over_part(n, self.size).length()
    }

    /// The dent or the bent lips that the cut under way has made so far.
    pub fn crease(&self) -> Option<Crease> {
        let (s, (n, limit)) = (self.slit.as_ref()?, self.slit_plane()?);
        let path = by_part(s.now - s.from, self.size);
        let way = path.unit();
        let from = way.dot(by_part(s.from, self.size));
        Some(Crease { n, limit, way, dull: s.dull, deepest: path.length(), from, to: from + path.length() })
    }

    /// The parts as they look now: with the slot of an unfinished cut, and with
    /// bent and ragged lips where the blade dragged material along. `gives`:
    /// how far each material lets itself be dragged, in metres.
    pub fn shown(&self, thick: f64, gives: &[f64]) -> Vec<(Scrap, bool)> {
        let give = |s: &Scrap| gives.get(s.stuff as usize).copied().unwrap_or(0.0);
        let mut left: Vec<Scrap> = self.scraps.clone();
        let mut creases = self.creases.clone();
        if let (Some(s), Some((n, l)), Some(c)) = (&self.slit, self.slit_plane(), self.crease()) {
            creases.push(c);
            let half = thick / 2.0 / self.metres(n);
            // In the surface of the cut, at right angles to the edge.
            let (edge, way) = (by_part(s.edge, self.size).unit(), by_part(s.now - s.from, self.size));
            let ahead = by_part((way - edge * way.dot(edge)).unit(), self.size);
            let tool = vec![(n, l + half), (-n, half - l), (ahead.unit(), ahead.unit().dot(s.now))];
            left = left.into_iter().flat_map(|p| {
                // Still only dented here.
                if way.length() < give(&p) * s.dull {
                    return vec![p];
                }
                match p.shape.minus(&tool) {
                    None => vec![p],
                    Some(left) => left.into_iter().map(|shape| Scrap { shape, ..p }).collect(),
                }
            }).collect();
        }
        let mut all: Vec<(Scrap, bool)> = left.into_iter().map(|s| (s, false)).collect();
        for c in &creases {
            let whole = self.metres(c.n);
            let wide = LIP / whole;
            let mut next = vec![];
            for (s, bent) in all {
                let deep = (give(&s) * c.dull).min(c.deepest);
                let (low, high) = s.shape.points().map(|p| c.n.dot(p) - c.limit).fold((1e9f64, -1e9f64), |a, d| (a.0.min(d), a.1.max(d)));
                if deep < 0.004 || low > wide || high < -wide {
                    next.push((s, bent));
                    continue;
                }
                // Narrow strips along the cut, so that there is something to bend.
                let mut strips = vec![];
                let mut rest = Some(s.shape.clone());
                for at in [-wide, -wide * 0.4, 0.0, wide * 0.4, wide] {
                    let Some(r) = rest else { break };
                    let (below, above) = r.split(c.n, c.limit + at, false);
                    strips.extend(below);
                    rest = above;
                }
                strips.extend(rest);
                let (along, step) = (c.way_in(self.size), 0.05 * c.way_step(self.size));
                for strip in strips {
                    let d = strip.points().map(|p| (c.n.dot(p) - c.limit).abs()).fold(0.0, f64::max);
                    if d > wide * 1.001 {
                        next.push((Scrap { shape: strip, ..s }, bent));
                        continue;
                    }
                    let (from, to) = strip.points().map(|p| along.dot(p)).fold((1e9f64, -1e9f64), |a, d| (a.0.min(d), a.1.max(d)));
                    let mut rest = Some(strip);
                    let mut k = (from / step).floor() + 1.0;
                    while k * step < to && k * step < from + 20.0 * step {
                        let Some(r) = rest else { break };
                        let (below, above) = r.split(along, k * step, false);
                        next.extend(below.map(|shape| (Scrap { shape, ..s }, true)));
                        rest = above;
                        k += 1.0;
                    }
                    next.extend(rest.map(|shape| (Scrap { shape, ..s }, true)));
                }
            }
            for (s, _) in next.iter_mut().filter(|s| s.1) {
                let deep = (give(s) * c.dull).min(c.deepest);
                // Faces between two strips are never seen.
                let step = 0.05 * c.way_step(self.size);
                s.shape.faces.retain(|f| {
                    let (over, along) = (f.normal.dot(c.n), f.normal.dot(c.way_in(self.size)));
                    let on = |at: f64| (f.limit * over.signum() - c.limit - at).abs() < 1e-6;
                    let k = f.limit / step;
                    !(over.abs() > 0.99999 && [-wide, -wide * 0.4, 0.0, wide * 0.4, wide].into_iter().any(on)
                        || along.abs() > 0.99999 && (k - k.round()).abs() < 1e-5)
                });
                for p in s.shape.faces.iter_mut().flat_map(|f| &mut f.corners) {
                    let off = (c.n.dot(*p) - c.limit) * whole;
                    let near = (1.0 - off.abs() / LIP).max(0.0);
                    let far = c.way.dot(by_part(*p, self.size));
                    let there = ((far - c.from) / 0.03 + 1.0).clamp(0.0, 1.0) * ((c.to - far) / 0.03 + 1.0).clamp(0.0, 1.0);
                    if near == 0.0 || there == 0.0 {
                        continue;
                    }
                    let rest = by_part(*p + v3(self.spot[0] as f64, self.spot[1] as f64, self.spot[2] as f64), self.size);
                    let pull = deep * near * near * there;
                    // Torn, not cut with scissors: some bits were dragged further.
                    let drag = c.way * (pull * (0.55 + 0.9 * rough(rest)));
                    let out = over_part(c.n, self.size).unit() * (pull * 0.6 * (rough(rest + v3(7.0, 3.0, 5.0)) - 0.25) * off.signum());
                    // And wavy, up and down along the edge.
                    let wave = over_part(c.n, self.size).unit().cross(c.way) * (pull * 1.1 * (rough(rest * 0.7 + v3(1.0, 9.0, 4.0)) - 0.5));
                    *p = *p + over_part(drag + out + wave, self.size);
                }
            }
            all = next;
        }
        all
    }
}

/// A splinter still moves as if each corner of its box had this weight (kg), or
/// the slightest push would stretch it into a thread.
const LIGHTEST: f64 = 0.03;

/// What a cut leaves in one box has to weigh at least this much (kg).
const SPLINTER: f64 = 0.01;

/// Width of the bent strip on each side of a cut, metres.
const LIP: f64 = 0.08;

/// A smooth random number from 0 to 1 for every place, about 4 cm between hills.
fn rough(p: V3) -> f64 {
    let p = p * 25.0;
    let base = p.array().map(f64::floor);
    let at = |i: usize| {
        let n = (0..3).fold(17u64, |h, a| (h ^ (base[a] as i64 + (i >> a & 1) as i64) as u64).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(23));
        (n.wrapping_mul(0x94d049bb133111eb) >> 40) as f64 / (1u64 << 24) as f64
    };
    let share = shares(v3(p.x - base[0], p.y - base[1], p.z - base[2]));
    (0..8).map(|i| at(i) * share[i]).sum()
}

impl Lattice {
    /// Adds a grid of boxes filled with parts. Boxes without parts are left out.
    /// `weight`: times the weight of the parts, plus so many kg in each box.
    /// `counts` boxes of `size` from `low`; the outer ones also hold what sticks out.
    pub fn fill(&mut self, block: u32, low: V3, size: V3, counts: [usize; 3], parts: &[Scrap], weight: (f64, f64), kind: BarKind) {
        self.frame.kinds.push(kind);
        let mut found: BTreeMap<[i32; 3], Vec<Scrap>> = BTreeMap::new();
        for part in parts {
            let mut bits = vec![(part.shape.clone(), [0i32; 3])];
            for axis in 0..3 {
                let mut next = vec![];
                for (shape, mut spot) in bits {
                    let mut rest = Some(shape);
                    for i in 1..counts[axis] {
                        let Some(s) = rest else { break };
                        let at = low.array()[axis] + size.array()[axis] * i as f64;
                        let (below, above) = s.split(V3::axis(axis), at, false);
                        spot[axis] = i as i32 - 1;
                        next.extend(below.map(|b| (b, spot)));
                        rest = above;
                    }
                    spot[axis] = counts[axis] as i32 - 1;
                    next.extend(rest.map(|b| (b, spot)));
                }
                bits = next;
            }
            for (mut shape, spot) in bits {
                let corner = low + by_part(size, v3(spot[0] as f64, spot[1] as f64, spot[2] as f64));
                for f in &mut shape.faces {
                    f.corners.iter_mut().for_each(|p| *p = over_part(*p - corner, size));
                    f.normal = by_part(f.normal, size).unit();
                    f.limit = f.normal.dot(f.corners[0]);
                }
                if shape.volume() > 1e-9 {
                    found.entry(spot).or_default().push(Scrap { shape, ..*part });
                }
            }
        }
        let mut ids: BTreeMap<[i32; 3], u32> = BTreeMap::new();
        for (spot, scraps) in found {
            let joints = std::array::from_fn(|n| {
                let p = [spot[0] + (n & 1) as i32, spot[1] + (n >> 1 & 1) as i32, spot[2] + (n >> 2) as i32];
                *ids.entry(p).or_insert_with(|| {
                    self.frame.add_joint(low + by_part(size, v3(p[0] as f64, p[1] as f64, p[2] as f64)), 0.0)
                })
            });
            let mut c = Cell {
                joints, block, spot, size, sides: vec![], scraps, creases: vec![], slit: None, alive: true, loose: false, mass: 0.0, heavier: 1.0,
                corner_mass: [0.0; 8], low: ZERO, high: ZERO, touch: vec![], welds: vec![], boxes: vec![], bars: vec![], version: 0,
            };
            c.weigh(&self.density);
            c.heavier = weight.0 + weight.1 / c.mass;
            c.weigh(&self.density);
            self.cells.push(c);
        }
    }

    pub fn world(&self, cell: u32, p: V3) -> V3 {
        self.place(&Spot { cell, share: shares(p) })
    }

    pub fn place(&self, s: &Spot) -> V3 {
        let j = &self.cells[s.cell as usize].joints;
        (0..8).fold(ZERO, |sum, i| sum + self.frame.joints[j[i] as usize].at * s.share[i])
    }

    pub fn speed(&self, s: &Spot) -> V3 {
        let j = &self.cells[s.cell as usize].joints;
        (0..8).fold(ZERO, |sum, i| sum + self.frame.joints[j[i] as usize].speed * s.share[i])
    }

    pub fn push(&mut self, s: &Spot, force: V3) {
        for i in 0..8 {
            let j = self.cells[s.cell as usize].joints[i];
            self.frame.joints[j as usize].push += force * s.share[i];
        }
    }

    /// How light this place feels when pushed: 1 / kg.
    pub fn lightness(&self, s: &Spot) -> f64 {
        let j = &self.cells[s.cell as usize].joints;
        (0..8).map(|i| s.share[i] * s.share[i] / self.frame.joints[j[i] as usize].mass).sum()
    }

    /// Middle of a box, and the table that turns box lengths into metres.
    pub fn stretch(&self, cell: u32) -> (V3, M3) {
        let j = self.cells[cell as usize].joints.map(|j| self.frame.joints[j as usize].at);
        let mut row = [ZERO; 3];
        let mut middle = ZERO;
        for (n, p) in j.iter().enumerate() {
            middle += *p * 0.125;
            for (axis, r) in row.iter_mut().enumerate() {
                *r += *p * if n >> axis & 1 == 1 { 0.25 } else { -0.25 };
            }
        }
        (middle, M3(row).flipped())
    }

    /// Finds where a point in the world lies within a box.
    pub fn local(&self, cell: u32) -> impl Fn(V3) -> V3 {
        let (middle, table) = self.stretch(cell);
        let back = table.undo();
        move |p| back.of(p - middle) + v3(0.5, 0.5, 0.5)
    }

    /// Average friction of what is in this box.
    pub fn grip(&self, cell: u32) -> f64 {
        let (mut sum, mut all) = (0.0, 1e-12);
        for s in &self.cells[cell as usize].scraps {
            let m = s.shape.volume();
            sum += m * self.friction.get(s.stuff as usize).copied().unwrap_or(0.4);
            all += m;
        }
        sum / all
    }

    pub fn mass(&self) -> f64 {
        self.cells.iter().filter(|c| c.alive).map(|c| c.mass).sum()
    }

    /// Which parts of two neighbours along an axis are one piece of material,
    /// or which bits within one box (axis None).
    fn find_links(&self, a: usize, b: usize, axis: Option<usize>) -> Vec<(u32, u32)> {
        let mut found = vec![];
        let (p, q) = (&self.cells[a], &self.cells[b]);
        let shift = axis.map_or(ZERO, V3::axis);
        for (i, s) in p.scraps.iter().enumerate() {
            for (k, t) in q.scraps.iter().enumerate() {
                if s.part != t.part || (axis.is_none() && k <= i) {
                    continue;
                }
                let (u, v) = (p.boxes[i], q.boxes[k]);
                let (vl, vh) = (v.0 + shift, v.1 + shift);
                let e = 3e-3;
                if u.0.x > vh.x + e || u.0.y > vh.y + e || u.0.z > vh.z + e || vl.x > u.1.x + e || vl.y > u.1.y + e || vl.z > u.1.z + e {
                    continue;
                }
                let touch = s.shape.faces.iter().any(|f| t.shape.faces.iter().any(|g| {
                    if f.normal.dot(g.normal) > -0.9999 {
                        return false;
                    }
                    let g = Face { limit: g.limit + g.normal.dot(shift), corners: g.corners.iter().map(|c| *c + shift).collect(), ..*g };
                    shared(f, &g).is_some_and(|c| (1..c.len() - 1).any(|i| (c[i] - c[0]).cross(c[i + 1] - c[0]).length() > 1e-7))
                }));
                if touch {
                    found.push((i as u32, k as u32));
                }
            }
        }
        if axis.is_none() {
            for w in &p.welds {
                let holds = |part: u32, at: V3| p.scraps.iter().position(|s| {
                    s.part == part && s.shape.faces.iter().all(|f| f.normal.dot(at) <= f.limit + 2e-3)
                });
                if let (Some(i), Some(k)) = (holds(w.parts.0, w.at.0), holds(w.parts.1, w.at.1)) {
                    found.push((i as u32, k as u32));
                }
            }
        }
        found
    }

    /// Fixes parts that lie against each other, then the rest to whatever is
    /// closest, until each block is one thing. Do this once, after `fill`.
    pub fn weld(&mut self) {
        for c in self.cells.iter_mut() {
            for i in 0..c.scraps.len() {
                for k in i + 1..c.scraps.len() {
                    if c.scraps[i].part == c.scraps[k].part {
                        continue;
                    }
                    let mut spots = close(c, i, k, FIXED);
                    spots.truncate(8);
                    c.welds.extend(spots.into_iter().map(|s| s.1));
                }
            }
        }
        loop {
            let (group, first) = self.groups();
            // The closest pair of parts in one box that do not hang together yet.
            let mut best: Option<(f64, usize, Weld)> = None;
            for (n, c) in self.cells.iter().enumerate() {
                for i in 0..c.scraps.len() {
                    for k in i + 1..c.scraps.len() {
                        if group[first[n] + i] == group[first[n] + k] {
                            continue;
                        }
                        let limit = best.as_ref().map_or(9.0, |b| b.0);
                        if let Some((far, w)) = close(c, i, k, limit).into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) {
                            best = Some((far, n, w));
                        }
                    }
                }
            }
            let Some((far, n, w)) = best else { return };
            // A joint of some size: every spot about as close as the closest.
            let c = &mut self.cells[n];
            let ids = (c.scraps.iter().position(|s| s.part == w.parts.0), c.scraps.iter().position(|s| s.part == w.parts.1));
            c.welds.push(w);
            if let (Some(i), Some(k)) = ids {
                let more: Vec<Weld> = close(c, i, k, far * 1.1 + 0.01).into_iter().take(6).map(|s| s.1).collect();
                c.welds.extend(more);
            }
        }
    }

    /// Which group each part of each box belongs to when only real material and
    /// welds count, and where the parts of each box start in that list.
    fn groups(&mut self) -> (Vec<u32>, Vec<usize>) {
        let mut first = vec![];
        let mut count = 0;
        let mut at: BTreeMap<(u32, [i32; 3]), Vec<usize>> = BTreeMap::new();
        for (i, c) in self.cells.iter().enumerate() {
            first.push(count);
            count += c.scraps.len();
            if c.alive {
                at.entry((c.block, c.spot)).or_default().push(i);
            }
        }
        let mut same: Vec<u32> = (0..count as u32).collect();
        fn root(g: &mut [u32], mut i: u32) -> u32 {
            while g[i as usize] != i {
                g[i as usize] = g[g[i as usize] as usize];
                i = g[i as usize];
            }
            i
        }
        // What was found before still holds for boxes that did not change.
        let old = std::mem::take(&mut self.links);
        for i in (0..self.cells.len()).filter(|i| self.cells[*i].alive) {
            let mut look = vec![(i, None)];
            for axis in 0..3 {
                let mut spot = self.cells[i].spot;
                spot[axis] += 1;
                look.extend(at.get(&(self.cells[i].block, spot)).into_iter().flatten().map(|k| (*k, Some(axis))));
            }
            for (k, axis) in look {
                if axis.is_some() && (self.cells[i].loose || self.cells[k].loose) {
                    continue;
                }
                let key = (i as u32, k as u32);
                let now = (self.cells[i].version, self.cells[k].version, self.cells[i].welds.len());
                let links = match old.get(&key) {
                    Some((was, links)) if *was == now => links.clone(),
                    _ => self.find_links(i, k, axis),
                };
                for (a, b) in &links {
                    let (a, b) = (root(&mut same, first[i] as u32 + a), root(&mut same, first[k] as u32 + b));
                    same[a.max(b) as usize] = a.min(b);
                }
                self.links.insert(key, (now, links));
            }
        }
        let group = (0..count as u32).map(|i| root(&mut same, i)).collect();
        (group, first)
    }

    /// Boxes that hold parts of different objects become one box for each object.
    fn separate(&mut self) -> Vec<(u32, u32)> {
        let (group, first) = self.groups();
        let mut made = vec![];
        for n in 0..first.len() {
            let c = &self.cells[n];
            if !c.alive {
                continue;
            }
            let of = |i: usize| group[first[n] + i];
            self.belongs[n] = of(0);
            if (1..c.scraps.len()).all(|i| of(i) == of(0)) {
                continue;
            }
            let mut kinds: BTreeMap<u32, (f64, Vec<Scrap>)> = BTreeMap::new();
            for (i, s) in c.scraps.iter().enumerate() {
                let k = kinds.entry(of(i)).or_default();
                k.0 += s.shape.volume() * self.density[s.stuff as usize];
                k.1.push(s.clone());
            }
            let mut kinds: Vec<_> = kinds.into_iter().collect();
            // The heaviest keeps the old number.
            kinds.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
            for (i, (g, (_, scraps))) in kinds.into_iter().enumerate() {
                if i == 0 {
                    self.cells[n].scraps = scraps;
                    self.cells[n].weigh(&self.density);
                    self.belongs[n] = g;
                } else {
                    let mut twin = self.cells[n].clone();
                    twin.slit = None;
                    twin.scraps = scraps;
                    twin.weigh(&self.density);
                    self.cells.push(twin);
                    self.belongs.push(g);
                    made.push((n as u32, self.cells.len() as u32 - 1));
                }
            }
        }
        made
    }

    fn connected(&self, a: usize, b: usize) -> bool {
        let (p, q) = (&self.cells[a], &self.cells[b]);
        if p.loose || q.loose || self.belongs[a] != self.belongs[b] {
            return false;
        }
        // Untouched boxes of one object stay a firm whole; after a cut only
        // material counts.
        p.sides.is_empty() && q.sides.is_empty() || self.links.get(&(a as u32, b as u32)).is_some_and(|l| !l.1.is_empty())
    }

    /// The blade was drawn back before it got through the surface: the dent stays.
    pub fn leave_dent(&mut self, cell: u32) {
        let c = &mut self.cells[cell as usize];
        let dent = c.crease().filter(|d| d.deepest > 0.004);
        c.creases.extend(dent);
        c.slit = None;
        c.version += 1;
    }

    /// Divides a box along a flat cut. Call `join` when all cuts are made.
    /// Returns the new box, which is the part above the surface.
    pub fn divide(&mut self, cell: u32, n: V3, limit: f64, thick: f64) -> u32 {
        let c = &mut self.cells[cell as usize];
        let half = thick / 2.0 / c.metres(n);
        let before = c.mass;
        if let Some(mut crease) = c.crease() {
            // The blade went all the way.
            crease.to = 1e3;
            c.creases.push(crease);
        }
        c.slit = None;
        let mut other = c.clone();
        for (c, n, l) in [(&mut *c, n, limit - half), (&mut other, -n, -limit - half)] {
            c.scraps = std::mem::take(&mut c.scraps).into_iter().filter_map(|s| {
                let shape = s.shape.split(n, l, true).0.filter(|s| s.volume() > 1e-9)?;
                Some(Scrap { shape, ..s })
            }).collect();
            c.sides.push((n, l));
            c.weigh(&self.density);
            if c.mass < SPLINTER {
                // Too light to be a thing of its own: it joins the chips.
                c.scraps.clear();
                c.weigh(&self.density);
            }
            c.alive = !c.scraps.is_empty();
        }
        self.chips += before - c.mass - other.mass;
        self.cells.push(other);
        self.cells.len() as u32 - 1
    }

    /// Works out again what hangs together, after cuts or tears. Returns boxes
    /// that had to be shared out between separate objects: old and new number.
    pub fn join(&mut self) -> Vec<(u32, u32)> {
        self.belongs.resize(self.cells.len(), 0);
        let mut made = self.separate();
        let mut more = made.len();
        while more > 0 {
            // The shared-out boxes are new, so look once more at who holds whom.
            let next = self.separate();
            more = next.len();
            made.extend(next);
        }
        let n = self.cells.len();
        let mut at: BTreeMap<(u32, [i32; 3]), Vec<usize>> = BTreeMap::new();
        for (i, c) in self.cells.iter().enumerate().filter(|(_, c)| c.alive) {
            at.entry((c.block, c.spot)).or_default().push(i);
        }
        let mut same: Vec<usize> = (0..n * 8).collect();
        fn root(same: &mut [usize], mut i: usize) -> usize {
            while same[i] != i {
                same[i] = same[same[i]];
                i = same[i];
            }
            i
        }
        for i in 0..n {
            if !self.cells[i].alive {
                continue;
            }
            for axis in 0..3 {
                let mut spot = self.cells[i].spot;
                spot[axis] += 1;
                for &k in at.get(&(self.cells[i].block, spot)).into_iter().flatten() {
                    if !self.connected(i, k) {
                        continue;
                    }
                    for corner in (0..8).filter(|c| c >> axis & 1 == 0) {
                        let (a, b) = (root(&mut same, i * 8 + (corner | 1 << axis)), root(&mut same, k * 8 + corner));
                        same[a.max(b)] = a.min(b);
                    }
                }
            }
        }
        // Each group of corners gets its own joint. The first keeps the old one.
        let old: BTreeMap<(u32, u32), Bar> = self.frame.bars.iter().map(|b| ((b.a, b.b), *b)).collect();
        let mut joint_of: BTreeMap<usize, u32> = BTreeMap::new();
        let mut taken = vec![false; self.frame.joints.len()];
        let mut came_from: Vec<u32> = (0..self.frame.joints.len() as u32).collect();
        for i in 0..n {
            for corner in 0..8 {
                if !self.cells[i].alive {
                    continue;
                }
                let r = root(&mut same, i * 8 + corner);
                let had = self.cells[i].joints[corner];
                let id = *joint_of.entry(r).or_insert_with(|| {
                    if !std::mem::replace(&mut taken[had as usize], true) {
                        return had;
                    }
                    let twin = self.frame.joints[had as usize];
                    self.frame.joints.push(twin);
                    came_from.push(had);
                    self.frame.joints.len() as u32 - 1
                });
                self.cells[i].joints[corner] = id;
            }
        }
        for j in &mut self.frame.joints {
            j.held = false;
            j.mass = 0.0;
        }
        for c in self.cells.iter().filter(|c| c.alive) {
            for (j, m) in c.joints.iter().zip(c.corner_mass) {
                self.frame.joints[*j as usize].mass += m.max(LIGHTEST);
            }
        }
        // Bars between all corners of each box; boxes share the ones between them.
        let mut bars: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        self.frame.bars.clear();
        for c in self.cells.iter_mut().filter(|c| c.alive) {
            c.bars.clear();
            for i in 0..8 {
                for k in i + 1..8 {
                    let (a, b) = (c.joints[i].min(c.joints[k]), c.joints[i].max(c.joints[k]));
                    let frame = &mut self.frame;
                    let id = *bars.entry((a, b)).or_insert_with(|| {
                        let (p, q) = (frame.joints[a as usize], frame.joints[b as usize]);
                        let kind = frame.kinds[c.block as usize];
                        let whole = |n: usize| by_part(c.size, v3((n & 1) as f64, (n >> 1 & 1) as f64, (n >> 2) as f64));
                        let (u, v) = (came_from[a as usize], came_from[b as usize]);
                        let was = old.get(&(u.min(v), u.max(v)));
                        let made = (whole(i) - whole(k)).length();
                        let mut bar = was.copied().unwrap_or(Bar {
                            a, b, kind: c.block as u8, made, rest: made, force_per_metre: 0.0, damp: 0.0, snapped: false,
                        });
                        let both = p.mass * q.mass / (p.mass + q.mass);
                        (bar.a, bar.b) = (a, b);
                        bar.force_per_metre = (kind.stiffness / made).min(both * FASTEST * FASTEST);
                        bar.damp = 2.0 * kind.damping * (bar.force_per_metre * both).sqrt();
                        frame.bars.push(bar);
                        frame.bars.len() as u32 - 1
                    });
                    c.bars.push(id);
                }
            }
        }
        // Joints that nobody uses any more stay in the list but weigh nothing to speak of.
        for (j, used) in self.frame.joints.iter_mut().zip(&taken) {
            if !used {
                *j = Joint { at: ZERO, speed: ZERO, push: ZERO, mass: 1e-9, held: true };
            }
        }
        self.name_bodies(&[]);
        made
    }

    /// Numbers the separate pieces. `ties` are pairs of boxes held together otherwise.
    pub fn name_bodies(&mut self, ties: &[(u32, u32)]) {
        let mut group: Vec<u32> = (0..self.cells.len() as u32).collect();
        let mut first: Vec<u32> = vec![u32::MAX; self.frame.joints.len()];
        fn root(g: &mut [u32], mut i: u32) -> u32 {
            while g[i as usize] != i {
                g[i as usize] = g[g[i as usize] as usize];
                i = g[i as usize];
            }
            i
        }
        let mut pairs = ties.to_vec();
        for (i, c) in self.cells.iter().enumerate().filter(|(_, c)| c.alive) {
            for j in c.joints {
                match first[j as usize] {
                    u32::MAX => first[j as usize] = i as u32,
                    f => pairs.push((f, i as u32)),
                }
            }
        }
        for (a, b) in pairs {
            let (a, b) = (root(&mut group, a), root(&mut group, b));
            group[a.max(b) as usize] = a.min(b);
        }
        let mut names: BTreeMap<u32, u32> = BTreeMap::new();
        self.body = (0..self.cells.len() as u32).map(|i| {
            if !self.cells[i as usize].alive {
                return u32::MAX;
            }
            let r = root(&mut group, i);
            let next = names.len() as u32;
            *names.entry(r).or_insert(next)
        }).collect();
        self.bodies = names.len();
    }

    /// Takes whole parts away, such as a pane that shatters. Returns their
    /// weight and the places they were in. Call `join` afterwards.
    pub fn drop_parts(&mut self, gone: &[u32]) -> (f64, Vec<V3>) {
        let (mut weight, mut places) = (0.0, vec![]);
        for i in 0..self.cells.len() {
            if !self.cells[i].alive || !self.cells[i].scraps.iter().any(|s| gone.contains(&s.part)) {
                continue;
            }
            let (lost, kept) = std::mem::take(&mut self.cells[i].scraps).into_iter().partition(|s| gone.contains(&s.part));
            self.cells[i].scraps = lost;
            places.extend(self.cells[i].scraps.iter().map(|s| self.world(i as u32, s.shape.measure().1)));
            let c = &mut self.cells[i];
            let before = c.mass;
            c.scraps = kept;
            c.alive = !c.scraps.is_empty();
            c.weigh(&self.density);
            weight += before - c.mass;
        }
        (weight, places)
    }

    /// Boxes with most of their bars snapped, or pulled far out of shape, are
    /// torn out: they become lumps of their own. Call `join` and then `mend`
    /// with the list that comes back.
    pub fn tear(&mut self) -> Vec<u32> {
        let mut torn = vec![];
        for (i, c) in self.cells.iter_mut().enumerate().filter(|(_, c)| c.alive) {
            let mut bad = 0;
            for b in &c.bars {
                let b = &self.frame.bars[*b as usize];
                let long = (self.frame.joints[b.a as usize].at - self.frame.joints[b.b as usize].at).length();
                bad += (b.snapped as usize) * 2 + (long > b.made * STRETCHED || long < b.made / STRETCHED) as usize * 5;
                // One side drawn out this far is a thread, not a box.
                bad += (long > b.made * 2.1) as usize * 100;
            }
            if bad > c.bars.len() {
                c.loose = true;
                torn.push(i as u32);
            }
        }
        torn
    }

    /// Gives torn-out lumps their box shape back, where they are and with the
    /// speed they have, so that they fly on as solid bits.
    pub fn mend(&mut self, torn: &[u32]) {
        for &i in torn {
            let c = &self.cells[i as usize];
            if !c.alive || !c.loose {
                continue;
            }
            let (_, table) = self.stretch(i);
            let axes = table.flipped().0;
            let x = if axes[0].length() > 1e-6 { axes[0].unit() } else { V3::axis(0) };
            let y = axes[1] - x * axes[1].dot(x);
            let y = if y.length() > 1e-6 { y.unit() } else { side(x) };
            let z = x.cross(y);
            let joint = |n: usize| self.frame.joints[c.joints[n] as usize];
            let all: f64 = (0..8).map(|n| joint(n).mass).sum();
            let (mut at, mut speed, mut middle) = (ZERO, ZERO, ZERO);
            let home = |n: usize| by_part(c.size, v3((n & 1) as f64, (n >> 1 & 1) as f64, (n >> 2) as f64));
            for n in 0..8 {
                let share = joint(n).mass / all;
                at += joint(n).at * share;
                speed += joint(n).speed * share;
                middle += home(n) * share;
            }
            for n in 0..8 {
                let r = home(n) - middle;
                let j = &mut self.frame.joints[c.joints[n] as usize];
                j.at = at + x * r.x + y * r.y + z * r.z;
                j.speed = speed;
            }
            for b in &c.bars {
                let b = &mut self.frame.bars[*b as usize];
                (b.rest, b.snapped) = (b.made, false);
            }
        }
    }

    /// Takes away separate pieces lighter than this. True if there were any.
    pub fn sweep(&mut self, lighter: f64) -> bool {
        let mut weight = vec![0.0; self.bodies];
        for (c, b) in self.cells.iter().zip(&self.body).filter(|(c, _)| c.alive) {
            weight[*b as usize] += c.mass;
        }
        let mut any = false;
        for (c, b) in self.cells.iter_mut().zip(&self.body) {
            if c.alive && weight[*b as usize] < lighter {
                self.chips += c.mass;
                (c.alive, c.mass) = (false, 0.0);
                c.scraps.clear();
                c.version += 1;
                any = true;
            }
        }
        any
    }

    /// Box around one cell in the world, a little generous.
    pub fn bounds(&self, cell: u32) -> (V3, V3) {
        let c = &self.cells[cell as usize];
        let (l, h) = (c.low, c.high);
        let far = v3(1e9, 1e9, 1e9);
        (0..8).fold((far, -far), |(a, b), n| {
            let pick = |i: usize, l: f64, h: f64| if n >> i & 1 == 1 { h } else { l };
            let p = self.world(cell, v3(pick(0, l.x, h.x), pick(1, l.y, h.y), pick(2, l.z, h.z)));
            (a.min(p), b.max(p))
        })
    }

    /// Weight, middle, and speed of each separate piece.
    pub fn pieces(&self) -> Vec<(f64, V3, V3)> {
        let mut all = vec![(0.0, ZERO, ZERO); self.bodies];
        for (i, c) in self.cells.iter().enumerate().filter(|(_, c)| c.alive) {
            let b = &mut all[self.body[i] as usize];
            for (j, m) in c.joints.iter().zip(c.corner_mass) {
                let j = &self.frame.joints[*j as usize];
                b.0 += m;
                b.1 += j.at * m;
                b.2 += j.speed * m;
            }
        }
        all.into_iter().map(|(m, a, s)| (m, a * (1.0 / m), s * (1.0 / m))).collect()
    }

    pub fn bent(&self) -> f64 {
        let bad = self.frame.bars.iter().filter(|b| b.snapped || b.bent() > 0.03).count();
        bad as f64 / self.frame.bars.len().max(1) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beam() -> Lattice {
        let mut l = Lattice { density: vec![1000.0], ..Lattice::default() };
        let kind = BarKind { stiffness: 1e6, damping: 0.2, springs_back: 0.05, snaps: 0.5, hardens: 1.0 };
        let part = Scrap { shape: Shape::cuboid(ZERO, v3(2.0, 0.4, 0.4)), stuff: 0, part: 0 };
        l.fill(0, ZERO, v3(0.4, 0.4, 0.4), [5, 1, 1], &[part], (1.0, 0.0), kind);
        l.weld();
        l.join();
        l
    }

    /// Cutting a beam lengthwise keeps it in one piece until the last box is
    /// cut. Then there are two, and no weight has appeared or vanished.
    #[test]
    fn falls_apart_at_the_last_cut() {
        let mut l = beam();
        assert!((l.mass() - 320.0).abs() < 1e-6);
        for i in 0..5 {
            assert_eq!(l.bodies, 1);
            l.divide(i, v3(0.0, 0.0, 1.0), 0.5, 0.01);
            l.join();
        }
        assert_eq!(l.bodies, 2);
        assert!((l.mass() + l.chips - 320.0).abs() < 1e-6 && (l.chips - 8.0).abs() < 1e-6);
        assert!((l.frame.mass() - l.mass()).abs() < 1e-4);
    }

    /// Two parts that only hang together at one end come apart when that end is
    /// cut off, although they still lie side by side in the same boxes.
    #[test]
    fn parts_come_loose_when_nothing_holds_them() {
        let mut l = Lattice { density: vec![1000.0], ..Lattice::default() };
        let kind = BarKind { stiffness: 1e6, damping: 0.2, springs_back: 0.05, snaps: 0.5, hardens: 1.0 };
        let plank = |y: f64, x: f64, part| Scrap { shape: Shape::cuboid(v3(0.0, y, 0.0), v3(x, y + 0.05, 0.4)), stuff: 0, part };
        let post = Scrap { shape: Shape::cuboid(v3(1.9, 0.05, 0.0), v3(2.0, 0.3, 0.4)), stuff: 0, part: 2 };
        l.fill(0, ZERO, v3(0.4, 0.4, 0.4), [5, 1, 1], &[plank(0.0, 2.0, 0), plank(0.3, 2.0, 1), post], (1.0, 0.0), kind);
        l.weld();
        l.join();
        assert_eq!((l.bodies, l.cells.len()), (1, 5));
        l.divide(3, v3(1.0, 0.0, 0.0), 0.5, 0.01);
        l.join();
        assert_eq!(l.bodies, 3);
    }

    /// Two cuts that cross make four pieces.
    #[test]
    fn crossing_cuts_make_four() {
        let mut l = beam();
        for i in 0..5 {
            l.divide(i, v3(0.0, 0.0, 1.0), 0.5, 0.0);
        }
        l.divide(2, v3(1.0, 0.0, 0.0), 0.5, 0.0);
        l.join();
        assert_eq!(l.bodies, 3);
        l.divide(7, v3(1.0, 0.0, 0.0), 0.5, 0.0);
        l.join();
        assert_eq!(l.bodies, 4);
    }
}
