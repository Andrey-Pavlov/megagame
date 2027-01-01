//! The air around the car and through the house: which way it can go, and what
//! gets into it when things are hit, burn or blow up.

use crate::{scene::{Scene, SolidId}, world::World};
use mechanics::{gang::Beside, haze::{Haze, DUST, HEAT, SOOT, STEAM}, space::{v3, V3}};
use std::collections::VecDeque;

pub const AIR_TICK: u64 = 50_000;
const CELL: f64 = 0.35;
const LOW: [f64; 3] = [-8.05, 0.0, -11.2];
const SIZE: [usize; 3] = [46, 15, 72];
/// A light breeze, in metres per second.
const WIND: [f64; 2] = [0.55, 0.12];
/// Boxes whose walls are looked at again per tick, after something broke.
const LOOKS: usize = 3;
/// Share of what a hit crushes that is fine enough to hang in the air.
const FINE: f64 = 0.018;
/// Kilograms of smoke from one gram of explosive, and joules.
const BLAST_SOOT: f64 = 0.00007;
const BLAST_HEAT: f64 = 1200.0;

pub struct Air {
    pub haze: Haze,
    /// The air flows next to everything else, on another core of the processor.
    flows: Beside<Haze>,
    spare: Option<Haze>,
    stale: VecDeque<u32>,
    waits: Vec<bool>,
}

impl Air {
    pub fn new(scene: &Scene) -> Air {
        let mut air = Air { haze: Haze::new(LOW, CELL, SIZE, WIND), flows: Beside::new(), spare: None, stale: VecDeque::new(), waits: vec![false; SIZE[0] * SIZE[1] * SIZE[2]] };
        let mut near = vec![];
        for y in 0..SIZE[1] - 1 {
            for z in 0..SIZE[2] - 1 {
                for x in 0..SIZE[0] - 1 {
                    air.look(scene, [x, y, z], &mut near);
                }
            }
        }
        air.haze.settle();
        air
    }

    /// How open are the three sides of a box? Four lines through each side tell.
    fn look(&mut self, scene: &Scene, c: [usize; 3], near: &mut Vec<u32>) {
        let m = self.haze.middle(c);
        let m = v3(m[0], m[1], m[2]);
        for axis in 0..3 {
            let way = V3::axis(axis);
            let (a, b) = (V3::axis((axis + 1) % 3) * (CELL * 0.25), V3::axis((axis + 2) % 3) * (CELL * 0.25));
            let e = (a + b) * 1.05;
            near.clear();
            scene.in_box(m - e, m + way * CELL + e, near);
            let mut free = 4;
            if !near.is_empty() {
                for off in [a + b, a - b, -a + b, -a - b] {
                    let (p, q) = (m + off, m + off + way * CELL);
                    let stops = |i: &u32| {
                        let s = &scene.solids[*i as usize];
                        // Thin things such as a steering wheel do not count.
                        let d = s.high - s.low;
                        d.dot(way).max(0.0) >= 0.0 && scene.pieces(SolidId(*i as usize)).iter().any(|k| k.within(p - s.at, q - s.at).is_some())
                    };
                    free -= near.iter().any(stops) as u32;
                }
            }
            self.haze.set_open(c, axis, free as f64 / 4.0);
        }
    }

    /// Something here changed shape or went away.
    pub fn changed(&mut self, low: V3, high: V3) {
        let place = |p: V3, more: f64| -> [usize; 3] {
            let p = p.array();
            std::array::from_fn(|k| (((p[k] - LOW[k]) / CELL + more).max(0.0) as usize).min(SIZE[k] - 2))
        };
        // The sides belong to the box before them, half a box further back.
        let (a, b) = (place(low, -1.0), place(high, 0.0));
        for y in a[1]..=b[1] {
            for z in a[2]..=b[2] {
                for x in a[0]..=b[0] {
                    let i = self.haze.index([x, y, z]);
                    if !std::mem::replace(&mut self.waits[i], true) {
                        self.stale.push_back(i as u32);
                    }
                }
            }
        }
    }

    /// A little of the work, every millisecond, so that no moment has to do it all.
    pub fn slice(&mut self, scene: &Scene) {
        let mut near = vec![];
        for _ in 0..LOOKS {
            let Some(i) = self.stale.pop_front() else { break };
            let i = i as usize;
            self.waits[i] = false;
            let c = [i % SIZE[0], i / (SIZE[0] * SIZE[2]), i / SIZE[0] % SIZE[2]];
            self.look(scene, c, &mut near);
        }
    }

    /// Picks up the step that was started last time, and starts the next one.
    fn flow_on(&mut self, dt: f64) {
        if let Some(mut done) = self.flows.take() {
            self.haze.take_back(&mut done);
            self.spare = Some(done);
        }
        if self.haze.busy.is_some() {
            let mut copy = self.spare.take().unwrap_or_else(|| Haze::new(LOW, CELL, SIZE, WIND));
            self.haze.lend(&mut copy);
            self.flows.start(move || {
                copy.step(dt);
                copy
            });
        }
    }
}

impl World {
    /// Dust from crushed brick, plaster or glass. `volume` in cubic metres.
    pub(crate) fn dust(&mut self, stuff: crate::scene::StuffId, at: V3, way: V3, volume: f64) {
        let m = &self.scene.stuff[stuff.0];
        let dusty = if m.shatters || m.look[3] < 1.0 { 0.1 } else if m.tension > 0.0 { 1.0 } else if m.grain { 0.25 } else { 0.0 };
        if dusty > 0.0 {
            // It comes out in a puff, a hand's width in front of the hole.
            let at = at + way * 0.15;
            self.air.haze.add(at.array(), DUST, (volume * m.density * FINE * dusty).min(0.03));
        }
    }

    pub(crate) fn gun_smoke(&mut self, at: V3, powder: f64) {
        self.air.haze.add(at.array(), SOOT, powder * 0.006);
        self.air.haze.add(at.array(), HEAT, powder * 2e5);
    }

    pub(crate) fn blast_smoke(&mut self, at: V3, charge: f64) {
        let grams = charge * 1e3;
        for (x, y, z) in [(0.0, 0.2, 0.0), (0.4, 0.3, 0.0), (-0.4, 0.3, 0.0), (0.0, 0.3, 0.4), (0.0, 0.3, -0.4), (0.0, 0.7, 0.0)] {
            let p = (at + v3(x, y, z)).array();
            self.air.haze.add(p, SOOT, grams * BLAST_SOOT / 6.0);
            self.air.haze.add(p, HEAT, grams * BLAST_HEAT / 6.0);
            // What it blows off the ground.
            if at.y < 0.6 {
                self.air.haze.add(p, DUST, grams * 0.0005 / 6.0);
            }
        }
        self.air.haze.blast(at.array(), 6.5 * charge.powf(1.0 / 3.0));
        self.air.haze.burst(at.array(), 9.0, 3.2);
    }

    /// Smoke, dust and steam can be left out, for a slow PC or a clear view.
    pub(crate) fn allow_fog(&mut self, on: bool) {
        for kind in [SOOT, DUST, STEAM] {
            self.air.haze.without[kind] = !on;
            if !on {
                self.air.haze.clear(kind);
            }
        }
    }

    pub fn foggy(&self) -> bool {
        !self.air.haze.without[SOOT]
    }

    pub(crate) fn move_air(&mut self) {
        let dt = AIR_TICK as f64 * 1e-6;
        let hot = v3(1.40, 0.95, 0.12).array();
        if self.engine.steam > 0.0 {
            self.air.haze.add(hot, STEAM, self.engine.steam * dt);
            self.air.haze.add(hot, HEAT, self.engine.steam * dt * 4e5);
        }
        if self.engine.smoke > 0.0 {
            self.air.haze.add(hot, SOOT, self.engine.smoke * dt * 0.3);
            self.air.haze.add(hot, HEAT, self.engine.smoke * dt * 3e5);
        }
        self.air.flow_on(dt);
    }
}
