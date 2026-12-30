//! Buildings, curbs and other solid things that can be cut, crushed and
//! overloaded. Pieces that lose their support break off, fall, hit things and
//! break again. Nothing here knows what is being built or what hits it.

use crate::cells::{bit, far_to_near, inside_ball, layer, spot, Block, Grid, Solid, EMPTY};
use crate::space::{v3, Turn, M3, V3, ZERO};
use crate::stress::{Link, Stress, GROUND};

/// Pieces with fewer cells than this turn to dust.
const DUST: u32 = 6;
/// Contacts kept between two pieces.
const CONTACTS: usize = 8;
const SOLVER_ROUNDS: usize = 8;
/// Rounds of the weight calculation for a standing structure, each step.
const STRESS_ROUNDS: u32 = 12;
const STRESS_LIMIT: u32 = 500;
const BALANCED: f64 = 0.01;

/// Numbers in pascal and kg per cubic metre.
#[derive(Clone, Debug)]
pub struct Stuff {
    pub name: String,
    pub density: f64,
    pub stiffness: f64,
    pub pull_strength: f64,
    pub crush_strength: f64,
    pub shear_strength: f64,
    pub grip: f64,
}

/// Where two neighbouring blocks, or a block and the ground, are joined.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bond {
    pub a: u32,
    pub b: u32,
    axis: usize,
    pub broken: bool,
    area: f64,
    /// Resistance to bending around the two axes after `axis`.
    section: [f64; 2],
    stiff: [f64; 6],
    pull: f64,
    crush: f64,
    shear: f64,
}

/// What changes about a block.
#[derive(Clone, Debug)]
pub struct Live {
    pub body: u32,
    bonds: [u32; 6],
    low: V3,
    high: V3,
    middle: V3,
    pub mass: f64,
    /// Outside force on it, in the directions of its own grid.
    load: V3,
    hit: V3,
    lean: [f64; 6],
    dirty: bool,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub grid: u32,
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
    pub blocks: Vec<u32>,
    table: M3,
    undo_weight: M3,
    reach: f64,
    quiet: u32,
    wait: u32,
    split: bool,
    work: Option<(Stress, Vec<u32>)>,
    settled: bool,
}

impl Body {
    pub fn to_world(&self, local: V3) -> V3 {
        self.at + self.table.of(local - self.middle)
    }
    fn to_local(&self, world: V3) -> V3 {
        self.table.flipped().of(world - self.at) + self.middle
    }
    fn speed_at(&self, world: V3) -> V3 {
        self.speed + self.spin.cross(world - self.at)
    }
    fn undo_weight_now(&self) -> M3 {
        self.table.times(self.undo_weight).times(self.table.flipped())
    }
}

#[derive(Clone, Copy)]
struct Contact {
    a: usize,
    b: usize,
    block_a: u32,
    block_b: u32,
    at: V3,
    normal: V3,
    depth: f64,
    grip: f64,
    push: f64,
    drag: V3,
}

const NOBODY: usize = usize::MAX;

#[derive(Clone, Debug, Default)]
pub struct Breakable {
    pub stuffs: Vec<Stuff>,
    pub grids: Vec<Grid>,
    pub blocks: Vec<Block>,
    pub live: Vec<Live>,
    pub bonds: Vec<Bond>,
    pub bodies: Vec<Body>,
    dirty: Vec<u32>,
    /// Blocks that lost cells and bodies that were made, since someone last cleared these lists.
    pub cut_blocks: Vec<u32>,
    pub new_bodies: Vec<u32>,
    /// Joints that gave way under weight or a blow.
    pub overloaded: usize,
    pub contacts: usize,
}

fn cross_section(grid: &Grid, blocks: &[Block], stuffs: &[Stuff], bond: &mut Bond) {
    let cell = grid.cell;
    let a = &blocks[bond.a as usize];
    let axis = bond.axis;
    let (near, far, cells) = if bond.b == GROUND {
        (a, a, a.mask & layer(axis, 0) & (a.mask & layer(axis, 1)) >> 4)
    } else {
        let b = &blocks[bond.b as usize];
        (b, a, far_to_near(a.mask, axis) & b.mask)
    };
    // Cut almost through behind the joint counts too.
    let thin = |m: u64, n: usize| (m & layer(axis, n)).count_ones();
    let weakest = if bond.b == GROUND {
        cells.count_ones()
    } else {
        cells.count_ones().min(thin(far.mask, 2)).min(thin(near.mask, 1))
    };
    let share = weakest as f64 / cells.count_ones().max(1) as f64;
    if weakest == 0 {
        bond.broken = true;
        bond.area = 0.0;
        return;
    }
    let shift = if bond.b == GROUND { 0 } else { [3, 12, 48][axis] };
    let around = [(axis + 2) % 3, (axis + 1) % 3]; // cells spread along these resist bending
    let (mut n, mut stiffness) = (0.0, 0.0);
    let (mut pull, mut crush, mut shear) = (0.0, 0.0, 0.0);
    let (mut sum, mut squares, mut low, mut high) = ([0.0; 2], [0.0; 2], [9.0_f64; 2], [-9.0_f64; 2]);
    let mut left = cells;
    while left != 0 {
        let c = left.trailing_zeros() as usize;
        left &= left - 1;
        let (p, q) = (&stuffs[near.stuff[c] as usize], &stuffs[far.stuff[c + shift] as usize]);
        n += 1.0;
        stiffness += p.stiffness.min(q.stiffness);
        pull += p.pull_strength.min(q.pull_strength);
        crush += p.crush_strength.min(q.crush_strength);
        shear += p.shear_strength.min(q.shear_strength);
        for k in 0..2 {
            let s = spot(c)[around[k]] as f64;
            sum[k] += s;
            squares[k] += s * s;
            low[k] = low[k].min(s);
            high[k] = high[k].max(s);
        }
    }
    let one = cell * cell;
    bond.area = n * one * share;
    let e = stiffness / n;
    (bond.pull, bond.crush, bond.shear) = (pull / n, crush / n, shear / n);
    let length = cell * 4.0;
    let mut second = [0.0; 2];
    for k in 0..2 {
        let spread = squares[k] - sum[k] * sum[k] / n;
        second[k] = (spread * one + n * one / 12.0) * one * share;
        bond.section[k] = second[k] / ((high[k] - low[k] + 1.0) * cell / 2.0);
    }
    let (m, k) = ((axis + 1) % 3, (axis + 2) % 3);
    bond.stiff[axis] = e * bond.area / length;
    bond.stiff[m] = 0.4 * bond.stiff[axis];
    bond.stiff[k] = 0.4 * bond.stiff[axis];
    bond.stiff[3 + m] = e * second[0] / length;
    bond.stiff[3 + k] = e * second[1] / length;
    bond.stiff[3 + axis] = 0.4 * e * (second[0] + second[1]) / length;
}

impl Bond {
    /// How close to giving way: above 1 it breaks.
    fn overload(&self, s: &crate::stress::Strain) -> f64 {
        let bend = s.bend[0].abs() / self.section[0] + s.bend[1].abs() / self.section[1];
        let along = s.along / self.area;
        let slide = s.sideways / self.area + s.twist.abs() / (self.section[0] + self.section[1]);
        let pressed = (-along).max(0.0);
        ((along + bend) / self.pull)
            .max((bend - along) / self.crush)
            .max(slide / (self.shear + 0.6 * pressed))
    }
}

impl Breakable {
    /// Adds a standing structure. Its lowest cells are fixed to the ground.
    pub fn build(&mut self, grid: Grid, list: Vec<([i32; 3], u64, [u8; 64])>) -> u32 {
        let id = self.grids.len() as u32;
        self.grids.push(grid);
        self.build_more(id, list)
    }

    fn build_more(&mut self, grid: u32, list: Vec<([i32; 3], u64, [u8; 64])>) -> u32 {
        let first = self.blocks.len() as u32;
        let body = self.bodies.len() as u32;
        for (at, mask, stuff) in list {
            let id = self.blocks.len() as u32;
            self.grids[grid as usize].set(at, id);
            self.blocks.push(Block { grid, at, mask, stuff });
            self.live.push(Live {
                body, bonds: [EMPTY; 6], low: ZERO, high: ZERO, middle: ZERO, mass: 0.0,
                load: ZERO, hit: ZERO, lean: [0.0; 6], dirty: false,
            });
            self.measure(id);
        }
        for a in first..self.blocks.len() as u32 {
            for axis in 0..3 {
                let mut at = self.blocks[a as usize].at;
                at[axis] += 1;
                let b = self.grids[grid as usize].get(at);
                if b != EMPTY {
                    self.add_bond(a, b, axis);
                }
            }
            if self.blocks[a as usize].at[1] == 0 {
                self.add_bond(a, GROUND, 1);
            }
        }
        self.make_body(grid, (first..self.blocks.len() as u32).collect(), true);
        self.bodies[body as usize].settled = false;
        body
    }

    fn add_bond(&mut self, a: u32, b: u32, axis: usize) {
        let mut bond = Bond { a, b, axis, ..Bond::default() };
        let grid = &self.grids[self.blocks[a as usize].grid as usize];
        cross_section(grid, &self.blocks, &self.stuffs, &mut bond);
        if bond.broken {
            return;
        }
        let id = self.bonds.len() as u32;
        self.bonds.push(bond);
        if b == GROUND {
            self.live[a as usize].bonds[2] = id;
        } else {
            self.live[a as usize].bonds[axis * 2 + 1] = id;
            self.live[b as usize].bonds[axis * 2] = id;
        }
    }

    /// Weight, middle and outer size of a block.
    fn measure(&mut self, id: u32) {
        let b = &self.blocks[id as usize];
        let cell = self.grids[b.grid as usize].cell;
        let (mut mass, mut sum) = (0.0, ZERO);
        let (mut low, mut high) = (v3(9.0, 9.0, 9.0), ZERO);
        let mut left = b.mask;
        while left != 0 {
            let c = left.trailing_zeros() as usize;
            left &= left - 1;
            let [x, y, z] = spot(c).map(|v| v as f64);
            let m = self.stuffs[b.stuff[c] as usize].density * cell * cell * cell;
            mass += m;
            sum += v3(x + 0.5, y + 0.5, z + 0.5) * m;
            low = low.min(v3(x, y, z));
            high = high.max(v3(x + 1.0, y + 1.0, z + 1.0));
        }
        let corner = v3(b.at[0] as f64, b.at[1] as f64, b.at[2] as f64) * (4.0 * cell);
        let l = &mut self.live[id as usize];
        l.mass = mass;
        if mass > 0.0 {
            l.middle = corner + sum * (cell / mass);
            l.low = corner + low * cell;
            l.high = corner + high * cell;
        }
    }

    fn weigh(&mut self, body: usize) {
        let b = &mut self.bodies[body];
        let (mut mass, mut sum) = (0.0, ZERO);
        for id in &b.blocks {
            let l = &self.live[*id as usize];
            mass += l.mass;
            sum += l.middle * l.mass;
        }
        if mass <= 0.0 {
            b.alive = false;
            return;
        }
        let middle = sum * (1.0 / mass);
        let (mut weight, mut reach) = (M3::NONE, 0.0_f64);
        for id in &b.blocks {
            let l = &self.live[*id as usize];
            let r = l.middle - middle;
            let s = l.high - l.low;
            let own = v3(s.y * s.y + s.z * s.z, s.x * s.x + s.z * s.z, s.x * s.x + s.y * s.y) * (l.mass / 12.0);
            weight = weight.plus(M3::turning_weight(l.mass, r));
            weight = weight.plus(M3([v3(own.x, 0.0, 0.0), v3(0.0, own.y, 0.0), v3(0.0, 0.0, own.z)]));
            let far = (l.high - middle).max(middle - l.low);
            reach = reach.max(far.dot(far));
        }
        b.at += b.table.of(middle - b.middle);
        b.middle = middle;
        b.mass = mass;
        b.undo_weight = weight.undo();
        b.reach = reach.sqrt();
    }

    fn make_body(&mut self, grid: u32, blocks: Vec<u32>, fixed: bool) -> usize {
        let id = self.bodies.len();
        for b in &blocks {
            self.live[*b as usize].body = id as u32;
        }
        self.bodies.push(Body {
            grid, fixed, alive: true, asleep: false, at: ZERO, turn: Turn::NONE, speed: ZERO, spin: ZERO,
            mass: 0.0, middle: ZERO, blocks, table: M3::ONE, undo_weight: M3::NONE, reach: 0.0, quiet: 0,
            wait: 0, split: false, work: None, settled: true,
        });
        self.weigh(id);
        self.new_bodies.push(id as u32);
        id
    }

    fn dirty(&mut self, block: u32) {
        if !self.live[block as usize].dirty {
            self.live[block as usize].dirty = true;
            self.dirty.push(block);
        }
    }

    /// Takes cells away from a block, and returns their weight.
    fn take(&mut self, block: u32, cells: u64) -> f64 {
        let b = &mut self.blocks[block as usize];
        let gone = b.mask & cells;
        if gone == 0 {
            return 0.0;
        }
        b.mask &= !cells;
        let cell = self.grids[b.grid as usize].cell;
        let (mut left, mut mass) = (gone, 0.0);
        while left != 0 {
            mass += self.stuffs[b.stuff[left.trailing_zeros() as usize] as usize].density;
            left &= left - 1;
        }
        self.dirty(block);
        mass * cell * cell * cell
    }

    /// Bodies of one grid that a ball could touch.
    pub fn near(&self, middle: V3, radius: f64, grid: u32) -> Vec<u32> {
        let close = |b: &Body| {
            let d = b.at - middle;
            b.alive && b.grid == grid && d.dot(d) < (b.reach + radius) * (b.reach + radius)
        };
        (0..self.bodies.len()).filter(|i| close(&self.bodies[*i])).map(|i| i as u32).collect()
    }

    /// Erases everything of a body between four corners. Returns the weight taken.
    pub fn cut(&mut self, body: u32, corners: [V3; 4]) -> f64 {
        let b = &self.bodies[body as usize];
        let Some(solid) = Solid::from_corners(corners.map(|p| b.to_local(p))) else { return 0.0 };
        self.cut_range(body, solid.low, solid.high, |at, cell| solid.inside(at, cell))
    }

    pub fn cut_ball(&mut self, body: u32, middle: V3, radius: f64) -> f64 {
        let p = self.bodies[body as usize].to_local(middle);
        let r = v3(radius, radius, radius);
        self.cut_range(body, p - r, p + r, |at, cell| inside_ball(at, cell, p, radius))
    }

    fn cut_range(&mut self, body: u32, low: V3, high: V3, shape: impl Fn([i32; 3], f64) -> u64) -> f64 {
        let grid = self.bodies[body as usize].grid as usize;
        let (range, cell) = (self.grids[grid].range(low, high), self.grids[grid].cell);
        let mut mass = 0.0;
        for z in range[2].0..=range[2].1 {
            for y in range[1].0..=range[1].1 {
                for x in range[0].0..=range[0].1 {
                    let id = self.grids[grid].get([x, y, z]);
                    if id != EMPTY && self.live[id as usize].body == body && self.blocks[id as usize].mask != 0 {
                        mass += self.take(id, shape([x, y, z], cell));
                    }
                }
            }
        }
        mass
    }

    /// A springy ball pressed against a body. Returns the force on the ball, and
    /// crushes cells that get more than their material can take.
    pub fn press(&mut self, body: u32, middle: V3, radius: f64, speed: V3, spring: impl Fn(f64) -> f64, damp: f64, dt: f64) -> Option<(V3, V3)> {
        let b = &self.bodies[body as usize];
        let p = b.to_local(middle);
        let grid = &self.grids[b.grid as usize];
        let r = v3(radius, radius, radius);
        let range = grid.range(p - r, p + r);
        let cell = grid.cell;
        let mut hits: Vec<(u32, usize, f64)> = vec![];
        let (mut way, mut deepest, mut total) = (ZERO, 0.0_f64, 0.0);
        for z in range[2].0..=range[2].1 {
            for y in range[1].0..=range[1].1 {
                for x in range[0].0..=range[0].1 {
                    let id = grid.get([x, y, z]);
                    if id == EMPTY || self.live[id as usize].body != body {
                        continue;
                    }
                    let mut left = self.blocks[id as usize].mask;
                    while left != 0 {
                        let c = left.trailing_zeros() as usize;
                        left &= left - 1;
                        let s = spot(c);
                        let low = v3((x * 4 + s[0]) as f64, (y * 4 + s[1]) as f64, (z * 4 + s[2]) as f64) * cell;
                        let near = p.max(low).min(low + v3(cell, cell, cell));
                        let d = p - near;
                        let l = d.length();
                        if l < radius {
                            let depth = radius - l;
                            way += if l > 1e-9 { d * (depth / l) } else { v3(0.0, depth, 0.0) };
                            deepest = deepest.max(depth);
                            total += depth;
                            hits.push((id, c, depth));
                        }
                    }
                }
            }
        }
        if hits.is_empty() {
            return None;
        }
        let b = &self.bodies[body as usize];
        let normal = b.table.of(way.unit());
        let slide = speed - b.speed_at(middle);
        let into = slide.dot(normal);
        let push = (spring(deepest) - damp * into).max(0.0);
        let along = slide - normal * into;
        let force = normal * push - along * (0.7 * push / along.length().max(0.2));
        let back = b.table.flipped().of(-force);
        for (id, c, depth) in &hits {
            let share = depth / total;
            self.live[*id as usize].hit += back * (share * dt);
            let limit = self.stuffs[self.blocks[*id as usize].stuff[*c] as usize].crush_strength * cell * cell;
            if push * share > limit {
                self.take(*id, 1 << c);
            }
        }
        let b = &mut self.bodies[body as usize];
        if !b.fixed {
            let arm = middle - normal * radius - b.at;
            let turn = b.undo_weight_now().of(arm.cross(-force));
            b.speed -= force * (dt / b.mass);
            b.spin += turn * dt;
            b.asleep = false;
            b.quiet = 0;
        }
        Some((force, normal))
    }

    /// Let everything fall, land, lean and break for one step.
    pub fn step(&mut self, gravity: f64, dt: f64) {
        self.mend_bonds();
        self.split_bodies();
        self.fall(gravity, dt);
        self.break_loose(gravity, dt);
        self.lean(gravity, STRESS_ROUNDS);
        self.split_bodies();
    }

    /// Finishes the weight calculation of new structures before play starts.
    pub fn settle(&mut self, gravity: f64) {
        for _ in 0..200 {
            self.lean(gravity, 1000);
            self.split_bodies();
            if self.bodies.iter().all(|b| !b.fixed || !b.alive || b.settled) {
                break;
            }
        }
    }

    /// After cutting: joints get weaker or disappear.
    fn mend_bonds(&mut self) {
        let list = std::mem::take(&mut self.dirty);
        for id in &list {
            let i = *id as usize;
            self.live[i].dirty = false;
            self.cut_blocks.push(*id);
            if self.blocks[i].mask.count_ones() < DUST {
                self.blocks[i].mask = 0;
            }
            self.measure(*id);
            for bond in self.live[i].bonds {
                if bond != EMPTY && !self.bonds[bond as usize].broken {
                    let b = &mut self.bonds[bond as usize];
                    let grid = &self.grids[self.blocks[i].grid as usize];
                    cross_section(grid, &self.blocks, &self.stuffs, b);
                }
            }
            let body = self.live[i].body as usize;
            let b = &mut self.bodies[body];
            b.split = true;
            b.settled = false;
        }
    }

    /// Groups of blocks that no longer hold on to each other go their own way.
    fn split_bodies(&mut self) {
        let mut any = false;
        for id in 0..self.bodies.len() {
            if !self.bodies[id].split || !self.bodies[id].alive {
                continue;
            }
            self.bodies[id].split = false;
            let all = std::mem::take(&mut self.bodies[id].blocks);
            let mut seen = vec![false; all.len()];
            let place = |b: u32| all.binary_search(&b).ok();
            let mut groups: Vec<(bool, Vec<u32>)> = vec![];
            for first in 0..all.len() {
                if seen[first] || self.blocks[all[first] as usize].mask == 0 {
                    continue;
                }
                seen[first] = true;
                let (mut group, mut held, mut n) = (vec![all[first]], false, 0);
                while n < group.len() {
                    let me = group[n];
                    n += 1;
                    for bond in self.live[me as usize].bonds {
                        if bond == EMPTY || self.bonds[bond as usize].broken {
                            continue;
                        }
                        let b = &self.bonds[bond as usize];
                        if b.b == GROUND {
                            held = true;
                            continue;
                        }
                        let other = if b.a == me { b.b } else { b.a };
                        if let Some(p) = place(other) {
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
                any = true;
                let cells: u32 = group.iter().map(|b| self.blocks[*b as usize].mask.count_ones()).sum();
                if cells < 2 * DUST {
                    for b in group {
                        self.blocks[b as usize].mask = 0;
                        self.cut_blocks.push(b);
                    }
                    continue;
                }
                let old = self.bodies[id].clone_motion();
                let new = self.make_body(self.bodies[id].grid, group, false);
                let b = &mut self.bodies[new];
                // It stays exactly where it was, and keeps moving the same way.
                b.at = old.at + old.table.of(b.middle - old.middle);
                b.turn = old.turn;
                b.table = old.table;
                b.speed = old.speed + old.spin.cross(b.at - old.at);
                b.spin = old.spin;
                b.wait = 4;
            }
            kept.sort_unstable();
            self.bodies[id].blocks = kept;
            if self.bodies[id].fixed {
                self.bodies[id].settled = false;
                self.weigh(id);
            } else {
                let before = self.bodies[id].at;
                self.weigh(id);
                let b = &mut self.bodies[id];
                b.speed += b.spin.cross(b.at - before);
            }
        }
        if any {
            for b in &mut self.bodies {
                b.asleep = false;
                b.quiet = 0;
            }
        }
    }

    fn solid_at(&self, body: usize, c: [i32; 3]) -> Option<u32> {
        if c[0] < 0 || c[1] < 0 || c[2] < 0 {
            return None;
        }
        let id = self.grids[self.bodies[body].grid as usize].get([c[0] >> 2, c[1] >> 2, c[2] >> 2]);
        if id == EMPTY || self.live[id as usize].body != body as u32 {
            return None;
        }
        let b = self.blocks[id as usize].mask >> bit(c[0] & 3, c[1] & 3, c[2] & 3) & 1;
        (b == 1).then_some(id)
    }

    /// Is this point inside a body? Gives the block, the shortest way out and how far.
    fn poke(&self, body: usize, world: V3) -> Option<(u32, V3, f64)> {
        let b = &self.bodies[body];
        let cell = self.grids[b.grid as usize].cell;
        let p = (b.to_local(world) * (1.0 / cell)).array();
        let c = p.map(|v| v.floor() as i32);
        let block = self.solid_at(body, c)?;
        let mut best = (V3::axis(1), 4.0);
        for axis in 0..3 {
            for way in [1, -1] {
                let part = p[axis] - c[axis] as f64;
                let mut far = if way > 0 { 1.0 - part } else { part };
                let mut n = c;
                while far < best.1 {
                    n[axis] += way;
                    if self.solid_at(body, n).is_none() {
                        best = (V3::axis(axis) * way as f64, far);
                        break;
                    }
                    far += 1.0;
                }
            }
        }
        Some((block, b.table.of(best.0), best.1 * cell))
    }

    fn corners(&self, block: u32) -> [V3; 8] {
        let l = &self.live[block as usize];
        let b = &self.bodies[l.body as usize];
        let inset = self.grids[b.grid as usize].cell * 0.2;
        let i = v3(inset, inset, inset);
        let (low, high) = (l.low + i, l.high - i);
        std::array::from_fn(|n| {
            let pick = |k: usize, a: f64, b: f64| if n >> k & 1 == 0 { a } else { b };
            b.to_world(v3(pick(0, low.x, high.x), pick(1, low.y, high.y), pick(2, low.z, high.z)))
        })
    }

    fn grip(&self, block: u32) -> f64 {
        let b = &self.blocks[block as usize];
        self.stuffs[b.stuff[b.mask.trailing_zeros().min(63) as usize] as usize].grip
    }

    /// Corners of a's blocks that are inside b.
    fn find_contacts(&self, a: usize, b: usize, flip: bool, found: &mut Vec<Contact>) {
        let (one, two) = (&self.bodies[a], &self.bodies[b]);
        let half = self.grids[one.grid as usize].block_size();
        let mut try_block = |id: u32| {
            if self.blocks[id as usize].mask == 0 {
                return;
            }
            let middle = one.to_world(self.live[id as usize].middle);
            let d = middle - two.at;
            if d.dot(d) > (two.reach + half) * (two.reach + half) {
                return;
            }
            for p in self.corners(id) {
                if let Some((block, out, depth)) = self.poke(b, p) {
                    let c = Contact {
                        a, b, block_a: id, block_b: block, at: p, normal: out, depth,
                        grip: (self.grip(id) * self.grip(block)).sqrt(), push: 0.0, drag: ZERO,
                    };
                    found.push(if flip {
                        Contact { a: b, b: a, block_a: block, block_b: id, normal: -out, ..c }
                    } else {
                        c
                    });
                }
            }
        };
        if one.fixed {
            let r = v3(two.reach, two.reach, two.reach);
            let grid = &self.grids[one.grid as usize];
            let p = one.to_local(two.at);
            let range = grid.range(p - r, p + r);
            for z in range[2].0..=range[2].1 {
                for y in range[1].0..=range[1].1 {
                    for x in range[0].0..=range[0].1 {
                        let id = grid.get([x, y, z]);
                        if id != EMPTY && self.live[id as usize].body == a as u32 {
                            try_block(id);
                        }
                    }
                }
            }
        } else {
            one.blocks.iter().for_each(|id| try_block(*id));
        }
    }

    /// Keeps the deepest contact and those furthest apart.
    fn thin_out(found: &mut Vec<Contact>, all: &mut Vec<Contact>) {
        if found.len() > CONTACTS {
            let deepest = (0..found.len()).fold(0, |b, i| if found[i].depth > found[b].depth { i } else { b });
            found.swap(0, deepest);
            for n in 1..CONTACTS {
                let mut best = (n, -1.0);
                for i in n..found.len() {
                    let far = found[..n].iter().map(|c| (c.at - found[i].at).dot(c.at - found[i].at)).fold(1e9, f64::min);
                    if far > best.1 {
                        best = (i, far);
                    }
                }
                found.swap(n, best.0);
            }
            found.truncate(CONTACTS);
        }
        all.append(found);
    }

    fn fall(&mut self, gravity: f64, dt: f64) {
        for l in &mut self.live {
            // Blows arrive at once and fade within a few steps.
            let new = l.hit * (1.0 / dt);
            let old = l.load * 0.8;
            l.load = if new.dot(new) > old.dot(old) { new } else { old };
            if l.load.dot(l.load) < 1.0 {
                l.load = ZERO;
            }
            l.hit = ZERO;
        }
        let loose: Vec<usize> = (0..self.bodies.len()).filter(|i| self.bodies[*i].alive && !self.bodies[*i].fixed).collect();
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
                for id in &one.blocks {
                    if self.blocks[*id as usize].mask == 0 {
                        continue;
                    }
                    for p in self.corners(*id) {
                        if p.y < 0.0 {
                            found.push(Contact {
                                a: i, b: NOBODY, block_a: *id, block_b: EMPTY, at: p, normal: V3::axis(1),
                                depth: -p.y, grip: self.grip(*id), push: 0.0, drag: ZERO,
                            });
                        }
                    }
                }
                Self::thin_out(&mut found, &mut all);
            }
            let touching = |j: usize| {
                let two = &self.bodies[j];
                let d = one.at - two.at;
                let r = one.reach + two.reach;
                two.alive && d.dot(d) < r * r && !(one.asleep && (two.asleep || two.fixed))
            };
            for j in (0..self.bodies.len()).filter(|j| self.bodies[*j].fixed).chain(loose[n + 1..].iter().copied()) {
                if touching(j) {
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
            for (body, block, f) in [(c.a, c.block_a, force), (c.b, c.block_b, -force)] {
                if body != NOBODY {
                    let local = self.bodies[body].table.flipped().of(f);
                    self.live[block as usize].hit += local;
                }
            }
        }
        for i in loose {
            let b = &mut self.bodies[i];
            if b.asleep {
                continue;
            }
            b.at += b.speed * dt;
            b.turn = b.turn.spun(b.spin, dt);
            b.table = b.turn.table();
            let lively = b.speed.dot(b.speed) + b.spin.dot(b.spin) * b.reach * b.reach;
            b.quiet = if lively < 0.02 { b.quiet + 1 } else { 0 };
            if b.quiet > 40 {
                b.asleep = true;
                b.speed = ZERO;
                b.spin = ZERO;
            }
        }
    }

    fn push_apart(&mut self, all: &mut [Contact], dt: f64) {
        // A sleeping piece is woken by a real knock, otherwise it holds like the ground.
        let mut wake = vec![];
        for c in all.iter() {
            if c.b == NOBODY {
                continue;
            }
            for (me, other) in [(c.a, c.b), (c.b, c.a)] {
                if self.bodies[me].asleep && self.bodies[other].speed_at(c.at).length() > 0.5 {
                    wake.push(me);
                }
            }
        }
        for w in wake {
            self.bodies[w].asleep = false;
            self.bodies[w].quiet = 0;
        }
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

    fn stress_of(&self, body: usize, load: impl Fn(&Live) -> [f64; 6], warm: bool) -> (Stress, Vec<u32>) {
        let b = &self.bodies[body];
        let half = self.grids[b.grid as usize].block_size() / 2.0;
        let (mut links, mut ids) = (vec![], vec![]);
        for (n, id) in b.blocks.iter().enumerate() {
            let l = &self.live[*id as usize];
            for bond in [l.bonds[1], l.bonds[3], l.bonds[5], l.bonds[2]] {
                if bond == EMPTY || self.bonds[bond as usize].broken {
                    continue;
                }
                let j = &self.bonds[bond as usize];
                let (other, arm) = if j.b == GROUND {
                    (GROUND, -half)
                } else if j.a != *id {
                    continue;
                } else {
                    match b.blocks.binary_search(&j.b) {
                        Ok(p) => (p as u32, half),
                        Err(_) => continue,
                    }
                };
                links.push(Link { a: n as u32, b: other, axis: j.axis, arm, stiff: j.stiff });
                ids.push(bond);
            }
        }
        let loads = b.blocks.iter().map(|id| load(&self.live[*id as usize])).collect();
        let lean = b.blocks.iter().map(|id| if warm { self.live[*id as usize].lean } else { [0.0; 6] }).collect();
        (Stress::start(links, loads, lean), ids)
    }

    /// Breaks the most overloaded joints. True when something gave way.
    fn give_way(&mut self, stress: &Stress, ids: &[u32]) -> bool {
        let over: Vec<(u32, f64)> = ids.iter().enumerate()
            .filter(|(_, id)| !self.bonds[**id as usize].broken)
            .map(|(n, id)| (*id, self.bonds[*id as usize].overload(&stress.strain(n))))
            .filter(|(_, o)| *o > 1.0).collect();
        let worst = over.iter().fold(0.0_f64, |w, (_, o)| w.max(*o));
        for (id, o) in &over {
            if *o > 0.5 * worst {
                self.bonds[*id as usize].broken = true;
                self.overloaded += 1;
            }
        }
        !over.is_empty()
    }

    /// Standing structures: a few rounds per step, then break what is too weak.
    fn lean(&mut self, gravity: f64, rounds: u32) {
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if !b.alive || !b.fixed {
                continue;
            }
            let loaded = b.blocks.iter().any(|id| self.live[*id as usize].load != ZERO);
            if b.work.is_none() {
                if b.settled && !loaded {
                    continue;
                }
                let load = |l: &Live| [l.load.x, l.load.y - l.mass * gravity, l.load.z, 0.0, 0.0, 0.0];
                self.bodies[i].work = Some(self.stress_of(i, load, true));
                // Changes from here on ask for another go.
                self.bodies[i].settled = !loaded;
            }
            let Some((mut stress, ids)) = self.bodies[i].work.take() else { continue };
            stress.work(rounds, BALANCED);
            if stress.error() > BALANCED && stress.rounds < STRESS_LIMIT {
                self.bodies[i].work = Some((stress, ids));
                continue;
            }
            // Blocks may have left since this calculation began.
            if stress.error() <= BALANCED && self.give_way(&stress, &ids) {
                self.bodies[i].split = true;
                self.bodies[i].settled = false;
            } else if stress.error() > BALANCED {
                self.bodies[i].settled = false;
            }
            for (l, bond) in stress.links.iter().zip(&ids) {
                let j = self.bonds[*bond as usize];
                self.live[j.a as usize].lean = stress.lean[l.a as usize];
                if l.b != GROUND {
                    self.live[j.b as usize].lean = stress.lean[l.b as usize];
                }
            }
        }
    }

    /// Falling pieces: a hard knock can break them.
    fn break_loose(&mut self, gravity: f64, dt: f64) {
        for i in 0..self.bodies.len() {
            let b = &mut self.bodies[i];
            if !b.alive || b.fixed || b.asleep || b.blocks.len() < 2 {
                continue;
            }
            if b.wait > 0 {
                b.wait -= 1;
                continue;
            }
            let (mut force, mut twist, mut size) = (ZERO, ZERO, 0.0);
            for id in &b.blocks {
                let l = &self.live[*id as usize];
                // `hit` still holds the contact forces of this step.
                force += l.hit;
                twist += (l.middle - b.middle).cross(l.hit);
                size += l.hit.length();
            }
            if size / dt < 3.0 * b.mass * gravity {
                continue;
            }
            // The whole piece is thrown around, so each block's own weight pushes back.
            let slow = force * (1.0 / (b.mass * dt));
            let twirl = b.undo_weight.of(twist) * (1.0 / dt);
            let middle = b.middle;
            let load = |l: &Live| {
                let f = l.hit * (1.0 / dt) - (slow + twirl.cross(l.middle - middle)) * l.mass;
                [f.x, f.y, f.z, 0.0, 0.0, 0.0]
            };
            let (mut stress, ids) = self.stress_of(i, load, false);
            stress.work(80, 0.05);
            self.bodies[i].wait = 6;
            if self.give_way(&stress, &ids) {
                self.bodies[i].split = true;
            }
        }
    }

    /// Nothing moves and no calculation is waiting.
    pub fn calm(&self) -> bool {
        self.dirty.is_empty()
            && self.bodies.iter().all(|b| !b.alive || if b.fixed { b.settled && b.work.is_none() } else { b.asleep })
    }

    pub fn standing_mass(&self) -> f64 {
        self.bodies.iter().filter(|b| b.fixed && b.alive).map(|b| b.mass).sum()
    }
}

/// The part of a body's motion that its pieces inherit.
struct Motion {
    at: V3,
    turn: Turn,
    table: M3,
    speed: V3,
    spin: V3,
    middle: V3,
}

impl Body {
    fn clone_motion(&self) -> Motion {
        Motion { at: self.at, turn: self.turn, table: self.table, speed: self.speed, spin: self.spin, middle: self.middle }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn concrete() -> Stuff {
        Stuff {
            name: "concrete".into(), density: 2400.0, stiffness: 3e10, pull_strength: 4e6,
            crush_strength: 3e7, shear_strength: 4e6, grip: 0.7,
        }
    }

    /// A table: two walls of 2.4 m with a slab of 20 cm on top.
    fn table(length: i32) -> Breakable {
        let mut w = Breakable { stuffs: vec![concrete()], ..Breakable::default() };
        let wall = layer(0, 0) | layer(0, 1);
        let slab = layer(1, 2) | layer(1, 3);
        let mut list = vec![];
        for x in 0..length {
            for z in 0..5 {
                for y in 0..6 {
                    let mut mask = 0;
                    if x == 0 || x == length - 1 {
                        mask |= wall;
                    }
                    if y == 5 {
                        mask |= slab;
                    }
                    if mask != 0 {
                        list.push(([x, y, z], mask, [0; 64]));
                    }
                }
            }
        }
        w.build(Grid::new(0.1, [length, 6, 5]), list);
        w.settle(9.81);
        w
    }

    fn run(w: &mut Breakable, seconds: f64) {
        for _ in 0..(seconds * 120.0) as usize {
            w.step(9.81, 1.0 / 120.0);
        }
    }

    /// A roof on two walls stays up. Without the walls it falls, and comes to rest on the ground.
    #[test]
    fn unsupported_roof_falls() {
        let mut w = table(10);
        let whole = w.standing_mass();
        run(&mut w, 1.0);
        assert_eq!(w.standing_mass(), whole);
        for x in [0.0, 3.6] {
            w.cut_range(0, v3(x, 1.0, 0.0), v3(x + 0.3, 1.3, 1.9), |_, _| !0);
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
        let left = |length: i32| {
            let mut w = table(length);
            let before = w.standing_mass();
            let x = (length - 1) as f64 * 0.4;
            w.cut_range(0, v3(x, 0.0, 0.0), v3(x + 0.3, 1.7, 1.9), |_, _| !0);
            run(&mut w, 3.0);
            w.standing_mass() / before
        };
        assert!(left(5) > 0.6, "{}", left(5));
        assert!(left(16) < 0.5, "{}", left(16));
    }
}
