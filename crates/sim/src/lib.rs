//! The simulation. It decides everything and knows nothing about drawing.
//! World state lives in lists; things refer to each other by ID.

pub mod content;
mod math;

use content::Content;
use math::{sin_cos, PI};

/// One fixed step: a millionth of a second. A bullet moves under 1 mm per step.
/// This fine step only runs while a shot is being worked out.
pub const STEP: f64 = 1e-6;
/// The gel is tracked in slices this thick.
pub const SLICE: f64 = 0.005;
/// Distance from the muzzle to the front of the block.
pub const MUZZLE_GAP: f64 = 0.5;
/// A bullet this far behind the block is no longer tracked.
const RANGE_END: f64 = 0.5;
/// "Tumbling" is reported once the bullet has tilted this far.
const TUMBLE_ANGLE: f64 = 20.0 * PI / 180.0;
const STOP_SPEED: f64 = 3.0;

pub const MIN_THICKNESS: f64 = 0.05;
pub const MAX_THICKNESS: f64 = 1.0;
pub const MAX_WOBBLE: f64 = 5.0 * PI / 180.0;

macro_rules! id {
    ($($n:ident),*) => {$(
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct $n(pub usize);
    )*};
}
id!(MaterialId, AmmoId, WeaponId, ProjectileId);

#[derive(Clone, Debug)]
pub enum Command {
    /// Fresh block, nothing fired yet. Thickness in metres.
    NewBlock { material: MaterialId, thickness: f64 },
    /// Wobble: how far the bullet points off its path when it arrives, in radians.
    Fire { weapon: WeaponId, wobble: f64 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum EventKind {
    Fired,
    EnteredBlock,
    StartedTumbling,
    TurnedSideways,
    LeftBlock,
    StoppedInBlock,
    BlockSettled,
    /// The command made no sense, for example firing twice into one block.
    Refused,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub time: f64,
    pub depth: f64,
    pub speed: f64,
    pub energy: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flight {
    Flying,
    Stopped,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub ammo: AmmoId,
    /// Position; the front of the block is x = 0.
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// Direction the point faces, in radians.
    pub angle: f64,
    pub turn_rate: f64,
    pub flight: Flight,
    inside: bool,
    tumbling: bool,
    sideways: bool,
}

/// One slice of the block with the cavity through it.
#[derive(Clone, Debug, Default)]
pub struct Slice {
    /// Height of the bullet's path here.
    pub centre: f64,
    /// Radius of the hole the bullet itself cut.
    pub cut: f64,
    /// Cavity radius squared, and how fast that changes. In this form the
    /// cavity grows and shrinks like a ball thrown upwards.
    area: f64,
    area_rate: f64,
    /// Largest radius so far.
    pub widest: f64,
    /// Energy taken from the bullet (joules).
    pub energy: f64,
}

impl Slice {
    pub fn radius(&self) -> f64 {
        self.area.sqrt()
    }
}

#[derive(Clone, Debug)]
pub struct Block {
    pub material: MaterialId,
    pub thickness: f64,
    pub slices: Vec<Slice>,
}

pub struct World {
    pub content: Content,
    pub air: MaterialId,
    pub block: Block,
    pub projectiles: Vec<Projectile>,
    pub events: Vec<Event>,
    pub steps: u64,
    awake: bool,
}

impl World {
    pub fn new(content: Content) -> Result<World, String> {
        let air = content.material_id("air")?;
        Ok(World {
            content,
            air,
            block: Block { material: air, thickness: 0.0, slices: vec![] },
            projectiles: vec![],
            events: vec![],
            steps: 0,
            awake: false,
        })
    }

    pub fn time(&self) -> f64 {
        self.steps as f64 * STEP
    }

    /// False once nothing moves any more, so no work is wasted on it.
    pub fn awake(&self) -> bool {
        self.awake
    }

    pub fn speed(&self, id: ProjectileId) -> f64 {
        let p = &self.projectiles[id.0];
        (p.vx * p.vx + p.vy * p.vy).sqrt()
    }

    pub fn energy(&self, id: ProjectileId) -> f64 {
        let v = self.speed(id);
        0.5 * self.content.ammo[self.projectiles[id.0].ammo.0].mass * v * v
    }

    /// Angle between where the bullet points and where it is going.
    pub fn tilt(&self, id: ProjectileId) -> f64 {
        let p = &self.projectiles[id.0];
        let v = self.speed(id);
        if v == 0.0 {
            return p.angle;
        }
        tilt_parts(p, v).0
    }

    pub fn command(&mut self, c: Command) {
        match c {
            Command::NewBlock { material, thickness } => {
                if material.0 >= self.content.materials.len() || !thickness.is_finite() {
                    return self.log(EventKind::Refused, None);
                }
                let count = (thickness.clamp(MIN_THICKNESS, MAX_THICKNESS) / SLICE).round();
                self.block = Block {
                    material,
                    thickness: count * SLICE,
                    slices: vec![Slice::default(); count as usize],
                };
                self.projectiles.clear();
                self.events.clear();
                self.steps = 0;
                self.awake = false;
            }
            Command::Fire { weapon, wobble } => {
                if weapon.0 >= self.content.weapons.len()
                    || self.block.slices.is_empty()
                    || !self.projectiles.is_empty()
                    || !wobble.is_finite()
                {
                    return self.log(EventKind::Refused, None);
                }
                let w = &self.content.weapons[weapon.0];
                self.projectiles.push(Projectile {
                    ammo: w.ammo,
                    x: -MUZZLE_GAP,
                    y: 0.0,
                    vx: w.muzzle_speed,
                    vy: 0.0,
                    angle: wobble.clamp(0.0, MAX_WOBBLE),
                    turn_rate: 0.0,
                    flight: Flight::Flying,
                    inside: false,
                    tumbling: false,
                    sideways: false,
                });
                self.awake = true;
                self.log(EventKind::Fired, Some(ProjectileId(0)));
            }
        }
    }

    /// Advance by exactly one fixed step.
    pub fn step(&mut self) {
        if !self.awake {
            return;
        }
        self.steps += 1;
        for i in 0..self.projectiles.len() {
            if self.projectiles[i].flight == Flight::Flying {
                self.move_projectile(ProjectileId(i));
            }
        }
        let gel_moving = self.move_cavity();
        let flying = self.projectiles.iter().any(|p| p.flight == Flight::Flying);
        if !gel_moving && !flying {
            self.awake = false;
            self.log(EventKind::BlockSettled, None);
        }
    }

    /// Step until everything is still.
    pub fn run(&mut self) {
        while self.awake {
            self.step();
        }
    }

    fn move_projectile(&mut self, id: ProjectileId) {
        let v = self.speed(id);
        let thickness = self.block.thickness;
        let p = &mut self.projectiles[id.0];
        let a = &self.content.ammo[p.ammo.0];
        let inside = p.x >= 0.0 && p.x < thickness;
        let m = &self.content.materials[if inside { self.block.material.0 } else { self.air.0 }];

        let (tilt, s, c) = tilt_parts(p, v);
        let s_abs = s.abs();
        let front = PI * 0.25 * a.diameter * a.diameter;
        // The pointed tip makes the side smaller than a plain rectangle.
        let side = 0.8 * a.diameter * a.length;
        let end_drag = if c >= 0.0 { a.drag_nose } else { a.drag_base };
        let push = 0.5 * m.density * v * v;

        let drag_area = end_drag * front * c * c + a.drag_side * side * s * s;
        let facing_area = front * c.abs() + side * s_abs;
        let drag = push * drag_area + m.toughness * facing_area;
        let lift = push * m.lift * side * 2.0 * s * c;

        // Drag can slow a bullet to a halt, never throw it backwards.
        let slow = (drag / a.mass * STEP).min(v);
        let bend = lift / a.mass * STEP;
        let (dx, dy) = (p.vx / v, p.vy / v);
        p.vx += -dx * slow - dy * bend;
        p.vy += -dy * slow + dx * bend;

        // Gel pushes a tilted bullet further over until it flies base first.
        let twist = push * front * a.length * m.tumble * s
            - m.turn_drag * m.density * v * a.length * a.length * a.length * a.length * p.turn_rate;
        p.turn_rate += twist / a.turn_inertia * STEP;
        p.angle += p.turn_rate * STEP;

        let (old_x, old_y) = (p.x, p.y);
        p.x += p.vx * STEP;
        p.y += p.vy * STEP;

        let after = (p.vx * p.vx + p.vy * p.vy).sqrt();
        let lost = 0.5 * a.mass * (v * v - after * after);
        let stopped = after < STOP_SPEED;
        if stopped {
            p.vx = 0.0;
            p.vy = 0.0;
            p.turn_rate = 0.0;
            p.flight = Flight::Stopped;
        } else if p.x > thickness + RANGE_END || p.x < -MUZZLE_GAP {
            p.flight = Flight::Gone;
        }

        let now_inside = p.x >= 0.0 && p.x < thickness;
        let was_inside = std::mem::replace(&mut p.inside, now_inside);
        let tumbles = now_inside && !p.tumbling && tilt.abs() > TUMBLE_ANGLE;
        p.tumbling |= tumbles;
        let turns = now_inside && !p.sideways && c <= 0.0;
        p.sideways |= turns;

        if inside {
            let n = ((old_x / SLICE) as usize).min(self.block.slices.len() - 1);
            let cut = 0.5 * (a.diameter * c.abs() + a.length * s_abs).min(a.length);
            let slice = &mut self.block.slices[n];
            slice.centre = old_y;
            slice.cut = slice.cut.max(cut);
            slice.area = slice.area.max(cut * cut);
            slice.energy += lost;
            // Energy lost by the bullet throws the gel outwards.
            let k = PI * m.density * m.inertia * 0.25;
            slice.area_rate = (slice.area_rate * slice.area_rate + lost / SLICE / k).sqrt();
        }

        let who = Some(id);
        if now_inside && !was_inside {
            self.log(EventKind::EnteredBlock, who);
        }
        if tumbles {
            self.log(EventKind::StartedTumbling, who);
        }
        if turns {
            self.log(EventKind::TurnedSideways, who);
        }
        if was_inside && !now_inside {
            self.log(EventKind::LeftBlock, who);
        }
        if stopped {
            self.log(EventKind::StoppedInBlock, who);
        }
    }

    /// Returns true while any slice still moves.
    fn move_cavity(&mut self) -> bool {
        let m = &self.content.materials[self.block.material.0];
        let pull = 2.0 * m.spring / (m.density * m.inertia);
        let mut moving = false;
        for s in &mut self.block.slices {
            if s.area_rate == 0.0 {
                continue;
            }
            s.area_rate -= pull * STEP;
            s.area += s.area_rate * STEP;
            let floor = s.cut * s.cut;
            if s.area <= floor {
                s.area = floor;
                s.area_rate = -s.area_rate * m.bounce;
                // Too weak to open visibly again (under a tenth of a square cm).
                if s.area_rate * s.area_rate < 2.0 * pull * 1e-5 {
                    s.area_rate = 0.0;
                }
            }
            s.widest = s.widest.max(s.area.sqrt());
            moving |= s.area_rate != 0.0;
        }
        moving
    }

    fn log(&mut self, kind: EventKind, who: Option<ProjectileId>) {
        let (depth, speed, energy) = match who {
            Some(id) => (self.projectiles[id.0].x, self.speed(id), self.energy(id)),
            None => (0.0, 0.0, 0.0),
        };
        self.events.push(Event { kind, time: self.time(), depth, speed, energy });
    }

    pub fn event(&self, kind: EventKind) -> Option<&Event> {
        self.events.iter().find(|e| e.kind == kind)
    }

    /// One number for the whole state. Equal runs give equal numbers.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut add = |v: f64| {
            for b in v.to_bits().to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100000001b3);
            }
        };
        add(self.steps as f64);
        for p in &self.projectiles {
            for v in [p.x, p.y, p.vx, p.vy, p.angle, p.turn_rate] {
                add(v);
            }
        }
        for s in &self.block.slices {
            for v in [s.centre, s.cut, s.area, s.area_rate, s.widest, s.energy] {
                add(v);
            }
        }
        for e in &self.events {
            for v in [e.kind as u8 as f64, e.time, e.depth, e.speed, e.energy] {
                add(v);
            }
        }
        h
    }
}

/// Tilt, and its sine and cosine, measured against the direction of travel.
fn tilt_parts(p: &Projectile, v: f64) -> (f64, f64, f64) {
    let (s, c) = sin_cos(p.angle);
    let (dx, dy) = (p.vx / v, p.vy / v);
    let sin = s * dx - c * dy;
    let cos = c * dx + s * dy;
    (math::angle_of(sin, cos), sin, cos)
}
