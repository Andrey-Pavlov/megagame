//! The simulation. It decides everything and knows nothing about drawing.
//! World state lives in lists; things refer to each other by ID.

pub mod content;
mod math;

use content::{Ammo, Content};
use math::{sin_cos, PI};

/// One fixed step: a millionth of a second. A bullet moves under 1 mm per step.
/// This fine step only runs while a bullet is near a block or gel is moving.
pub const STEP: f64 = 1e-6;
/// Bullets far from their block use one step per millisecond: this many fine steps.
pub const FAR_STEPS: u64 = 1000;
const FAR_STEP: f64 = 1e-3;
const GRAVITY: f64 = 9.81;
/// The gel is tracked in slices this thick.
pub const SLICE: f64 = 0.005;
pub const BLOCK_HEIGHT: f64 = 0.2;
/// A bullet this far behind, above or below the block is no longer tracked.
const RANGE_END: f64 = 0.25;
/// "Tumbling" is reported once the bullet has tilted this far.
const TUMBLE_ANGLE: f64 = 20.0 * PI / 180.0;
const STOP_SPEED: f64 = 3.0;

pub const MIN_THICKNESS: f64 = 0.05;
pub const MAX_THICKNESS: f64 = 1.0;
pub const MIN_DISTANCE: f64 = 0.1;
pub const MAX_DISTANCE: f64 = 1500.0;
pub const MAX_DELAY: f64 = 600.0;
pub const MAX_WOBBLE: f64 = 5.0 * PI / 180.0;

macro_rules! id {
    ($($n:ident),*) => {$(
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct $n(pub usize);
    )*};
}
id!(MaterialId, AmmoId, WeaponId, ProjectileId, BlockId);

#[derive(Clone, Debug)]
pub enum Command {
    /// Empty the range and set the clock to zero.
    Clear,
    /// A fresh block with a rifle this far in front of it. Lengths in metres.
    AddBlock { material: MaterialId, thickness: f64, distance: f64 },
    /// Pull the trigger at a moment on the clock (in seconds). The rifle is aimed
    /// so the bullet drops onto the middle of the block.
    /// Wobble: how far the bullet points off its path when it arrives, in radians.
    Fire { weapon: WeaponId, block: BlockId, wobble: f64, at: f64 },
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
    pub block: Option<BlockId>,
    pub time: f64,
    pub depth: f64,
    pub speed: f64,
    pub energy: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flight {
    /// The trigger is not pulled yet.
    Waiting,
    Flying,
    Stopped,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub ammo: AmmoId,
    pub target: BlockId,
    /// Step number at which the trigger is pulled.
    start: u64,
    /// Close enough to the block to need fine steps.
    near: bool,
    wobble: f64,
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
    /// Has touched the block, so the air no longer keeps it straight.
    upset: bool,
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
    /// Has snapped shut at least once.
    closed: bool,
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
    /// From the muzzle to the front of the block.
    pub distance: f64,
    pub slices: Vec<Slice>,
    moving: bool,
}

pub struct World {
    pub content: Content,
    pub air: MaterialId,
    pub blocks: Vec<Block>,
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
            blocks: vec![],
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
            Command::Clear => {
                self.blocks.clear();
                self.projectiles.clear();
                self.events.clear();
                self.steps = 0;
                self.awake = false;
            }
            Command::AddBlock { material, thickness, distance } => {
                let known = material.0 < self.content.materials.len();
                if !known || !thickness.is_finite() || !distance.is_finite() {
                    return self.log(EventKind::Refused, None);
                }
                let count = (thickness.clamp(MIN_THICKNESS, MAX_THICKNESS) / SLICE).round();
                self.blocks.push(Block {
                    material,
                    thickness: count * SLICE,
                    distance: distance.clamp(MIN_DISTANCE, MAX_DISTANCE),
                    slices: vec![Slice::default(); count as usize],
                    moving: false,
                });
            }
            Command::Fire { weapon, block, wobble, at } => {
                let known = weapon.0 < self.content.weapons.len() && block.0 < self.blocks.len();
                let used = self.projectiles.iter().any(|p| p.target == block);
                if !known || used || !wobble.is_finite() || !at.is_finite() {
                    return self.log(EventKind::Refused, None);
                }
                // Triggers are pulled on a whole millisecond, never in the past.
                let wanted = (at.clamp(0.0, MAX_DELAY) / FAR_STEP).round() as u64 * FAR_STEPS;
                let start = wanted.max(self.steps.div_ceil(FAR_STEPS) * FAR_STEPS);
                let (s, c) = sin_cos(self.aim(weapon, self.blocks[block.0].distance));
                let speed = self.content.weapons[weapon.0].muzzle_speed;
                self.projectiles.push(Projectile {
                    ammo: self.content.weapons[weapon.0].ammo,
                    target: block,
                    start,
                    near: false,
                    wobble: wobble.clamp(0.0, MAX_WOBBLE),
                    x: -self.blocks[block.0].distance,
                    y: 0.0,
                    vx: speed * c,
                    vy: speed * s,
                    angle: 0.0,
                    turn_rate: 0.0,
                    flight: Flight::Waiting,
                    inside: false,
                    upset: false,
                    tumbling: false,
                    sideways: false,
                });
                self.awake = true;
                if start == self.steps {
                    self.launch(ProjectileId(self.projectiles.len() - 1));
                }
            }
        }
    }

    fn launch(&mut self, id: ProjectileId) {
        let p = &mut self.projectiles[id.0];
        p.flight = Flight::Flying;
        p.follow_path();
        p.check_near();
        self.log(EventKind::Fired, Some(id));
    }

    /// The upward angle at which the bullet lands on the middle of the block.
    fn aim(&self, weapon: WeaponId, distance: f64) -> f64 {
        let w = &self.content.weapons[weapon.0];
        let (ammo, air) = (&self.content.ammo[w.ammo.0], self.content.materials[self.air.0].density);
        let mut angle = 0.0;
        for _ in 0..12 {
            let (s, c) = sin_cos(angle);
            let (mut x, mut y, mut vx, mut vy) =
                (-distance, 0.0, w.muzzle_speed * c, w.muzzle_speed * s);
            while x + vx * FAR_STEP < 0.0 && vx > 1.0 {
                fly(ammo, air, FAR_STEP, &mut x, &mut y, &mut vx, &mut vy);
            }
            angle -= (y - x / vx * vy) / distance;
        }
        angle
    }

    fn fine(&self) -> bool {
        self.blocks.iter().any(|b| b.moving)
            || self.projectiles.iter().any(|p| p.flight == Flight::Flying && p.near)
    }

    /// How much time the next `step` will cover, in fine steps.
    pub fn next_step(&self) -> u64 {
        if self.fine() { 1 } else { FAR_STEPS - self.steps % FAR_STEPS }
    }

    /// True while a bullet is at a block or a cavity has not closed yet.
    pub fn impact(&self) -> bool {
        self.projectiles.iter().any(|p| p.flight == Flight::Flying && p.near)
            || self.blocks.iter().any(|b| {
                b.moving && b.slices.iter().any(|s| s.area_rate != 0.0 && !s.closed)
            })
    }

    /// Advance by one fixed step: a fine one if something needs it, else a far one.
    pub fn step(&mut self) {
        if !self.awake {
            return;
        }
        self.steps += self.next_step();
        for i in 0..self.projectiles.len() {
            if self.projectiles[i].flight == Flight::Flying && self.projectiles[i].near {
                self.move_projectile(ProjectileId(i));
            }
        }
        for i in 0..self.blocks.len() {
            if self.blocks[i].moving {
                self.move_cavity(BlockId(i));
            }
        }
        if self.steps % FAR_STEPS == 0 {
            self.move_far();
        }
        let busy = |p: &Projectile| matches!(p.flight, Flight::Flying | Flight::Waiting);
        if !self.blocks.iter().any(|b| b.moving) && !self.projectiles.iter().any(busy) {
            self.awake = false;
            self.log(EventKind::BlockSettled, None);
        }
    }

    /// Bullets far from their block, once per millisecond.
    fn move_far(&mut self) {
        for i in 0..self.projectiles.len() {
            let p = &mut self.projectiles[i];
            if p.flight == Flight::Flying && !p.near {
                let ammo = &self.content.ammo[p.ammo.0];
                let air = self.content.materials[self.air.0].density;
                fly(ammo, air, FAR_STEP, &mut p.x, &mut p.y, &mut p.vx, &mut p.vy);
                p.follow_path();
                p.check_near();
            } else if p.flight == Flight::Waiting && p.start <= self.steps {
                self.launch(ProjectileId(i));
            }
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
        let p = &mut self.projectiles[id.0];
        let block = &mut self.blocks[p.target.0];
        let thickness = block.thickness;
        let within = |x: f64, y: f64| x >= 0.0 && x < thickness && y.abs() <= BLOCK_HEIGHT / 2.0;
        let a = &self.content.ammo[p.ammo.0];
        let inside = within(p.x, p.y);
        if !inside {
            let air = self.content.materials[self.air.0].density;
            fly(a, air, STEP, &mut p.x, &mut p.y, &mut p.vx, &mut p.vy);
            if p.upset {
                p.angle += p.turn_rate * STEP;
            } else {
                p.follow_path();
            }
            let past = p.x > thickness || p.upset;
            p.inside = within(p.x, p.y);
            if p.inside {
                p.upset = true;
                self.log(EventKind::EnteredBlock, Some(id));
            } else if past
                && (p.x > thickness + RANGE_END
                    || p.x < -RANGE_END
                    || p.y.abs() > BLOCK_HEIGHT / 2.0 + RANGE_END)
            {
                p.flight = Flight::Gone;
            }
            return;
        }
        let m = &self.content.materials[block.material.0];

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
        }

        p.inside = within(p.x, p.y);
        let left = !p.inside;
        let tumbles = !p.tumbling && tilt.abs() > TUMBLE_ANGLE;
        p.tumbling |= tumbles;
        let turns = !p.sideways && c <= 0.0;
        p.sideways |= turns;

        let n = ((old_x / SLICE) as usize).min(block.slices.len() - 1);
        let cut = (0.5 * (a.diameter * c.abs() + a.length * s_abs)).min(a.length / 2.0);
        let slice = &mut block.slices[n];
        slice.centre = old_y;
        slice.cut = slice.cut.max(cut);
        slice.area = slice.area.max(cut * cut);
        slice.energy += lost;
        slice.closed = false;
        // Energy lost by the bullet throws the gel outwards.
        let k = PI * m.density * m.inertia * 0.25;
        slice.area_rate = (slice.area_rate * slice.area_rate + lost / SLICE / k).sqrt();
        block.moving = true;

        let who = Some(id);
        if tumbles {
            self.log(EventKind::StartedTumbling, who);
        }
        if turns {
            self.log(EventKind::TurnedSideways, who);
        }
        if left && !stopped {
            self.log(EventKind::LeftBlock, who);
        }
        if stopped {
            self.log(EventKind::StoppedInBlock, who);
        }
    }

    fn move_cavity(&mut self, id: BlockId) {
        let block = &mut self.blocks[id.0];
        let m = &self.content.materials[block.material.0];
        let pull = 2.0 * m.spring / (m.density * m.inertia);
        let mut moving = false;
        for s in &mut block.slices {
            if s.area_rate == 0.0 {
                continue;
            }
            s.area_rate -= pull * STEP;
            s.area += s.area_rate * STEP;
            let floor = s.cut * s.cut;
            if s.area <= floor {
                s.area = floor;
                s.closed = true;
                s.area_rate = -s.area_rate * m.bounce;
                // Too weak to open visibly again (under a tenth of a square cm).
                if s.area_rate * s.area_rate < 2.0 * pull * 1e-5 {
                    s.area_rate = 0.0;
                }
            }
            s.widest = s.widest.max(s.area.sqrt());
            moving |= s.area_rate != 0.0;
        }
        block.moving = moving;
    }

    fn log(&mut self, kind: EventKind, who: Option<ProjectileId>) {
        let (block, depth, speed, energy) = match who {
            Some(id) => {
                let p = &self.projectiles[id.0];
                (Some(p.target), p.x, self.speed(id), self.energy(id))
            }
            None => (None, 0.0, 0.0, 0.0),
        };
        self.events.push(Event { kind, block, time: self.time(), depth, speed, energy });
    }

    pub fn event(&self, block: BlockId, kind: EventKind) -> Option<&Event> {
        self.events.iter().find(|e| e.kind == kind && e.block == Some(block))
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
        for s in self.blocks.iter().flat_map(|b| &b.slices) {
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

impl Projectile {
    /// Would the next far step reach the block?
    fn check_near(&mut self) {
        self.near = self.x + self.vx * FAR_STEP * 1.1 >= 0.0;
    }

    /// In flight the spin keeps the point along the path, off by the wobble.
    fn follow_path(&mut self) {
        let v = (self.vx * self.vx + self.vy * self.vy).sqrt();
        self.angle = math::angle_of(self.vy / v, self.vx / v) + self.wobble;
    }
}

/// One step through air: slowed by drag, pulled down by gravity.
fn fly(a: &Ammo, air: f64, dt: f64, x: &mut f64, y: &mut f64, vx: &mut f64, vy: &mut f64) {
    let v = (*vx * *vx + *vy * *vy).sqrt();
    let front = PI * 0.25 * a.diameter * a.diameter;
    let slow = 0.5 * air * v * a.drag_in_air(v) * front / a.mass * dt;
    *vx -= *vx * slow;
    *vy -= *vy * slow + GRAVITY * dt;
    *x += *vx * dt;
    *y += *vy * dt;
}

/// Tilt, and its sine and cosine, measured against the direction of travel.
fn tilt_parts(p: &Projectile, v: f64) -> (f64, f64, f64) {
    let (s, c) = sin_cos(p.angle);
    let (dx, dy) = (p.vx / v, p.vy / v);
    let sin = s * dx - c * dy;
    let cos = c * dx + s * dy;
    (math::angle_of(sin, cos), sin, cos)
}
