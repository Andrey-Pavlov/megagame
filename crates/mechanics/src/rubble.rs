//! Buildings, curbs and other things made of true solids that are joined face to
//! face. They can be cut with any shape, chipped and overloaded. Pieces that lose
//! their support break off, fall, hit things and break again. Nothing here knows
//! what is being built or what hits it.

use crate::balance::{Balance, Both, Joint, Link, GROUND};
use crate::breakable::Stuff;
use crate::carve::{ball, shared, Shape, Tool};
use crate::space::{v3, Turn, M3, V3, ZERO};

const CONTACTS: usize = 8;
const SOLVER_ROUNDS: usize = 8;
/// Rounds of the weight calculation for a standing structure, each step.
const BALANCE_ROUNDS: u32 = 40;
const BALANCE_LIMIT: u32 = 600;
const BALANCED: f64 = 0.02;
/// Size of the boxes in which pieces are looked up, in metres.
const BOX: f64 = 1.0;
const NOBODY: usize = usize::MAX;

#[derive(Clone, Debug)]
pub struct Bond {
    pub a: u32,
    pub b: u32,
    pub broken: bool,
    joint: Joint,
    face_a: usize,
    face_b: usize,
    pull: f64,
    crush: f64,
    shear: f64,
}

/// One convex solid. Its shape is stored where it was built, and stays there
/// when its body moves.
#[derive(Clone, Debug)]
pub struct Piece {
    pub shape: Shape,
    pub stuff: u8,
    pub body: u32,
    pub alive: bool,
    pub mass: f64,
    pub middle: V3,
    weight: M3,
    low: V3,
    high: V3,
    corners: Vec<V3>,
    /// Faces that are hidden against a neighbour.
    inner: Vec<bool>,
    bonds: Vec<u32>,
    /// Outside force and twist, in the directions it was built in.
    load: Both,
    hit: Both,
    /// Weight of sleeping bodies that lie on it.
    steady: Both,
    lean: Both,
}

/// Finds pieces by place.
#[derive(Clone, Debug)]
struct Lookup {
    low: V3,
    size: [i32; 3],
    boxes: Vec<Vec<u32>>,
}

impl Lookup {
    fn range(&self, low: V3, high: V3) -> [(i32, i32); 3] {
        let (l, h) = ((low - self.low).array(), (high - self.low).array());
        [0, 1, 2].map(|n| (((l[n] / BOX).floor() as i32).max(0), ((h[n] / BOX).floor() as i32).min(self.size[n] - 1)))
    }

    fn visit(&self, low: V3, high: V3, mut f: impl FnMut(usize)) {
        let r = self.range(low, high);
        for z in r[2].0..=r[2].1 {
            for y in r[1].0..=r[1].1 {
                for x in r[0].0..=r[0].1 {
                    f(((z * self.size[1] + y) * self.size[0] + x) as usize);
                }
            }
        }
    }

    fn find(&self, low: V3, high: V3) -> Vec<u32> {
        let mut all = vec![];
        self.visit(low, high, |b| all.extend_from_slice(&self.boxes[b]));
        all.sort_unstable();
        all.dedup();
        all
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    /// Which structure it came from.
    pub from: u32,
    /// Stands on the ground, and is held by it.
    pub fixed: bool,
    pub alive: bool,
    pub asleep: bool,
    pub at: V3,
    pub turn: Turn,
    pub speed: V3,
    pub spin: V3,
    pub mass: f64,
    pub middle: V3,
    /// In rising order.
    pub pieces: Vec<u32>,
    table: M3,
    undo_weight: M3,
    pub reach: f64,
    quiet: u32,
    age: f64,
    wait: u32,
    split: bool,
    /// Pieces of other bodies it sleeps on, and how hard it presses them.
    rests_on: Vec<(u32, Both)>,
    work: Option<(Balance, Vec<u32>)>,
    tries: u32,
    settled: bool,
}

impl Body {
    pub fn to_world(&self, local: V3) -> V3 {
        self.at + self.table.of(local - self.middle)
    }
    pub fn to_local(&self, world: V3) -> V3 {
        self.table.flipped().of(world - self.at) + self.middle
    }
    pub fn speed_at(&self, world: V3) -> V3 {
        self.speed + self.spin.cross(world - self.at)
    }
    fn undo_weight_now(&self) -> M3 {
        self.table.times(self.undo_weight).times(self.table.flipped())
    }
    /// Where its building plan's origin will be, and how it is turned, a moment from now.
    pub fn place(&self, ahead: f64) -> (V3, Turn) {
        if self.asleep || self.fixed {
            return (self.to_world(ZERO), self.turn);
        }
        let turn = self.turn.spun(self.spin, ahead);
        (self.at + self.speed * ahead - turn.table().of(self.middle), turn)
    }
}

#[derive(Clone, Copy)]
struct Contact {
    a: usize,
    b: usize,
    piece_a: u32,
    piece_b: u32,
    at: V3,
    normal: V3,
    depth: f64,
    grip: f64,
    push: f64,
    drag: V3,
}

/// A hard thing pressed into a body more than its material can take.
#[derive(Clone, Copy, Debug)]
struct Bite {
    body: u32,
    at: V3,
    radius: f64,
    depth: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Rubble {
    pub stuffs: Vec<Stuff>,
    pub pieces: Vec<Piece>,
    pub bonds: Vec<Bond>,
    pub bodies: Vec<Body>,
    lookups: Vec<Lookup>,
    /// Smallest piece that is kept, in cubic metres, for each structure.
    dust: Vec<f64>,
    bites: Vec<Bite>,
    /// Places where something broke or disappeared, with a size.
    stirred: Vec<(V3, f64)>,
    /// Pieces that disappeared or appeared, and bodies that were made, since
    /// someone last cleared these lists.
    pub gone: Vec<u32>,
    pub made: Vec<u32>,
    pub new_bodies: Vec<u32>,
    /// Joints that gave way under weight or a blow.
    pub overloaded: usize,
    pub contacts: usize,
}

impl Rubble {
    pub fn new(stuffs: Vec<Stuff>) -> Rubble {
        Rubble { stuffs, ..Rubble::default() }
    }

    /// Adds a standing structure. Faces at height zero are fixed to the ground.
    /// Pieces smaller than `dust` cubic metres disappear when they are cut off.
    pub fn build(&mut self, parts: &[(Shape, u8)], at: V3, dust: f64) -> u32 {
        let far = v3(1e9, 1e9, 1e9);
        let (low, high) = parts.iter().fold((far, -far), |(l, h), (s, _)| {
            let (a, b) = s.bounds();
            (l.min(a), h.max(b))
        });
        let size = (high - low).array().map(|v| (v / BOX) as i32 + 1);
        let from = self.lookups.len() as u32;
        self.lookups.push(Lookup { low, size, boxes: vec![vec![]; (size[0] * size[1] * size[2]) as usize] });
        self.dust.push(dust);
        let body = self.bodies.len() as u32;
        self.new_body(from, vec![], true);
        let first = self.pieces.len() as u32;
        for (shape, stuff) in parts {
            self.add_piece(shape.clone(), *stuff, body, Both::default());
        }
        for a in first..self.pieces.len() as u32 {
            let p = &self.pieces[a as usize];
            let e = v3(0.01, 0.01, 0.01);
            for b in self.lookups[from as usize].find(p.low - e, p.high + e) {
                if b > a {
                    self.join(a, b);
                }
            }
            self.join_ground(a);
        }
        for a in first..self.pieces.len() as u32 {
            self.hide_inner(a);
        }
        self.weigh(body as usize);
        let b = &mut self.bodies[body as usize];
        b.settled = false;
        b.at += at;
        body
    }

    fn new_body(&mut self, from: u32, pieces: Vec<u32>, fixed: bool) -> usize {
        let id = self.bodies.len();
        for p in &pieces {
            self.pieces[*p as usize].body = id as u32;
        }
        self.bodies.push(Body {
            from, fixed, alive: true, asleep: false, at: ZERO, turn: Turn::NONE, speed: ZERO, spin: ZERO,
            mass: 0.0, middle: ZERO, pieces, table: M3::ONE, undo_weight: M3::NONE, reach: 0.0, quiet: 0, age: 0.0,
            wait: 0, split: false, rests_on: vec![], work: None, tries: 0, settled: true,
        });
        self.new_bodies.push(id as u32);
        id
    }

    fn add_piece(&mut self, shape: Shape, stuff: u8, body: u32, lean: Both) -> u32 {
        let id = self.pieces.len() as u32;
        let (volume, middle, weight) = shape.measure();
        let density = self.stuffs[stuff as usize].density;
        let (low, high) = shape.bounds();
        let (corners, inner) = (shape.corners(), vec![false; shape.faces.len()]);
        self.pieces.push(Piece {
            shape, stuff, body, alive: true, mass: volume * density, middle,
            weight: M3([weight.0[0] * density, weight.0[1] * density, weight.0[2] * density]),
            low, high, corners, inner, bonds: vec![], load: Both::default(), hit: Both::default(), steady: Both::default(), lean,
        });
        let look = &mut self.lookups[self.bodies[body as usize].from as usize];
        let mut boxes = vec![];
        look.visit(low, high, |b| boxes.push(b));
        for b in boxes {
            look.boxes[b].push(id);
        }
        self.bodies[body as usize].pieces.push(id);
        self.made.push(id);
        id
    }

    /// Joins two pieces where their faces touch.
    fn join(&mut self, a: u32, b: u32) {
        let (p, q) = (&self.pieces[a as usize], &self.pieces[b as usize]);
        let (s, t) = (&self.stuffs[p.stuff as usize], &self.stuffs[q.stuff as usize]);
        for (n, f) in p.shape.faces.iter().enumerate() {
            for (m, g) in q.shape.faces.iter().enumerate() {
                let Some(corners) = shared(f, g) else { continue };
                let length = (q.middle - p.middle).dot(f.normal).max(0.05);
                let Some(joint) = Joint::new(corners, f.normal, s.stiffness.min(t.stiffness), length) else { continue };
                let bond = Bond {
                    a, b, broken: false, joint, face_a: n, face_b: m,
                    pull: s.pull_strength.min(t.pull_strength),
                    crush: s.crush_strength.min(t.crush_strength),
                    shear: s.shear_strength.min(t.shear_strength),
                };
                return self.keep_bond(bond);
            }
        }
    }

    fn join_ground(&mut self, a: u32) {
        let p = &self.pieces[a as usize];
        let s = &self.stuffs[p.stuff as usize];
        let Some(n) = p.shape.faces.iter().position(|f| f.normal.y < -0.9999 && f.limit.abs() < 1e-6) else { return };
        let f = &p.shape.faces[n];
        let length = p.middle.y.max(0.05);
        if let Some(joint) = Joint::new(f.corners.clone(), f.normal, s.stiffness, length) {
            let bond = Bond {
                a, b: GROUND, broken: false, joint, face_a: n, face_b: 0,
                pull: s.pull_strength, crush: s.crush_strength, shear: s.shear_strength,
            };
            self.keep_bond(bond);
        }
    }

    fn keep_bond(&mut self, bond: Bond) {
        let id = self.bonds.len() as u32;
        self.pieces[bond.a as usize].bonds.push(id);
        if bond.b != GROUND {
            self.pieces[bond.b as usize].bonds.push(id);
        }
        self.bonds.push(bond);
    }

    fn hide_inner(&mut self, id: u32) {
        let p = &self.pieces[id as usize];
        let mut covered = vec![0.0; p.shape.faces.len()];
        for b in &p.bonds {
            let b = &self.bonds[*b as usize];
            if !b.broken {
                covered[if b.a == id { b.face_a } else { b.face_b }] += b.joint.area;
            }
        }
        let inner = p.shape.faces.iter().zip(covered).map(|(f, c)| {
            c > 0.0 && {
                let size: f64 = (1..f.corners.len() - 1)
                    .map(|i| (f.corners[i] - f.corners[0]).cross(f.corners[i + 1] - f.corners[0]).length() / 2.0).sum();
                c > 0.6 * size
            }
        }).collect();
        self.pieces[id as usize].inner = inner;
    }

    fn weigh(&mut self, body: usize) {
        let b = &mut self.bodies[body];
        let (mut mass, mut sum) = (0.0, ZERO);
        for id in &b.pieces {
            let p = &self.pieces[*id as usize];
            mass += p.mass;
            sum += p.middle * p.mass;
        }
        if mass <= 0.0 {
            b.alive = false;
            b.mass = 0.0;
            return;
        }
        let middle = sum * (1.0 / mass);
        let (mut weight, mut reach) = (M3::NONE, 0.0_f64);
        for id in &b.pieces {
            let p = &self.pieces[*id as usize];
            weight = weight.plus(M3::turning_weight(p.mass, p.middle - middle)).plus(p.weight);
            for c in &p.corners {
                reach = reach.max((*c - middle).dot(*c - middle));
            }
        }
        let shift = b.table.of(middle - b.middle);
        b.speed += b.spin.cross(shift);
        b.at += shift;
        b.middle = middle;
        b.mass = mass;
        b.undo_weight = weight.undo();
        b.reach = reach.sqrt();
    }

    /// Living bodies from one structure that a ball could touch.
    pub fn near(&self, middle: V3, radius: f64, from: u32) -> Vec<u32> {
        let close = |b: &Body| {
            let d = b.at - middle;
            b.alive && b.from == from && d.dot(d) < (b.reach + radius) * (b.reach + radius)
        };
        (0..self.bodies.len()).filter(|i| close(&self.bodies[*i])).map(|i| i as u32).collect()
    }

    /// Takes a solid tool out of a body, true to shape. Returns the weight removed.
    pub fn cut(&mut self, body: u32, tool: &Tool) -> f64 {
        let b = &self.bodies[body as usize];
        let back = b.table.flipped();
        let tool: Tool = tool.iter().map(|(n, l)| {
            let turned = back.of(*n);
            (turned, l - n.dot(b.at) + turned.dot(b.middle))
        }).collect();
        let Some(solid) = Shape::from_sides(&tool) else { return 0.0 };
        let (low, high) = solid.bounds();
        let from = b.from as usize;
        let mut removed = 0.0;
        for id in self.lookups[from].find(low, high) {
            let p = &self.pieces[id as usize];
            let apart = |a: V3, b: V3| a.x > b.x || a.y > b.y || a.z > b.z;
            if !p.alive || p.body != body || apart(p.low, high) || apart(low, p.high) {
                continue;
            }
            // Misses are found from both sides, which keeps pieces from being divided for nothing.
            if p.shape.faces.iter().any(|f| solid.points().all(|q| f.normal.dot(q) >= f.limit - 1e-7)) {
                continue;
            }
            let Some(rest) = p.shape.minus(&tool) else { continue };
            let (mass, stuff, lean) = (p.mass, p.stuff, p.lean);
            let around: Vec<u32> = p.bonds.iter().filter(|b| !self.bonds[**b as usize].broken).copied().collect();
            let grounded = around.iter().any(|b| self.bonds[*b as usize].b == GROUND);
            let others: Vec<u32> = around.iter().filter_map(|b| {
                let b = &self.bonds[*b as usize];
                if b.b == GROUND { None } else { Some(if b.a == id { b.b } else { b.a }) }
            }).collect();
            self.remove_piece(id);
            let mut fresh: Vec<u32> = vec![];
            let mut kept = 0.0;
            for s in rest {
                if s.volume() > self.dust[from] {
                    let n = self.add_piece(s, stuff, body, lean);
                    kept += self.pieces[n as usize].mass;
                    for o in others.iter().chain(&fresh) {
                        self.join(n, *o);
                    }
                    if grounded {
                        self.join_ground(n);
                    }
                    fresh.push(n);
                }
            }
            for n in fresh.into_iter().chain(others) {
                self.hide_inner(n);
            }
            removed += mass - kept;
        }
        if removed > 0.0 {
            let b = &mut self.bodies[body as usize];
            b.split = true;
            b.settled = false;
        }
        removed
    }

    fn remove_piece(&mut self, id: u32) {
        let bonds = std::mem::take(&mut self.pieces[id as usize].bonds);
        for b in bonds {
            self.bonds[b as usize].broken = true;
        }
        let p = &mut self.pieces[id as usize];
        p.alive = false;
        self.stirred.push((self.bodies[p.body as usize].to_world(p.middle), (p.high - p.low).length() / 2.0));
        let (low, high, from) = (p.low, p.high, self.bodies[p.body as usize].from as usize);
        let look = &mut self.lookups[from];
        let mut boxes = vec![];
        look.visit(low, high, |b| boxes.push(b));
        for b in boxes {
            look.boxes[b].retain(|p| *p != id);
        }
        self.gone.push(id);
    }

    /// A springy ball pressed against a body. Returns the force on the ball.
    /// A hard ball chips the material when the pressure is too high for it.
    #[allow(clippy::too_many_arguments)]
    pub fn press(&mut self, body: u32, middle: V3, radius: f64, hard: bool, speed: V3, spring: impl Fn(f64) -> f64, damp: f64, dt: f64) -> Option<V3> {
        let b = &self.bodies[body as usize];
        let p = b.to_local(middle);
        let r = v3(radius, radius, radius);
        let mut hits: Vec<(u32, f64, V3)> = vec![];
        let (mut way, mut deepest, mut total) = (ZERO, 0.0_f64, 0.0);
        let look = &self.lookups[b.from as usize];
        for id in look.find(p - r, p + r) {
            let q = &self.pieces[id as usize];
            if q.body != body || !q.alive || p.max(q.low).min(q.high).sub_length(p) > radius {
                continue;
            }
            let (depth, out, on) = match q.shape.nearest(p) {
                Some(near) => {
                    let d = p - near;
                    (radius - d.length(), d.unit(), near)
                }
                None => {
                    let Some((n, far)) = self.way_out(id, p) else { continue };
                    (radius + far, n, p)
                }
            };
            if depth > 0.0 {
                way += out * depth;
                deepest = deepest.max(depth);
                total += depth;
                hits.push((id, depth, on));
            }
        }
        if hits.is_empty() {
            return None;
        }
        let normal = b.table.of(way.unit());
        let slide = speed - b.speed_at(middle);
        let into = slide.dot(normal);
        let push = (spring(deepest) - damp * into).max(0.0);
        let along = slide - normal * into;
        let force = normal * push - along * (0.7 * push / along.length().max(0.2));
        let back = b.table.flipped().of(-force);
        let mut weakest = f64::MAX;
        for (id, depth, on) in &hits {
            let q = &mut self.pieces[*id as usize];
            let f = back * (depth / total * dt);
            q.hit.go += f;
            q.hit.turn += (*on - q.middle).cross(f);
            weakest = weakest.min(self.stuffs[q.stuff as usize].pull_strength);
        }
        // Brittle stone splinters under a blunt edge at about three times its
        // pulling strength. The contact is taken as a quarter of a ball's cap.
        let patch = 0.25 * crate::math::PI * radius * deepest;
        if hard && push > 3.0 * weakest * patch {
            let bite = Bite { body, at: middle, radius, depth: deepest };
            match self.bites.iter_mut().find(|b| b.body == body && (b.at - middle).length() < radius) {
                Some(b) if b.depth < deepest => *b = bite,
                Some(_) => {}
                None => self.bites.push(bite),
            }
        }
        if !self.bodies[body as usize].fixed {
            self.wake(body as usize);
            let b = &mut self.bodies[body as usize];
            let arm = middle - normal * radius - b.at;
            let turn = b.undo_weight_now().of(arm.cross(-force));
            b.speed -= force * (dt / b.mass);
            b.spin += turn * dt;
        }
        Some(force)
    }

    /// Let everything fall, land, lean and break for one step.
    pub fn step(&mut self, gravity: f64, dt: f64) {
        for b in std::mem::take(&mut self.bites) {
            if self.bodies[b.body as usize].alive {
                let mut tool = ball(b.at, b.radius - 0.4 * b.depth);
                tool.retain(|(n, _)| n.array().iter().filter(|v| v.abs() > 0.1).count() != 2);
                self.cut(b.body, &tool);
            }
        }
        self.split_bodies();
        self.fall(gravity, dt);
        self.break_loose(gravity, dt);
        self.lean(gravity, BALANCE_ROUNDS);
        self.split_bodies();
    }

    /// Finishes the weight calculation of new structures before play starts.
    pub fn settle(&mut self, gravity: f64) {
        for _ in 0..200 {
            self.lean(gravity, 5000);
            self.split_bodies();
            if self.bodies.iter().all(|b| !b.fixed || !b.alive || b.settled) {
                break;
            }
        }
    }

    /// Groups of pieces that no longer hold on to each other go their own way.
    fn split_bodies(&mut self) {
        for id in 0..self.bodies.len() {
            if !self.bodies[id].split || !self.bodies[id].alive {
                continue;
            }
            self.bodies[id].split = false;
            let mut all = std::mem::take(&mut self.bodies[id].pieces);
            all.retain(|p| self.pieces[*p as usize].alive);
            let mut seen = vec![false; all.len()];
            let mut groups: Vec<(bool, Vec<u32>)> = vec![];
            for first in 0..all.len() {
                if seen[first] {
                    continue;
                }
                seen[first] = true;
                let (mut group, mut held, mut n) = (vec![all[first]], false, 0);
                while n < group.len() {
                    let me = group[n];
                    n += 1;
                    for bond in &self.pieces[me as usize].bonds {
                        let b = &self.bonds[*bond as usize];
                        if b.broken {
                            continue;
                        }
                        if b.b == GROUND {
                            held = true;
                            continue;
                        }
                        let other = if b.a == me { b.b } else { b.a };
                        if let Ok(p) = all.binary_search(&other) {
                            if !seen[p] {
                                seen[p] = true;
                                group.push(other);
                            }
                        }
                    }
                }
                group.sort_unstable();
                groups.push((held, group));
            }
            let fixed = self.bodies[id].fixed;
            let stays = if fixed {
                None
            } else {
                (0..groups.len()).max_by_key(|g| (groups[*g].1.len(), groups.len() - g))
            };
            let mut kept = vec![];
            for (g, (held, group)) in groups.into_iter().enumerate() {
                if (fixed && held) || stays == Some(g) {
                    kept.extend(group);
                    continue;
                }
                let from = self.bodies[id].from;
                let size: f64 = group.iter().map(|p| {
                    let p = &self.pieces[*p as usize];
                    p.mass / self.stuffs[p.stuff as usize].density
                }).sum();
                if size < 3.0 * self.dust[from as usize] {
                    group.into_iter().for_each(|p| self.remove_piece(p));
                    continue;
                }
                let new = self.new_body(from, group, false);
                let old = &self.bodies[id];
                // It stays exactly where it was, and keeps moving the same way.
                let (at, turn, table, speed, spin, middle) = (old.at, old.turn, old.table, old.speed, old.spin, old.middle);
                let b = &mut self.bodies[new];
                (b.at, b.turn, b.table, b.speed, b.spin, b.middle, b.wait) = (at, turn, table, speed, spin, middle, 4);
                self.weigh(new);
                self.stirred.push((self.bodies[new].at, self.bodies[new].reach));
            }
            kept.sort_unstable();
            self.bodies[id].pieces = kept;
            self.weigh(id);
            self.bodies[id].settled = !fixed;
        }
        // Whatever lay against something that changed has to look for new support.
        for (at, size) in std::mem::take(&mut self.stirred) {
            for i in 0..self.bodies.len() {
                let b = &self.bodies[i];
                if b.asleep && b.alive && (b.at - at).length() < b.reach + size + 0.1 {
                    self.wake(i);
                }
            }
        }
    }

    /// Shortest way out of a piece through a face that is not against a neighbour.
    fn way_out(&self, id: u32, p: V3) -> Option<(V3, f64)> {
        let q = &self.pieces[id as usize];
        let mut best: Option<(V3, f64)> = None;
        for (f, inner) in q.shape.faces.iter().zip(&q.inner) {
            let far = f.limit - f.normal.dot(p);
            if far <= 0.0 {
                return None;
            }
            if !inner && best.map_or(true, |b| far < b.1) {
                best = Some((f.normal, far));
            }
        }
        Some(best.unwrap_or((V3::axis(1), 0.02)))
    }

    /// Is this point inside a body? Gives the piece, the way out and how far.
    fn poke(&self, body: usize, world: V3) -> Option<(u32, V3, f64)> {
        let b = &self.bodies[body];
        let p = b.to_local(world);
        let look = &self.lookups[b.from as usize];
        let c = (p - look.low).array().map(|v| (v / BOX).floor() as i32);
        if (0..3).any(|n| c[n] < 0 || c[n] >= look.size[n]) {
            return None;
        }
        for id in &look.boxes[((c[2] * look.size[1] + c[1]) * look.size[0] + c[0]) as usize] {
            let q = &self.pieces[*id as usize];
            if q.body == body as u32 && p.max(q.low).min(q.high) == p {
                if let Some((n, far)) = self.way_out(*id, p) {
                    return Some((*id, b.table.of(n), far.min(0.3)));
                }
            }
        }
        None
    }

    fn grip(&self, piece: u32) -> f64 {
        self.stuffs[self.pieces[piece as usize].stuff as usize].grip
    }

    /// Corners of a's pieces that are inside b.
    fn find_contacts(&self, a: usize, b: usize, flip: bool, found: &mut Vec<Contact>) {
        let (one, two) = (&self.bodies[a], &self.bodies[b]);
        let mut try_piece = |id: u32| {
            let p = &self.pieces[id as usize];
            let d = one.to_world(p.middle) - two.at;
            let r = two.reach + (p.high - p.low).length() / 2.0 + 0.05;
            if d.dot(d) > r * r {
                return;
            }
            for c in &p.corners {
                // A little inside the corner, so pieces that just came apart do not collide.
                let at = one.to_world(*c + (p.middle - *c).unit() * 0.012);
                if let Some((piece, out, depth)) = self.poke(b, at) {
                    let c = Contact {
                        a, b, piece_a: id, piece_b: piece, at, normal: out, depth,
                        grip: (self.grip(id) * self.grip(piece)).sqrt(), push: 0.0, drag: ZERO,
                    };
                    found.push(if flip {
                        Contact { a: b, b: a, piece_a: piece, piece_b: id, normal: -out, ..c }
                    } else {
                        c
                    });
                }
            }
        };
        if one.pieces.len() > 60 {
            let (r, p) = (v3(two.reach, two.reach, two.reach), one.to_local(two.at));
            for id in self.lookups[one.from as usize].find(p - r, p + r) {
                if self.pieces[id as usize].body == a as u32 {
                    try_piece(id);
                }
            }
        } else {
            one.pieces.iter().for_each(|id| try_piece(*id));
        }
    }

    /// Keeps the deepest contact and those furthest apart.
    fn thin_out(found: &mut Vec<Contact>, all: &mut Vec<Contact>) {
        if found.len() > CONTACTS {
            let deepest = (0..found.len()).fold(0, |b, i| if found[i].depth > found[b].depth { i } else { b });
            found.swap(0, deepest);
            let mut far: Vec<f64> = vec![f64::MAX; found.len()];
            for n in 1..CONTACTS {
                let mut best = n;
                for i in n..found.len() {
                    let d = found[n - 1].at - found[i].at;
                    far[i] = far[i].min(d.dot(d));
                    if far[i] > far[best] {
                        best = i;
                    }
                }
                found.swap(n, best);
                far.swap(n, best);
            }
            found.truncate(CONTACTS);
        }
        all.append(found);
    }

    fn fall(&mut self, gravity: f64, dt: f64) {
        for p in self.pieces.iter_mut().filter(|p| p.alive) {
            // Blows arrive at once and fade within a few steps.
            let new = Both { go: p.hit.go * (1.0 / dt), turn: p.hit.turn * (1.0 / dt) };
            let old = Both { go: p.load.go * 0.8, turn: p.load.turn * 0.8 };
            p.load = if new.go.dot(new.go) > old.go.dot(old.go) { new } else { old };
            if p.load.go.dot(p.load.go) < 1.0 {
                p.load = Both::default();
            }
            p.hit = Both::default();
        }
        let loose: Vec<usize> = (0..self.bodies.len()).filter(|i| self.bodies[*i].alive && !self.bodies[*i].fixed).collect();
        let fixed: Vec<usize> = (0..self.bodies.len()).filter(|i| self.bodies[*i].alive && self.bodies[*i].fixed).collect();
        for i in &loose {
            let b = &mut self.bodies[*i];
            if !b.asleep {
                b.speed.y -= gravity * dt;
            }
        }
        let mut all: Vec<Contact> = vec![];
        let mut found: Vec<Contact> = vec![];
        for (n, &i) in loose.iter().enumerate() {
            let one = &self.bodies[i];
            if !one.asleep && one.at.y < one.reach {
                for id in &one.pieces {
                    for c in &self.pieces[*id as usize].corners {
                        let p = one.to_world(*c);
                        if p.y < 0.0 {
                            found.push(Contact {
                                a: i, b: NOBODY, piece_a: *id, piece_b: GROUND, at: p, normal: V3::axis(1),
                                depth: -p.y, grip: self.grip(*id), push: 0.0, drag: ZERO,
                            });
                        }
                    }
                }
                Self::thin_out(&mut found, &mut all);
            }
            for &j in fixed.iter().chain(&loose[n + 1..]) {
                let two = &self.bodies[j];
                let d = one.at - two.at;
                let r = one.reach + two.reach;
                if d.dot(d) < r * r && !(one.asleep && (two.asleep || two.fixed)) {
                    self.find_contacts(i, j, false, &mut found);
                    self.find_contacts(j, i, true, &mut found);
                    Self::thin_out(&mut found, &mut all);
                }
            }
        }
        self.contacts = all.len();
        self.push_apart(&mut all, dt);
        for c in &all {
            let force = c.normal * c.push + c.drag;
            for (body, piece, f) in [(c.a, c.piece_a, force), (c.b, c.piece_b, -force)] {
                if body != NOBODY {
                    let b = &self.bodies[body];
                    let (f, on) = (b.table.flipped().of(f), b.to_local(c.at));
                    let p = &mut self.pieces[piece as usize];
                    p.hit.go += f;
                    p.hit.turn += (on - p.middle).cross(f);
                }
            }
        }
        let mut sleepers = vec![];
        for i in loose {
            let b = &mut self.bodies[i];
            if b.asleep {
                continue;
            }
            b.at += b.speed * dt;
            b.turn = b.turn.spun(b.spin, dt);
            b.table = b.turn.table();
            let lively = b.speed.dot(b.speed) + b.spin.dot(b.spin) * b.reach * b.reach;
            // The longer it has been rolling around, the sooner it may rest.
            b.age += dt;
            let still = 0.05 + 0.1 * b.age;
            if lively < 2.0 * still {
                // Almost still: let it come to rest instead of trembling.
                b.speed = b.speed * 0.95;
                b.spin = b.spin * 0.95;
            }
            b.quiet = if lively < still { b.quiet + 1 } else { 0 };
            if b.quiet > 40 {
                b.asleep = true;
                b.speed = ZERO;
                b.spin = ZERO;
                sleepers.push(i);
            }
        }
        for c in all.iter().filter(|c| c.b != NOBODY) {
            let force = (c.normal * c.push + c.drag) * (1.0 / dt);
            for (me, other, piece, f) in [(c.a, c.b, c.piece_b, -force), (c.b, c.a, c.piece_a, force)] {
                if sleepers.contains(&me) {
                    let b = &self.bodies[other];
                    let (f, on) = (b.table.flipped().of(f), b.to_local(c.at));
                    let w = Both { go: f, turn: (on - self.pieces[piece as usize].middle).cross(f) };
                    self.bodies[me].rests_on.push((piece, w));
                    self.rest_on(piece, w, 1.0);
                }
            }
        }
    }

    fn wake(&mut self, body: usize) {
        let b = &mut self.bodies[body];
        b.asleep = false;
        b.quiet = 0;
        for (piece, w) in std::mem::take(&mut b.rests_on) {
            self.rest_on(piece, w, -1.0);
        }
    }

    fn rest_on(&mut self, piece: u32, weight: Both, k: f64) {
        let p = &mut self.pieces[piece as usize];
        p.steady.go += weight.go * k;
        p.steady.turn += weight.turn * k;
        self.bodies[p.body as usize].settled = false;
    }

    fn push_apart(&mut self, all: &mut [Contact], dt: f64) {
        // A sleeping piece is woken by a real knock, otherwise it holds like the ground.
        let mut wake = vec![];
        for c in all.iter().filter(|c| c.b != NOBODY) {
            for (me, other) in [(c.a, c.b), (c.b, c.a)] {
                if self.bodies[me].asleep && self.bodies[other].speed_at(c.at).length() > 0.5 {
                    wake.push(me);
                }
            }
        }
        wake.into_iter().for_each(|w| self.wake(w));
        let moves: Vec<bool> = self.bodies.iter().map(|b| b.alive && !b.fixed && !b.asleep).collect();
        let weights: Vec<M3> = self.bodies.iter().zip(&moves)
            .map(|(b, m)| if *m { b.undo_weight_now() } else { M3::NONE }).collect();
        let give = |s: &Self, body: usize, at: V3, way: V3| {
            if body == NOBODY || !moves[body] {
                return 0.0;
            }
            let arm = (at - s.bodies[body].at).cross(way);
            1.0 / s.bodies[body].mass + weights[body].of(arm).dot(arm)
        };
        let ease: Vec<f64> = all.iter()
            .map(|c| 1.0 / (give(self, c.a, c.at, c.normal) + give(self, c.b, c.at, c.normal)).max(1e-9)).collect();
        for _ in 0..SOLVER_ROUNDS {
            for (c, ease) in all.iter_mut().zip(&ease) {
                let speed = |s: &Self, b: usize| if b == NOBODY || !moves[b] { ZERO } else { s.bodies[b].speed_at(c.at) };
                let rel = speed(self, c.a) - speed(self, c.b);
                let into = rel.dot(c.normal);
                let out = (0.15 * (c.depth - 0.01).max(0.0) / dt).min(1.0);
                let push = (c.push + (out - into) * ease).max(0.0);
                let mut change = c.normal * (push - c.push);
                c.push = push;
                let slide = rel - c.normal * into;
                let mut drag = c.drag - slide * (ease * 0.7);
                let most = c.grip * push;
                let l = drag.length();
                if l > most {
                    drag = drag * (most / l);
                }
                change += drag - c.drag;
                c.drag = drag;
                for (body, k) in [(c.a, 1.0), (c.b, -1.0)] {
                    if body != NOBODY && moves[body] {
                        let b = &mut self.bodies[body];
                        b.speed += change * (k / b.mass);
                        b.spin += weights[body].of((c.at - b.at).cross(change)) * k;
                    }
                }
            }
        }
    }

    fn balance_of(&self, body: usize, load: impl Fn(&Piece) -> Both, warm: bool) -> (Balance, Vec<u32>) {
        let b = &self.bodies[body];
        let (mut links, mut ids) = (vec![], vec![]);
        for (n, id) in b.pieces.iter().enumerate() {
            for bond in &self.pieces[*id as usize].bonds {
                let j = &self.bonds[*bond as usize];
                if j.broken || j.a != *id {
                    continue;
                }
                let arm = |p: u32| j.joint.at - self.pieces[p as usize].middle;
                let (other, arm_b) = if j.b == GROUND {
                    (GROUND, ZERO)
                } else {
                    match b.pieces.binary_search(&j.b) {
                        Ok(p) => (p as u32, arm(j.b)),
                        Err(_) => continue,
                    }
                };
                links.push(Link { a: n as u32, b: other, arm_a: arm(*id), arm_b, push: j.joint.push, turn: j.joint.turn });
                ids.push(*bond);
            }
        }
        let loads = b.pieces.iter().map(|id| load(&self.pieces[*id as usize])).collect();
        let lean = b.pieces.iter().map(|id| if warm { self.pieces[*id as usize].lean } else { Both::default() }).collect();
        (Balance::start(links, loads, lean), ids)
    }

    /// Breaks the most overloaded joints, or only almost the very worst when the answer
    /// is not `sure`. True when something gave way.
    fn give_way(&mut self, balance: &Balance, ids: &[u32], sure: bool) -> bool {
        let mut over: Vec<(u32, f64)> = vec![];
        for (n, id) in ids.iter().enumerate() {
            let b = &self.bonds[*id as usize];
            if b.broken {
                continue;
            }
            let l = b.joint.load(&balance.links[n], &balance.lean);
            let much = (l.pull / b.pull).max(l.press / b.crush).max(l.slide / (b.shear + 0.3 * l.press));
            if much > 1.0 {
                over.push((*id, much));
            }
        }
        let worst = over.iter().fold(0.0_f64, |w, (_, o)| w.max(*o));
        for (id, o) in &over {
            if *o >= if sure { 0.5 * worst } else { 0.8 * worst } {
                self.break_bond(*id);
            }
        }
        !over.is_empty()
    }

    fn break_bond(&mut self, id: u32) {
        let b = &mut self.bonds[id as usize];
        b.broken = true;
        let (a, b) = (b.a, b.b);
        self.overloaded += 1;
        self.hide_inner(a);
        if b != GROUND {
            self.hide_inner(b);
        }
    }

    /// Standing structures: a few rounds per step, then break what is too weak.
    fn lean(&mut self, gravity: f64, rounds: u32) {
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if !b.alive || !b.fixed {
                continue;
            }
            if b.work.is_none() {
                let loaded = b.pieces.iter().any(|id| self.pieces[*id as usize].load.go != ZERO);
                if b.settled && !loaded {
                    continue;
                }
                let load = |p: &Piece| Both {
                    go: p.load.go + p.steady.go - v3(0.0, p.mass * gravity, 0.0),
                    turn: p.load.turn + p.steady.turn,
                };
                self.bodies[i].work = Some(self.balance_of(i, load, true));
                // Changes from here on ask for another go.
                self.bodies[i].settled = !loaded;
            }
            let Some((mut work, ids)) = self.bodies[i].work.take() else { continue };
            work.work(rounds, BALANCED);
            let done = work.error() <= BALANCED;
            if !done && work.rounds < BALANCE_LIMIT {
                self.bodies[i].work = Some((work, ids));
                continue;
            }
            for (l, bond) in work.links.iter().zip(&ids) {
                let j = &self.bonds[*bond as usize];
                self.pieces[j.a as usize].lean = work.lean[l.a as usize];
                if l.b != GROUND {
                    self.pieces[j.b as usize].lean = work.lean[l.b as usize];
                }
            }
            // Pieces may have left since this calculation began: their joints are skipped.
            // Something so wobbly that it has no answer hangs by a thread. After
            // a few tries the thread is judged by the forces found so far.
            let tries = if done { 0 } else { self.bodies[i].tries + 1 };
            self.bodies[i].tries = tries % 2;
            if !done && tries < 2 {
                self.bodies[i].settled = false;
            } else if self.give_way(&work, &ids, done) {
                self.bodies[i].split = true;
                self.bodies[i].settled = false;
            }
        }
    }

    /// Falling pieces: a hard knock can break them.
    fn break_loose(&mut self, gravity: f64, dt: f64) {
        for i in 0..self.bodies.len() {
            let b = &mut self.bodies[i];
            if !b.alive || b.fixed || b.asleep || b.pieces.len() < 2 {
                continue;
            }
            if b.wait > 0 {
                b.wait -= 1;
                continue;
            }
            let (mut force, mut twist, mut size) = (ZERO, ZERO, 0.0);
            for id in &b.pieces {
                let p = &self.pieces[*id as usize];
                force += p.hit.go;
                twist += (p.middle - b.middle).cross(p.hit.go) + p.hit.turn;
                size += p.hit.go.length();
            }
            if size / dt < 3.0 * b.mass * gravity {
                continue;
            }
            // The whole piece is thrown around, so each part's own weight pushes back.
            let slow = force * (1.0 / (b.mass * dt));
            let twirl = b.undo_weight.of(twist) * (1.0 / dt);
            let middle = b.middle;
            let load = |p: &Piece| Both {
                go: p.hit.go * (1.0 / dt) - (slow + twirl.cross(p.middle - middle)) * p.mass,
                turn: p.hit.turn * (1.0 / dt) - p.weight.of(twirl),
            };
            let (mut work, ids) = self.balance_of(i, load, false);
            work.work(80, 0.05);
            self.bodies[i].wait = 6;
            if self.give_way(&work, &ids, true) {
                self.bodies[i].split = true;
            }
        }
    }

    /// Nothing moves and no calculation is waiting.
    pub fn calm(&self) -> bool {
        self.bites.is_empty()
            && self.bodies.iter().all(|b| !b.alive || if b.fixed { b.settled && b.work.is_none() } else { b.asleep })
    }

    pub fn standing_mass(&self) -> f64 {
        self.bodies.iter().filter(|b| b.fixed && b.alive).map(|b| b.mass).sum()
    }
}

impl V3 {
    fn sub_length(self, o: V3) -> f64 {
        (self - o).length()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carve::{beam, cuboid};

    fn concrete() -> Stuff {
        Stuff {
            name: "concrete".into(), density: 2400.0, stiffness: 3e10, pull_strength: 4e6,
            crush_strength: 3e7, shear_strength: 4e6, grip: 0.7,
        }
    }

    /// Two walls of 2.2 m with a slab of 20 cm on top.
    fn table(length: f64) -> Rubble {
        let mut w = Rubble { stuffs: vec![concrete()], ..Rubble::default() };
        let mut parts = vec![];
        for (low, high) in [
            (v3(0.0, 0.0, 0.0), v3(0.2, 2.2, 2.0)),
            (v3(length - 0.2, 0.0, 0.0), v3(length, 2.2, 2.0)),
            (v3(0.0, 2.2, 0.0), v3(length, 2.4, 2.0)),
        ] {
            parts.extend(crate::plan::divide(Shape::cuboid(low, high), 0.7).into_iter().map(|s| (s, 0)));
        }
        w.build(&parts, ZERO, 2e-5);
        w.settle(9.81);
        w
    }

    fn run(w: &mut Rubble, seconds: f64) {
        for _ in 0..(seconds * 120.0) as usize {
            w.step(9.81, 1.0 / 120.0);
        }
    }

    /// A roof on two walls stays up. Without the walls it falls, and comes to rest on the ground.
    #[test]
    fn unsupported_roof_falls() {
        let mut w = table(4.0);
        let whole = w.standing_mass();
        run(&mut w, 1.0);
        assert_eq!(w.standing_mass(), whole);
        for x in [-0.1, 3.7] {
            w.cut(0, &cuboid(v3(x, 0.2, -0.1), v3(x + 0.4, 2.1, 2.1)));
        }
        run(&mut w, 6.0);
        let slab = w.bodies.iter().filter(|b| b.alive && !b.fixed).max_by(|a, b| a.mass.total_cmp(&b.mass)).unwrap();
        assert!(slab.at.y < 1.6, "{:?}", slab.at);
        assert!(w.calm(), "still moving");
        assert!(w.bodies.iter().all(|b| !b.alive || b.at.y > -0.1));
    }

    /// With one wall gone, a short roof holds on by itself and a long one breaks off.
    #[test]
    fn long_overhang_breaks() {
        let left = |length: f64| {
            let mut w = table(length);
            let before = w.standing_mass();
            w.cut(0, &cuboid(v3(length - 0.3, -0.1, -0.1), v3(length + 0.1, 2.1, 2.1)));
            run(&mut w, 3.0);
            w.standing_mass() / before
        };
        assert!(left(2.0) > 0.6, "{}", left(2.0));
        assert!(left(6.5) < 0.5, "{}", left(6.5));
    }

    /// A laser hole through a standing wall removes only the hole, and the wall stays up.
    #[test]
    fn wall_survives_a_laser_hole() {
        let mut w = table(4.0);
        let before = w.standing_mass();
        let taken = w.cut(0, &beam(v3(-1.0, 1.1, 1.0), v3(1.0, 1.1, 1.0), 0.05, 12));
        run(&mut w, 1.0);
        assert!((taken / 2400.0 - 0.2 * 0.0025 * 3.215).abs() < 1e-4, "{taken}");
        assert!((before - w.standing_mass() - taken).abs() < 1e-6);
    }
}
