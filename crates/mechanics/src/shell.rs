//! Thin-walled structures: hulls, decks, bulkheads, containers. Plates between
//! joints that bend, stay bent, crumple and tear off, each with its own
//! material and thickness. Made for thousands of plates: everything is a flat
//! list, and each step only does a few sums per bar.
//!
//! A plate acts through six bars: its four edges and its two diagonals.
//! Neighbours share the edge bar. Where plates run on in a straight line, a
//! "rib" resists folding.

use crate::space::{V3, ZERO};

pub const NONE: u32 = u32::MAX;

#[derive(Clone, Debug)]
pub struct Metal {
    pub name: String,
    pub density: f64,
    /// Pascal at which it starts to bend for good.
    pub yields: f64,
    /// How hard it is to stretch, in pascal. Little: it gives and springs back.
    /// Everything here is about ten times springier than the real thing, which
    /// allows longer steps; the force and the energy to wreck a plate stay real.
    pub stiffness: f64,
    /// Lasting stretch at which it tears. A big plate tears sooner than a small
    /// thick one, because all the stretch gathers in one narrow line: the
    /// limit is `tears + necks * thickness / size`.
    pub tears: f64,
    pub necks: f64,
    /// Metal that is stretched fast is stronger: twice as strong at this many
    /// times its own length per second. Zero: speed makes no difference.
    pub quickens: f64,
    /// Breaks to pieces instead of splitting, like glass.
    pub shatters: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub at: V3,
    pub speed: V3,
    pub push: V3,
    pub mass: f64,
    /// Plates still attached. Zero means there is nothing here any more.
    pub plates: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub a: u32,
    pub b: u32,
    /// Newton for twice the length, and the pull at which it yields.
    pub stiff: f64,
    pub limit: f64,
    pub made: f64,
    pub rest: f64,
    /// Newton per metre, newton per metre per second, and stretch that springs
    /// back. All follow from the above; `Shell::weigh` works them out.
    spring: f64,
    damp: f64,
    slack: f64,
    quickens: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Rib {
    pub a: u32,
    pub middle: u32,
    pub b: u32,
    /// The two plates it runs over.
    pub plates: [u32; 2],
    pub limit: f64,
    /// Sag that springs back, and sag that stays.
    slack: f64,
    pub bend: f64,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Plate {
    pub corners: [u32; 4],
    pub bars: [u32; 6],
    pub metal: u8,
    pub thickness: f64,
    pub size: f64,
    pub mass: f64,
    pub alive: bool,
}

/// A plate that tore off, or one splinter of it. It flies on in a straight line.
#[derive(Clone, Copy, Debug)]
pub struct Torn {
    pub plate: u32,
    pub corners: [V3; 4],
    pub speed: V3,
    pub spin: V3,
    pub mass: f64,
    /// The part of the plate that this is.
    pub part: f64,
    pub time: f64,
}

/// Weight of a joint that has to do with the length of a step. Kept apart from
/// `Joint`, which every step reads and which has to stay small.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ballast {
    /// Lightest that the joint may be.
    pub least: f64,
    /// The part of its weight that was only added to reach that.
    pub added: f64,
}

/// A place where the metal has split. The two joints were one; the gap between
/// them shows how far the crack is open.
#[derive(Clone, Copy, Debug)]
pub struct Crack {
    pub a: u32,
    pub b: u32,
    /// One plate on each side.
    pub plates: [u32; 2],
    pub time: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Shell {
    pub metals: Vec<Metal>,
    pub joints: Vec<Joint>,
    /// One for each joint.
    pub ballast: Vec<Ballast>,
    pub bars: Vec<Bar>,
    pub ribs: Vec<Rib>,
    pub plates: Vec<Plate>,
    /// Plates around each joint.
    pub around: Vec<Vec<u32>>,
    /// Stiffness and pull that a plate gives to its long edges, short edges and diagonals.
    pub shares: Vec<[(f64, f64); 3]>,
    pub torn: Vec<Torn>,
    pub cracks: Vec<Crack>,
    /// Plates that got other corners. Whoever draws them empties this list.
    pub changed: Vec<u32>,
    /// Height of the stiffening ribs behind each plate, in metres. For plain
    /// sheet without ribs, its thickness.
    pub rib_height: f64,
    /// The least stretch at which any of the metals tears.
    pub weakest: f64,
    /// Energy that went into bending and tearing metal, in joule.
    pub bent_energy: f64,
    pub time: f64,
    pub suspects: Vec<u32>,
    /// Length of a step, set by `finish`.
    pub dt: f64,
    /// Weight added so that a step is never too coarse for a small part.
    pub added_mass: f64,
}

/// How far a bar can be crushed before it is a solid lump and pushes back.
const CRUSHED: f64 = 0.25;
/// How fast ringing dies out, as a share of the most possible.
const DAMPING: f64 = 0.06;
/// How much stronger metal gets while it is stretched. This spreads damage out.
const HARDENS: f64 = 2.0;
/// Pieces that a brittle plate breaks into, each way.
const SPLINTERS: (usize, usize) = (2, 3);
/// Past this many times the stretch at which it splits, a plate is in shreds.
const RUINED: f64 = 2.2;
/// Folding between two plates: sag, as a share of the length, that springs back.
const RIB_SAG: f64 = 0.012;

/// Only plain sums, so that it is equal on every PC. Good to about 1 percent
/// between a millionth and a thousand.
fn fifth_root(x: f64) -> f64 {
    if x < 1e-6 {
        return 0.0;
    }
    let mut y = x.sqrt().sqrt().max(0.06);
    for _ in 0..6 {
        y = 0.8 * y + 0.2 * x / (y * y * y * y);
    }
    y
}

impl Shell {
    pub fn add_joint(&mut self, at: V3) -> u32 {
        self.joints.push(Joint { at, speed: ZERO, push: ZERO, mass: 0.0, plates: 0 });
        self.around.push(vec![]);
        self.joints.len() as u32 - 1
    }

    /// Corners go around the plate. `finish` must follow after the last one.
    pub fn add_plate(&mut self, corners: [u32; 4], metal: u8, thickness: f64) -> u32 {
        let at = corners.map(|c| self.joints[c as usize].at);
        let size = (at[2] - at[0]).cross(at[3] - at[1]).length() / 2.0;
        let mass = size * thickness * self.metals[metal as usize].density;
        for c in corners {
            self.joints[c as usize].mass += mass / 4.0;
            self.joints[c as usize].plates += 1;
            self.around[c as usize].push(self.plates.len() as u32);
        }
        self.plates.push(Plate { corners, bars: [NONE; 6], metal, thickness, size, mass, alive: true });
        self.plates.len() as u32 - 1
    }

    /// The share of metal that plate p gives to its bar number n, and the pull it holds.
    fn share(&self, p: &Plate, n: usize) -> (f64, f64) {
        let c = p.corners.map(|c| c as usize);
        let side = |a: usize, b: usize| (self.joints[c[a]].at - self.joints[c[b]].at).length();
        let (u, v) = ((side(0, 1) + side(2, 3)) / 2.0, (side(1, 2) + side(3, 0)) / 2.0);
        let wide = match n {
            0 | 2 => 0.35 * v,
            1 | 3 => 0.35 * u,
            _ => 0.35 * u.min(v),
        };
        let area = wide * p.thickness;
        (area * self.metals[p.metal as usize].stiffness, area * self.metals[p.metal as usize].yields)
    }

    /// Works out bars and ribs. `dt` is the step that will be used.
    pub fn finish(&mut self, dt: f64) {
        let mut known = std::collections::BTreeMap::new();
        self.dt = dt;
        self.weakest = self.metals.iter().map(|m| m.tears).fold(f64::MAX, f64::min);
        for i in 0..self.plates.len() {
            let c = self.plates[i].corners;
            let quickens = self.metals[self.plates[i].metal as usize].quickens;
            let pairs = [(c[0], c[1]), (c[1], c[2]), (c[2], c[3]), (c[3], c[0]), (c[0], c[2]), (c[1], c[3])];
            self.shares.push([0, 1, 4].map(|n| self.share(&self.plates[i], n)));
            for (n, (a, b)) in pairs.into_iter().enumerate() {
                let bar = *known.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let made = (self.joints[a as usize].at - self.joints[b as usize].at).length();
                    self.bars.push(Bar { a, b, stiff: 0.0, limit: 0.0, made, rest: made, spring: 0.0, damp: 0.0, slack: 0.0, quickens });
                    self.bars.len() as u32 - 1
                });
                let (stiff, limit) = self.shares[i][if n < 4 { n % 2 } else { 2 }];
                self.bars[bar as usize].stiff += stiff;
                self.bars[bar as usize].limit += limit;
                self.plates[i].bars[n] = bar;
            }
        }
        self.add_ribs();
        // Stiffness that each joint feels decides how heavy it must be.
        let mut stiff = vec![0.0; self.joints.len()];
        for b in &self.bars {
            let k = b.stiff / b.made;
            stiff[b.a as usize] += k;
            stiff[b.b as usize] += k;
        }
        for r in &self.ribs {
            let k = r.limit / r.slack;
            stiff[r.middle as usize] += k;
            stiff[r.a as usize] += k / 2.0;
            stiff[r.b as usize] += k / 2.0;
        }
        self.ballast.clear();
        for (j, k) in self.joints.iter_mut().zip(stiff) {
            let least = 0.8 * k * dt * dt;
            let added = (least - j.mass).max(0.0);
            self.ballast.push(Ballast { least, added });
            self.added_mass += added;
            j.mass += added;
        }
        for b in 0..self.bars.len() {
            self.weigh(b);
        }
    }

    /// Puts lasting weight on a joint. It first takes the place of ballast.
    pub fn load(&mut self, joint: u32, mass: f64) {
        let b = &mut self.ballast[joint as usize];
        let instead = mass.min(b.added);
        b.added -= instead;
        self.joints[joint as usize].mass += mass - instead;
        self.added_mass -= instead;
    }

    /// Call after the last `load`: how hard metal rings depends on its weight.
    pub fn loaded(&mut self) {
        (0..self.bars.len()).for_each(|b| self.weigh(b));
    }

    /// Works out how a bar behaves after its metal or its joints have changed.
    fn weigh(&mut self, bar: usize) {
        let b = &mut self.bars[bar];
        if b.stiff <= 0.0 {
            return;
        }
        let (p, q) = (self.joints[b.a as usize].mass, self.joints[b.b as usize].mass);
        b.spring = b.stiff / b.made;
        b.slack = b.limit / b.spring;
        b.damp = 2.0 * DAMPING * (b.spring * p * q / (p + q)).sqrt();
    }

    /// Two plates that share an edge and lie in one plane carry on each other's lines.
    fn add_ribs(&mut self) {
        for bar in 0..self.bars.len() {
            let users = self.plates_of(bar as u32);
            for (i, &p) in users.iter().enumerate() {
                for &q in &users[i + 1..] {
                    let normal = |x: u32| {
                        let c = self.plates[x as usize].corners.map(|c| self.joints[c as usize].at);
                        (c[2] - c[0]).cross(c[3] - c[1]).unit()
                    };
                    let edge = |x: u32| self.plates[x as usize].bars[..4].iter().position(|b| *b == bar as u32);
                    let (Some(ep), Some(eq)) = (edge(p), edge(q)) else { continue };
                    if normal(p).dot(normal(q)).abs() < 0.8 {
                        continue;
                    }
                    let (cp, cq) = (self.plates[p as usize], self.plates[q as usize]);
                    for (mine, far) in [(ep, (ep + 3) % 4), ((ep + 1) % 4, (ep + 2) % 4)] {
                        let middle = cp.corners[mine];
                        let there = if cq.corners[eq] == middle { (eq + 3) % 4 } else { (eq + 2) % 4 };
                        let (a, b) = (cp.corners[far], cq.corners[there]);
                        let (pa, pm, pb) = (self.joints[a as usize].at, self.joints[middle as usize].at, self.joints[b as usize].at);
                        if (pm - pa).unit().dot((pb - pm).unit()) < 0.8 {
                            continue;
                        }
                        let hold = |x: &Plate| self.metals[x.metal as usize].yields * x.thickness;
                        let long = (pb - pa).length() / 2.0;
                        let wide = self.bars[bar].made / 2.0;
                        let limit = 2.0 * hold(&cp).min(hold(&cq)) * wide * self.rib_height / long;
                        let bend = (pm - (pa + pb) * 0.5).length();
                        self.ribs.push(Rib { a, middle, b, plates: [p, q], limit, slack: RIB_SAG * 2.0 * long, bend, alive: true });
                    }
                }
            }
        }
    }

    /// The plates that hold a bar.
    pub fn plates_of(&self, bar: u32) -> Vec<u32> {
        let b = &self.bars[bar as usize];
        self.around[b.a as usize].iter().copied().filter(|p| self.plates[*p as usize].bars.contains(&bar)).collect()
    }

    /// Adds the push of all bent and stretched metal.
    pub fn pull(&mut self) {
        let joints = &mut self.joints[..];
        let mut bent = 0.0;
        for (i, bar) in self.bars.iter_mut().enumerate() {
            if bar.stiff <= 0.0 {
                continue;
            }
            let (a, b) = (&joints[bar.a as usize], &joints[bar.b as usize]);
            let line = b.at - a.at;
            let length = line.length().max(1e-6);
            let way = line * (1.0 / length);
            let mut stretch = length - bar.rest;
            let apart = (b.speed - a.speed).dot(way);
            let mut lump = 1.0;
            // Most of the metal only springs, and what has hardened gives way even later.
            if stretch.abs() > bar.slack {
                let mut slack = bar.slack * (1.0 + HARDENS * ((bar.rest - bar.made).abs() / bar.made).min(0.3));
                if bar.quickens > 0.0 && stretch.abs() > slack {
                    slack *= 1.0 + fifth_root(apart.abs() / (length * bar.quickens));
                }
                if stretch > slack {
                    bent += bar.limit * (stretch - slack);
                    bar.rest = length - slack;
                    stretch = slack;
                    self.suspects.push(i as u32);
                } else if stretch < -slack {
                    if length > CRUSHED * bar.made {
                        bent += bar.limit * (-stretch - slack);
                        bar.rest = length + slack;
                        stretch = -slack;
                    } else {
                        lump = 1.5;
                    }
                }
            }
            let force = way * (bar.spring * stretch * lump + bar.damp * apart);
            joints[bar.a as usize].push += force;
            joints[bar.b as usize].push -= force;
        }
        self.bent_energy += bent;
        for r in &mut self.ribs {
            if !r.alive {
                continue;
            }
            let (a, m, b) = (&joints[r.a as usize], &joints[r.middle as usize], &joints[r.b as usize]);
            if a.plates.min(m.plates).min(b.plates) == 0 {
                r.alive = false;
                continue;
            }
            let (a, m, b) = (a.at, m.at, b.at);
            let off = m - (a + b) * 0.5;
            let sag = off.length();
            let slack = r.slack;
            let mut more = sag - r.bend;
            if more.abs() > slack {
                r.bend = sag - slack.copysign(more);
                more = slack.copysign(more);
            }
            if sag < 1e-9 {
                continue;
            }
            let force = off * (r.limit * more / (slack * sag));
            joints[r.middle as usize].push -= force;
            joints[r.a as usize].push += force * 0.5;
            joints[r.b as usize].push += force * 0.5;
        }
        self.tear();
    }

    /// Metal that has been stretched too far splits at a corner, across the
    /// pull. The crack runs on from corner to corner, so walls open like petals.
    /// A plate that is ruined all over comes off.
    fn tear(&mut self) {
        let suspects = std::mem::take(&mut self.suspects);
        for &bar in &suspects {
            let b = self.bars[bar as usize];
            if b.stiff <= 0.0 {
                continue;
            }
            let stretch = b.rest / b.made - 1.0;
            if stretch <= self.weakest {
                continue;
            }
            let near: Vec<u32> = self.plates_of(bar);
            let holds = near.iter().map(|p| self.tears_at(&self.plates[*p as usize])).fold(f64::MAX, f64::min);
            if stretch <= holds {
                continue;
            }
            // A plate that cracked but did not come loose takes more, up to a point.
            if stretch > RUINED * holds || self.metals[self.plates[near[0] as usize].metal as usize].shatters {
                for p in near {
                    self.tear_off(p);
                }
                continue;
            }
            // The end with the most stretched surroundings goes first. The
            // other end follows when it is overloaded itself.
            let way = (self.joints[b.b as usize].at - self.joints[b.a as usize].at).unit();
            let first = if self.split(b.a, way) { b.a } else { b.b };
            if first == b.b {
                self.split(b.b, -way);
            }
        }
        self.suspects = suspects;
        self.suspects.clear();
    }

    /// Lasting stretch at which this plate tears.
    pub fn tears_at(&self, p: &Plate) -> f64 {
        let m = &self.metals[p.metal as usize];
        m.tears + m.necks * p.thickness / p.size.sqrt()
    }

    /// Opens the metal at a joint: plates on the far side of the plane across
    /// `way` get a corner of their own. False if all plates are on one side.
    pub fn split(&mut self, joint: u32, way: V3) -> bool {
        let old = self.joints[joint as usize];
        let (mut far, mut near) = (vec![], vec![]);
        for &p in &self.around[joint as usize] {
            if (self.middle(&self.plates[p as usize]) - old.at).dot(way) > 0.0 { far.push(p) } else { near.push(p) }
        }
        if far.is_empty() || near.is_empty() {
            return false;
        }
        let part = far.len() as f64 / (far.len() + near.len()) as f64;
        let new = self.joints.len() as u32;
        self.joints.push(Joint { mass: old.mass * part, push: old.push * part, plates: far.len() as u32, ..old });
        let j = &mut self.joints[joint as usize];
        (j.mass, j.push, j.plates) = (old.mass * (1.0 - part), old.push * (1.0 - part), near.len() as u32);
        let own = self.ballast[joint as usize];
        self.ballast.push(Ballast { least: own.least * part, added: own.added * part });
        self.ballast[joint as usize] = Ballast { least: own.least * (1.0 - part), added: own.added * (1.0 - part) };
        let mut moved: Vec<(u32, u32)> = vec![];
        for &p in &far {
            for n in 0..4 {
                if self.plates[p as usize].corners[n] == joint {
                    self.plates[p as usize].corners[n] = new;
                }
            }
            for n in 0..6 {
                let bar = self.plates[p as usize].bars[n];
                let b = self.bars[bar as usize];
                if b.a != joint && b.b != joint {
                    continue;
                }
                let (stiff, limit) = self.shares[p as usize][if n < 4 { n % 2 } else { 2 }];
                self.less(bar, stiff, limit);
                match moved.iter().find(|m| m.0 == bar) {
                    Some(&(_, to)) => {
                        self.bars[to as usize].stiff += stiff;
                        self.bars[to as usize].limit += limit;
                        self.plates[p as usize].bars[n] = to;
                    }
                    None => {
                        let swap = |x: u32| if x == joint { new } else { x };
                        self.bars.push(Bar { a: swap(b.a), b: swap(b.b), stiff, limit, ..b });
                        moved.push((bar, self.bars.len() as u32 - 1));
                        self.plates[p as usize].bars[n] = self.bars.len() as u32 - 1;
                    }
                }
            }
        }
        for &(_, to) in &moved {
            self.weigh(to as usize);
        }
        for r in self.ribs.iter_mut().filter(|r| r.alive && (r.a == joint || r.b == joint || r.middle == joint)) {
            let moves = r.plates.map(|p| far.contains(&p));
            if r.middle == joint {
                r.alive = moves[0] == moves[1];
            }
            for (end, moves) in [(&mut r.a, moves[0]), (&mut r.b, moves[1]), (&mut r.middle, moves[0])] {
                if *end == joint && moves {
                    *end = new;
                }
            }
        }
        self.cracks.push(Crack { a: joint, b: new, plates: [near[0], far[0]], time: self.time });
        self.changed.extend(&far);
        self.around[joint as usize] = near;
        self.around.push(far.clone());
        // Something that hangs on nothing any more flies off by itself.
        for p in far.iter().chain(&self.around[joint as usize].clone()) {
            if self.plates[*p as usize].corners.iter().all(|c| self.joints[*c as usize].plates == 1) {
                self.tear_off(*p);
            }
        }
        true
    }

    /// Takes metal out of a bar. A bar without metal is gone.
    fn less(&mut self, bar: u32, stiff: f64, limit: f64) {
        let b = &mut self.bars[bar as usize];
        (b.stiff, b.limit) = (b.stiff - stiff, b.limit - limit);
        if b.stiff < 1e-3 * stiff {
            (b.stiff, b.limit) = (0.0, 0.0);
        }
        self.weigh(bar as usize);
    }

    /// Takes a plate out of the structure. Its weight flies off with it.
    pub fn tear_off(&mut self, p: u32) {
        let plate = self.plates[p as usize];
        if !plate.alive {
            return;
        }
        self.plates[p as usize].alive = false;
        for (n, bar) in plate.bars.into_iter().enumerate() {
            let (stiff, limit) = self.shares[p as usize][if n < 4 { n % 2 } else { 2 }];
            self.less(bar, stiff, limit);
        }
        let j = plate.corners.map(|c| self.joints[c as usize]);
        // Machines and cargo that were fixed to it go along.
        let mut mass = 0.0;
        let mut speed = ZERO;
        for (q, c) in j.iter().zip(plate.corners) {
            let part = q.mass / q.plates as f64;
            mass += part;
            speed += q.speed * part;
            if q.plates == 1 {
                // Nothing stays behind to receive the push of this step.
                speed += q.push * self.dt;
            }
            let q = &mut self.joints[c as usize];
            let left = 1.0 - 1.0 / q.plates as f64;
            let b = &mut self.ballast[c as usize];
            (b.least, b.added) = (b.least * left, b.added * left);
            q.plates -= 1;
            q.mass -= part;
            self.around[c as usize].retain(|x| *x != p);
        }
        speed = speed * (1.0 / mass);
        let middle = (j[0].at + j[1].at + j[2].at + j[3].at) * 0.25;
        let (mut turning, mut reach) = (ZERO, 1e-6);
        for q in j {
            let r = q.at - middle;
            turning += r.cross(q.speed - speed);
            reach += r.dot(r);
        }
        let spin = turning * (1.0 / reach);
        let whole = Torn { plate: p, corners: j.map(|q| q.at), speed, spin, mass, part: 1.0, time: self.time };
        let metal = &self.metals[plate.metal as usize];
        if metal.shatters {
            // The tension that was in it drives the splinters apart.
            let burst = metal.yields / (metal.stiffness * metal.density).sqrt();
            self.shatter(whole, burst);
        } else {
            self.torn.push(whole);
        }
    }

    /// Splits a loose plate into splinters that together weigh and move the same.
    fn shatter(&mut self, t: Torn, burst: f64) {
        let c = t.corners;
        let on = |u: f64, v: f64| (c[0] * (1.0 - u) + c[1] * u) * (1.0 - v) + (c[3] * (1.0 - u) + c[2] * u) * v;
        let middle = on(0.5, 0.5);
        let (across, down) = SPLINTERS;
        let count = (across * down) as f64;
        // Uneven cuts, that differ from plate to plate but not from run to run.
        let odd = |n: usize, i: usize| {
            let shift = ((t.plate as usize * 7 + i * 5) % 11) as f64 / 11.0 - 0.5;
            if i == 0 || i == n { i as f64 / n as f64 } else { (i as f64 + 0.6 * shift) / n as f64 }
        };
        let first = self.torn.len();
        let mut sum = ZERO;
        for a in 0..across {
            for b in 0..down {
                let (u, w, v, x) = (odd(across, a), odd(across, a + 1), odd(down, b), odd(down, b + 1));
                let corners = [on(u, v), on(w, v), on(w, x), on(u, x)];
                let away = (corners[0] + corners[2]) * 0.5 - middle;
                let speed = t.speed + t.spin.cross(away) + away.unit() * burst;
                let tumble = t.spin + t.corners[(a + b) % 4].cross(away).unit() * (burst / (0.2 + away.length()));
                sum += speed;
                self.torn.push(Torn { corners, speed, spin: tumble, mass: t.mass / count, part: 1.0 / count, ..t });
            }
        }
        let too_much = sum * (1.0 / count) - t.speed;
        self.torn[first..].iter_mut().for_each(|s| s.speed -= too_much);
    }

    /// Moves everything on by one step.
    pub fn go(&mut self, dt: f64) {
        for j in &mut self.joints {
            if j.plates == 0 {
                j.push = ZERO;
                continue;
            }
            j.speed += j.push * (dt / j.mass);
            j.at += j.speed * dt;
            j.push = ZERO;
        }
        self.time += dt;
    }

    /// Ribs go when a plate under them is gone. A few times per second is enough.
    pub fn tidy(&mut self) {
        for r in &mut self.ribs {
            r.alive = r.alive && r.plates.iter().all(|p| self.plates[*p as usize].alive);
        }
    }

    pub fn normal(&self, p: &Plate) -> V3 {
        let c = p.corners.map(|c| self.joints[c as usize].at);
        (c[2] - c[0]).cross(c[3] - c[1]) * 0.5
    }

    pub fn middle(&self, p: &Plate) -> V3 {
        let c = p.corners.map(|c| self.joints[c as usize].at);
        (c[0] + c[1] + c[2] + c[3]) * 0.25
    }

    /// Weight and movement of all joints that are still part of something.
    pub fn motion(&self) -> (f64, V3) {
        self.joints.iter().filter(|j| j.plates > 0).fold((0.0, ZERO), |(m, p), j| (m + j.mass, p + j.speed * j.mass))
    }

    /// Movement energy in joule, without what has torn off.
    pub fn energy(&self) -> f64 {
        self.joints.iter().filter(|j| j.plates > 0).map(|j| 0.5 * j.mass * j.speed.dot(j.speed)).sum()
    }

    /// Which joints hang together. Gives every joint the number of its part,
    /// biggest part first, and the weight of each part.
    pub fn parts(&self) -> (Vec<u32>, Vec<f64>) {
        let mut up: Vec<u32> = (0..self.joints.len() as u32).collect();
        fn top(up: &mut [u32], mut i: u32) -> u32 {
            while up[i as usize] != i {
                up[i as usize] = up[up[i as usize] as usize];
                i = up[i as usize];
            }
            i
        }
        for b in self.bars.iter().filter(|b| b.stiff > 0.0) {
            let (x, y) = (top(&mut up, b.a), top(&mut up, b.b));
            up[x.max(y) as usize] = x.min(y);
        }
        let mut weight = vec![0.0; up.len()];
        for i in 0..up.len() as u32 {
            if self.joints[i as usize].plates > 0 {
                weight[top(&mut up, i) as usize] += self.joints[i as usize].mass;
            }
        }
        let mut order: Vec<u32> = (0..up.len() as u32).filter(|i| weight[*i as usize] > 0.0).collect();
        order.sort_by(|a, b| weight[*b as usize].total_cmp(&weight[*a as usize]).then(a.cmp(b)));
        let mut number = vec![NONE; up.len()];
        for (n, i) in order.iter().enumerate() {
            number[*i as usize] = n as u32;
        }
        let of = (0..up.len() as u32).map(|i| number[top(&mut up, i) as usize]).collect();
        (of, order.iter().map(|i| weight[*i as usize]).collect())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::space::v3;

    /// A flat strip of steel plates, n long and 2 wide.
    fn strip(n: usize, tears: f64) -> Shell {
        let mut s = Shell { rib_height: 0.25, ..Shell::default() };
        s.metals.push(Metal { name: "steel".into(), density: 7850.0, yields: 355e6, stiffness: 18e9, tears, necks: 0.0, quickens: 0.0, shatters: false });
        for i in 0..=n {
            for k in 0..3 {
                s.add_joint(v3(i as f64 * 2.0, 0.0, k as f64 * 2.0));
            }
        }
        for i in 0..n as u32 {
            for k in 0..2 {
                let a = i * 3 + k;
                s.add_plate([a, a + 3, a + 4, a + 1], 0, 0.02);
            }
        }
        s.finish(1e-3);
        s
    }

    fn pull_ends(s: &mut Shell, speed: f64, steps: usize) {
        let n = s.joints.len();
        for _ in 0..steps {
            s.pull();
            // The ends are held in a machine that moves steadily.
            for k in 0..3 {
                for (i, v) in [(k, -speed), (n - 1 - k, speed)] {
                    s.joints[i].push = ZERO;
                    s.joints[i].speed = v3(v, 0.0, 0.0);
                }
            }
            s.go(1e-3);
        }
    }

    /// A strip pulled a little springs back, pulled more stays longer, and
    /// pulled hard it tears into two parts at its weakest spot.
    #[test]
    fn stretches_then_tears_in_two() {
        let mut s = strip(8, 0.15);
        pull_ends(&mut s, 1.0, 60);
        assert_eq!(s.bent_energy, 0.0);
        pull_ends(&mut s, 1.5, 300);
        assert!(s.bent_energy > 0.0 && s.torn.is_empty() && s.parts().1.len() == 1);
        // A missing plate is the weak spot where the tear starts.
        s.tear_off(8);
        pull_ends(&mut s, 5.0, 500);
        assert!(s.torn.len() < 8 && s.parts().1.len() >= 2, "{:?}", s.parts().1);
    }

    /// The same blow bends steel, breaks nothing in springy titanium, and
    /// shatters glass into splinters that together weigh as much as before.
    #[test]
    fn every_material_breaks_its_own_way() {
        let hit = |yields, stiffness, tears, shatters| {
            let mut s = strip(8, tears);
            s = Shell { metals: vec![Metal { yields, stiffness, shatters, ..s.metals[0].clone() }], joints: s.joints, rib_height: 0.25, ..Shell::default() };
            s.around = vec![vec![]; s.joints.len()];
            s.joints.iter_mut().for_each(|j| (j.mass, j.plates) = (0.0, 0));
            for i in 0..8u32 {
                for k in 0..2 {
                    let a = i * 3 + k;
                    s.add_plate([a, a + 3, a + 4, a + 1], 0, 0.02);
                }
            }
            s.finish(1e-3);
            let mass = s.motion().0;
            pull_ends(&mut s, 2.0, 250);
            let flown: f64 = s.torn.iter().map(|t| t.mass).sum();
            assert!((s.motion().0 + flown - mass).abs() < 1e-6 * mass);
            (s.bent_energy, s.torn.len())
        };
        let (steel, titanium, glass) = (hit(355e6, 18e9, 0.15, false), hit(850e6, 12e9, 0.15, false), hit(60e6, 18e9, 0.006, true));
        assert!(steel.0 > 0.0 && steel.1 == 0, "{steel:?}");
        assert!(titanium == (0.0, 0), "{titanium:?}");
        assert!(glass.1 >= 6, "{glass:?}");
    }

    /// Crumpling and tearing neither create nor lose movement or weight:
    /// what the structure loses, the torn plates carry away.
    #[test]
    fn nothing_moves_by_itself() {
        let mut s = strip(8, 0.05);
        for (i, j) in s.joints.iter_mut().enumerate() {
            j.speed = v3(if i < 12 { -80.0 } else { 80.0 }, (i % 3) as f64, 0.0);
        }
        let (mass, before) = s.motion();
        let energy = s.energy();
        for _ in 0..500 {
            s.pull();
            s.go(1e-3);
        }
        let ((left, mut after), mut flown) = (s.motion(), 0.0);
        for t in &s.torn {
            after += t.speed * t.mass;
            flown += t.mass;
        }
        assert!(!s.torn.is_empty() && left < mass);
        assert!((left + flown - mass).abs() < 1e-6 * mass);
        assert!((after - before).length() < 1e-6 * mass * 80.0, "{after:?} {before:?}");
        assert!(s.energy() < energy);
    }

    /// Two published steel rules: a large thin plate tears sooner than a small
    /// thick one, and steel that is stretched fast is stronger.
    #[test]
    fn steel_follows_the_published_rules() {
        let mut s = strip(4, 0.056);
        s.metals[0].necks = 0.54;
        let plate = |size: f64, thickness: f64| Plate { size: size * size, thickness, ..s.plates[0] };
        assert!((s.tears_at(&plate(2.0, 0.025)) - 0.0628).abs() < 1e-3);
        assert!((s.tears_at(&plate(0.125, 0.025)) - 0.164).abs() < 1e-3);
        for (x, y) in [(1e-4, 0.1585), (0.01, 0.3981), (1.0, 1.0), (32.0, 2.0)] {
            assert!((fifth_root(x) / y - 1.0).abs() < 0.02, "{x}: {}", fifth_root(x));
        }
    }

    /// Cargo first replaces the weight that was only there to keep the sums steady.
    #[test]
    fn cargo_takes_the_place_of_ballast() {
        let mut s = strip(4, 0.1);
        let before = s.motion().0;
        s.ballast[0] = Ballast { least: 500.0, added: 300.0 };
        s.load(0, 200.0);
        assert!((s.motion().0 - before).abs() < 1e-9 && s.ballast[0].added == 100.0);
        s.load(0, 400.0);
        assert!((s.motion().0 - before - 300.0).abs() < 1e-9 && s.ballast[0].added == 0.0);
    }
}
