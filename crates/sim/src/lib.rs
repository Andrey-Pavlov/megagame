//! The simulation. It decides everything and knows nothing about drawing.
//! World state lives in lists; things refer to each other by ID.

pub mod content;

use content::Content;
use mechanics::{
    cavity::Hole,
    fingerprint::Fingerprint,
    flight::{self, Mover},
    math::{angle_of, sin_cos, PI},
    solid::Body,
};

/// One fixed step: a millionth of a second. A bullet moves under 1 mm per step.
/// This fine step only runs while a bullet is near a block or gel is moving.
pub const STEP: f64 = 1e-6;
/// Bullets far from their block use one step per millisecond: this many fine steps.
pub const FAR_STEPS: u64 = 1000;
const FAR_STEP: f64 = 1e-3;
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
    /// Position and speed; the front of the block is x = 0.
    pub at: Mover,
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
    pub hole: Hole,
    /// Largest radius so far.
    pub widest: f64,
    /// Energy taken from the bullet (joules).
    pub energy: f64,
}

impl Slice {
    pub fn radius(&self) -> f64 {
        self.hole.radius()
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
        self.projectiles[id.0].at.speed()
    }

    /// Energy of moving and of turning end over end.
    pub fn energy(&self, id: ProjectileId) -> f64 {
        let p = &self.projectiles[id.0];
        p.energy(&self.content.ammo[p.ammo.0].body)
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
                let distance = self.blocks[block.0].distance;
                let (s, c) = sin_cos(self.aim(weapon, distance));
                let speed = self.content.weapons[weapon.0].muzzle_speed;
                self.projectiles.push(Projectile {
                    ammo: self.content.weapons[weapon.0].ammo,
                    target: block,
                    start,
                    near: false,
                    wobble: wobble.clamp(0.0, MAX_WOBBLE),
                    at: Mover { x: -distance, y: 0.0, vx: speed * c, vy: speed * s },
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
        let air = self.content.materials[self.air.0].density;
        flight::aim(&self.content.ammo[w.ammo.0].flyer(), air, w.muzzle_speed, distance, FAR_STEP)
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
                b.moving && b.slices.iter().any(|s| s.hole.moving() && !s.hole.closed)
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
                p.at.fly(&ammo.flyer(), air, FAR_STEP);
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
        let inside = within(p.at.x, p.at.y);
        if !inside {
            let air = self.content.materials[self.air.0].density;
            p.at.fly(&a.flyer(), air, STEP);
            if p.upset {
                p.angle += p.turn_rate * STEP;
            } else {
                p.follow_path();
            }
            let past = p.at.x > thickness || p.upset;
            p.inside = within(p.at.x, p.at.y);
            if p.inside {
                p.upset = true;
                self.log(EventKind::EnteredBlock, Some(id));
            } else if past
                && (p.at.x > thickness + RANGE_END
                    || p.at.x < -RANGE_END
                    || p.at.y.abs() > BLOCK_HEIGHT / 2.0 + RANGE_END)
            {
                p.flight = Flight::Gone;
            }
            return;
        }
        let m = &self.content.materials[block.material.0];

        let body = &a.body;
        let before = p.energy(body);
        let (tilt, _, c) = tilt_parts(p, v);
        // The gel pushes on every part of the surface that moves into it. That
        // alone slows, bends and turns the bullet.
        let (sin, cos) = sin_cos(p.angle);
        let (along, across) = (p.at.vx * cos + p.at.vy * sin, p.at.vy * cos - p.at.vx * sin);
        let push = body.push(m.density, m.toughness, along, across, p.turn_rate);
        p.at.vx += (push.along * cos - push.across * sin) / body.mass * STEP;
        p.at.vy += (push.along * sin + push.across * cos) / body.mass * STEP;
        p.turn_rate += push.torque / body.turn_inertia * STEP;
        p.angle += p.turn_rate * STEP;

        let (old_x, old_y) = (p.at.x, p.at.y);
        p.at.x += p.at.vx * STEP;
        p.at.y += p.at.vy * STEP;

        let lost = (before - p.energy(body)).max(0.0);
        let after = p.at.speed();
        let stopped = after < STOP_SPEED;
        if stopped {
            p.at.vx = 0.0;
            p.at.vy = 0.0;
            p.turn_rate = 0.0;
            p.flight = Flight::Stopped;
        }

        p.inside = within(p.at.x, p.at.y);
        let left = !p.inside;
        let tumbles = !p.tumbling && tilt.abs() > TUMBLE_ANGLE;
        p.tumbling |= tumbles;
        let turns = !p.sideways && c <= 0.0;
        p.sideways |= turns;

        let n = ((old_x / SLICE) as usize).min(block.slices.len() - 1);
        // Half the height of the bullet as seen from the front.
        let cut = body.radius * c.abs() + body.length / 2.0 * (1.0 - c * c).max(0.0).sqrt();
        let cut = cut.min(body.length / 2.0);
        let slice = &mut block.slices[n];
        slice.centre = old_y;
        slice.cut = slice.cut.max(cut);
        slice.energy += lost;
        slice.hole.hit(&m.soft(), lost / SLICE, slice.cut);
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
        let soft = self.content.materials[block.material.0].soft();
        let mut moving = false;
        for s in &mut block.slices {
            if !s.hole.moving() {
                continue;
            }
            s.hole.step(&soft, s.cut, STEP);
            s.widest = s.widest.max(s.radius());
            moving |= s.hole.moving();
        }
        block.moving = moving;
    }

    fn log(&mut self, kind: EventKind, who: Option<ProjectileId>) {
        let (block, depth, speed, energy) = match who {
            Some(id) => {
                let p = &self.projectiles[id.0];
                (Some(p.target), p.at.x, self.speed(id), self.energy(id))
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
        let mut f = Fingerprint::default();
        f.add(&[self.steps as f64]);
        for p in &self.projectiles {
            f.add(&[p.at.x, p.at.y, p.at.vx, p.at.vy, p.angle, p.turn_rate]);
        }
        for s in self.blocks.iter().flat_map(|b| &b.slices) {
            f.add(&[s.centre, s.cut, s.hole.area, s.hole.rate, s.widest, s.energy]);
        }
        for e in &self.events {
            f.add(&[e.kind as u8 as f64, e.time, e.depth, e.speed, e.energy]);
        }
        f.number()
    }
}

impl Projectile {
    fn energy(&self, body: &Body) -> f64 {
        0.5 * body.mass * self.at.speed() * self.at.speed()
            + 0.5 * body.turn_inertia * self.turn_rate * self.turn_rate
    }

    /// Would the next far step reach the block?
    fn check_near(&mut self) {
        self.near = self.at.x + self.at.vx * FAR_STEP * 1.1 >= 0.0;
    }

    /// In flight the spin keeps the point along the path, off by the wobble.
    fn follow_path(&mut self) {
        let v = self.at.speed();
        self.angle = angle_of(self.at.vy / v, self.at.vx / v) + self.wobble;
    }
}

/// Tilt, and its sine and cosine, measured against the direction of travel.
fn tilt_parts(p: &Projectile, v: f64) -> (f64, f64, f64) {
    let (s, c) = sin_cos(p.angle);
    let (dx, dy) = (p.at.vx / v, p.at.vy / v);
    let sin = s * dx - c * dy;
    let cos = c * dx + s * dy;
    (angle_of(sin, cos), sin, cos)
}
