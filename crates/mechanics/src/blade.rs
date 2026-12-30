//! A rigid blade with two sharp edges that cuts through anything built with
//! `lattice`. How far it gets follows from the material in its way: every part
//! resists with its own toughness over the area that is cut, and the flat of
//! the blade pushes sideways. Swords, axes, propellers, wires, plasma cutters.

use crate::lattice::{shares, Crease, Lattice, Slit, Spot};
use crate::space::{V3, ZERO};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
pub struct Blade {
    /// Both ends of its middle line.
    pub low: V3,
    pub high: V3,
    /// Which way the front edge faces, at right angles to the middle line.
    pub front: V3,
    pub width: f64,
    pub thick: f64,
    /// How wide the edge is, in metres: a razor has far less than a tenth of a
    /// millimetre. All material in its way is squashed aside.
    pub edge: f64,
    /// Push of crumpling material against the flat, pascal.
    pub crush: f64,
    /// How many times harder it is to break through a surface than to cut on.
    pub bite: f64,
    /// Share of a material's strength with which it clamps the flat.
    pub clamp: f64,
}

/// What matters about a material when it is cut.
#[derive(Clone, Copy, Debug, Default)]
pub struct Matter {
    /// Joule for each square metre that is torn or cracked.
    pub tears: f64,
    /// Pascal at which it breaks.
    pub strength: f64,
    /// Against the blade.
    pub friction: f64,
    /// How far it lets itself be dragged along before the edge breaks through,
    /// in metres. 0 = brittle, breaks at once.
    pub gives: f64,
}

/// What the blade did in one step.
#[derive(Clone, Debug, Default)]
pub struct Work {
    /// Boxes cut through.
    pub cut: usize,
    /// Boxes being cut right now.
    pub cutting: usize,
    /// Joule taken by cutting.
    pub energy: f64,
    /// Where most of it happened.
    pub at: V3,
    /// Parts the edge has reached.
    pub parts: Vec<u32>,
    /// Every part it ever broke into, and until when the dent before that grows.
    pub opened: BTreeMap<u32, f64>,
    /// Seconds of work so far.
    pub time: f64,
}

const DEPTHS: usize = 48;
/// Friction of the faces of a cut that is already through; mostly steel.
const RUBS: f64 = 0.3;
/// Width of the edge at which materials give exactly as far as `Matter::gives` says.
const NORMAL_EDGE: f64 = 0.0006;
/// Squashing something that is held on all sides takes about three times its
/// strength. The same factor links hardness and strength.
const SQUASH: f64 = 3.0;

/// A soft but firm contact: works towards parting at a calm speed, never
/// throws things away. Newton to push with along the direction of the contact.
/// `parting` is the speed at which it opens, `lightness` 1 / kg.
pub fn contact(deep: f64, parting: f64, lightness: f64, dt: f64) -> f64 {
    let wanted = (deep * 30.0).min(1.0);
    (0.2 * (wanted - parting) / (lightness * dt)).max(0.0)
}

impl Blade {
    /// How far a dull edge drags material along, compared with a normal one.
    pub fn dull(&self) -> f64 {
        (self.edge / NORMAL_EDGE).sqrt()
    }

    fn side(&self) -> V3 {
        (self.high - self.low).unit().cross(self.front)
    }

    /// Boxes close enough to look at in the next step of `dt`.
    pub fn near(&self, l: &Lattice, dt: f64) -> Vec<u32> {
        let up = (self.high - self.low).unit();
        let long = (self.high - self.low).length();
        (0..l.cells.len() as u32).filter(|i| {
            // A quick look first: most boxes are nowhere near.
            let c = &l.cells[*i as usize];
            let j = &l.frame.joints[c.joints[0] as usize];
            let r = j.at - self.low;
            let along = r.dot(up).clamp(0.0, long);
            let far = 3.0 * c.size.length() + 0.5 + self.width + j.speed.length() * dt;
            c.alive && (r - up * along).dot(r - up * along) < far * far
        }).filter(|i| {
            let (a, b) = l.bounds(*i);
            let (a, b) = (a.min(l.stretch(*i).0), b.max(l.stretch(*i).0));
            let middle = (a + b) * 0.5;
            let j = l.cells[*i as usize].joints[0];
            let reach = (b - a).length() / 2.0 + 0.3 + self.width + l.frame.joints[j as usize].speed.length() * dt;
            let along = (middle - self.low).dot(up);
            let off = middle - self.low - up * along;
            off.dot(off) < reach * reach && along > -reach && along < long + reach
        }).collect()
    }

    /// Does the straight line from p to q run through the blade?
    pub fn between(&self, p: V3, q: V3) -> bool {
        let up = (self.high - self.low).unit();
        let side = self.side();
        let (a, b) = (side.dot(p - self.low), side.dot(q - self.low));
        if a * b > 0.0 || a == b {
            return false;
        }
        let m = p + (q - p) * (a / (a - b)) - self.low;
        m.dot(self.front).abs() < self.width / 2.0 && m.dot(up) > 0.0 && m.dot(up) < (self.high - self.low).length()
    }

    /// Pushes and cuts for one small step. Boxes that are cut through are
    /// divided; the caller then has to `join` and to look for `near` ones again.
    pub fn work(&self, l: &mut Lattice, near: &[u32], matter: &[Matter], dt: f64, done: &mut Work) -> Vec<(u32, u32)> {
        let mut divided = vec![];
        done.time += dt;
        let side = self.side();
        let mut most = 0.0;
        for &cell in near {
            if !l.cells[cell as usize].alive {
                continue;
            }
            let local = l.local(cell);
            for (by, way) in [(0u8, self.front), (1, -self.front)] {
                let shift = way * (self.width / 2.0);
                let (a, b) = (local(self.low + shift), local(self.high + shift));
                let c = &l.cells[cell as usize];
                if c.slit.as_ref().is_some_and(|s| s.by != by) {
                    continue;
                }
                let Some((from, to)) = c.crossing(a, b) else {
                    let Some(s) = &c.slit else { continue };
                    // The edge has left this box. Out at the far side, or drawn back?
                    let here = Spot { cell, share: shares(s.now) };
                    let deep = (s.now - s.from).length();
                    let away = by_part(s.now - s.from, c.size).length();
                    if away < s.bites && l.speed(&here).dot(way) > 0.0 {
                        l.leave_dent(cell);
                    } else if deep > 0.02 && (l.speed(&here).dot(way) < 0.0 || deep > 0.8) {
                        let (n, limit) = c.slit_plane().unwrap_or((V3::axis(2), 9.0));
                        divided.push((cell, l.divide(cell, n, limit, self.thick)));
                        done.cut += 1;
                    }
                    break;
                };
                let middle = a + (b - a) * ((from + to) / 2.0);
                let spot = Spot { cell, share: shares(middle) };
                let speed = l.speed(&spot);
                let (ahead, across) = (-speed.dot(way), speed.dot(side));
                let light = l.lightness(&spot);
                let long = (to - from) * (self.high - self.low).length();
                // The flat holds back anything that slides sideways.
                let hold = (self.crush * long * self.width).min(0.2 * across.abs() / (light * dt));
                let mut push = side * -hold.copysign(across);
                if c.slit.is_none() {
                    // Skimming along an earlier cut is not a new one.
                    let skims = c.sides.iter().any(|(n, limit)| (limit - n.dot(middle)) * c.metres(*n) < 0.03);
                    if ahead > 0.0 && ahead > 0.3 * across.abs() && !skims {
                        self.enter(l, cell, by, middle, (b - a).unit(), &spot, matter, done);
                    }
                }
                if let Some(s) = &mut l.cells[cell as usize].slit {
                    s.now = middle;
                    let size = l.cells[cell as usize].size;
                    let s = l.cells[cell as usize].slit.as_ref().unwrap();
                    let d = s.now - s.from;
                    let deep = by_part(d, size).length();
                    if ahead > 0.0 {
                        let need = s.force.get((deep / s.part) as usize).copied().unwrap_or(0.0);
                        let force = need.min(0.5 * ahead / (light * dt));
                        push += way * force;
                        done.energy += force * ahead * dt;
                        done.cutting += 1;
                        if force > most {
                            most = force;
                            done.at = l.place(&spot);
                        }
                    }
                }
                l.push(&spot, push);
                break;
            }
            self.part(l, cell, side, dt);
        }
        divided
    }

    /// The first touch: which materials lie in the way, and how deep.
    fn enter(&self, l: &mut Lattice, cell: u32, by: u8, from: V3, edge: V3, spot: &Spot, matter: &[Matter], done: &mut Work) {
        let speed = l.speed(spot);
        let back = l.stretch(cell).1.undo();
        let way = -back.of(speed);
        let c = &mut l.cells[cell as usize];
        let n = edge.cross(way).unit();
        if n == ZERO {
            return;
        }
        let limit = n.dot(from);
        let size = c.size;
        let metres = |p: V3| by_part(p, size);
        let up = metres(edge).unit();
        let ahead = metres(way);
        let ahead = (ahead - up * ahead.dot(up)).unit();
        let part = c.size.length() * 1.2 / DEPTHS as f64;
        let dull = (self.edge / NORMAL_EDGE).sqrt();
        let mut force = vec![0.0; DEPTHS];
        let mut bites = f64::MAX;
        for s in &c.scraps {
            let (Some(below), Some(_)) = s.shape.split(n, limit, true) else { continue };
            let Some(cap) = below.faces.last() else { continue };
            // The cut face as (depth, height), and its area up to each depth.
            let flat: Vec<(f64, f64)> = cap.corners.iter().map(|p| {
                let r = metres(*p - from);
                (r.dot(ahead), r.dot(up))
            }).collect();
            let area = |d: f64| area_up_to(&flat, d);
            let (behind, all) = (area(0.0), area(1e3));
            if all - behind < 1e-9 {
                continue;
            }
            let m = matter[s.stuff as usize];
            let (near, far) = flat.iter().fold((1e9f64, -1e9f64), |a, p| (a.0.min(p.0), a.1.max(p.0)));
            let near = near.max(0.0);
            // The first touch of a whole part: it is dragged along and pushes
            // back harder and harder until the edge breaks through.
            let gives = m.gives * dull;
            let until = *done.opened.entry(s.part).or_insert(done.time + gives / speed.length().max(1e-3));
            let gives = if done.time <= until { gives } else { 0.0 };
            done.parts.push(s.part);
            let long = (far - near).max(1e-6);
            // Joule for each square metre of cut: tearing it, and squashing what
            // the edge is too wide to pass.
            let costs = m.tears + SQUASH * m.strength * self.edge;
            let strong = costs * (all - behind) / long * (long / self.thick).min(1.0);
            bites = bites.min(near + gives);
            for (i, f) in force.iter_mut().enumerate() {
                let (d0, d1) = (i as f64 * part, (i + 1) as f64 * part);
                if gives > 0.0 && d1 > near && d0 < near + gives {
                    let share = (((d0 + d1) / 2.0 - near) / gives).clamp(0.0, 1.0);
                    *f += self.bite * strong * share;
                    continue;
                }
                let cut = (area(d1) - area(d0)) / part;
                // What was cut lies tight against both sides of the flat.
                let beside = (area(d1) - area((d1 - self.width).max(0.0))).max(0.0);
                *f += cut * costs + 2.0 * beside * m.friction * self.clamp * m.strength;
            }
        }
        let bites = if bites == f64::MAX { 0.0 } else { bites };
        c.slit = Some(Slit { from, now: from, edge, by, force, part, bites, dull });
    }

    /// Keeps the cut faces on both sides of the flat.
    fn part(&self, l: &mut Lattice, cell: u32, side: V3, dt: f64) {
        if l.cells[cell as usize].sides.is_empty() {
            return;
        }
        let (middle, table) = l.stretch(cell);
        let back = table.undo();
        let local = |p: V3| back.of(p - middle) + V3 { x: 0.5, y: 0.5, z: 0.5 };
        let (a, b) = (local(self.low), local(self.high));
        for i in 0..l.cells[cell as usize].sides.len() {
            let c = &l.cells[cell as usize];
            let (n, limit) = c.sides[i];
            // The way out of this half, in the world.
            let out = back.flipped().of(n);
            let steep = out.length();
            let out = out * (1.0 / steep);
            if out.dot(side).abs() < 0.5 {
                continue;
            }
            let (mut from, mut to) = (0.0f64, 1.0f64);
            for axis in 0..3 {
                let (p, q) = (a.array()[axis], b.array()[axis]);
                // Nothing outside its own parts can touch the blade.
                if n.array()[axis].abs() > 0.9 {
                    continue;
                }
                let (u, v) = (c.low.array()[axis], c.high.array()[axis]);
                for (dp, dq) in [(u - p, u - q), (p - v, q - v)] {
                    if dp > 0.0 && dq > 0.0 {
                        from = 2.0;
                    } else if dp > 0.0 {
                        from = from.max(dp / (dp - dq));
                    } else if dq > 0.0 {
                        to = to.min(dp / (dp - dq));
                    }
                }
            }
            if from >= to {
                continue;
            }
            let p = a + (b - a) * ((from + to) / 2.0);
            // The cut face already leaves room for half the blade.
            let deep = (limit - n.dot(p)) / steep + self.thick / 2.0;
            if deep <= 0.0 || deep > 0.12 {
                continue;
            }
            let spot = Spot { cell, share: shares(p) };
            let speed = l.speed(&spot);
            let push = contact(deep, -speed.dot(out), l.lightness(&spot), dt);
            let slide = speed - out * speed.dot(out);
            let rub = (RUBS * push).min(0.2 * slide.length() / (l.lightness(&spot) * dt));
            l.push(&spot, out * -push - slide.unit() * rub);
        }
    }
}

/// One clean stroke through everything between two lines of sight: from `eye`
/// past `a` to past `b`, as far as `reach`. A box is cut when the stroke goes
/// through its middle part. The stroke wedges the sides apart at `parting` m/s
/// without giving the whole any push. `dull` as in `Blade::dull`. Returns the boxes that were divided;
/// the caller has to `join`, and then to `wedge`.
pub fn slash(l: &mut Lattice, eye: V3, a: V3, b: V3, reach: f64, thick: f64, dull: f64) -> Vec<(u32, u32)> {
    let along = b - a;
    let (a, b) = ((a - eye).unit(), (b - eye).unit());
    let n = a.cross(b).unit();
    let mut divided = vec![];
    if n == ZERO || (a - b).length() < 0.01 {
        return divided;
    }
    // Flat directions that point out of the wedge on both ends.
    let (out_a, out_b) = (a.cross(n).unit(), n.cross(b).unit());
    let out_a = if out_a.dot(b) > 0.0 { -out_a } else { out_a };
    let out_b = if out_b.dot(a) > 0.0 { -out_b } else { out_b };
    for cell in 0..l.cells.len() as u32 {
        let c = &l.cells[cell as usize];
        if !c.alive {
            continue;
        }
        let (middle, table) = l.stretch(cell);
        let r = middle - eye;
        if r.length() > reach || out_a.dot(r) > 0.0 || out_b.dot(r) > 0.0 || r.dot(a + b) < 0.0 {
            continue;
        }
        let local = table.flipped().of(n);
        let steep = local.length();
        let half = V3 { x: 0.5, y: 0.5, z: 0.5 };
        let (local, limit) = (local * (1.0 / steep), (local.dot(half) - n.dot(r)) / steep);
        let (low, high) = c.reach();
        let corner = |i: usize| V3 {
            x: if i & 1 == 1 { high.x } else { low.x },
            y: if i & 2 == 2 { high.y } else { low.y },
            z: if i & 4 == 4 { high.z } else { low.z },
        };
        let above = (0..8).filter(|i| local.dot(corner(*i)) > limit).count();
        if above == 0 || above == 8 || steep < 1e-6 {
            continue;
        }
        // A cut that was under way here is finished first, or it would heal.
        let mut parts = vec![cell];
        if let Some((m, d)) = c.slit_plane() {
            let other = l.divide(cell, m, d, thick);
            divided.push((cell, other));
            parts.push(other);
        }
        // The edge drags material along the stroke before it gives way.
        let way = by_part(table.undo().of(along), l.cells[cell as usize].size).unit();
        let crease = Crease { n: local, limit, way, dull, deepest: 1.0, from: -1e3, to: 1e3 };
        for p in parts {
            if l.cells[p as usize].alive {
                l.cells[p as usize].creases.push(crease);
                divided.push((p, l.divide(p, local, limit, thick)));
            }
        }
    }
    divided
}

/// Drives the two sides of a stroke apart, each as much as its weight allows,
/// and drags the cut boxes along with the blade by `drag` (metres per second).
pub fn wedge(l: &mut Lattice, divided: &[(u32, u32)], parting: f64, drag: V3) {
    let mut pushed = BTreeSet::new();
    for (low, high) in divided {
        let (Some(a), Some(b)) = (l.cells.get(*low as usize), l.cells.get(*high as usize)) else { continue };
        if !a.alive || !b.alive {
            continue;
        }
        let Some((n, _)) = b.sides.last().copied() else { continue };
        // Out of the upper half, so it has to move the other way.
        let out = l.stretch(*high).1.undo().flipped().of(n).unit();
        let all = a.mass + b.mass;
        for (cell, way) in [(*low, out * (parting * b.mass / all)), (*high, out * (-parting * a.mass / all))] {
            for j in l.cells[cell as usize].joints {
                if pushed.insert(j) {
                    l.frame.joints[j as usize].speed += way + drag;
                }
            }
        }
    }
}

fn by_part(a: V3, b: V3) -> V3 {
    V3 { x: a.x * b.x, y: a.y * b.y, z: a.z * b.z }
}

/// Area of a flat convex shape on the near side of a line at depth `d`.
fn area_up_to(p: &[(f64, f64)], d: f64) -> f64 {
    let mut kept: Vec<(f64, f64)> = vec![];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        if a.0 <= d {
            kept.push(a);
        }
        if (a.0 < d) != (b.0 < d) && a.0 != b.0 {
            kept.push((d, a.1 + (b.1 - a.1) * (d - a.0) / (b.0 - a.0)));
        }
    }
    let n = kept.len();
    (0..n).map(|i| {
        let (a, b) = (kept[i], kept[(i + 1) % n]);
        a.0 * b.1 - b.0 * a.1
    }).sum::<f64>().abs() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bend::BarKind, carve::Shape, lattice::Scrap, space::v3};

    fn throw(speed: f64, toughness: f64, gives: f64) -> (Lattice, Work) {
        let mut l = Lattice { density: vec![500.0], ..Lattice::default() };
        let kind = BarKind { stiffness: 2e6, damping: 0.3, springs_back: 0.05, snaps: 0.5, hardens: 1.0 };
        l.fill(0, v3(-2.0, 1.0, -0.3), v3(0.35, 0.3, 0.2), [4, 2, 3], &[Scrap { shape: Shape::cuboid(v3(-2.0, 1.0, -0.3), v3(-0.6, 1.6, 0.3)), stuff: 0, part: 0 }], (1.0, 0.0), kind);
        l.join();
        l.frame.joints.iter_mut().for_each(|j| j.speed = v3(speed, 0.0, 0.0));
        let blade = Blade { low: ZERO, high: v3(0.0, 3.0, 0.0), front: v3(-1.0, 0.0, 0.0), width: 0.12, thick: 0.01, edge: 0.0006, crush: 4e5, bite: 1.0, clamp: 0.0 };
        let mut w = Work::default();
        let dt = 1.0 / 4000.0;
        for _ in 0..1600 {
            l.frame.pull();
            let near = blade.near(&l, dt);
            if !blade.work(&mut l, &near, &[Matter { tears: toughness * 0.001, strength: 0.0, friction: 0.0, gives }], dt, &mut w).is_empty() {
                l.join();
            }
            l.frame.go(0.0, dt);
        }
        (l, w)
    }

    /// A fast block is cut in two and flies on. The speed it loses is the
    /// energy the cut took.
    #[test]
    fn a_fast_block_is_sliced() {
        let (l, w) = throw(20.0, 5e7, 0.0);
        assert_eq!((l.bodies, w.cut), (2, 8));
        // Area 1.4 x 0.6 m, 1 cm wide, a tenth of the toughness.
        let expected = 1.4 * 0.6 * 0.01 * 5e6;
        assert!((w.energy / expected - 1.0).abs() < 0.1, "{} {expected}", w.energy);
        let left = l.frame.energy();
        let started = 0.5 * 252.0 * 400.0;
        assert!(started - left > 0.85 * w.energy && started - left < 1.6 * w.energy, "{started} {left} {}", w.energy);
    }

    /// Too slow or too tough: the block gets stuck on the blade in one piece.
    #[test]
    fn a_tough_block_gets_stuck() {
        let (l, _) = throw(8.0, 3e8, 0.0);
        assert_eq!(l.bodies, 1);
        assert!(l.pieces()[0].2.length() < 0.5, "{:?} {:?}", l.pieces(), l.bent());
        assert!(l.cells.iter().any(|c| c.slit.is_some()));
    }

    /// Something that gives way takes a dent first: a slow block bounces off with
    /// a dent and no cut, while a brittle one of the same toughness is cut into.
    #[test]
    fn a_dent_comes_before_the_cut() {
        let cut = |l: &Lattice| l.cells.iter().any(|c| c.slit.as_ref().is_some_and(|s| (s.now - s.from).length() * 0.35 > s.bites));
        let (soft, _) = throw(1.5, 3e8, 0.1);
        let (brittle, _) = throw(1.5, 3e8, 0.0);
        assert!(!cut(&soft) && cut(&brittle));
        assert!(soft.cells.iter().any(|c| c.crease().is_some() || !c.creases.is_empty()));
    }
}
