//! A car made of real parts meets a sword that nothing can break. Only the
//! start is chosen; the cut and everything after it follow from `mechanics`.

use mechanics::{
    axle::{beam, level, lowest, Tie}, carve::Shape, chance::Chance, leak::Tank, bend::BarKind, blade::{self, Blade, Matter, Work}, bump::{self, Touch}, datafile::{self, Entry},
    fingerprint::Fingerprint, lattice::{shares, Lattice, Scrap, Spot}, math::{exp, ln, sin_cos, PI}, space::{v3, Turn, V3, ZERO}, spill::{Drop, Spill},
};
use street::scene::Stuff;

pub const GRAVITY: f64 = 9.81;
/// Fixed length of a step, and the smaller steps in which the car bends.
pub const STEP: f64 = 1.0 / 960.0;
const PARTS: usize = 4;
/// Every so many steps: look for new contacts and torn or shattered parts.
const LOOK: u64 = 8;
/// Where the middle of the car starts. The sword stands at 0.
pub const START_X: f64 = -7.0;
const LONGEST: f64 = 25.0;
/// How far a stroke of the player reaches, and how wide a gap it leaves, in metres.
const SLASH_REACH: f64 = 40.0;
const SLASH_THICK: f64 = 0.004;
/// Glass breaks when its surroundings bend more than this share.
const GLASS_BENDS: f64 = 0.05;
/// The street car needs a house in its file; this one has nothing in it.
const NO_HOUSE: &str = "[layers]\nbrick = 0.2,0.06,0.1\njoint = 0.01\ncavity = 0.05\nlintel = 0.1\nouter = red brick\ninner = silicate brick\n";

/// The liquid of one tank that is in one box of the lattice.
#[derive(Clone)]
struct Wet {
    spot: [i32; 3],
    shape: Shape,
    tank: usize,
}

/// A cut through a tank or a hose.
#[derive(Clone)]
struct Leak {
    /// The same place on both sides of the cut.
    sides: [Spot; 2],
    tank: usize,
    hole: usize,
    /// Out of the first side, in box lengths.
    out: V3,
    /// Cubic metres that ran out but did not make a whole drop yet.
    owed: f64,
}

/// Size of a drop, in cubic metres. Bigger than real ones: a splash each.
const DROP: f64 = 4e-5;

#[derive(Clone)]
pub struct Content {
    wet: Vec<Wet>,
    /// Each tank and which liquid is in it.
    tanks: Vec<(Tank, u32)>,
    pub stuffs: Vec<Stuff>,
    car: Lattice,
    ties: Vec<Tie>,
    pub sword: Sword,
    from: V3,
    tyre_grip: f64,
    metal_grip: f64,
    parting: f64,
    drag: f64,
    matter: Vec<Matter>,
    /// How far each material lets a blade drag it along, for the screen.
    pub gives: Vec<f64>,
    /// Part numbers from here on belong to wheels.
    pub body_blocks: u32,
    /// What each part is called.
    pub names: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Sword {
    pub height: f64,
    pub width: f64,
    pub thick: f64,
    /// Share of the toughness that the sharpest and the dullest edge meet.
    blunt: [f64; 2],
    crush: f64,
    grip: f64,
    bite: f64,
    clamp: f64,
}

fn numbers<const N: usize>(e: &Entry, key: &str) -> Result<[f64; N], String> {
    let words: Vec<f64> = e.text(key)?.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    words.try_into().map_err(|_| format!("[{}] '{key}' needs {N} numbers", e.name))
}

fn kind(e: &Entry, key: &str) -> Result<BarKind, String> {
    let [stiffness, damping, springs_back, snaps, hardens] = numbers(e, key)?;
    if stiffness <= 0.0 {
        return Err(format!("[{}] '{key}' must be stiff", e.name));
    }
    Ok(BarKind { stiffness, damping, springs_back, snaps, hardens })
}

impl Content {
    pub fn load(materials: &str, car: &str, slicing: &str) -> Result<Content, String> {
        let scene = street::build::street(materials, car, NO_HOUSE)?;
        let entries = datafile::read(slicing)?;
        let find = |name: &str| entries.iter().find(|e| e.name == name).ok_or(format!("there is no [{name}]"));
        let (e, s) = (find("car")?, find("sword")?);
        let mut l = Lattice { density: scene.stuff.iter().map(|s| s.density).collect(), ..Lattice::default() };
        let axles: [f64; 2] = numbers(e, "axles")?;
        let (radius, width, middle) = (e.above_zero("wheel_radius")?, e.above_zero("wheel_width")?, e.above_zero("wheel_middle")?);
        let mut body = vec![];
        let mut wheels = [vec![], vec![], vec![], vec![]];
        for (n, solid) in scene.solids.iter().enumerate().filter(|(_, s)| s.liquid_of.is_none()) {
            let form = &scene.forms[solid.form.0];
            let turns = ["tyre", "rim", "brake disc"].contains(&solid.name.trim_start_matches("rear "));
            for p in &form.pieces {
                let mut shape = p.shape.clone();
                shape.faces.iter_mut().for_each(|f| f.raw = false);
                let scrap = Scrap { shape, stuff: form.stuff.0 as u32, part: n as u32 };
                if turns {
                    wheels[(p.low.x < 0.0) as usize * 2 + (p.low.z > 0.0) as usize].push(scrap);
                } else {
                    body.push(scrap);
                }
            }
        }
        let (from, to): ([f64; 3], [f64; 3]) = (numbers(e, "from")?, numbers(e, "to")?);
        let boxes: [f64; 3] = numbers(e, "boxes")?;
        let counts = boxes.map(|n| (n as usize).clamp(1, 30));
        let size = V3::from_array(std::array::from_fn(|i| (to[i] - from[i]) / counts[i] as f64));
        l.fill(0, V3::from_array(from), size, counts, &body, (e.above_zero("body_weight")?, e.number("box_weight")?), kind(e, "body")?);
        let body_cells = l.cells.len();
        // The liquids are divided over the same boxes.
        let mut pool = Lattice { density: l.density.clone(), ..Lattice::default() };
        let mut liquids = vec![];
        for solid in &scene.solids {
            let Some(t) = solid.liquid_of else { continue };
            let form = &scene.forms[solid.form.0];
            liquids.extend(form.pieces.iter().map(|p| Scrap { shape: p.shape.clone(), stuff: form.stuff.0 as u32, part: t.0 as u32 }));
        }
        pool.fill(0, V3::from_array(from), size, counts, &liquids, (1.0, 0.0), kind(e, "body")?);
        let wet = pool.cells.into_iter().flat_map(|c| {
            let spot = c.spot;
            c.scraps.into_iter().map(move |s| Wet { spot, shape: s.shape, tank: s.part as usize })
        }).collect();
        for (n, parts) in wheels.iter().enumerate() {
            let at = v3(axles[n / 2], radius, if n % 2 == 1 { middle } else { -middle });
            let half = v3(radius, radius, width / 2.0);
            l.fill(n as u32 + 1, at - half, half * 2.0, [1, 1, 1], parts, (e.above_zero("wheel_weight")?, 0.0), kind(e, "wheels")?);
        }
        if l.cells.len() != body_cells + 4 {
            return Err("[car] needs four wheels".into());
        }
        l.weld();
        l.join();
        if l.cells.len() != body_cells + 4 {
            return Err("[car] has parts that nothing holds".into());
        }
        let mut ties = vec![];
        let sprung: f64 = l.cells[..body_cells].iter().map(|c| c.mass).sum();
        let balance = l.cells[..body_cells].iter().enumerate()
            .map(|(i, c)| l.world(i as u32, v3(0.5, 0.5, 0.5)).x * c.mass).sum::<f64>() / sprung;
        for n in 0..4 {
            // The front axle carries more when the weight is further to the front.
            let share = ((balance - axles[1 - n / 2]) / (axles[n / 2] - axles[1 - n / 2])).clamp(0.05, 0.95);
            // Two points of the axle, on the inside of the wheel.
            for inward in [0.25, 0.42] {
                let wheel = (body_cells + n) as u32;
                let z = 0.5 - inward / width;
                let place = l.world(wheel, v3(0.5, 0.5, if n % 2 == 1 { z } else { 1.0 - z }));
                // Hangs on the strongest box close by.
                let holder = (0..body_cells as u32).filter_map(|c| {
                    let p = l.local(c)(place);
                    let far = (p - p.max(ZERO).min(v3(1.0, 1.0, 1.0))).length();
                    (far < 0.8).then(|| (far * 20.0 - l.cells[c as usize].mass / 10.0, c))
                }).min_by(|a, b| a.0.total_cmp(&b.0)).ok_or("a wheel has nothing to hang on")?.1;
                ties.push(Tie {
                    wheel: Spot { cell: wheel, share: shares(l.local(wheel)(place)) },
                    holder: Spot { cell: holder, share: shares(l.local(holder)(place)) },
                    carries: sprung * GRAVITY * share / 4.0, spring: e.above_zero("spring")?, damper: e.above_zero("damper")?,
                    tears: 0.1, torn: false,
                });
            }
        }
        let g = find("gives")?;
        let gives: Vec<f64> = scene.stuff.iter().map(|s| g.number(&s.name).unwrap_or(0.0)).collect();
        let matter = scene.stuff.iter().zip(&gives).map(|(s, g)| Matter { toughness: s.toughness, gives: *g }).collect();
        Ok(Content {
            names: scene.solids.iter().map(|s| s.name.clone()).collect(), gives, matter, wet, from: V3::from_array(from),
            tanks: scene.vessels.iter().map(|v| (v.tank.clone(), v.liquid.0 as u32)).collect(), stuffs: scene.stuff, car: l, ties, tyre_grip: e.above_zero("tyre_grip")?, metal_grip: e.above_zero("metal_grip")?,
            parting: s.number("parting")?, drag: s.number("drag")?,
            body_blocks: 1,
            sword: Sword {
                height: s.above_zero("height")?, width: s.above_zero("width")?, thick: s.above_zero("thickness")?,
                blunt: numbers(s, "blunt")?, crush: s.above_zero("crush")?, grip: s.above_zero("grip")?,
                bite: s.above_zero("bite")?, clamp: s.number("clamp")?,
            },
        })
    }
}

/// How the car arrives and how the sword stands. All that is chosen beforehand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    /// Metres per second.
    pub speed: f64,
    /// 0 = nose first, 90 degrees = sideways. Radians.
    pub angle: f64,
    /// Metres that the middle of the car passes beside the sword.
    pub offset: f64,
    /// How far the sword leans over sideways. Radians.
    pub lean: f64,
    /// Upright in the ground, or lying across the road.
    pub upright: bool,
    /// Height of a blade that lies across the road, in metres.
    pub height: f64,
    /// 1 = razor, 0 = about as sharp as a steel bar.
    pub sharp: f64,
}

impl Default for Start {
    fn default() -> Start {
        Start { speed: 100.0 / 3.6, angle: 0.0, offset: 0.0, lean: 0.0, upright: true, height: 0.75, sharp: 0.85 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Touched,
    Divided,
    Glass,
    WheelOff,
    Stuck,
    AllStill,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub time: f64,
    /// Speed of the heaviest piece, m/s.
    pub speed: f64,
    pub pieces: usize,
    pub places: Vec<V3>,
}

/// Is this direction between the two others?
fn a_between(m: V3, a: V3, b: V3) -> bool {
    let n = a.cross(b);
    a.cross(m).dot(n) > 0.0 && m.cross(b).dot(n) > 0.0
}

pub struct World {
    content: Content,
    pub car: Lattice,
    pub ties: Vec<Tie>,
    /// Where each end of a tie is within its box.
    tie_at: Vec<(V3, V3)>,
    pub start: Start,
    pub blade: Blade,
    pub steps: u64,
    pub events: Vec<Event>,
    pub work: Work,
    /// Newton metre per step, newest value.
    pub power: f64,
    pub since_cut: u32,
    pub glass_lost: f64,
    touches: Vec<Touch>,
    quiet: u32,
    pub asleep: bool,
    /// When it stops at the latest.
    until: f64,
    pub slashes: u32,
    tanks: Vec<Tank>,
    leaks: Vec<Leak>,
    pub spill: Spill,
    chance: Chance,
}

/// Pieces lighter than this are crumbs, not worth counting (kg).
const CRUMB: f64 = 2.0;
/// Separate bits lighter than this are swept up with the chips (kg).
const SPECK: f64 = 0.2;

impl World {
    pub fn new(content: Content) -> World {
        let sword = content.sword;
        let mut w = World {
            car: content.car.clone(), ties: vec![], tie_at: vec![], start: Start::default(),
            blade: Blade {
                low: ZERO, high: v3(0.0, sword.height, 0.0), front: v3(-1.0, 0.0, 0.0), width: sword.width,
                thick: sword.thick, blunt: sword.blunt[0], crush: sword.crush, grip: sword.grip,
                bite: sword.bite, clamp: sword.clamp,
            },
            steps: 0, events: vec![], work: Work::default(), power: 0.0, since_cut: 100_000, glass_lost: 0.0, touches: vec![],
            quiet: 0, asleep: false, until: LONGEST, slashes: 0, tanks: vec![], leaks: vec![], spill: Spill::default(),
            chance: Chance::new(7), content,
        };
        w.begin(Start::default());
        w
    }

    pub fn gives(&self) -> &[f64] {
        &self.content.gives
    }

    pub fn stuffs(&self) -> &[Stuff] {
        &self.content.stuffs
    }

    pub fn sword(&self) -> Sword {
        self.content.sword
    }

    /// Everything new, with the car on its way.
    pub fn begin(&mut self, start: Start) {
        let start = Start {
            speed: start.speed.clamp(0.0, 70.0), angle: start.angle.clamp(-PI, PI),
            offset: start.offset.clamp(-3.0, 3.0), lean: start.lean.clamp(-1.0, 1.0),
            upright: start.upright, height: start.height.clamp(0.1, 2.0), sharp: start.sharp.clamp(0.0, 1.0),
        };
        self.start = start;
        self.car = self.content.car.clone();
        self.ties = self.content.ties.clone();
        // Before anything is cut, the wheels belong to the car.
        self.car.name_bodies(&self.ties.iter().map(|t| (t.wheel.cell, t.holder.cell)).collect::<Vec<_>>());
        self.tie_at = self.ties.iter().map(|t| {
            // Places within the box follow from the shares of its corners.
            let at = |s: &Spot| (0..8).fold(ZERO, |p, n| p + v3((n & 1) as f64, (n >> 1 & 1) as f64, (n >> 2) as f64) * s.share[n]);
            (at(&t.wheel), at(&t.holder))
        }).collect();
        (self.steps, self.power, self.since_cut, self.glass_lost, self.quiet, self.asleep) = (0, 0.0, 100_000, 0.0, 0, false);
        (self.until, self.slashes) = (LONGEST, 0);
        self.tanks = self.content.tanks.iter().map(|t| t.0.clone()).collect();
        self.leaks.clear();
        self.spill = Spill::default();
        self.chance = Chance::new(7);
        self.events.clear();
        self.touches.clear();
        self.work = Work::default();
        let [sharpest, dullest] = self.content.sword.blunt;
        // Each step on the slider makes it duller by the same factor.
        self.blade.blunt = sharpest * exp((1.0 - start.sharp) * ln(dullest / sharpest));
        let (s, c) = sin_cos(start.lean);
        // Reaches a little into the ground, so nothing slips under it.
        let up = v3(0.0, c, s);
        self.blade.low = up * -0.3;
        self.blade.high = up * self.content.sword.height;
        if !start.upright {
            // The same blade on its side, tilted by the same angle.
            let long = v3(0.0, s, c) * (self.content.sword.height / 2.0 + 0.4);
            self.blade.low = v3(0.0, start.height, 0.0) - long;
            self.blade.high = v3(0.0, start.height, 0.0) + long;
        }
        let turn = Turn::about(v3(0.0, 1.0, 0.0), start.angle).table();
        let ahead = turn.of(v3(1.0, 0.0, 0.0));
        let forward = start.speed * ahead.x;
        let mut spin_at: Vec<Option<V3>> = vec![None; self.car.frame.joints.len()];
        for (i, cell) in self.car.cells.iter().enumerate().filter(|(_, c)| c.block > 0) {
            let middle = self.car.world(i as u32, v3(0.5, 0.5, 0.5));
            cell.joints.iter().for_each(|j| spin_at[*j as usize] = Some(middle));
        }
        for (j, wheel) in self.car.frame.joints.iter_mut().zip(spin_at) {
            let r = turn.of(j.at);
            j.speed = v3(start.speed, 0.0, 0.0);
            if let Some(m) = wheel {
                // Wheels already roll as fast as the car moves along them.
                let spin = turn.of(v3(0.0, 0.0, -forward / m.y));
                j.speed += spin.cross(r - turn.of(m));
            }
            j.at = r + v3(START_X, 0.0, start.offset);
        }
    }

    pub fn time(&self) -> f64 {
        self.steps as f64 * STEP
    }

    pub fn awake(&self) -> bool {
        (!self.asleep || self.dripping()) && self.time() < self.until
    }

    /// Is liquid still running or falling? It goes on after the metal lies still.
    fn dripping(&self) -> bool {
        !self.spill.drops.is_empty() || self.tanks.iter().flat_map(|t| &t.holes).map(|h| h.flow).sum::<f64>() > 0.05 * DROP * STEP
    }

    pub fn cutting(&self) -> bool {
        self.since_cut < 100
    }

    pub fn event(&self, kind: EventKind) -> Option<&Event> {
        self.events.iter().find(|e| e.kind == kind)
    }

    /// Separate pieces that are more than crumbs: weight, middle, speed. Heaviest first.
    pub fn pieces(&self) -> Vec<(f64, V3, V3)> {
        let mut all: Vec<_> = self.car.pieces().into_iter().filter(|p| p.0 > CRUMB).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all
    }

    pub fn name(&self, part: u32) -> &str {
        &self.content.names[part as usize]
    }

    /// What a separate piece is made of: weight and the names of its parts, heaviest first.
    pub fn made_of(&self) -> Vec<(f64, Vec<String>)> {
        let mut all = vec![(0.0, vec![]); self.car.bodies];
        for (c, b) in self.car.cells.iter().zip(&self.car.body).filter(|(c, _)| c.alive) {
            let (weight, names): &mut (f64, Vec<String>) = &mut all[*b as usize];
            *weight += c.mass;
            for s in &c.scraps {
                let name = &self.content.names[s.part as usize];
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all
    }

    fn note(&mut self, kind: EventKind, places: Vec<V3>) {
        let pieces = self.pieces();
        let speed = pieces.first().map_or(0.0, |p| p.2.length());
        self.events.push(Event { kind, time: self.time(), speed, pieces: pieces.len(), places });
    }

    /// Boxes were divided: which half does each axle hang on now?
    fn move_ties(&mut self, divided: &[(u32, u32)]) {
        for (a, b) in divided {
            for (t, at) in self.ties.iter_mut().zip(&self.tie_at) {
                t.divided(&self.car, *a, *b, at.0, at.1);
            }
        }
    }

    /// Where a cut went through a tank or a hose, the liquid can get out.
    fn open_tanks(&mut self, divided: &[(u32, u32)], thick: f64) {
        for (a, b) in divided {
            let c = &self.car.cells[*a as usize];
            let Some((n, limit)) = c.sides.last().copied().filter(|_| c.block == 0) else { continue };
            let metres = |p: V3| v3(p.x * c.size.x, p.y * c.size.y, p.z * c.size.z);
            for w in self.content.wet.iter().filter(|w| w.spot == c.spot) {
                let (Some(half), Some(_)) = w.shape.split(n, limit, true) else { continue };
                let Some(cap) = half.faces.last() else { continue };
                let middle = cap.corners.iter().fold(ZERO, |s, p| s + *p) * (1.0 / cap.corners.len() as f64);
                // The way out is a gap as wide as the blade, all along the cut.
                let long = cap.corners.iter().map(|p| metres(*p - middle).length()).fold(0.0, f64::max) * 2.0;
                let tank = &mut self.tanks[w.tank];
                let low = cap.corners.iter().map(|p| p.y).fold(f64::MAX, f64::min);
                tank.pierce(self.content.from.y + (c.spot[1] as f64 + low) * c.size.y, long * thick);
                let share = shares(middle);
                self.leaks.push(Leak {
                    sides: [Spot { cell: *a, share }, Spot { cell: *b, share }], tank: w.tank, hole: tank.holes.len() - 1, out: n, owed: 0.0,
                });
            }
        }
    }

    fn pour(&mut self) {
        let mut open: Vec<bool> = vec![false; self.tanks.len()];
        self.leaks.iter().for_each(|l| open[l.tank] = true);
        for (t, _) in self.tanks.iter_mut().zip(&open).filter(|t| *t.1) {
            let before = t.volume();
            t.step(STEP);
            // What the tank lost, shared by how much runs out of each hole.
            let all: f64 = t.holes.iter().map(|h| h.flow).sum();
            let lost = before - t.volume();
            t.holes.iter_mut().for_each(|h| h.flow = if all > 0.0 { h.flow / all * lost } else { 0.0 });
        }
        for l in &mut self.leaks {
            let hole = &self.tanks[l.tank].holes[l.hole];
            l.owed += hole.flow;
            while l.owed >= DROP {
                l.owed -= DROP;
                let side = (self.chance.next() < 0.5) as usize;
                let side = if self.car.cells[l.sides[side].cell as usize].alive { side } else { 1 - side };
                let spot = l.sides[side];
                if !self.car.cells[spot.cell as usize].alive {
                    // Nothing left to run out of: it falls where the car was cut.
                    self.spill.drops.push(Drop { at: self.work.at, speed: ZERO, volume: DROP, stuff: self.content.tanks[l.tank].1 });
                    continue;
                }
                let out = self.car.stretch(spot.cell).1.undo().flipped().of(l.out).unit() * if side == 0 { 1.0 } else { -1.0 };
                let mut wild = || v3(self.chance.bell(), self.chance.bell(), self.chance.bell());
                let jet = out * hole.speed.min(5.0) * 0.6 + wild() * (0.15 * hole.speed.min(5.0) + 0.1);
                let mut at = self.car.place(&spot) + wild() * 0.03;
                at.y = at.y.max(0.01);
                self.spill.drops.push(Drop { at, speed: self.car.speed(&spot) + jet, volume: DROP, stuff: self.content.tanks[l.tank].1 });
            }
        }
        self.spill.step(STEP);
    }

    /// Cubic metres still in the tanks, and on their way out but less than a drop.
    pub fn liquid_left(&self) -> f64 {
        self.tanks.iter().map(|t| t.volume()).sum()
    }

    pub fn unshed(&self) -> f64 {
        self.leaks.iter().map(|l| l.owed).sum()
    }

    /// After cuts and tears: what hangs together now?
    fn rejoin(&mut self) {
        let before = self.car.body.iter().filter(|b| **b != u32::MAX).max().map_or(0, |b| b + 1);
        let shared_out = self.car.join();
        self.move_ties(&shared_out);
        let ties: Vec<(u32, u32)> = self.ties.iter().filter(|t| !t.torn).map(|t| (t.wheel.cell, t.holder.cell)).collect();
        self.car.name_bodies(&ties);
        if self.car.sweep(SPECK) {
            let shared_out = self.car.join();
            self.move_ties(&shared_out);
            self.car.name_bodies(&ties);
        }
        if self.car.bodies as u32 > before && self.pieces().len() > self.events.iter().map(|e| e.pieces).max().unwrap_or(1) {
            self.note(EventKind::Divided, vec![]);
        }
    }

    fn drop_glass(&mut self, parts: &[u32]) {
        let glass: Vec<u32> = self.car.cells.iter().filter(|c| c.alive).flat_map(|c| &c.scraps)
            .filter(|s| parts.contains(&s.part) && self.content.stuffs[s.stuff as usize].shatters)
            .map(|s| s.part).collect();
        if glass.is_empty() {
            return;
        }
        let (weight, places) = self.car.drop_parts(&glass);
        self.glass_lost += weight;
        self.note(EventKind::Glass, places);
        self.rejoin();
    }

    /// Contact points close to the ground.
    fn low_points(&self) -> Vec<(Spot, f64)> {
        let mut list = vec![];
        for (i, c) in self.car.cells.iter().enumerate().filter(|(_, c)| c.alive) {
            let low = c.joints.iter().map(|j| self.car.frame.joints[*j as usize].at.y).fold(f64::MAX, f64::min);
            if low > 0.5 {
                continue;
            }
            let wheel = c.block >= self.content.body_blocks;
            if wheel && c.sides.is_empty() {
                continue;
            }
            let grip = if wheel { self.content.tyre_grip } else { self.content.metal_grip };
            for p in &c.touch {
                let s = Spot { cell: i as u32, share: shares(*p) };
                if self.car.place(&s).y < 0.02 + self.car.speed(&s).y.abs() * STEP {
                    list.push((s, grip));
                }
            }
        }
        list
    }

    /// A stroke by the player's own sword, from the eye between two directions.
    /// It cuts anything. Returns how many boxes it went through.
    pub fn slash(&mut self, eye: V3, a: V3, b: V3) -> usize {
        let divided = blade::slash(&mut self.car, eye, a, b, SLASH_REACH, SLASH_THICK, self.blade.dull());
        if divided.is_empty() {
            return 0;
        }
        self.open_tanks(&divided, SLASH_THICK);
        self.move_ties(&divided);
        let n = (a - eye).cross(b - eye);
        for t in &mut self.ties {
            // An axle with its ends on different sides of the stroke is cut too.
            let (p, q) = (self.car.stretch(t.wheel.cell).0 - eye, self.car.place(&t.holder) - eye);
            let m = p + (q - p) * (n.dot(p) / (n.dot(p) - n.dot(q)));
            t.torn |= n.dot(p) * n.dot(q) < 0.0 && a_between(m, a - eye, b - eye);
        }
        self.rejoin();
        blade::wedge(&mut self.car, &divided, self.content.parting, (b - a).unit() * (self.content.drag * self.blade.dull()));
        let shattered: Vec<u32> = divided.iter().flat_map(|d| [d.0, d.1]).flat_map(|c| &self.car.cells[c as usize].scraps)
            .filter(|s| s.shape.faces.iter().any(|f| f.raw)).map(|s| s.part).collect();
        self.drop_glass(&shattered);
        self.touches = bump::find(&self.car);
        (self.asleep, self.quiet) = (false, 0);
        self.until = self.time() + LONGEST;
        self.slashes += 1;
        divided.len()
    }

    pub fn step(&mut self) {
        if !self.awake() {
            return;
        }
        if self.asleep {
            self.pour();
            self.steps += 1;
            return;
        }
        if self.steps % LOOK == 0 {
            self.look();
        }
        let dt = STEP / PARTS as f64;
        let mut near = self.blade.near(&self.car, STEP);
        let mut low = self.low_points();
        let round: Vec<u32> = (0..self.car.cells.len() as u32).filter(|i| {
            let c = &self.car.cells[*i as usize];
            c.alive && c.block >= self.content.body_blocks && c.sides.is_empty()
        }).collect();
        let before = self.work.energy;
        self.work.cutting = 0;
        for _ in 0..PARTS {
            self.car.frame.pull();
            for i in &round {
                for s in lowest(&self.car, *i) {
                    bump::ground(&mut self.car, &s, self.content.tyre_grip, dt);
                }
            }
            for (s, grip) in &low {
                bump::ground(&mut self.car, s, *grip, dt);
            }
            bump::press(&mut self.car, &self.touches, 0.3, dt);
            let mut torn = false;
            for t in &mut self.ties {
                let was = t.torn;
                // An axle is cut like everything else.
                let hub = self.car.stretch(t.wheel.cell).0;
                t.torn |= !was && self.blade.between(hub, self.car.place(&t.holder));
                t.pull(&mut self.car, dt);
                torn |= t.torn != was;
            }
            for t in self.ties.iter().step_by(2) {
                level(&mut self.car, t, dt);
            }
            for axle in self.ties.chunks(4) {
                if self.car.body[axle[0].holder.cell as usize] == self.car.body[axle[2].holder.cell as usize] {
                    beam(&mut self.car, &axle[0], &axle[2], dt);
                }
            }
            let divided = self.blade.work(&mut self.car, &near, &self.content.matter, dt, &mut self.work);
            self.open_tanks(&divided, self.blade.thick);
            self.move_ties(&divided);
            if !divided.is_empty() || torn {
                self.rejoin();
                if torn {
                    self.note(EventKind::WheelOff, vec![]);
                }
                near = self.blade.near(&self.car, STEP);
                low = self.low_points();
                self.touches = bump::find(&self.car);
            }
            self.car.frame.go(GRAVITY, dt);
        }
        if !self.work.parts.is_empty() {
            let parts = std::mem::take(&mut self.work.parts);
            if self.event(EventKind::Touched).is_none() {
                self.note(EventKind::Touched, vec![]);
            }
            self.drop_glass(&parts);
        }
        self.power = (self.work.energy - before) / STEP;
        self.since_cut = if self.power > 1000.0 { 0 } else { self.since_cut.saturating_add(1) };
        self.pour();
        self.steps += 1;
    }

    fn look(&mut self) {
        let mut broken = vec![];
        for c in self.car.cells.iter().filter(|c| c.alive) {
            let worst = c.bars.iter().map(|b| self.car.frame.bars[*b as usize].bent()).fold(0.0, f64::max);
            if worst > GLASS_BENDS {
                broken.extend(c.scraps.iter().filter(|s| self.content.stuffs[s.stuff as usize].shatters).map(|s| s.part));
            }
        }
        self.drop_glass(&broken);
        let torn = self.car.tear();
        if !torn.is_empty() {
            self.rejoin();
            self.car.mend(&torn);
        }
        self.touches = bump::find(&self.car);
        // Bent metal rubs against itself: what hardly moves comes to rest.
        if self.car.pieces().iter().all(|p| p.0 < CRUMB || p.2.length() < 0.25) {
            self.car.frame.joints.iter_mut().for_each(|j| j.speed = j.speed * 0.97);
        }
        let calm = self.car.pieces().iter().all(|p| p.0 < CRUMB || p.2.length() < 0.06)
            && self.car.frame.energy() < 0.006 * self.car.frame.mass();
        self.quiet = if calm { self.quiet + 1 } else { 0 };
        if self.quiet > 80 {
            self.asleep = true;
            self.car.frame.joints.iter_mut().for_each(|j| j.speed = ZERO);
            if self.car.cells.iter().any(|c| c.alive && c.slit.is_some()) {
                self.note(EventKind::Stuck, vec![]);
            }
            self.note(EventKind::AllStill, vec![]);
        }
    }

    pub fn run(&mut self) {
        while self.awake() {
            self.step();
        }
    }

    /// Changes when anything in the world changes.
    pub fn fingerprint(&self) -> u64 {
        let mut f = Fingerprint::default();
        for j in &self.car.frame.joints {
            f.add(&j.at.array());
        }
        f.add(&[self.car.mass(), self.work.energy, self.car.bodies as f64, self.spill.volume()]);
        f.number()
    }
}
