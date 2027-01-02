//! Fire in the scene: which parts of what can burn, what sets it alight, and
//! what is left afterwards. How it spreads is worked out by `flame`.

use crate::{drapes::Drape, hold::distance, scene::SolidId, world::World};
use mechanics::{
    carve::cuboid, chance::Chance, flame::{Flames, Fuel, Patch, BLOWS_OUT}, pierce, space::{v3, V3, ZERO},
};
use std::collections::VecDeque;

pub const FIRE_TICK: u64 = 100_000;
/// Not in the same millisecond as other slow work.
pub(crate) const FIRE_LATER: u64 = 33_000;
/// Big things burn in parts of about this size, in metres.
const PART: f64 = 0.4;
/// Petrol on the ground: kilograms per square metre and second, joules per
/// kilogram, share that becomes soot, and the least depth that burns.
const PETROL: (f64, f64, f64, f64) = (0.055, 31e6, 0.004, 1e-5);

#[derive(Default)]
pub struct Fire {
    pub flames: Flames,
    /// For each patch: its middle and its corners, where it was built.
    spots: Vec<(V3, V3, V3)>,
    full: Vec<f64>,
    /// Solids that have been divided into patches.
    known: Vec<bool>,
    /// Squares of the ground that burn.
    pub pools: Vec<u32>,
    lit: Vec<bool>,
    /// Which solid a new one broke off from.
    pub(crate) splits: Vec<(SolidId, SolidId)>,
    /// How black each solid is, in quarters. Changed ones since the last look.
    black: Vec<u8>,
    pub blackened: Vec<(SolidId, u8)>,
    /// Burned parts to take away, and solids still to divide.
    ashes: VecDeque<usize>,
    waiting: VecDeque<SolidId>,
    /// Nothing can catch fire.
    pub off: bool,
    seen: std::collections::HashSet<[i32; 3]>,
}

impl Fire {
    pub fn new(haste: f64) -> Fire {
        Fire { flames: Flames::new(haste), ..Default::default() }
    }
}

/// How far this much heat reaches, in metres.
fn scorched(joules: f64) -> f64 {
    (joules / 2e4).sqrt().clamp(0.3, 1.5)
}

impl World {
    /// Divides a solid into patches that can burn.
    fn divide(&mut self, id: SolidId) {
        let f = &mut self.fire;
        f.known.resize(self.scene.solids.len().max(f.known.len()), false);
        if std::mem::replace(&mut f.known[id.0], true) {
            return;
        }
        let Some(fuel) = self.scene.stuff_of(id).fuel else { return };
        let s = &self.scene.solids[id.0];
        if s.gone || s.liquid_of.is_some() {
            return;
        }
        let density = self.scene.stuff_of(id).density;
        let d = (s.high - s.low).array();
        let many: [usize; 3] = std::array::from_fn(|k| ((d[k] / PART).round() as usize).clamp(1, 40));
        let low = s.low.array();
        for n in 0..many[0] * many[1] * many[2] {
            let c = [n % many[0], n / many[0] % many[1], n / (many[0] * many[1])];
            let a: [f64; 3] = std::array::from_fn(|k| low[k] + d[k] * c[k] as f64 / many[k] as f64);
            let b: [f64; 3] = std::array::from_fn(|k| low[k] + d[k] * (c[k] + 1) as f64 / many[k] as f64);
            let (a, b) = (v3(a[0], a[1], a[2]), v3(b[0], b[1], b[2]));
            // Small things are one part, that needs no cutting.
            let (l, h) = (a - s.at, b - s.at);
            let mut inside = vec![];
            let touches = |p: &&pierce::Piece| p.low.x < h.x && p.low.y < h.y && p.low.z < h.z && p.high.x > l.x && p.high.y > l.y && p.high.z > l.z;
            let mut pieces: Vec<_> = self.scene.pieces(id).iter().filter(touches).cloned().collect();
            if many == [1; 3] {
                inside = pieces;
            } else {
                pierce::cut_out(&mut pieces, &cuboid(l, h), 0.0, &mut inside);
            }
            let (mut volume, mut middle, mut skin) = (0.0, ZERO, 0.0);
            for p in &inside {
                let (v, m, ..) = p.shape.measure();
                volume += v;
                middle += m * v;
                skin += p.shape.faces.iter().map(|f| crate::fall::area(&f.corners) * 0.5).sum::<f64>();
            }
            if volume < 1e-7 {
                continue;
            }
            let at = middle * (1.0 / volume) + s.at;
            f.flames.patches.push(Patch {
                at: at.array(), fuel, area: skin.min(0.6), left: volume * density, heat: 293.0, lit: false, owner: id.0 as u32,
            });
            f.spots.push((at, a, b));
            f.full.push(volume * density);
        }
    }

    /// Looks at some of what may catch fire here, so that a blast finds it done.
    pub(crate) fn learn_fuel(&mut self, at: V3, joules: f64) {
        if self.fire.off {
            return;
        }
        let before = self.fire.flames.patches.len();
        for n in self.close_by(at, scorched(joules)) {
            self.divide(n);
            if self.fire.flames.patches.len() > before + 25 {
                break;
            }
        }
    }

    fn close_by(&self, at: V3, reach: f64) -> Vec<SolidId> {
        let e = v3(reach, reach, reach);
        let mut near = vec![];
        self.scene.in_box(at - e, at + e + v3(0.0, reach, 0.0), &mut near);
        for n in self.loose.near(at - e, at + e + v3(0.0, reach, 0.0)) {
            near.extend(self.loose.bodies[n].parts.iter().copied());
        }
        near.sort();
        near.into_iter().map(|n| SolidId(n as usize)).filter(|n| self.fire.known.get(n.0) != Some(&true)).collect()
    }

    pub(crate) fn allow_fire(&mut self, on: bool) {
        self.fire.off = !on;
        if !on {
            let f = &mut self.fire;
            f.flames.patches.iter_mut().for_each(|p| (p.lit, p.heat) = (false, 293.0));
            for i in std::mem::take(&mut f.pools) {
                f.lit[i as usize] = false;
            }
            self.drapes.iter_mut().for_each(|d| d.fire.iter_mut().for_each(|f| f.0 = 293.0));
        }
    }

    /// A blast tears flames off, from the ground as well.
    pub(crate) fn blow_fire_out(&mut self) {
        let haze = &self.air.haze;
        let quick = |p: [f64; 3]| haze.gust(p).iter().map(|v| v * v).sum::<f64>().sqrt();
        self.fire.flames.blow_out(quick);
        let (f, flood) = (&mut self.fire, &self.flood);
        let (nx, h) = (flood.size[0], flood.cell);
        let lit = &mut f.lit;
        f.pools.retain(|&i| {
            let i = i as usize;
            let on = quick([flood.low[0] + (i % nx) as f64 * h, 0.1, flood.low[1] + (i / nx) as f64 * h]) < BLOWS_OUT;
            lit[i] &= on;
            on
        });
        for d in &mut self.drapes {
            for (i, f) in d.fire.iter_mut().enumerate() {
                if quick(d.cloth.at[i].array()) > BLOWS_OUT {
                    f.0 = f.0.min(COTTON.lights - 90.0);
                }
            }
        }
    }

    /// Something hot touches this place: joules per square metre at 0.3 m.
    pub fn scorch(&mut self, at: V3, joules: f64) {
        if self.fire.off {
            return;
        }
        let reach = scorched(joules);
        for n in self.close_by(at, reach) {
            self.divide(n);
        }
        for i in 0..self.fire.spots.len() {
            let p = &self.fire.flames.patches[i];
            let (here, low, high) = (v3(p.at[0], p.at[1], p.at[2]), self.fire.spots[i].1, self.fire.spots[i].2);
            // To the nearest side of the patch, not to its middle.
            let half = (high - low) * 0.5;
            let d = at - here;
            let far = v3((d.x.abs() - half.x).max(0.0), (d.y.abs() - half.y).max(0.0), (d.z.abs() - half.z).max(0.0)).length();
            if far < reach {
                self.fire.flames.scorch(i, joules / (1.0 + (far / 0.3).powi(2)));
            }
        }
        for d in &mut self.drapes {
            for i in 0..d.cloth.at.len() {
                let far = (d.cloth.at[i] - at).length();
                if far < reach {
                    d.warm(i, joules / (1.0 + (far / 0.3).powi(2)));
                }
            }
        }
        if at.y < reach {
            self.light_petrol(at, reach);
        }
    }

    /// A beam warms the edges of everything it goes through: joules per square
    /// metre. A quick cut only chars wood; staying in one place lights it.
    pub(crate) fn heat_along(&mut self, from: V3, way: V3, touched: Vec<SolidId>, joules: f64) {
        if self.fire.off {
            return;
        }
        for &id in &touched {
            self.divide(id);
        }
        self.follow_splits();
        for i in 0..self.fire.spots.len() {
            let id = SolidId(self.fire.flames.patches[i].owner as usize);
            if !touched.contains(&id) {
                continue;
            }
            let (from, way) = match self.scene.solids[id.0].body.map(|b| &self.loose.bodies[b]) {
                Some(b) => (b.to_built(from), b.way_to_built(way)),
                None => (from, way),
            };
            let (_, a, b) = self.fire.spots[i];
            let on = from + way * ((a + b) * 0.5 - from).dot(way);
            if (on - on.max(a).min(b)).length() < 0.05 {
                self.fire.flames.scorch(i, joules);
            }
        }
        for d in &mut self.drapes {
            for i in 0..d.cloth.at.len() {
                let p = d.cloth.at[i] - from;
                if p.dot(way) > 0.0 && (p - way * p.dot(way)).length() < 0.10 {
                    d.warm(i, joules);
                }
            }
        }
        if way.y < -1e-3 {
            self.light_petrol(from + way * (from.y / -way.y), 0.2);
        }
    }

    /// Petrol gives off gas that any flame or spark near it sets alight.
    pub fn light_petrol(&mut self, at: V3, reach: f64) {
        if self.fire.off {
            return;
        }
        let f = &self.flood;
        self.fire.lit.resize(f.size[0] * f.size[1], false);
        let n = (reach / f.cell).ceil() as i64;
        for z in -n..=n {
            for x in -n..=n {
                if (x * x + z * z) as f64 * f.cell * f.cell <= reach * reach {
                    let i = f.index(at.x + x as f64 * f.cell, at.z + z as f64 * f.cell);
                    if f.depth[0][i] > PETROL.3 * 3.0 && !std::mem::replace(&mut self.fire.lit[i], true) {
                        self.fire.pools.push(i as u32);
                    }
                }
            }
        }
    }

    /// A hard hit on steel throws sparks. They only matter right above petrol.
    pub(crate) fn spark(&mut self, at: V3, energy: f64, luck: &mut Chance) {
        if at.y < 0.8 && energy > 150.0 && luck.next() < 0.05 && self.flood.volume(0) > 0.0 {
            self.light_petrol(at, 0.45);
        }
    }

    pub fn burning(&self) -> bool {
        !self.fire.pools.is_empty() || self.fire.flames.burning() || self.drapes.iter().any(|d| d.burns())
    }

    /// Work that fire leaves behind is done bit by bit, so no picture has to
    /// wait for it: one burned part is taken away, one solid is divided.
    pub(crate) fn clear_ashes(&mut self) {
        while let Some(id) = self.fire.waiting.pop_front() {
            if self.fire.known.get(id.0) != Some(&true) {
                self.divide(id);
                break;
            }
        }
        let Some(i) = self.fire.ashes.pop_front() else { return };
        self.follow_splits();
        let (_, a, b) = self.fire.spots[i];
        let id = SolidId(self.fire.flames.patches[i].owner as usize);
        if self.scene.solids[id.0].gone {
            return;
        }
        // What has burned is not there any more. The edge is never straight.
        let mut luck = Chance::new(i as u64);
        let o = self.scene.solids[id.0].at;
        let e = v3(0.004, 0.004, 0.004);
        let mut tool = cuboid(a - e - o, b + e - o);
        for (n, limit) in &mut tool {
            let lean = v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5) * 0.24;
            let m = (a + b) * 0.5 - o;
            let half = *limit - n.dot(m);
            *n = (*n + lean).unit();
            *limit = n.dot(m) + half;
        }
        self.cut(id, &tool);
    }

    fn follow_splits(&mut self) {
        for (from, to) in std::mem::take(&mut self.fire.splits) {
            if self.fire.known.get(from.0) != Some(&true) {
                continue;
            }
            // The part that fell off takes its fire along.
            self.fire.known.resize(self.scene.solids.len(), false);
            self.fire.known[to.0] = true;
            let (a, b) = (self.scene.solids[from.0].at, self.scene.solids[to.0].at);
            for i in 0..self.fire.spots.len() {
                let spot = self.fire.spots[i].0;
                if self.fire.flames.patches[i].owner == from.0 as u32
                    && distance(self.scene.pieces(to), spot - b).0 < distance(self.scene.pieces(from), spot - a).0
                {
                    self.fire.flames.patches[i].owner = to.0 as u32;
                }
            }
        }
    }

    pub(crate) fn move_fire(&mut self, dt: f64) {
        self.follow_splits();
        if !self.burning() {
            if self.fire.flames.patches.iter().any(|p| p.heat > 295.0) {
                self.fire.flames.step(&mut self.air.haze, dt);
            }
            self.fire.flames.places.clear();
            return;
        }
        let places = std::mem::take(&mut self.fire.flames.places);
        for i in 0..self.fire.spots.len() {
            let p = self.fire.flames.patches[i];
            let id = SolidId(p.owner as usize);
            if self.scene.solids[id.0].gone {
                let p = &mut self.fire.flames.patches[i];
                (p.left, p.lit) = (0.0, false);
            } else if self.scene.solids[id.0].body.is_some() {
                self.fire.flames.patches[i].at = self.now_at(id, self.fire.spots[i].0, ZERO).0.array();
            }
        }
        // What new things are close enough to catch fire? Once per half metre
        // is enough, and only a few places at a time.
        if (self.time + FIRE_LATER) % (100 * FIRE_TICK) == 0 {
            self.fire.seen.clear();
        }
        let mut looked = 0;
        for (at, _) in places {
            if looked < 10 && self.fire.seen.insert(at.map(|v| (v * 2.0).floor() as i32)) {
                looked += 1;
                let more = self.close_by(v3(at[0], at[1], at[2]), 1.0);
                self.fire.waiting.extend(more);
            }
        }
        self.burn_petrol(dt);
        let mut drapes = std::mem::take(&mut self.drapes);
        for d in &mut drapes {
            d.smoulder(&mut self.fire.flames, &mut self.air.haze, dt);
        }
        self.drapes = drapes;
        let gone = self.fire.flames.step(&mut self.air.haze, dt);
        self.fire.ashes.extend(gone);
        // Petrol close to any flame.
        for (at, _) in self.fire.flames.places.clone() {
            if at[1] < 0.6 {
                self.light_petrol(v3(at[0], 0.0, at[2]), 0.4);
            }
        }
        if (self.time + FIRE_LATER) % 1_000_000 == 0 {
            self.show_char();
            self.crack_panes();
        }
    }

    fn burn_petrol(&mut self, dt: f64) {
        let (burns, gives, soot, least) = PETROL;
        let f = &mut self.flood;
        let nx = f.size[0];
        let size = f.cell * f.cell;
        let mut next = vec![];
        for i in std::mem::take(&mut self.fire.pools) {
            let i = i as usize;
            if f.depth[0][i] <= least {
                self.fire.lit[i] = false;
                f.empty(0, i, 1.0);
                continue;
            }
            let at = v3(f.low[0] + ((i % nx) as f64 + 0.5) * f.cell, 0.02, f.low[1] + ((i / nx) as f64 + 0.5) * f.cell);
            let share = self.fire.flames.feed(&mut self.air.haze, at.array(), burns * gives * size, burns * soot * size, dt);
            f.empty(0, i, burns / 745.0 * dt * share);
            next.push(i as u32);
            // The map of the ground ends somewhere, and so does the fire.
            let (x, all) = (i % nx, f.depth[0].len());
            for j in [(x + 1 < nx).then_some(i + 1), (x > 0).then(|| i - 1), (i + nx < all).then_some(i + nx), i.checked_sub(nx)].into_iter().flatten() {
                if f.depth[0][j] > least * 3.0 && !std::mem::replace(&mut self.fire.lit[j], true) {
                    next.push(j as u32);
                }
            }
        }
        self.fire.pools = next;
    }

    fn show_char(&mut self) {
        let mut sums: Vec<(f64, f64)> = vec![(0.0, 0.0); self.scene.solids.len()];
        for (p, full) in self.fire.flames.patches.iter().zip(&self.fire.full) {
            let s = &mut sums[p.owner as usize];
            s.0 += if p.left <= 0.0 { 0.0 } else if p.lit { 0.6 + 0.4 * (1.0 - p.left / full) } else { 0.4 * ((p.heat - 380.0) / 190.0).clamp(0.0, 1.0) };
            s.1 += (p.left > 0.0) as u8 as f64;
        }
        self.fire.black.resize(sums.len(), 0);
        for (i, (sum, n)) in sums.into_iter().enumerate().filter(|(_, s)| s.1 > 0.0) {
            let now = (sum / n * 4.0).round() as u8;
            if now > self.fire.black[i] && !self.scene.solids[i].gone {
                self.fire.black[i] = now;
                self.fire.blackened.push((SolidId(i), now));
            }
        }
    }

    /// Glass that is heated from one side cracks and falls out.
    fn crack_panes(&mut self) {
        for i in 0..self.scene.solids.len() {
            let s = &self.scene.solids[i];
            let m = self.scene.stuff_of(SolidId(i));
            if s.gone || s.body.is_some() || s.liquid_of.is_some() || m.tension <= 0.0 || m.look[3] >= 1.0 {
                continue;
            }
            let at = (s.low + s.high) * 0.5;
            if self.fire.flames.arrives(&self.air.haze, at.array()) > 9e3 {
                self.blows.push(crate::fall::Blow { solid: SolidId(i), at: at - s.at, push: ZERO, shatter: true, lost: None });
            }
        }
    }
}

/// Cotton and the like.
const COTTON: Fuel = Fuel { burns: 0.02, gives: 16e6, soot: 0.004, lights: 600.0, warms: 0.0 };

impl Drape {
    fn burns(&self) -> bool {
        self.fire.iter().any(|f| f.1 > 0.0 && f.0 >= COTTON.lights)
    }

    fn start(&mut self) {
        if self.fire.is_empty() {
            self.fire = vec![(293.0, 1.0); self.cloth.at.len()];
        }
    }

    fn warm(&mut self, i: usize, joules: f64) {
        self.start();
        self.fire[i].0 += joules / (self.cloth.weight * 1400.0);
    }

    /// Every point has a temperature, and a share that is left of it.
    fn smoulder(&mut self, flames: &mut Flames, air: &mut mechanics::haze::Haze, dt: f64) {
        let c = &self.cloth;
        let (l, h) = c.bounds();
        if l.x > h.x || !self.burns() && flames.arrives(air, ((l + h) * 0.5).array()) < 800.0 && flames.arrives(air, v3(l.x, l.y, l.z).array()) < 800.0 {
            return;
        }
        self.start();
        let n = self.cloth.size[0];
        let count = self.cloth.at.len();
        let area = (h.y - l.y) * (h.x - l.x).max(h.z - l.z) / count as f64;
        let lit: Vec<bool> = self.fire.iter().map(|f| f.1 > 0.0 && f.0 >= COTTON.lights).collect();
        for i in 0..count {
            let at = self.cloth.at[i];
            if self.fire[i].1 <= 0.0 {
                continue;
            }
            if lit[i] {
                let rate = COTTON.burns * 2.0;
                let share = flames.feed(air, at.array(), rate * area * COTTON.gives, rate * area * COTTON.soot, dt);
                self.fire[i].1 -= rate / self.cloth.weight * dt * share;
                if self.fire[i].1 <= 0.0 {
                    self.cloth.burn(i);
                }
                continue;
            }
            // The flame of the next bit licks at it, most from below.
            let mut gets = flames.arrives(air, at.array());
            for (j, k) in [(i + n, 45e3), (i + 1, 16e3), (i.wrapping_sub(1), 16e3), (i.wrapping_sub(n), 7e3)] {
                if j < count && lit[j] && (self.cloth.at[j] - at).length() < 0.2 {
                    gets += k;
                }
            }
            let f = &mut self.fire[i];
            let t = f.0;
            let loses = 5.67e-8 * 1.8 * (t.powi(4) - 293f64.powi(4)) + 20.0 * (t - 293.0);
            let slope = 4.0 * 5.67e-8 * 1.8 * t.powi(3) + 20.0;
            f.0 += (gets - loses) * dt / (self.cloth.weight * 1400.0 + slope * dt);
        }
    }
}
