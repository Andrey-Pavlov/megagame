//! The rules of the street: walking, shooting, bullets through solids, leaks and
//! heat. Everything a bullet does follows from its shape, its speed and the
//! materials in its way.

use crate::scene::{BulletId, Scene, SolidId, StuffId, TankId};
use mechanics::{
    chance::Chance, datafile::read, fingerprint::Fingerprint, flight,
    math::{sin_cos, PI}, pierce, recoil::{Hold, Recoil},
    space::{v3, V3, ZERO}, tumble::Tumbler, walker::{Legs, Walker},
};
use sim::content::{Ammo, Content};

/// Time runs in whole microseconds. A flying bullet moves every 10, a bullet in
/// or near something solid every 1, people and rifles every 1000.
pub const FLY: u64 = 10;
pub const TICK: u64 = 1000;
const LIQUID_TICK: u64 = 20_000;
const FINE: f64 = 1e-6;
const FEET_TICK: u64 = 5_000;

const LEGS: Legs = Legs { grip: 18.0, jump: 3.0 };
const BODY_RADIUS: f64 = 0.28;
/// Slower than this inside a solid, a bullet is stuck.
const STUCK: f64 = 4.0;
const TOO_FAR: f64 = 450.0;
const LONGEST_FLIGHT: u64 = 3_000_000;
/// A bullet has left a solid once it went this far without touching it. Tiny
/// gaps inside a damaged brick do not count.
const LEFT_BEHIND: f64 = 0.002;
/// A tunnel is cut again after this much further way.
const CUT_EVERY: f64 = 0.04;
/// A brittle block that lost this share of itself falls out of the wall.
const FALLS_OUT: f64 = 0.55;
/// Half-sizes of a crater compared to its depth: brittle cones open wide.
const CONE: f64 = 1.25;
/// Bits of brick smaller than this fall to dust (a cube of 2 mm).
const CRUMBS: f64 = 8e-9;
const OLD_BULLETS: usize = 60;
/// No spray stays together further than this.
const SPRAY: f64 = 9.0;
const PUDDLE_DEPTH: f64 = 0.003;

/// Boiling away one kilogram of liquid takes this many joules (water).
const BOIL: f64 = 2.26e6;
const PIPES_HEAT: f64 = 4500.0;
const ENGINE_HEAT: f64 = 69_000.0;
const IDLE_POWER: f64 = 9000.0;

#[derive(Clone, Copy, Debug)]
pub enum Command {
    /// Forward and sideways, from -1 to 1.
    Move { ahead: f64, side: f64 },
    Look { yaw: f64, pitch: f64 },
    Stance { sprint: bool, crouch: bool, aim: bool },
    Jump,
    Trigger(bool),
    Automatic(bool),
    /// Metres from the car.
    Teleport(f64),
}

pub struct Rifle {
    pub ammo: usize,
    pub muzzle_speed: f64,
    pub hold: Hold,
    cycle: u64,
    gas_push: f64,
    bolt_push: f64,
    bolt_back: u64,
    scatter: f64,
    speed_scatter: f64,
    /// Upward angle of the barrel above the line of sight.
    pub rise: f64,
}

pub struct Player {
    pub body: Walker,
    pub yaw: f64,
    pub pitch: f64,
    pub ahead: f64,
    pub side: f64,
    pub sprint: bool,
    pub crouch: bool,
    pub aim: bool,
    /// 0 standing, 1 crouched.
    pub low: f64,
    jump: bool,
    trigger: bool,
    pub automatic: bool,
    fresh: bool,
    ready_at: u64,
    pub recoil: Recoil,
    kicks: Vec<(u64, f64)>,
}

/// Where the camera and the rifle are.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub camera: V3,
    pub look: V3,
    pub shoulder: V3,
    pub muzzle: V3,
    pub barrel: V3,
    /// Distance from the muzzle to what the player looks at.
    pub reach: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    Flying,
    Stuck,
    Gone,
}

struct Contact {
    solid: SolidId,
    entry: V3,
    last: V3,
    cut_to: V3,
    energy: f64,
    facing: V3,
    front_done: bool,
    seen: bool,
    /// Way travelled since it last touched this solid.
    away: f64,
}

pub struct Bullet {
    pub t: Tumbler,
    pub fate: Fate,
    pub born: u64,
    /// It has touched something, so spin no longer holds it straight.
    pub upset: bool,
    pub start: V3,
    contacts: Vec<Contact>,
    /// Where it has been, and how fast it was there.
    pub trail: Vec<(V3, f64)>,
}

/// One solid that one bullet went into: for the debug lines.
#[derive(Clone, Debug)]
pub struct Hit {
    pub bullet: BulletId,
    pub solid: SolidId,
    pub entry: V3,
    pub exit: V3,
    /// Which way the surface faces that was hit.
    pub facing: V3,
    pub before: f64,
    pub after: f64,
    pub stuck: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Happening {
    Shot,
    /// Material flew off here, in this direction. Size: cubic centimetres.
    Chips,
    /// A whole block or pane came down.
    Broke,
    Ground,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub what: Happening,
    pub at: V3,
    pub way: V3,
    pub size: f64,
    pub stuff: StuffId,
    pub solid: Option<SolidId>,
}

pub struct Leak {
    pub tank: TankId,
    pub hole: usize,
    pub at: V3,
    pub way: V3,
    /// How far it can spray before something is in the way.
    pub free: f64,
}

pub struct Puddle {
    pub liquid: StuffId,
    pub at: V3,
    pub volume: f64,
}

impl Puddle {
    pub fn radius(&self) -> f64 {
        (self.volume / (PI * PUDDLE_DEPTH)).sqrt()
    }
}

pub struct Engine {
    pub running: bool,
    pub heat: f64,
    pub pipes: f64,
    /// Kilograms per second.
    pub steam: f64,
    pub smoke: f64,
}

pub struct World {
    pub scene: Scene,
    pub rifle: Rifle,
    pub ammo: Vec<Ammo>,
    pub player: Player,
    pub bullets: Vec<Bullet>,
    live: Vec<usize>,
    pub hits: Vec<Hit>,
    pub events: Vec<Event>,
    pub leaks: Vec<Leak>,
    pub puddles: Vec<Puddle>,
    pub engine: Engine,
    /// Solids whose shape changed since the screen last looked.
    pub changed: Vec<SolidId>,
    /// Microseconds.
    pub time: u64,
    air: f64,
    soil: StuffId,
}

fn read_rifle(holds: &str, content: &Content) -> Result<Rifle, String> {
    let id = content.weapon_id("ak-103")?;
    let w = &content.weapons[id.0];
    let all = read(holds)?;
    let e = all.iter().find(|e| e.name == "ak-103").ok_or("holds has no [ak-103]")?;
    let ammo = &content.ammo[w.ammo.0];
    let air = content.materials[content.material_id("air")?.0].density;
    let bolt = e.number("bolt_mass")? * e.number("bolt_speed")?;
    let gas = e.number("gas_mass")? * e.number("gas_speed")? * (1.0 - e.number("brake")?.min(1.0));
    Ok(Rifle {
        ammo: w.ammo.0,
        muzzle_speed: w.muzzle_speed,
        hold: Hold {
            mass: e.above_zero("mass")? + e.number("arms_mass")?,
            inertia: e.above_zero("turning_weight")?,
            above: e.number("above")?,
            beside: e.number("beside")?,
            arms: 11.0,
            body: 3.5,
            body_inertia: 6.0,
        },
        cycle: (60e6 / e.above_zero("rounds_per_minute")? / TICK as f64).round() as u64 * TICK,
        gas_push: gas,
        bolt_push: bolt,
        bolt_back: (e.number("bolt_back")? * 1e6 / TICK as f64).round() as u64 * TICK,
        scatter: e.number("scatter")?,
        speed_scatter: e.number("speed_scatter")?,
        rise: flight::aim(&ammo.flyer(), air, w.muzzle_speed, e.above_zero("sights")?, 1e-4),
    })
}

impl World {
    pub fn new(materials: &str, ammo: &str, weapons: &str, holds: &str, car: &str, house: &str) -> Result<World, String> {
        let content = Content::load(materials, ammo, weapons)?;
        let rifle = read_rifle(holds, &content)?;
        let scene = crate::build::street(materials, car, house)?;
        let mut w = World {
            air: content.materials[content.material_id("air")?.0].density,
            soil: scene.stuff_id("soil")?,
            scene,
            rifle,
            ammo: content.ammo,
            player: Player {
                body: Walker { grounded: true, ..Default::default() },
                yaw: 0.0, pitch: 0.0, ahead: 0.0, side: 0.0,
                sprint: false, crouch: false, aim: false, low: 0.0, jump: false,
                trigger: false, automatic: true, fresh: false, ready_at: 0,
                recoil: Recoil::default(), kicks: vec![],
            },
            bullets: vec![],
            live: vec![],
            hits: vec![],
            events: vec![],
            leaks: vec![],
            puddles: vec![],
            engine: Engine { running: true, heat: 90.0, pipes: 380.0, steam: 0.0, smoke: 0.0 },
            changed: vec![],
            time: 0,
        };
        w.command(Command::Teleport(12.0));
        Ok(w)
    }

    pub fn command(&mut self, c: Command) {
        let p = &mut self.player;
        let ok = |v: f64| if v.is_finite() { v } else { 0.0 };
        match c {
            Command::Move { ahead, side } => {
                p.ahead = ok(ahead).clamp(-1.0, 1.0);
                p.side = ok(side).clamp(-1.0, 1.0);
            }
            Command::Look { yaw, pitch } => {
                p.yaw = ok(yaw).clamp(-1e4, 1e4);
                p.pitch = ok(pitch).clamp(-1.4, 1.4);
            }
            Command::Stance { sprint, crouch, aim } => (p.sprint, p.crouch, p.aim) = (sprint, crouch, aim),
            Command::Jump => p.jump = true,
            Command::Trigger(on) => {
                p.fresh |= on && !p.trigger;
                p.trigger = on;
            }
            Command::Automatic(on) => p.automatic = on,
            Command::Teleport(d) => {
                p.body = Walker { feet: v3(0.0, 0.0, ok(d).clamp(3.0, 400.0)), speed: ZERO, grounded: true };
                (p.yaw, p.pitch) = (0.0, 0.0);
                // From far away, look at the car and not over it.
                p.pitch = -0.04 * (12.0 / d.max(12.0));
            }
        }
    }

    /// True while a bullet is in the air or in something.
    pub fn shooting(&self) -> bool {
        !self.live.is_empty()
    }

    /// A bullet is close to the shooter or to something it can hit.
    pub fn close(&self) -> bool {
        self.live.iter().any(|&i| {
            let b = &self.bullets[i];
            (b.t.at - b.start).length() < 4.0 || self.scene.covers(b.t.at + b.t.speed * 0.004) || self.scene.covers(b.t.at)
        })
    }

    pub fn next_step(&self) -> u64 {
        if self.live.is_empty() { TICK - self.time % TICK } else { FLY }
    }

    pub fn step(&mut self) {
        self.time += self.next_step();
        let mut near = vec![];
        for n in 0..self.live.len() {
            self.move_bullet(BulletId(self.live[n]), &mut near);
        }
        self.live.retain(|&i| self.bullets[i].fate == Fate::Flying);
        if self.time % TICK == 0 {
            self.move_player();
            if self.time % LIQUID_TICK == 0 {
                self.move_liquids(LIQUID_TICK as f64 * 1e-6);
            }
        }
    }

    // ---- the person and the rifle ----

    pub fn view(&self) -> View {
        let p = &self.player;
        let (up, side) = p.recoil.body();
        let way = |yaw: f64, pitch: f64| {
            let ((sy, cy), (sp, cp)) = (sin_cos(yaw), sin_cos(pitch));
            v3(-sy * cp, sp, -cy * cp)
        };
        let look = way(p.yaw - side * 0.5, p.pitch + up * 0.5);
        let (sy, cy) = sin_cos(p.yaw);
        let right = v3(cy, 0.0, -sy);
        let height = 1.0 - 0.32 * p.low;
        let neck = p.body.feet + v3(0.0, 1.62 * height, 0.0);
        let (aside, back, lift) = if p.aim { (0.48, 0.62, 0.08) } else { (0.55, 2.5, 0.2) };
        let camera = neck + right * aside + v3(0.0, lift, 0.0) - look * back;
        // The player aims with steady eyes; the kick itself comes on top below.
        let steady = way(p.yaw, p.pitch);
        // What the player looks at, but nothing behind or beside the rifle.
        let skip = back + 1.4;
        let far = self.scene.look(camera + steady * skip, steady, 400.0).map_or(400.0, |l| l.0);
        let ground = if steady.y < -1e-4 { (camera.y / -steady.y - skip).max(0.0) } else { 400.0 };
        let target = camera + steady * (skip + far.min(ground));

        let shoulder = p.body.feet + v3(0.0, 1.43 * height, 0.0) + right * 0.17;
        let (up, side, back) = p.recoil.tool();
        let (sway_up, sway_side) = self.sway();
        let line = (target - shoulder).unit();
        let level = line.cross(v3(0.0, 1.0, 0.0)).unit();
        let above = level.cross(line);
        let barrel = (line + above * (self.rifle.rise + up + sway_up) + level * (side + sway_side)).unit();
        let muzzle = shoulder + barrel * (0.86 - back);
        View { camera, look, shoulder, muzzle, barrel, reach: (target - muzzle).length() }
    }

    /// Nobody holds a rifle perfectly still: breathing and small tremors.
    fn sway(&self) -> (f64, f64) {
        let p = &self.player;
        let t = self.time as f64 * 1e-6;
        let s = |rate: f64, shift: f64| sin_cos(2.0 * PI * rate * t + shift).0;
        let pace = p.body.speed.length();
        let size = 0.0011 * (1.0 + 1.6 * pace) * if p.aim { 0.45 } else { 1.0 } * (1.0 - 0.4 * p.low);
        (size * (s(0.27, 0.0) + 0.45 * s(1.13, 1.0) + 0.2 * s(3.1, 2.0)),
         size * (0.7 * s(0.19, 2.0) + 0.45 * s(0.91, 0.5) + 0.2 * s(2.7, 4.0)))
    }

    fn move_player(&mut self) {
        let dt = TICK as f64 * 1e-6;
        let p = &mut self.player;
        let (sy, cy) = sin_cos(p.yaw);
        let wish = v3(-sy, 0.0, -cy) * p.ahead + v3(cy, 0.0, -sy) * p.side;
        let l = wish.length();
        let pace = if p.crouch || p.aim { 1.6 } else if p.sprint { 6.2 } else { 3.4 };
        let wish = if l > 1.0 { wish * (pace / l) } else { wish * pace };
        p.body.step(&LEGS, wish, std::mem::take(&mut p.jump), dt);
        p.low = if p.crouch { (p.low + 5.0 * dt).min(1.0) } else { (p.low - 5.0 * dt).max(0.0) };
        if self.time % FEET_TICK == 0 {
            let feet = p.body.feet;
            let top = 1.75 - 0.5 * p.low;
            let mut near = vec![];
            for y in [0.35, 0.8, 1.3, 1.7] {
                let c = feet + v3(0.0, y, 0.0);
                for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    self.scene.near(c, c + v3(x, 0.0, z) * BODY_RADIUS, 0.05, &mut near);
                    for id in &near {
                        let (l, h) = self.scene.bounds(*id);
                        if h.y > feet.y + 0.3 && l.y < feet.y + top && self.scene.solids[id.0].liquid_of.is_none() {
                            p.body.keep_out(l, h, BODY_RADIUS);
                        }
                    }
                }
            }
        }
        // Recoil: every push that is due, then the arms and the body answer.
        let firm = 1.0 + 0.25 * p.low + if p.aim { 0.1 } else { 0.0 };
        let now = self.time;
        for k in p.kicks.iter().filter(|k| k.0 <= now) {
            p.recoil.kick(&self.rifle.hold, k.1);
        }
        p.kicks.retain(|k| k.0 > now);
        p.recoil.step(&self.rifle.hold, firm, dt);
        let wants = if p.automatic { p.trigger || p.fresh } else { p.fresh };
        if wants && now >= p.ready_at {
            p.fresh = false;
            p.ready_at = now + self.rifle.cycle;
            self.fire();
        }
    }

    fn fire(&mut self) {
        let v = self.view();
        let r = &self.rifle;
        let mut luck = Chance::new(self.bullets.len() as u64 + 1);
        let side = mechanics::space::side(v.barrel);
        let up = side.cross(v.barrel);
        let way = (v.barrel + side * (r.scatter * luck.bell()) + up * (r.scatter * luck.bell())).unit();
        let speed = r.muzzle_speed + r.speed_scatter * luck.bell();
        let body = &self.ammo[r.ammo].body;
        // A real bullet never leaves perfectly straight: up to about a degree.
        let (s, c) = sin_cos(2.0 * PI * luck.next());
        let axis = (way + (side * s + up * c) * (0.004 + 0.012 * luck.next())).unit();
        let push = body.mass * speed + r.gas_push;
        // The gas throws the bolt back; it hits the rear, then slams shut.
        let now = self.time;
        let shut = r.cycle - 15 * TICK;
        self.player.kicks.push((now, push - r.bolt_push));
        self.player.kicks.push((now + r.bolt_back, r.bolt_push * 1.5));
        self.player.kicks.push((now + shut, -r.bolt_push * 0.5));
        self.events.push(Event { what: Happening::Shot, at: v.muzzle, way, size: 0.0, stuff: self.soil, solid: None });
        self.live.push(self.bullets.len());
        self.bullets.push(Bullet {
            t: Tumbler { at: v.muzzle, speed: way * speed, axis, turn: ZERO },
            fate: Fate::Flying,
            born: now,
            upset: false,
            start: v.muzzle,
            contacts: vec![],
            trail: vec![(v.muzzle, speed)],
        });
        // Forget the paths of old bullets.
        if self.bullets.len() > OLD_BULLETS {
            let old = self.bullets.len() - 1 - OLD_BULLETS;
            if self.bullets[old].fate != Fate::Flying {
                self.bullets[old].trail = vec![];
            }
        }
    }

    // ---- bullets ----

    fn move_bullet(&mut self, id: BulletId, near: &mut Vec<SolidId>) {
        let dt = FLY as f64 * 1e-6;
        let ammo = &self.ammo[self.rifle.ammo];
        let b = &mut self.bullets[id.0];
        let way = b.t.speed * dt;
        self.scene.near(b.t.at - way.unit() * 0.014, b.t.at + way + way.unit() * 0.014, 0.015, near);
        if near.is_empty() && b.contacts.is_empty() {
            if b.upset {
                b.t.push(&ammo.body, self.air, 0.0, 1.0, dt);
                b.t.drift(dt);
            } else {
                b.t.fly_straight(&ammo.flyer(), self.air, dt);
            }
        } else {
            for _ in 0..FLY {
                self.bullet_in_solids(id, near);
                if self.bullets[id.0].fate != Fate::Flying {
                    break;
                }
            }
        }
        let b = &mut self.bullets[id.0];
        if self.time % TICK == 0 && b.fate == Fate::Flying {
            b.trail.push((b.t.at, b.t.speed.length()));
        }
        if b.t.at.y < 0.0 && b.fate == Fate::Flying {
            self.hit_ground(id);
        }
        let b = &mut self.bullets[id.0];
        let far = b.t.at.x.abs().max(b.t.at.z.abs()).max(b.t.at.y);
        if b.fate == Fate::Flying && (far > TOO_FAR || self.time - b.born > LONGEST_FLIGHT) {
            b.trail.push((b.t.at, b.t.speed.length()));
            b.fate = Fate::Gone;
        }
    }

    fn hit_ground(&mut self, id: BulletId) {
        let b = &mut self.bullets[id.0];
        let speed = b.t.speed.length();
        let energy = b.t.energy(&self.ammo[self.rifle.ammo].body);
        b.t.at.y = 0.0;
        b.trail.push((b.t.at, speed));
        b.fate = Fate::Stuck;
        for i in 0..b.contacts.len() {
            b.contacts[i].seen = false;
        }
        // The soil gives way until the energy is used up.
        let size = energy / self.scene.stuff[self.soil.0].toughness * 1e6;
        self.events.push(Event {
            what: Happening::Ground, at: b.t.at, way: v3(0.0, 1.0, 0.0), size, stuff: self.soil, solid: None,
        });
        self.close_contacts(id);
    }

    /// One microsecond near or in something solid.
    fn bullet_in_solids(&mut self, id: BulletId, near: &[SolidId]) {
        let body = &self.ammo[self.rifle.ammo].body;
        let b = &mut self.bullets[id.0];
        let way = b.t.speed.unit();
        let c = b.t.axis.dot(way).abs();
        // The foremost point of the bullet, along the way it goes.
        let front = body.length * 0.5 * c + body.radius * (1.0 - c * c).max(0.0).sqrt();
        let lead = b.t.at + way * front;
        let next = lead + b.t.speed * FINE;
        let (mut stopped, mut touched) = (false, false);
        for &solid in near {
            let s = &self.scene.solids[solid.0];
            let share = pierce::share(self.scene.pieces(solid), lead - s.at, next - s.at);
            if share <= 0.0 {
                continue;
            }
            let m = self.scene.stuff_of(solid);
            if let Some(t) = s.liquid_of {
                if lead.y > self.scene.vessels[t.0].tank.level {
                    continue;
                }
            } else if let Some(k) = b.contacts.iter_mut().find(|k| k.solid == solid) {
                k.seen = true;
                k.last = next;
            } else {
                let energy = b.t.energy(body);
                b.trail.push((lead, b.t.speed.length()));
                let facing = pierce::facing(self.scene.pieces(solid), lead - s.at, way);
                b.contacts.push(Contact {
                    solid, facing, entry: lead, last: next, cut_to: lead, energy, front_done: false, seen: true, away: 0.0,
                });
            }
            touched = true;
            b.upset = true;
            stopped |= b.t.push(body, m.density, m.toughness, share, FINE);
            stopped |= m.toughness > 0.0 && b.t.speed.length() < STUCK;
        }
        if !touched {
            if b.upset {
                b.t.push(body, self.air, 0.0, 1.0, FINE);
                b.t.drift(FINE);
            } else {
                b.t.fly_straight(&self.ammo[self.rifle.ammo].flyer(), self.air, FINE);
            }
        } else if !stopped {
            b.t.drift(FINE);
        }
        if stopped {
            b.fate = Fate::Stuck;
            b.trail.push((b.t.at, 0.0));
        }
        if !b.contacts.is_empty() {
            self.close_contacts(id);
        }
    }

    /// Cut the holes behind the bullet, and finish solids that it has left.
    fn close_contacts(&mut self, id: BulletId) {
        let mut i = 0;
        while i < self.bullets[id.0].contacts.len() {
            let b = &mut self.bullets[id.0];
            let stuck = b.fate == Fate::Stuck;
            let k = &mut b.contacts[i];
            let seen = std::mem::take(&mut k.seen);
            k.away = if seen { 0.0 } else { k.away + b.t.speed.length() * FINE };
            let left = k.away > LEFT_BEHIND || (stuck && !seen);
            let done = left || stuck;
            if done || (k.last - k.cut_to).length() > CUT_EVERY {
                self.bore(id, i, done, left);
            }
            if done {
                self.bullets[id.0].contacts.remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn bore(&mut self, id: BulletId, n: usize, done: bool, left: bool) {
        let body = &self.ammo[self.rifle.ammo].body;
        let b = &mut self.bullets[id.0];
        let (wide, narrow, along) = b.t.opening(body);
        let after = b.t.energy(body);
        let k = &mut b.contacts[n];
        let solid = k.solid;
        let (from, to, entry, before, facing) = (k.cut_to, k.last, k.entry, k.energy, k.facing);
        let first = !std::mem::replace(&mut k.front_done, true);
        k.cut_to = to;
        let deep = (to - entry).length();
        if deep <= 0.0 {
            return;
        }
        let way = (to - entry).unit();
        let o = self.scene.solids[solid.0].at;
        let m = self.scene.stuff_of(solid).clone();
        let stuff = self.scene.forms[self.scene.solids[solid.0].form.0].stuff;
        let force = (before - after).max(0.0) / deep;
        let mut luck = Chance::new((id.0 as u64) << 24 ^ (solid.0 as u64) << 4 ^ first as u64);

        // The tunnel reaches past the surface, so slanted surfaces open fully.
        let start = from - way * if first { 0.012 } else { 0.0005 };
        // But not into more of the same solid behind a crack.
        let clear = left && pierce::share(self.scene.pieces(solid), to + way * 0.001 - o, to + way * 0.012 - o) == 0.0;
        let end = if clear { to + way * 0.012 } else { to };
        let mut tools = vec![pierce::tunnel(start - o, end - o, wide, narrow, along, 8)];
        let mut craters = vec![];
        if m.tension > 0.0 {
            let depth = |share: f64| pierce::breakout_depth(force * share, m.tension).min(deep * 0.8);
            if first {
                craters.push((entry, -way, depth(m.front)));
            }
            if clear {
                craters.push((to, way, depth(1.0)));
            }
        }
        for (mouth, out, d) in &craters {
            if *d > 0.001 {
                tools.push(pierce::crater(*mouth - o, *out, *d, *d * CONE, 7, &mut luck));
            }
        }
        let form = self.scene.solids[solid.0].form;
        let mut pieces = match self.scene.solids[solid.0].own.take() {
            Some(p) => p,
            None => self.scene.forms[form.0].pieces.clone(),
        };
        // Brittle materials crumble at the edges, metal does not.
        let dust = if m.tension > 0.0 { CRUMBS } else { pierce::DUST };
        let gone: f64 = tools.iter().filter_map(|t| pierce::cut(&mut pieces, t, dust)).sum();
        self.scene.solids[solid.0].own = Some(pieces);
        if !self.changed.contains(&solid) {
            self.changed.push(solid);
        }
        let mut say = |what, at, way, size| {
            self.events.push(Event { what, at, way, size, stuff, solid: Some(solid) });
        };
        if gone > 0.0 {
            if first {
                say(Happening::Chips, entry, -way, gone * 0.4e6);
            }
            if left {
                say(Happening::Chips, to, way, gone * 0.6e6);
            }
        }
        if m.tension > 0.0 && (m.shatters || self.scene.left(solid) < FALLS_OUT) {
            let (l, h) = self.scene.bounds(solid);
            let volume = self.scene.forms[form.0].volume * 1e6;
            say(Happening::Broke, (l + h) * 0.5, way, volume);
            self.scene.solids[solid.0].gone = true;
        }
        if !done {
            return;
        }
        self.hits.push(Hit { bullet: id, solid, entry, exit: to, facing, before, after, stuck: !left });
        if left {
            let b = &mut self.bullets[id.0];
            b.trail.push((to, b.t.speed.length()));
            if let Some(t) = self.scene.solids[solid.0].wall_of {
                let v = &mut self.scene.vessels[t.0];
                let at = (entry + to) * 0.5;
                let (l, h) = (v.tank.floor, v.tank.ceiling);
                if at.y > l && at.y < h {
                    let out = if (at - v.middle).dot(way) > 0.0 { way } else { -way };
                    self.leaks.push(Leak { tank: t, hole: v.tank.holes.len(), at, way: out, free: SPRAY });
                    v.tank.pierce(at.y, PI * wide * narrow);
                }
            }
        }
    }

    // ---- liquids and heat ----

    /// Speed of the stream at a leak in m/s, and flow in cubic metres per second.
    pub fn stream(&self, l: &Leak) -> (f64, f64) {
        let h = &self.scene.vessels[l.tank.0].tank.holes[l.hole];
        (h.speed, h.flow)
    }

    fn move_liquids(&mut self, dt: f64) {
        let e = &mut self.engine;
        (e.steam, e.smoke) = (0.0, 0.0);
        for v in &mut self.scene.vessels {
            v.tank.step(dt);
        }
        // Holes can open or lose their way, so look again every second.
        if self.time % 1_000_000 < LIQUID_TICK || self.leaks.iter().any(|l| l.free == SPRAY) {
            for l in &mut self.leaks {
                let seen = self.scene.look(l.at + l.way * 0.012, l.way, SPRAY);
                l.free = seen.map_or(SPRAY - 0.01, |s| s.0 + 0.012);
            }
        }
        let e = &mut self.engine;
        let mut wet = vec![];
        for l in &self.leaks {
            let v = &self.scene.vessels[l.tank.0];
            let h = &v.tank.holes[l.hole];
            if h.flow <= 0.0 {
                continue;
            }
            // Part of it lands on the hot exhaust pipes and boils away as long
            // as the pipes are hot enough.
            let landed = h.flow * v.splash * v.tank.density;
            let oily = self.scene.stuff[v.liquid.0].name == "oil";
            if landed > 0.0 && e.pipes > 110.0 {
                let boiled = landed.min((e.pipes - 105.0) * 60.0 / BOIL);
                e.pipes -= boiled * BOIL * dt / PIPES_HEAT;
                if oily { e.smoke += boiled } else { e.steam += boiled }
            }
            // The rest falls in an arc to the ground.
            let out = l.way * h.speed;
            let fall = (out.y + (out.y * out.y + 2.0 * flight::GRAVITY * l.at.y).sqrt()) / flight::GRAVITY;
            // Sprays break up in the air and do not go further than this.
            let reach = v3(out.x, 0.0, out.z) * fall;
            let reach = reach * (1.0 / (1.0 + 0.45 * reach.length()));
            let reach = if l.free < 2.0 { v3(l.way.x, 0.0, l.way.z) * l.free } else { reach };
            wet.push((v.liquid, v3(l.at.x + reach.x, 0.0, l.at.z + reach.z), h.flow * dt * (1.0 - v.splash)));
        }
        for (liquid, at, volume) in wet {
            let same = |p: &&mut Puddle| p.liquid == liquid && (p.at - at).length() < 0.35 + 0.5 * p.radius();
            match self.puddles.iter_mut().find(same) {
                Some(p) => p.volume += volume,
                None => self.puddles.push(Puddle { liquid, at, volume }),
            }
        }
        // The engine idles. Without coolant or oil nothing takes its heat away.
        let filled = |name: &str| {
            self.scene.vessels.iter().find(|v| v.name == name)
                .map_or(1.0, |v| v.tank.volume() / ((v.tank.ceiling - v.tank.floor) * v.tank.area))
        };
        let (cooling, oil) = (filled("cooling"), filled("oil"));
        let made = if !e.running { 0.0 } else if oil < 0.1 { 3.0 * IDLE_POWER } else { IDLE_POWER };
        let taken = if cooling > 0.6 { 700.0 } else { 25.0 } * (e.heat - 77.0).max(0.0);
        e.heat += (made - taken) * dt / ENGINE_HEAT;
        let steady = if e.running { 380.0 } else { 20.0 };
        e.pipes += (steady - e.pipes) * dt / 40.0;
        // Oil on an overheated engine burns off.
        e.smoke += 2e-5 * (e.heat - 120.0).max(0.0);
        if e.heat > 170.0 {
            e.running = false;
        }
    }

    /// One number for the whole state. Equal runs give equal numbers.
    pub fn fingerprint(&self) -> u64 {
        let mut f = Fingerprint::default();
        f.add(&[self.time as f64, self.engine.heat, self.engine.pipes]);
        f.add(&self.player.body.feet.array());
        for b in &self.bullets {
            f.add(&b.t.at.array());
            f.add(&b.t.speed.array());
        }
        for h in &self.hits {
            f.add(&[h.solid.0 as f64, h.before, h.after]);
        }
        for v in &self.scene.vessels {
            f.add(&[v.tank.level, v.tank.pressure]);
        }
        for i in 0..self.scene.solids.len() {
            if self.scene.solids[i].own.is_some() {
                f.add(&[i as f64, self.scene.left(SolidId(i))]);
            }
        }
        f.number()
    }
}
