//! The rules of the street: walking, shooting, bullets through solids, leaks and
//! heat. Everything a bullet does follows from its shape, its speed and the
//! materials in its way.

use crate::arms::{Beam, Fuse, Grenade, BEAM_TICK};
use crate::fall::Blow;
use crate::scene::{BulletId, FormId, RoundId, Scene, SolidId, StuffId, TankId};
use mechanics::{
    chance::Chance, datafile::{read, Entry}, dent::{self, Dent}, fingerprint::Fingerprint, flight::{self, Flyer}, flood::Flood, loose::{Loose, BIG},
    math::{sin_cos, PI}, pierce, recoil::{Hold, Recoil}, solid::Body,
    space::{v3, V3, ZERO}, tumble::Tumbler, walker::Walker,
};
use sim::content::Content;
use std::time::Instant;

/// Time runs in whole microseconds. A flying bullet moves every 10, a fast bullet
/// in or near something solid every 1, people and rifles every 1000.
pub const FLY: u64 = 10;
pub const TICK: u64 = 1000;
/// Share of its strength that the thinnest metal sheet puts up against a bullet.
const THIN: f64 = 0.2;
/// From this many pieces on, holes get simpler shapes.
const FULL: usize = 90;
const LIQUID_TICK: u64 = 20_000;
pub(crate) const CLOTH_LATER: u64 = 11_000;
const FLOOD_TICK: u64 = 60_000;
/// What can lie on the ground, and how thick it is (square metres per second).
pub const BLOOD: usize = 3;
pub const SPILLS: [(&str, f64); 4] = [("petrol", 0.6e-6), ("coolant", 2.5e-6), ("oil", 1.0e-4), ("blood", 4.0e-6)];
pub(crate) const FEET_TICK: u64 = 4 * TICK;
/// Loose things move this often.
const FALL_TICK: u64 = 4_000;
/// The list of loose things near a bullet is made afresh this often.
/// Free flight takes this many steps at once.
const LEAP: u64 = 10;
const LOOK_AROUND: u64 = 100;

/// Splinters with fewer joules than this do no harm to anything solid.
const SPENT: f64 = 14.0;
/// Slower than this inside a solid, a bullet is stuck.
const STUCK: f64 = 4.0;
const TOO_FAR: f64 = 450.0;
const LONGEST_FLIGHT: u64 = 3_000_000;
/// A bullet has left a solid once it went this far without touching it. Tiny
/// gaps inside a damaged brick do not count.
const LEFT_BEHIND: f64 = 0.002;
/// A tunnel is cut again after this much further way.
const CUT_EVERY: f64 = 0.04;
/// Half-sizes of a crater compared to its depth. Where a bullet comes out it
/// pushes a cone loose; where it goes in, shallow flakes come off.
const CONE: f64 = 1.25;
const FLAKE: f64 = 2.2;
/// Share of the closing speed that is left when a surface throws a bullet back.
const SPRING_BACK: f64 = 0.45;
/// Less deep than this, as a share of its radius, a bullet lies on a surface and not in it.
const SHALLOW: f64 = 0.35;
/// Sheets thinner than this dent and tear open like petals.
const SHEET: f64 = 0.0032;
/// A solid with more pieces than this only gets plain holes.
const MANY_PIECES: usize = 420;
/// How many pieces a solid may have: to begin with, more per square metre of its
/// box, and never more than the last one. So a hit costs about as much everywhere.
const MOST_PIECES: (f64, f64, f64) = (260.0, 60.0, 900.0);
/// Tissue, for a bullet that comes back.
const FLESH: (f64, f64) = (1040.0, 400e3);
/// Bits of brick smaller than this fall to dust (a cube of 2 mm).
const CRUMBS: f64 = 8e-9;
const OLD_BULLETS: usize = 400;
/// No spray stays together further than this.
const SPRAY: f64 = 9.0;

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
    /// Another gun, and which of its rounds.
    Gun(usize),
    Load(usize),
    Throw,
    /// The grenade key: 1 pressed, 0 let go, 2 cooks it, 3 puts it away.
    Grenade(u8),
    /// At whatever lies in front.
    Kick,
    Prone(bool),
    /// A quick jump aside.
    Dodge,
    /// Into cover, and out again.
    Cover,
    Reload,
    /// The other weapon: 0 rifle, 1 sidearm.
    Swap(usize),
    /// First aid, as long as the key is held.
    Aid(bool),
    /// Heals the player completely, for trying things out.
    Mend,
    /// Takes the weapon at one's feet.
    Take,
    /// Warn of danger and slow time down for it?
    Sense(bool),
    /// May things burn, and may smoke and dust hang in the air?
    Fire(bool),
    Fog(bool),
    /// Loose things moved by the library Rapier, or by our own `loose`.
    Rapier(bool),
}

/// A kind of bullet. Soft ones flatten: then the later bodies count.
pub struct Round {
    pub name: String,
    pub bodies: Vec<Body>,
    /// From base to tip, one per body: how it looks.
    pub outlines: Vec<Vec<(f64, f64)>>,
    air_drag: Vec<(f64, f64)>,
    /// Pressure that starts to flatten it, and joules that do so completely.
    opens: f64,
    pub opening: f64,
    /// Share of its weight it loses on the way to the last body.
    sheds: f64,
    pub muzzle_speed: f64,
    /// Upward angle of the barrel above the line of sight.
    pub rise: f64,
}

impl Round {
    fn flyer(&self) -> Flyer<'_> {
        Flyer { drag: &self.air_drag, radius: self.bodies[0].radius, mass: self.bodies[0].mass }
    }
}

pub struct Rifle {
    pub name: String,
    pub rounds: Vec<RoundId>,
    /// Which of the rounds is loaded.
    pub loaded: usize,
    pub hold: Hold,
    /// Where the hands go: along the barrel from the muzzle, and above it.
    pub grips: ((f64, f64), (f64, f64)),
    /// From the shoulder to the muzzle.
    pub reach: f64,
    pub cycle: u64,
    /// A sidearm: one shot for every pull, and made for one hand.
    pub single: bool,
    /// Made to be held in one hand.
    pub sidearm: bool,
    /// The bolt has to be worked by hand after every shot.
    pub bolt: bool,
    /// Full magazines somebody gets along with it.
    pub spares: u32,
    /// How many times larger the sights show everything. 1: no scope.
    pub scope: f64,
    /// Rounds in one magazine.
    pub magazine: u32,
    /// Degrees per shot, and the chance of a jam while it is cool.
    pub heat: f64,
    pub jams: f64,
    gas_push: f64,
    /// Kilograms of gas per shot.
    powder: f64,
    bolt_push: f64,
    bolt_back: u64,
    scatter: f64,
    speed_scatter: f64,
    /// How far it wanders in the hands (radians).
    sway: f64,
    /// No bullets, but a cutting beam as long as the trigger is held.
    pub beam: bool,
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
    pub low_rate: f64,
    /// 0 on the feet, 1 on the belly.
    pub down: f64,
    down_rate: f64,
    pub prone: bool,
    /// Got up from the belly only as far as the knees, and stays there.
    pub kneels: bool,
    jump: bool,
    pub trigger: bool,
    pub automatic: bool,
    pub(crate) fresh: bool,
    pub(crate) ready_at: u64,
    pub recoil: Recoil,
    /// How far the eye is behind the scope, 0 to 1, and how fast that changes.
    pub scoped: f64,
    scoped_rate: f64,
    /// For a rifle with a bolt when nobody carries magazines: has it to be worked, and how
    /// long that still takes.
    pub spent: bool,
    pub bolting: f64,
    pub(crate) kicks: Vec<(u64, f64)>,
    pub dodge_at: u64,
    pub dodging: u64,
    /// Hidden behind this now, without having asked for it.
    pub cover: Option<crate::brain::Spot>,
    /// On the way to this cover, because the player asked for it.
    pub run_to: Option<crate::brain::Spot>,
    pub(crate) run_way: Vec<[f64; 2]>,
    /// Where somebody last hid behind something low, and how low: that lasts while looking
    /// around, and until the place is left.
    pub(crate) lair: Option<([f64; 2], f64)>,
    /// Until when it is worth telling that there is no cover that way.
    pub(crate) none_there: u64,
    /// What is in front as cover, its height, and until when that is not looked up again.
    pub(crate) nook: (u64, Option<(crate::brain::Spot, f64)>),
    /// Where the body stood before it leaned out to aim.
    pub home: Option<[f64; 2]>,
    /// Seconds since the player went slowly.
    pub slow: f64,
    /// The weapon held closer, because something is in the way: how far back (m),
    /// and how far up (radians).
    pub tuck: (f64, f64),
    pub eye: crate::eye::Eye,
    pub aiding: bool,
    pub going: crate::feet::Going,
}

/// Where the camera and the rifle are.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub camera: V3,
    pub look: V3,
    pub shoulder: V3,
    pub muzzle: V3,
    pub barrel: V3,
    pub target: V3,
    /// From just before the shooter to what they look at.
    pub far: f64,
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
    /// Newton seconds given to it so far.
    push: V3,
    /// Speed straight at the surface when it arrived, and depth of material there.
    closing: f64,
    thick: f64,
    /// Which way the little bit of surface faces that it met.
    grain: V3,
    /// The box in which it has lost material so far, where it was built.
    lost: (V3, V3),
}

pub struct Bullet {
    pub round: RoundId,
    pub t: Tumbler,
    /// How far it has flattened: which body of its round counts now.
    pub stage: usize,
    /// What every hit so far has done to its shape.
    pub dent: Dent,
    /// Loose bodies it could meet soon.
    around: Vec<usize>,
    /// Until when that list is good.
    sure: u64,
    /// Where it went into the ground.
    under: Option<V3>,
    struck: bool,
    /// Speed straight down when it hit the ground, and which way the ground faces there.
    dug: f64,
    slope: V3,
    pub fate: Fate,
    /// Who fired it.
    pub by: Option<usize>,
    pub born: u64,
    /// One of many small ones: it counts for people, and for everything else the others
    /// of its kind do the damage.
    pub(crate) spare: bool,
    /// It has touched something, so spin no longer holds it straight.
    pub upset: bool,
    pub start: V3,
    /// Metres ahead without anything in the way.
    free: f64,
    /// Steps it is ahead of the clock.
    rest: u64,
    contacts: Vec<Contact>,
    /// Where it was when cloth was last looked at.
    pub(crate) cloth_from: V3,
    /// Where it has been, and how fast it was there.
    pub trail: Vec<(V3, f64)>,
}

impl Bullet {
    /// It met something on its way, be it only for a moment.
    pub fn has_hit(&self) -> bool {
        self.upset
    }

    /// It is in something solid or in the ground right now.
    pub fn touches(&self) -> bool {
        self.under.is_some() || !self.contacts.is_empty()
    }
}

/// No road and no wall is smooth: a bullet always meets the near side of some bump, so the
/// surface leans towards it a little and sometimes aside. Without this all ricochets would
/// stay close to the surface.
fn grainy(facing: V3, way: V3, rough: f64, luck: &mut Chance) -> V3 {
    let along = way - facing * way.dot(facing);
    if rough <= 0.0 || along.length() < 1e-6 {
        return facing;
    }
    let along = along.unit();
    (facing - along * (rough * luck.next()) + facing.cross(along) * (rough * (luck.next() - 0.5))).unit()
}

/// How fast something leaves a surface that it came at with `closing` metres per second,
/// when the little bit that it met faces along `grain`.
fn rebound(facing: V3, grain: V3, closing: f64, speed: V3) -> f64 {
    SPRING_BACK * closing.max(0.0) + speed.length() * (1.0 - facing.dot(grain).powi(2)).max(0.0).sqrt()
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
    /// A bullet came back and hit the player. Size: joules.
    Struck,
    /// Something heavy landed. Size: kilograms.
    Landed,
    /// A beam cuts here.
    Burned,
    /// Size: grams of explosive.
    Blast,
    /// Blood sprays from here. Size: millilitres.
    Blood,
    /// Blood landed here; `way` is the way the surface faces. Size: millilitres.
    Splat,
    /// Blood that ran together here. Size: millilitres in all so far.
    Pool,
    /// A bleeding body was pulled over the ground: `at` is the middle, `way` from
    /// one end to the other. Size: millilitres.
    Smear,
    /// A bloody footprint; `way` is where the foot points. Size: how wet, 0 to 1.
    Print,
    /// Somebody let go of a weapon. Size: which one.
    Dropped,
    /// A weapon that stopped working, and one that was handled.
    Jammed,
    Handled,
    /// Something hit a weapon. Size: 1 when it is broken for good.
    Clang,
    /// A hole in the ground. `way`: radius and depth. Size: cubic centimetres.
    Crater,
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
    /// The solid with the hole, which may have come loose.
    pub solid: SolidId,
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
    pub air: crate::air::Air,
    pub guns: Vec<Rifle>,
    pub gun: usize,
    pub rounds: Vec<Round>,
    /// Per material: the round that stands for a splinter of it.
    splinters: Vec<Option<RoundId>>,
    /// Everything that has come loose.
    pub loose: Loose,
    /// Moves `loose` when it is there. Otherwise that moves itself.
    pub rapier: Option<rigid::Rigid>,
    pub(crate) blows: Vec<Blow>,
    pub(crate) unsettled: Vec<crate::fall::Unsettled>,
    /// Wood that breaks across: where, and how fast the ends are thrown.
    pub(crate) snaps: Vec<(SolidId, V3, V3)>,
    /// Wood that is bending right now.
    pub(crate) strained: Vec<crate::wood::Strain>,
    /// Pressure waves that are still on their way.
    pub(crate) waves: Vec<crate::arms::Wave>,
    /// Where the cutting beam was a moment ago. None: it is off.
    pub beam: Option<Beam>,
    pub grenade: Grenade,
    pub(crate) grenade_form: FormId,
    pub fuses: Vec<Fuse>,
    pub(crate) liquids: Vec<SolidId>,
    /// Solids that joined a loose body since the screen last looked.
    pub moved_to: Vec<(usize, SolidId)>,
    pub player: Player,
    pub bullets: Vec<Bullet>,
    pub(crate) live: Vec<usize>,
    /// Bullets that just lost some of their metal: where, and how fast.
    shed: Vec<(V3, V3)>,
    lead: StuffId,
    pub hits: Vec<Hit>,
    pub fire: crate::fire::Fire,
    pub folk: crate::folk::Folk,
    pub dangers: Vec<crate::sense::Danger>,
    /// Where the grenade in the player's hand would fly, while they aim.
    pub arc: Vec<V3>,
    pub senseless: bool,
    /// How far away the thing is that the player aims at, seen a moment ago.
    far_ahead: Option<f64>,
    pub drapes: Vec<crate::drapes::Drape>,
    pub(crate) resting: Vec<crate::rest::Resting>,
    /// Spent bullets that moved since the last look.
    pub shifted: Vec<BulletId>,
    pub events: Vec<Event>,
    pub leaks: Vec<Leak>,
    /// Liquid on the ground.
    pub flood: Flood,
    pub engine: Engine,
    /// Solids whose shape changed since the screen last looked.
    pub changed: Vec<SolidId>,
    /// Microseconds.
    pub time: u64,
    air_density: f64,
    /// Light bits that broke off.
    pub flakes: mechanics::flakes::Flakes,
    /// Solids that just became flakes, with the numbers of those.
    pub(crate) flaked: Vec<(SolidId, usize)>,
    pub soil: StuffId,
    /// Seconds of work: bullets, damage, falling, rest, air. Only for looking.
    pub spent: [f64; 5],
}

/// The road is a little higher in the middle, and never quite even.
fn spill_ground() -> Flood {
    let bumps = |x: f64, z: f64, size: f64| {
        let spot = |i: f64, k: f64| Chance::new((i + 1000.0) as u64 * 4099 + (k + 1000.0) as u64).next();
        let (u, v) = (x / size, z / size);
        let (i, k) = (u.floor(), v.floor());
        let (s, t) = (u - i, v - k);
        let (s, t) = (s * s * (3.0 - 2.0 * s), t * t * (3.0 - 2.0 * t));
        let row = |k: f64| spot(i, k) * (1.0 - s) + spot(i + 1.0, k) * s;
        row(k) * (1.0 - t) + row(k + 1.0) * t
    };
    let thick = SPILLS.iter().map(|s| s.1).collect();
    Flood::new([-7.0, -5.0], 0.07, [200, 160], thick, move |x, z| {
        -0.006 * (z - 0.9).abs().min(3.2) + 0.0045 * bumps(x, z, 0.9) + 0.0015 * bumps(x, z, 0.23)
    })
}

/// Steps from whole to fully flattened, and how many of them break bits off.
const STAGES: usize = 12;
const SHEDS: usize = 4;

fn read_round(e: &Entry, name: &str, muzzle_speed: f64) -> Result<Round, String> {
    let (outline, mass) = (e.curve("outline")?, e.above_zero("mass")?);
    let soft = e.text("opens_to").is_ok();
    let open = if soft { e.curve("opens_to")? } else { outline.clone() };
    if open.len() != outline.len() {
        return Err(format!("[{name}] 'opens_to' needs as many points as 'outline'"));
    }
    let stages = if soft { STAGES + 1 } else { 1 };
    let between = |k: usize| {
        let t = k as f64 / (stages - 1).max(1) as f64;
        outline.iter().zip(&open).map(|(a, b)| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)).collect::<Vec<_>>()
    };
    let sheds = if e.text("sheds").is_ok() { e.number("sheds")?.clamp(0.0, 0.9) } else { 0.0 };
    let left = |k: usize| mass * (1.0 - sheds * k as f64 / (stages - 1).max(1) as f64);
    Ok(Round {
        name: name.to_string(),
        outlines: (0..stages).map(&between).collect(),
        bodies: (0..stages).map(|k| Body::new(&between(k), left(k))).collect(),
        air_drag: e.curve("air_drag")?,
        opens: if soft { e.above_zero("opens_at")? } else { f64::INFINITY },
        sheds,
        opening: if soft { e.above_zero("opening")? } else { 1.0 },
        muzzle_speed,
        rise: 0.0,
    })
}

/// Which way a bullet is pressed: deep inside along its path, but at the surface
/// straight against that surface, so a ricochet gets a flat side.
fn pressed(way: V3, facing: V3, deep: f64, radius: f64) -> V3 {
    let graze = 1.0 - way.dot(facing).abs();
    let skin = (1.0 - deep / (2.0 * radius)).clamp(0.0, 1.0);
    (way * (1.0 - graze * skin) - facing * (graze * skin)).unit()
}

fn read_guns(holds: &str, ammo: &str, air: f64) -> Result<(Vec<Rifle>, Vec<Round>, Grenade), String> {
    let mut grenade = None;
    let (mut guns, mut rounds) = (vec![], vec![]);
    let kinds = read(ammo)?;
    for e in read(holds)? {
        if e.name == "grenade" {
            let name = e.text("fragment")?;
            let kind = kinds.iter().find(|k| k.name == name).ok_or(format!("unknown round '{name}'"))?;
            rounds.push(read_round(kind, name, 0.0)?);
            grenade = Some(Grenade {
                charge: e.above_zero("charge")?, shell: e.above_zero("shell")?, filling: e.above_zero("filling")?,
                fuse: e.above_zero("fuse")?, spread: e.number("spread")?, throw: e.above_zero("throw")?, fragment: RoundId(rounds.len() - 1),
                fragments: e.number("fragments")? as usize,
            });
            continue;
        }
        let bolt = e.number("bolt_mass")? * e.number("bolt_speed")?;
        let gas = e.number("gas_mass")? * e.number("gas_speed")? * (1.0 - e.number("brake")?.min(1.6));
        let mut loads = vec![];
        let beam = e.text("rounds")? == "beam";
        for l in e.text("rounds")?.split(',').filter(|_| !beam) {
            let (name, speed) = l.rsplit_once(':').ok_or(format!("[{}] rounds need name:speed", e.name))?;
            let kind = kinds.iter().find(|k| k.name == name.trim()).ok_or(format!("unknown round '{name}'"))?;
            let speed: f64 = speed.trim().parse().map_err(|_| format!("[{}] bad speed", e.name))?;
            let mut r = read_round(kind, name.trim(), speed)?;
            r.rise = flight::aim(&r.flyer(), air, speed, e.above_zero("sights")?, 1e-4);
            loads.push(RoundId(rounds.len()));
            rounds.push(r);
        }
        let hands = crate::build::list(&e, "grips")?;
        let [Some((a, b)), Some((c, d))] = [0, 1].map(|k| hands.get(k).and_then(|h| Some((*h.first()?, *h.get(1)?)))) else {
            return Err(format!("[{}] 'grips' needs two places", e.name));
        };
        guns.push(Rifle {
            grips: ((a, b), (c, d)),
            name: e.name.clone(),
            rounds: loads,
            loaded: 0,
            reach: e.above_zero("reach")?,
            hold: Hold {
                mass: e.above_zero("mass")? + e.number("arms_mass")?,
                inertia: e.above_zero("turning_weight")?,
                above: e.number("above")?,
                beside: e.number("beside")?,
                // Arms are as strong as they are: what weighs more swings more slowly.
                arms: 11.0 * (0.9 / e.above_zero("turning_weight")?).sqrt().min(1.0),
                body: 3.5,
                body_inertia: 6.0,
            },
            cycle: (60e6 / e.above_zero("rounds_per_minute")? / TICK as f64).round() as u64 * TICK,
            magazine: e.number("magazine")? as u32,
            heat: e.number("heat")?,
            jams: e.number("jams")?,
            gas_push: gas,
            powder: e.number("gas_mass")?,
            bolt_push: bolt,
            bolt_back: (e.number("bolt_back")? * 1e6 / TICK as f64).round() as u64 * TICK,
            scatter: e.number("scatter")?,
            speed_scatter: e.number("speed_scatter")?,
            beam,
            sway: e.number("sway")?,
            single: e.number("single").is_ok_and(|n| n > 0.0),
            sidearm: e.number("sidearm").is_ok_and(|n| n > 0.0),
            bolt: e.number("bolt").is_ok_and(|n| n > 0.0),
            spares: e.number("spares").unwrap_or(6.0) as u32,
            scope: e.number("scope").unwrap_or(1.0),
        });
    }
    Ok((guns, rounds, grenade.ok_or("holds has no [grenade]")?))
}

impl World {
    pub fn new(materials: &str, ammo: &str, weapons: &str, holds: &str, car: &str, house: &str) -> Result<World, String> {
        World::with_city(materials, ammo, weapons, holds, car, house, "")
    }

    /// The same street, but with more of the city around it.
    pub fn with_city(materials: &str, ammo: &str, weapons: &str, holds: &str, car: &str, house: &str, city: &str) -> Result<World, String> {
        let content = Content::load(materials, ammo, weapons)?;
        let air = content.materials[content.material_id("air")?.0].density;
        let (guns, rounds, grenade) = read_guns(holds, ammo, air)?;
        let mut scene = crate::build::street(materials, car, house, city)?;
        let mut rounds = rounds;
        let splinters = scene.stuff.iter().map(|m| (m.splinters > 0 && m.splinter.len() > 1).then(|| {
            let volume: f64 = m.splinter.windows(2).map(|w| PI * (w[1].0 - w[0].0) * (w[0].1 + w[1].1).powi(2) / 4.0).sum();
            rounds.push(Round {
                name: format!("{} splinter", m.name), outlines: vec![m.splinter.clone()], bodies: vec![Body::new(&m.splinter, volume * m.density)],
                air_drag: vec![(0.0, 1.0)], opens: f64::INFINITY, opening: 1.0, sheds: 0.0, muzzle_speed: 0.0, rise: 0.0,
            });
            RoundId(rounds.len() - 1)
        })).collect();
        let lead = scene.stuff_id("lead")?;
        let air_around = crate::air::Air::new(&scene);
        let grenade_form = scene.add_form(scene.stuff_id("grenade steel")?, crate::arms::grenade_shape(0.032));
        let drapes = crate::drapes::read_drapes(house, &scene)?;
        let haste = mechanics::datafile::read(house)?.iter().find(|e| e.name == "fire").map_or(Ok(1.0), |e| e.above_zero("haste"))?;
        let fire = crate::fire::Fire::new(haste);
        let mut w = World {
            air_density: air,
            flakes: Default::default(),
            flaked: vec![],
            soil: scene.stuff_id("soil")?,
            guns,
            gun: 0,
            rounds,
            loose: Loose::default(),
            rapier: Some(rigid::Rigid::default()),
            blows: vec![],
            unsettled: vec![],
            waves: vec![],
            strained: vec![],
            snaps: vec![],
            air: air_around,
            beam: None,
            splinters,
            shed: vec![],
            lead,
            grenade,
            grenade_form,
            fuses: vec![],
            spent: [0.0; 5],
            liquids: (0..scene.solids.len()).map(SolidId).filter(|s| scene.solids[s.0].liquid_of.is_some()).collect(),
            moved_to: vec![],
            scene,
            player: Player {
                eye: Default::default(),
                body: Walker { grounded: true, ..Default::default() },
                yaw: 0.0, pitch: 0.0, ahead: 0.0, side: 0.0,
                sprint: false, crouch: false, aim: false, low: 0.0, low_rate: 0.0, down: 0.0, down_rate: 0.0, prone: false, kneels: false, jump: false,
                trigger: false, automatic: true, fresh: false, ready_at: 0,
                recoil: Recoil::default(), scoped: 0.0, scoped_rate: 0.0, spent: false, bolting: 0.0, kicks: vec![], dodge_at: 0, dodging: 0, cover: None, run_to: None, run_way: vec![], none_there: 0, lair: None, nook: (0, None), home: None, slow: 0.0, tuck: (0.0, 0.0), going: Default::default(), aiding: false,
            },
            bullets: vec![],
            live: vec![],
            hits: vec![],
            fire,
            folk: Default::default(),
            dangers: vec![], arc: vec![],
            senseless: false, far_ahead: None,
            drapes,
            resting: vec![],
            shifted: vec![],
            events: vec![],
            leaks: vec![],
            flood: spill_ground(),
            engine: Engine { running: true, heat: 90.0, pipes: 380.0, steam: 0.0, smoke: 0.0 },
            changed: vec![],
            time: 0,
        };
        w.place_items();
        w.command(Command::Teleport(12.0));
        Ok(w)
    }

    pub fn command(&mut self, c: Command) {
        self.far_ahead = None;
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
            Command::Stance { sprint, crouch, aim } => {
                if crouch && !p.crouch {
                    // From the belly to the knees, and from there up again.
                    (p.kneels, p.prone) = (p.prone, false);
                }
                p.kneels &= !sprint;
                (p.sprint, p.crouch, p.aim) = (sprint, crouch, aim);
            }
            Command::Jump => (p.jump, p.prone, p.kneels, p.cover) = (!p.prone, false, false, None),
            Command::Prone(on) => (p.prone, p.kneels, p.cover) = (on, false, None),
            Command::Dodge => self.dodge(),
            Command::Cover => self.take_cover(),
            Command::Reload if !self.folk.all.is_empty() => self.reload(0),
            Command::Swap(n) if !self.folk.all.is_empty() => self.swap(0, n),
            Command::Reload | Command::Swap(_) => {}
            Command::Aid(on) => p.aiding = on,
            Command::Mend => self.mend(0),
            Command::Take => {
                let feet = p.body.feet;
                if let Some(l) = self.lying_near(feet, 2.2).filter(|_| !self.folk.all.is_empty()) {
                    self.pick_up(0, l);
                }
            }
            Command::Sense(on) => self.senseless = !on,
            Command::Trigger(on) => {
                p.fresh |= on && !p.trigger;
                p.trigger = on;
            }
            Command::Automatic(on) => p.automatic = on,
            // In a battle there is only what one carries.
            Command::Gun(n) if !self.folk.all.is_empty() => self.choose(n),
            Command::Load(n) if !self.folk.all.is_empty() => self.choose_load(n),
            Command::Teleport(_) if !self.folk.all.is_empty() => {}
            Command::Gun(n) if n < self.guns.len() => {
                self.gun = n;
                (p.spent, p.bolting) = (false, 0.0);
                p.ready_at = p.ready_at.max(self.time + 300 * TICK);
            }
            Command::Load(n) if n < self.guns[self.gun].rounds.len() => {
                self.guns[self.gun].loaded = n;
                p.ready_at = p.ready_at.max(self.time + 300 * TICK);
            }
            Command::Gun(_) | Command::Load(_) => {}
            Command::Throw => self.throw(),
            Command::Grenade(n) => self.grenade_key(n),
            Command::Kick => {
                self.start_kick(0);
            }
            Command::Fire(on) => self.allow_fire(on),
            Command::Fog(on) => self.allow_fog(on),
            Command::Rapier(on) => if on != self.rapier.is_some() { self.rapier = on.then(rigid::Rigid::default) },
            Command::Teleport(d) => {
                p.body = Walker { feet: v3(0.0, 0.0, ok(d).clamp(3.0, 400.0)), speed: ZERO, grounded: true, ..Default::default() };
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

    /// The player waits for the gun: they clicked again, or hold the trigger with no
    /// shot in the air to look at.
    pub fn waits_to_fire(&self) -> bool {
        let p = &self.player;
        !self.guns[self.gun].beam && self.time < p.ready_at && (p.fresh || p.trigger && p.automatic && self.own_bullet().is_none())
    }

    /// The player's newest bullet that still flies.
    pub fn own_bullet(&self) -> Option<BulletId> {
        self.live.iter().rev().map(|&i| BulletId(i)).find(|&i| self.bullets[i.0].by == Some(0) && !self.is_splinter(i))
    }

    /// Where a bullet is now. Its own place can be a moment ahead of the clock.
    pub fn place_now(&self, id: BulletId) -> V3 {
        let b = &self.bullets[id.0];
        b.t.at - b.t.speed * ((b.rest * FLY) as f64 * 1e-6)
    }

    /// A bullet is close to the shooter or to something it can hit.
    pub fn close(&self) -> bool {
        self.live.iter().any(|&i| self.near_something(BulletId(i)))
    }

    /// Worth a slow look: just fired, about to hit, or going through something.
    pub fn near_something(&self, id: BulletId) -> bool {
        let b = &self.bullets[id.0];
        let ahead = b.t.at + b.t.speed * 0.003;
        (b.t.at - b.start).length() < 2.5 || self.scene.covers(ahead) || self.scene.covers(b.t.at)
            || self.folk.all.iter().skip(1).any(|f| mechanics::vitals::between(b.t.at, ahead, f.body.feet, f.body.feet + v3(0.0, 1.7, 0.0)) < 0.8)
    }

    pub fn rifle(&self) -> &Rifle {
        &self.guns[self.gun]
    }

    /// What is loaded. A beam has no rounds.
    pub fn round(&self) -> Option<&Round> {
        let g = self.rifle();
        g.rounds.get(g.loaded).map(|r| &self.rounds[r.0])
    }

    pub fn next_step(&self) -> u64 {
        let end = TICK - self.time % TICK;
        // When all bullets are ahead of the clock, nothing happens in between.
        self.live.iter().map(|&i| (self.bullets[i].rest + 1) * FLY).min().map_or(end, |r| r.min(end))
    }

    pub fn step(&mut self) {
        self.step_within(u64::MAX);
    }

    /// The same, but never more than `most` microseconds: so time can pass smoothly
    /// in strong slow motion. The result is the same, however it is divided.
    pub fn step_within(&mut self, most: u64) {
        let step = self.next_step().min((most / FLY * FLY).max(FLY));
        self.time += step;
        for n in 0..self.live.len() {
            let b = &mut self.bullets[self.live[n]];
            b.rest = b.rest.saturating_sub(step / FLY - 1);
        }
        if !self.live.is_empty() {
            let begun = Instant::now();
            let mut near = vec![];
            for n in 0..self.live.len() {
                self.move_bullet(BulletId(self.live[n]), &mut near);
            }
            for (at, speed) in std::mem::take(&mut self.shed) {
                let mut luck = Chance::new(self.time);
                let (stuff, v) = (self.lead, speed.length());
                self.throw_splinters(stuff, at + speed * 1e-5, speed.unit(), 400.0, v, &mut luck);
            }
            for n in 0..self.live.len() {
                let id = BulletId(self.live[n]);
                if self.bullets[id.0].fate == Fate::Stuck && !self.is_splinter(id) {
                    self.come_to_rest(id);
                }
            }
            self.live.retain(|&i| self.bullets[i].fate == Fate::Flying);
            self.spent[0] += begun.elapsed().as_secs_f64();
        }
        if self.time % TICK == 0 {
            let begun = Instant::now();
            self.pierce_cloth();
            self.burn_fuses();
            self.follow_waves();
            if self.time % (4 * TICK) == 0 {
                self.clear_ashes();
            }
            self.hit_weapons();
            self.treat_hits();
            self.settle_damage();
            self.fly_flakes();
            self.mend_folk();
            if self.time % crate::wood::BEND_TICK == 0 {
                self.bend_wood();
            }
            let settled = Instant::now();
            self.move_player();
            if self.time % crate::folk::POSE_TICK == 0 {
                self.move_folk();
            }
            if self.time % crate::sense::SENSE_TICK == 0 && !self.folk.all.is_empty() {
                self.sense();
            }
            let walked = Instant::now();
            if self.time % FALL_TICK == 0 {
                self.move_loose(FALL_TICK as f64 * 1e-6);
                self.loose.bunch();
            }
            self.spent[1] += (settled - begun).as_secs_f64();
            self.spent[2] += walked.elapsed().as_secs_f64();
            if (self.time + crate::fire::FIRE_LATER) % crate::fire::FIRE_TICK == 0 {
                let begun = Instant::now();
                self.move_fire(crate::fire::FIRE_TICK as f64 * 1e-6);
                self.spent[4] += begun.elapsed().as_secs_f64();
            }
            if self.time % crate::air::AIR_TICK == 0 {
                let begun = Instant::now();
                self.move_air();
                self.spent[4] += begun.elapsed().as_secs_f64();
            }
            let begun = Instant::now();
            self.air.slice(&self.scene);
            self.spent[4] += begun.elapsed().as_secs_f64();
            self.spent[3] += (walked - settled).as_secs_f64();
            // Never all in the same millisecond.
            if (self.time + TICK) % LIQUID_TICK == 0 {
                self.move_liquids(LIQUID_TICK as f64 * 1e-6);
            }
            if self.time % LIQUID_TICK == 0 {
                self.follow_bullets(LIQUID_TICK as f64 * 1e-6);
            }
            if (self.time + CLOTH_LATER) % LIQUID_TICK == 0 {
                self.move_cloth(LIQUID_TICK as f64 * 1e-6);
            }
        }
    }

    // ---- the person and the rifle ----

    /// Where the camera looks from: just above the shoulders.
    pub(crate) fn neck(&self) -> V3 {
        let p = &self.player;
        let height = 1.0 - 0.32 * p.low - p.down * (0.80 - 0.32 * p.low);
        // Somebody who fell sees the world from where the head is.
        match self.folk.all.first().filter(|f| f.limp) {
            Some(_) => self.on_body(0, 2, v3(0.0, 1.6, 0.0)) + v3(0.0, 0.25, 0.0),
            None => {
                let (sy, cy) = sin_cos(p.yaw);
                let lean = self.folk.all.first().map_or(0.0, |f| crate::blind::LEAN * 1.15 * f.lean);
                p.body.feet + v3(cy * lean, 1.62 * height, -sy * lean)
            }
        }
    }

    /// Which way the camera looks, with what the kick does to it.
    pub(crate) fn looks(&self) -> V3 {
        let p = &self.player;
        let (up, side) = p.recoil.body();
        let ((sy, cy), (sp, cp)) = (sin_cos(p.yaw - side * 0.5), sin_cos(p.pitch + up * 0.5));
        v3(-sy * cp, sp, -cy * cp)
    }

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
        let height = 1.0 - 0.32 * p.low - p.down * (0.80 - 0.32 * p.low);
        let (camera, back) = self.eye_at(self.neck(), look, right);
        // The player aims with steady eyes; the kick itself comes on top below.
        let steady = way(p.yaw, p.pitch);
        // What the player looks at, but nothing behind or beside the rifle.
        let skip = back + 1.4;
        let far = match &self.beam {
            // A beam opens what it looks at, so it keeps the distance it began with.
            Some(b) => b.far,
            // A long look through the whole street: a few times per picture is enough.
            None => self.far_ahead.unwrap_or_else(|| self.look_past(camera + steady * skip, steady, 400.0, 1).map_or(400.0, |l| l.0)),
        };
        let ground = if steady.y < -1e-4 { (camera.y / -steady.y - skip).max(0.0) } else { 400.0 };
        let target = camera + steady * (skip + far.min(ground));

        let shoulder = p.body.feet + v3(0.0, 1.43 * height, 0.0) + right * 0.17 + self.folk.all.first().map_or(ZERO, |f| f.blind.at + right * (crate::blind::LEAN * f.lean));
        let shoulder = self.folk.all.first().map_or(shoulder, |f| f.stock(shoulder));
        let (strays, wide) = self.folk.all.first().map_or((0.0, 0.0), |f| f.strays((p.yaw, p.pitch)));
        let unseen = self.unseen(0);
        let (up, side, back) = p.recoil.tool();
        let (sway_up, sway_side) = self.sway();
        // With the eye behind the scope the weapon points where the eye looks.
        let line = ((target - shoulder).unit() * (1.0 - p.scoped) + steady * p.scoped).unit();
        let level = line.cross(v3(0.0, 1.0, 0.0)).unit();
        let above = level.cross(line);
        // A wall in front of the muzzle turns the weapon up.
        let (st, ct) = sin_cos(p.tuck.1);
        let (line, above) = (line * ct + above * st, above * ct - line * st);
        let barrel = (line + above * (self.round().map_or(0.0, |r| r.rise) + up + strays + sway_up + unseen.0) + level * (side + wide + sway_side + unseen.1)).unit();
        let shoulder = shoulder - above * (p.tuck.0 * 0.3);
        let muzzle = shoulder + barrel * (self.rifle().reach - back - p.tuck.0);
        View { target, camera, look, shoulder, muzzle, barrel, reach: (target - muzzle).length(), far }
    }

    /// Looks again how far away the thing is that the player aims at.
    pub(crate) fn look_ahead(&mut self) {
        self.far_ahead = None;
        self.far_ahead = Some(self.view().far);
    }

    /// The same, if something happened since the last look.
    pub(crate) fn look_ahead_again(&mut self) {
        if self.far_ahead.is_none() {
            self.look_ahead();
        }
    }

    /// Nobody holds a rifle perfectly still: breathing and small tremors.
    fn sway(&self) -> (f64, f64) {
        let p = &self.player;
        let t = self.time as f64 * 1e-6;
        let s = |rate: f64, shift: f64| sin_cos(2.0 * PI * rate * t + shift).0;
        let pace = p.body.speed.length();
        let size = self.rifle().sway * self.folk.all.first().map_or(1.0, |f| f.vitals.shaking() * f.unsettled()) * (1.0 + 0.6 * pace) * (1.0 + 1.3 * (1.0 - p.going.effort.fresh())) * if p.aim { 0.45 } else { 1.0 } * (1.0 - 0.4 * p.low) * (1.0 - 0.7 * p.down);
        (size * (s(0.27, 0.0) + 0.45 * s(1.13, 1.0) + 0.2 * s(3.1, 2.0)),
         size * (0.7 * s(0.19, 2.0) + 0.45 * s(0.91, 0.5) + 0.2 * s(2.7, 4.0)))
    }

    fn move_player(&mut self) {
        let dt = TICK as f64 * 1e-6;
        let cover = self.covered(dt);
        let me = self.folk.all.first();
        // Who binds a friend can walk along, slowly; for a wound of one's own one stays.
        let helps = me.and_then(|f| f.aids).map(|a| a.0).filter(|&o| o > 0);
        let left = me.map_or(1.0, |f| if f.aids.is_some() && helps.is_none() || f.limp { 0.0 } else { f.vitals.pace() });
        // On the belly the arms pull: that still works with broken legs.
        let crawl = me.map_or(1.0, |f| if f.aids.is_some() || f.limp { 0.0 } else { f.vitals.crawl() });
        let falls = me.is_some_and(|f| !f.vitals.can_stand());
        let me_up = me.map_or(true, |f| !f.limp && f.aids.is_none());
        let who = (!self.folk.all.is_empty()).then_some(0);
        let (mut body, mut g) = (self.player.body, self.player.going);
        if self.time % FEET_TICK == 0 {
            body.floor = self.support(body.feet, &mut vec![]);
            (g.legs, body.tilt) = self.legs(&g, body.feet, if self.player.down > 0.4 { crawl } else { left });
            g.roof = if self.player.low > 0.15 { self.roof(body.feet) } else { 0.0 };
        }
        let lunge = if self.folk.all.is_empty() { None } else { self.lunge(0) };
        let p = &mut self.player;
        let (sy, cy) = sin_cos(p.yaw);
        let wish = v3(-sy, 0.0, -cy) * p.ahead + v3(cy, 0.0, -sy) * p.side;
        let l = wish.length();
        let pace = if p.down > 0.4 { crawl } else { left } * g.quick() * if p.down > 0.4 { 0.6 } else if p.crouch || p.kneels || p.aim || g.roof > 0.5 { 1.6 } else if cover.is_some_and(|c| c.1 > 0.3) { 2.3 } else if p.sprint { 6.2 } else { 3.4 };
        let mut wish = if l > 1.0 { wish * (pace / l) } else { wish * pace };
        let mut low = f64::from(p.crouch || p.kneels).max(g.roof);
        if let Some((go, how)) = cover {
            wish = go.map_or(wish, |g| g * left);
            low = low.max(how);
        }
        if let Some(o) = helps {
            // Hands full: next to them by itself, as long as no key says otherwise.
            let to = self.folk.all[o].body.feet - body.feet;
            let to = v3(to.x, 0.0, to.z);
            wish = if l > 0.1 { wish * (1.9 / wish.length().max(1.9)) } else { to.unit() * ((to.length() - 0.75) * 4.0).clamp(0.0, 2.0) * left };
            let other = &self.folk.all[o];
            low = low.max(if other.limp || other.down > 0.4 { 1.1 } else { 0.45 + 0.5 * other.low.min(1.0) });
        }
        // Towards a grenade that the hand can't reach yet.
        if let Some((w, l)) = lunge {
            (wish, low) = (w, low.max(l));
        }
        if who.is_some() {
            wish = self.reel(0, wish);
        }
        let p = &mut self.player;
        // A dodge: both legs push aside as hard as they can, and then it carries on.
        if self.time < p.dodging {
            wish = body.speed;
            if self.time < g.leap.1 && body.grounded {
                let push = 2.2 * 92.0 * 11.0 / g.mass * g.effort.strength() * left;
                body.speed += g.leap.0 * (push * dt);
                g.effort.spend(push * body.speed.length() * g.mass * dt);
            }
        }
        let mut jump = std::mem::take(&mut p.jump) && body.grounded && p.down < 0.3 && me_up && g.climb.is_none();
        if jump {
            let way = if l > 0.1 { wish.unit() } else { v3(-sy, 0.0, -cy) };
            g.failed = None;
            g.climb = self.find_edge(body.feet, way, body.speed.dot(way).max(0.0));
        }
        if let Some((w, l, j)) = self.climb_on(who, &mut body, &mut g, self.player.low, dt) {
            (wish, low, jump) = (w, l, j);
        }
        if jump {
            g.effort.spend(g.mass * g.legs.jump * g.legs.jump);
        }
        body.step(&g.legs, wish, jump, dt);
        self.tire(who, &body, &mut g, self.player.low, dt);
        let p = &mut self.player;
        // Knees take the landing.
        p.low_rate += std::mem::take(&mut body.landed) * 1.3;
        // A body has weight: it needs about half a second to crouch, and more than a
        // second to lie down or get up.
        let before = p.low;
        let heavy = self.folk.all.first().map_or(1.0, |f| f.weary());
        // Nobody drops faster than a falling thing.
        crate::folk::ease_softly(&mut p.low, &mut p.low_rate, low, 9.0 / heavy, 42.0, dt);
        p.low = p.low.clamp(0.0, 1.8);
        if !body.grounded {
            // In the air it is the feet that come up, not the head that goes down.
            body.feet.y += (p.low - before) * 0.42;
        }
        let flat = p.prone || falls;
        crate::folk::ease(&mut p.down, &mut p.down_rate, f64::from(flat), if falls { 7.0 } else if flat { 3.8 / heavy.sqrt() } else { 3.0 / heavy }, dt);
        if self.time % FEET_TICK == 0 {
            let top = 1.75 - 0.5 * p.low;
            let lies = (p.down > 0.05).then(|| v3(-sy, 0.0, -cy) * p.down);
            self.keep_feet(&mut body, top, &g, lies);
            for f in self.folk.all.iter_mut().skip(1).filter(|f| !f.limp) {
                let hit = body.bump(g.mass, &mut f.body, f.going.mass, crate::folk::APART);
                if f.side == 1 {
                    crate::feet::shoulder(&body, hit, &mut f.body, f.going.mass);
                }
                if hit > 0.5 {
                    // Who runs into somebody is ready for it.
                    body.shoved = body.shoved * 0.6;
                }
            }
        }
        (self.player.body, self.player.going) = (body, g);
        if self.time % crate::eye::EYE_TICK == 0 {
            self.move_eye(crate::eye::EYE_TICK as f64 * 1e-6);
            if !self.folk.all.is_empty() && self.time % (2 * crate::eye::EYE_TICK) == 0 {
                self.look_ahead();
            }
        }
        let able = self.player_able();
        let out = self.folk.all.first().map_or(true, |f| f.blind.ready() && f.across.0 < 0.15);
        let p = &mut self.player;
        // Recoil: every push that is due, then the arms and the body answer.
        let firm = (if p.bolting > 0.0 { crate::kit::ONE_HAND } else { 1.0 } + 0.25 * p.low + if p.aim { 0.1 } else { 0.0 }) * self.folk.all.first().map_or(1.0, |f| f.grasp(self.guns[self.gun].sidearm) * (1.0 - (1.0 - crate::blind::LOOSE) * f.blind.share()));
        let now = self.time;
        for k in p.kicks.iter().filter(|k| k.0 <= now) {
            p.recoil.kick(&self.guns[self.gun].hold, k.1);
        }
        let hits: f64 = p.kicks.iter().filter(|k| k.0 <= now).map(|k| k.1).sum();
        if let Some(f) = self.folk.all.first_mut() {
            f.kicked(hits);
        }
        p.kicks.retain(|k| k.0 > now);
        p.recoil.step(&self.guns[self.gun].hold, firm, dt);
        // The eye comes behind the scope, and leaves it when the weapon is in the way.
        let g = &self.guns[self.gun];
        let looks = p.aim && g.scope > 1.0 && p.tuck.1 < 0.3 && !p.sprint && self.folk.all.first().map_or(true, |f| f.armed && f.vitals.awake && !f.limp && f.toss.is_none() && f.aids.is_none() && !matches!(f.busy, Some((crate::kit::Busy::Swap(_), _))));
        crate::folk::ease(&mut p.scoped, &mut p.scoped_rate, f64::from(looks), 13.0, dt);
        p.scoped = p.scoped.clamp(0.0, 1.0);
        if p.spent && self.folk.all.is_empty() && (p.bolting > 0.0 || !p.trigger) {
            // The same work on the bolt as in a battle, for who has endless rounds.
            let left = if p.bolting > 0.0 { p.bolting } else { crate::kit::BOLT };
            let (up, side, back) = mechanics::handling::due(&mechanics::handling::BOLT, 1.0 - left / crate::kit::BOLT, 1.0 - (left - dt) / crate::kit::BOLT);
            p.recoil.shove(&g.hold, up, side);
            p.recoil.kick(&g.hold, back);
            p.bolting = left - dt;
            p.spent = p.bolting > 0.0;
        }
        let able = able && !(p.spent && self.folk.all.is_empty());
        let wants = if p.automatic && !g.single { p.trigger || p.fresh } else { p.fresh };
        if !able {
            p.fresh = false;
            self.beam = None;
        } else if self.guns[self.gun].beam {
            p.fresh = false;
            let on = p.trigger && now >= p.ready_at;
            if !on {
                self.beam = None;
            } else if now % BEAM_TICK == 0 {
                self.burn();
            }
        } else if wants && now >= p.ready_at && p.tuck.1 < 0.3 && out {
            self.beam = None;
            p.fresh = false;
            p.ready_at = now + self.guns[self.gun].cycle;
            self.fire();
        }
    }

    fn fire(&mut self) {
        self.look_ahead();
        let v = self.view();
        let (gun, load) = (self.gun, self.rifle().loaded);
        if self.folk.all.is_empty() {
            self.player.spent = self.guns[gun].bolt;
        } else if !self.use_round(0) {
            return;
        }
        let kicks = self.let_fly(Some(0), v.muzzle, v.barrel, gun, load);
        self.player.kicks.extend(kicks);
    }

    /// One shot, whoever fires it. Gives the pushes of the weapon: when and how hard.
    pub(crate) fn let_fly(&mut self, by: Option<usize>, muzzle: V3, barrel: V3, gun: usize, load: usize) -> Vec<(u64, f64)> {
        let r = &self.guns[gun];
        let Some(&id) = r.rounds.get(load) else { return vec![] };
        let round = &self.rounds[id.0];
        let mut luck = Chance::new(self.bullets.len() as u64 + 1);
        let side = mechanics::space::side(barrel);
        let up = side.cross(barrel);
        let way = (barrel + side * (r.scatter * luck.bell()) + up * (r.scatter * luck.bell())).unit();
        let speed = round.muzzle_speed + r.speed_scatter * luck.bell();
        let body = &round.bodies[0];
        // A real bullet never leaves perfectly straight: up to about a degree.
        let (s, c) = sin_cos(2.0 * PI * luck.next());
        let axis = (way + (side * s + up * c) * (0.004 + 0.012 * luck.next())).unit();
        let push = body.mass * speed + r.gas_push;
        // The gas throws the bolt back; it hits the rear, then slams shut.
        let now = self.time;
        let shut = r.cycle - 15 * TICK;
        let powder = r.powder;
        let kicks = [(now, push - r.bolt_push), (now + r.bolt_back, r.bolt_push * 1.5), (now + shut, -r.bolt_push * 0.5)];
        self.events.push(Event { what: Happening::Shot, at: muzzle, way, size: powder, stuff: self.soil, solid: None });
        self.gun_smoke(muzzle, powder);
        self.launch(id, Tumbler { at: muzzle, speed: way * speed, axis, turn: ZERO }, false);
        if let Some(b) = self.bullets.last_mut() {
            b.by = by;
        }
        if let Some(by) = by.filter(|b| *b < self.folk.all.len()) {
            self.heed(by, muzzle, way);
        }
        kicks.to_vec()
    }

    // ---- bullets ----

    pub(crate) fn launch(&mut self, round: RoundId, t: Tumbler, upset: bool) {
        self.live.push(self.bullets.len());
        self.bullets.push(Bullet {
            round,
            stage: 0,
            dent: Dent::default(),
            around: vec![], sure: 0,
            under: None,
            struck: false,
            dug: 0.0,
            slope: ZERO,
            fate: Fate::Flying,
            by: None,
            born: self.time,
            spare: false,
            upset,
            free: 0.0,
            rest: 0,
            start: t.at,
            cloth_from: t.at,
            contacts: vec![],
            trail: vec![(t.at, t.speed.length())],
            t,
        });
        // Forget the paths of old bullets.
        if let Some(old) = self.bullets.len().checked_sub(1 + OLD_BULLETS) {
            if self.bullets[old].fate != Fate::Flying {
                self.bullets[old].trail = vec![];
            }
        }
    }

    /// A bit of something, not a bullet somebody fired.
    pub fn is_splinter(&self, id: BulletId) -> bool {
        self.rounds[self.bullets[id.0].round.0].muzzle_speed <= 0.0
    }

    fn body_of(&self, b: &Bullet) -> &Body {
        &self.rounds[b.round.0].bodies[b.stage]
    }

    /// Sharp bits fly off: small, quick, and dangerous like any bullet. Together
    /// they carry a share of the energy that the hit left behind.
    fn throw_splinters(&mut self, stuff: StuffId, at: V3, way: V3, energy: f64, pace: f64, luck: &mut Chance) {
        const SHARE: f64 = 0.06;
        const MOST_FLYING: usize = 140;
        let Some(round) = self.splinters[stuff.0] else { return };
        let mass = self.rounds[round.0].bodies[0].mass;
        let most = self.scene.stuff[stuff.0].splinters.min(MOST_FLYING.saturating_sub(self.live.len()));
        // Weak hits throw fewer of them, not slower ones.
        let count = most.min((energy / 90.0) as usize);
        for _ in 0..count {
            let speed = (2.0 * SHARE * energy / count as f64 / mass).sqrt().min(pace * 0.8 + 60.0) * (0.5 + 0.6 * luck.next());
            let aside = v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5);
            let to = (way + aside * 1.3).unit();
            let axis = (to + v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5)).unit();
            self.launch(round, Tumbler { at: at + to * 0.02, speed: to * speed, axis, turn: aside * 3000.0 }, true);
        }
    }

    /// Joules a bullet carries.
    pub fn energy(&self, b: &Bullet) -> f64 {
        b.t.energy(self.body_of(b))
    }

    fn move_bullet(&mut self, id: BulletId, near: &mut Vec<SolidId>) {
        let dt = FLY as f64 * 1e-6;
        let b = &mut self.bullets[id.0];
        if b.rest > 0 {
            b.rest -= 1;
            return;
        }
        let round = &self.rounds[b.round.0];
        let way = b.t.speed * dt;
        let (from, to) = (b.t.at - way.unit() * 0.014, b.t.at + way + way.unit() * 0.014);
        // Look ahead once, then fly that stretch without looking again.
        b.free -= way.length();
        if b.free < way.length() && b.contacts.is_empty() {
            const AHEAD: f64 = 1.5;
            const WIDE: f64 = 0.03;
            let w = way.unit();
            let s = mechanics::space::side(w);
            let mut free = AHEAD;
            // Three lines beside each other, because a bullet has a size.
            for off in [ZERO, s * WIDE * 0.3, s.cross(w) * WIDE * 0.3] {
                free = self.scene.look(b.t.at + off - w * 0.02, w, free + 0.02).map_or(free, |l| (l.0 - 0.02).min(free));
            }
            b.free = free - WIDE;
        }
        near.clear();
        if b.free < way.length() {
            self.scene.near(from, to, 0.015, near);
        }
        // Splinters and fragments are many: in free air they take longer steps.
        let light = round.muzzle_speed <= 0.0 && b.contacts.is_empty();
        let look = if (light || !b.upset) && b.contacts.is_empty() && b.around.is_empty() { TICK } else { LOOK_AROUND };
        if self.time % look <= FLY || b.trail.len() < 2 || look == TICK && self.time + LEAP * FLY > b.sure {
            b.sure = self.time + look * 3 / 2;
            let ahead = b.t.speed * (look as f64 * 2e-6);
            let e = v3(0.04, 0.04, 0.04);
            let (low, high) = (b.t.at.min(b.t.at + ahead) - e, b.t.at.max(b.t.at + ahead) + e);
            b.around = self.loose.near(low, high);
        }
        let wide = v3(0.03, 0.03, 0.03);
        for &n in &b.around {
            let body = &self.loose.bodies[n];
            let (l, h) = (from.min(to) - wide, from.max(to) + wide);
            if !body.alive || l.x > body.high.x || l.y > body.high.y || l.z > body.high.z || h.x < body.low.x || h.y < body.low.y || h.z < body.low.z {
                continue;
            }
            let (from, to) = (body.to_built(from), body.to_built(to));
            let e = v3(0.015, 0.015, 0.015);
            let (low, high) = (from.min(to) - e, from.max(to) + e);
            if body.parts.len() > BIG {
                let mut some = vec![];
                self.scene.in_box_of(low, high, Some(n), &mut some);
                near.extend(some.into_iter().map(|p| SolidId(p as usize)));
                continue;
            }
            for &p in &body.parts {
                let s = &self.scene.solids[p as usize];
                let apart = s.low.x > high.x || s.low.y > high.y || s.low.z > high.z
                    || s.high.x < low.x || s.high.y < low.y || s.high.z < low.z;
                if !apart && !s.gone {
                    near.push(SolidId(p as usize));
                }
            }
        }
        let ground = b.under.is_some() || to.y < 0.01;
        // Nothing near: take ten steps in one go.
        let leap = |l: u64| l - (self.time / FLY - 1) % l;
        let mut many = leap(LEAP);
        if (light || !b.upset) && b.free > way.length() * leap(TICK / FLY) as f64 + 0.01 {
            many = leap(TICK / FLY);
        }
        // Loose things in the way of those steps?
        let blocked = |many: u64| {
            let end = b.t.at + way * (many as f64 + 1.0);
            let (l, h) = (from.min(end) - wide, from.max(end) + wide);
            b.around.iter().map(|&n| &self.loose.bodies[n]).any(|o| {
                o.alive && !(l.x > o.high.x || l.y > o.high.y || l.z > o.high.z || h.x < o.low.x || h.y < o.low.y || h.z < o.low.z)
            })
        };
        if many > LEAP && !(self.time + many * FLY <= b.sure && !blocked(many)) {
            many = leap(LEAP);
        }
        let reach = way * many as f64;
        let shooter = b.t.at - self.player.body.feet;
        let far_off = shooter.dot(shooter) > (reach.length() + 2.0).powi(2);
        let mut dt = dt;
        if many > 1 && near.is_empty() && b.contacts.is_empty() && !ground && (b.around.is_empty() || !blocked(many))
            && b.free > reach.length() + 0.01 && b.t.at.y + reach.y > 0.02 && (far_off || !b.upset)
        {
            b.free -= reach.length() - way.length();
            b.rest = many - 1;
            dt *= many as f64;
        }
        if near.is_empty() && b.contacts.is_empty() && !ground {
            if b.upset {
                let was = b.t.speed;
                b.t.push(&round.bodies[b.stage], self.air_density, 0.0, 1.0, dt);
                b.dent.skew(&mut b.t, &round.bodies[b.stage], was, round.opening);
                b.t.drift(dt);
                b.dent.follow(b.t.axis);
            } else {
                b.t.fly_straight(&round.flyer(), self.air_density, dt);
            }
        } else {
            // Never further than about 0.7 mm at once, so slow ones need fewer steps.
            let steps = (b.t.speed.length() * dt / 0.00072).ceil().clamp(1.0, FLY as f64);
            for _ in 0..steps as u64 {
                self.bullet_in_solids(id, near, dt / steps);
                if self.bullets[id.0].fate != Fate::Flying {
                    break;
                }
            }
        }
        if self.bullets[id.0].upset && self.folk.all.is_empty() {
            self.bullet_in_player(id, dt);
        }
        let b = &mut self.bullets[id.0];
        // The pieces of a grenade are many, so their paths are kept more roughly.
        let often = if self.rounds[b.round.0].muzzle_speed > 0.0 { TICK } else { 8 * TICK };
        if self.time % often == 0 && b.fate == Fate::Flying {
            b.trail.push((b.t.at, b.t.speed.length()));
        }
        let far = b.t.at.x.abs().max(b.t.at.z.abs()).max(b.t.at.y);
        // What flies out of the city never comes back. In a battle it only matters
        // when somebody stands out there in its way.
        if b.fate == Fate::Flying && self.time % TICK == 0 && !self.folk.all.is_empty() && !self.scene.covers(b.t.at)
            && self.scene.within_reach(b.t.at, v3(b.t.speed.x, 0.0, b.t.speed.z).unit(), 1e3).is_none_or(|r| r.0 > 30.0)
            && !self.folk.all.iter().any(|f| {
                let (to, way) = (f.body.feet + v3(0.0, 1.0, 0.0) - b.t.at, b.t.speed.unit());
                let ahead = to.dot(way);
                ahead > -3.0 && (to - way * ahead).length() < 3.0
            })
        {
            b.fate = Fate::Gone;
            b.trail.push((b.t.at, b.t.speed.length()));
        }
        // A splinter that got too weak to hurt is done with. Some go on as flakes,
        // which only have to be worked out once.
        if b.fate == Fate::Flying && b.contacts.is_empty() && self.rounds[b.round.0].muzzle_speed <= 0.0 && self.time % TICK == 0
            && b.t.energy(&self.rounds[b.round.0].bodies[b.stage]) < SPENT
        {
            b.fate = Fate::Gone;
            b.trail.push((b.t.at, b.t.speed.length()));
            if id.0 % 5 == 0 && self.time > b.born + 2 * TICK {
                let (t, shape) = (b.t, &self.rounds[b.round.0].bodies[b.stage]);
                let stuff = self.splinters.iter().position(|r| *r == Some(b.round)).unwrap_or(self.scene.forms[self.grenade_form.0].stuff.0);
                let (long, wide) = (shape.length, 2.0 * shape.radius);
                self.flakes.add(mechanics::flakes::Chunk {
                    at: t.at, size: v3(long, wide * 0.6, wide), turn: mechanics::space::Turn::about(v3(0.0, 1.0, 0.0), id.0 as f64),
                    speed: t.speed * (12.0 / t.speed.length().max(12.0)), stuff: stuff as u32,
                });
            }
        }
        if b.fate == Fate::Flying && (far > TOO_FAR || b.t.at.y < -3.0 || self.time - b.born > LONGEST_FLIGHT) {
            b.trail.push((b.t.at, b.t.speed.length()));
            b.fate = Fate::Gone;
        }
    }

    /// A bullet that bounced or tumbled can hit the shooter as well.
    fn bullet_in_player(&mut self, id: BulletId, dt: f64) {
        let feet = self.player.body.feet;
        let b = &mut self.bullets[id.0];
        let d = b.t.at - feet;
        let tall = 1.78 - 0.5 * self.player.low;
        if d.x * d.x + d.z * d.z > 0.19 * 0.19 || d.y < 0.0 || d.y > tall || b.fate != Fate::Flying {
            return;
        }
        let body = &self.rounds[b.round.0].bodies[b.stage];
        if !std::mem::replace(&mut b.struck, true) {
            self.events.push(Event {
                what: Happening::Struck, at: b.t.at, way: -b.t.speed.unit(), size: b.t.energy(body), stuff: self.soil, solid: None,
            });
        }
        if b.t.push(body, FLESH.0, FLESH.1, 1.0, dt) || b.t.speed.length() < STUCK {
            b.fate = Fate::Gone;
            b.trail.push((b.t.at, 0.0));
        }
    }

    /// A moment near or in something solid: a microsecond for a fast bullet.
    fn bullet_in_solids(&mut self, id: BulletId, near: &[SolidId], fine: f64) {
        let b = &mut self.bullets[id.0];
        let round = &self.rounds[b.round.0];
        let body = &round.bodies[b.stage];
        let way = b.t.speed.unit();
        let c = b.t.axis.dot(way).abs();
        // The foremost point of the bullet, along the way it goes.
        let front = body.length * 0.5 * c + body.radius * (1.0 - c * c).max(0.0).sqrt();
        let lead = b.t.at + way * front;
        let next = lead + b.t.speed * fine;
        let (mut stopped, mut touched) = (false, false);
        let (mut squeeze, mut against, was, had) = (0.0f64, way, b.t.speed, b.t.energy(body));
        for &solid in near {
            let s = &self.scene.solids[solid.0];
            let loose = s.body.map(|n| &self.loose.bodies[n]);
            let built = |p: V3| loose.map_or(p, |l| l.to_built(p)) - s.at;
            let pieces = self.scene.pieces(solid);
            let rows = self.scene.rows(solid);
            let share = rows.share(pieces, built(lead), built(next));
            if share <= 0.0 {
                continue;
            }
            let m = self.scene.stuff_of(solid);
            // A weak splinter just drops where it hits.
            if round.muzzle_speed <= 0.0 && m.toughness > 1e6 && b.t.energy(body) < SPENT {
                b.fate = Fate::Stuck;
                b.trail.push((lead, 0.0));
                return;
            }
            if b.spare && s.owner.is_none() && s.liquid_of.is_none() {
                self.events.push(Event { what: Happening::Chips, at: lead, way: -way, size: 0.05, stuff: self.scene.forms[s.form.0].stuff, solid: Some(solid) });
                b.fate = Fate::Gone;
                b.trail.push((lead, 0.0));
                return;
            }
            // A slow bit does not get through the skin. Measured with small shot and steel
            // balls: the more surface for its weight, the faster it has to be.
            if round.muzzle_speed <= 0.0 && s.owner.is_some_and(|o| o.flesh) && b.contacts.is_empty() {
                let wide = body.radius * (0.5 * PI * body.radius + body.length);
                if b.t.speed.length() < 22.0 + 1247.0 * wide / body.mass {
                    b.fate = Fate::Gone;
                    b.trail.push((lead, 0.0));
                    return;
                }
            }
            let mut known = None;
            if let Some(t) = s.liquid_of {
                if built(lead).y > self.scene.vessels[t.0].tank.level {
                    continue;
                }
            } else if let Some(k) = b.contacts.iter().position(|k| k.solid == solid) {
                b.contacts[k].seen = true;
                b.contacts[k].last = next;
                known = Some(k);
            } else {
                let energy = b.t.energy(body);
                b.trail.push((lead, b.t.speed.length()));
                let inward = loose.map_or(way, |l| l.way_to_built(way));
                let e = v3(0.003, 0.003, 0.003);
                let flat = pierce::facing(rows.near(pieces, built(lead) - e, built(lead) + e), built(lead), inward);
                // Also a little further on: a line exactly along a joint finds nothing.
                let on = (built(next) - built(lead)).unit() * 0.002;
                let deep = [ZERO, on, -on].iter().map(|&m| 0.03 * rows.share(pieces, built(lead) + m + flat * 1e-4, built(lead) + m - flat * 0.03)).fold(0.0, f64::max);
                let facing = loose.map_or(flat, |l| l.table.of(flat));
                known = Some(b.contacts.len());
                let mut luck = Chance::new((id.0 as u64) << 20 ^ b.trail.len() as u64);
                let grain = grainy(facing, way, m.rough, &mut luck);
                b.contacts.push(Contact {
                    grain,
                    solid, facing, entry: lead, last: next, cut_to: lead, energy, front_done: false, seen: true, away: 0.0,
                    push: ZERO, closing: -b.t.speed.dot(grain), thick: deep, lost: (v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9)),
                });
            }
            touched = true;
            b.upset = true;
            let before = b.t.speed;
            // Thick metal has to be pushed aside; a sheet thinner than the bullet
            // only tears and folds back, which takes far less.
            let sheet = known.filter(|_| m.tension <= 0.0 && m.toughness > 1e9)
                .map_or(1.0, |k| (b.contacts[k].thick / (2.0 * body.radius)).clamp(THIN, 1.0));
            let sunk = known.map_or(1.0, |k| { let c = &b.contacts[k]; b.t.sunk(body, c.facing, (c.entry - lead).dot(c.facing), c.thick) });
            stopped |= b.t.push(body, m.density, m.toughness, share * sheet * sunk, fine);
            if let Some(k) = known {
                if !stopped && m.toughness > 0.0 {
                    let c = &b.contacts[k];
                    b.t.throw_back(body, m.toughness * m.rind, c.grain, (c.entry - lead).dot(c.facing), c.thick, SPRING_BACK * c.closing, share, fine);
                }
                let k = &mut b.contacts[k];
                k.push += (before - b.t.speed) * body.mass;
            }
            let presses = sheet.sqrt() * (m.toughness + 0.5 * m.density * b.t.speed.dot(b.t.speed));
            if presses > squeeze {
                squeeze = presses;
                against = known.map_or(way, |k| pressed(way, b.contacts[k].facing, (b.contacts[k].entry - lead).dot(b.contacts[k].facing), body.radius));
            }
            stopped |= m.toughness > 0.0 && b.t.speed.length() < STUCK;
        }
        // The ground is a solid too, and a shallow bullet leaves it again.
        if next.y < 0.0 && !touched {
            let land = self.scene.land(lead.x, lead.z).unwrap_or(self.soil);
            let m = &self.scene.stuff[land.0];
            if b.under.is_none() {
                b.under = Some(lead);
                let energy = b.t.energy(body);
                b.trail.push((lead, b.t.speed.length()));
                self.events.push(Event {
                    what: Happening::Ground, at: v3(lead.x, 0.0, lead.z), way: v3(way.x * 0.5, 1.0, way.z * 0.5).unit(),
                    size: energy * -way.y / m.toughness * 1e6, stuff: land, solid: None,
                });
                let mut luck = Chance::new((id.0 as u64) << 20 ^ b.trail.len() as u64);
                b.slope = grainy(v3(0.0, 1.0, 0.0), way, m.rough, &mut luck);
                b.dug = -b.t.speed.dot(b.slope);
            }
            touched = true;
            b.upset = true;
            squeeze = m.toughness + 0.5 * m.density * b.t.speed.dot(b.t.speed);
            against = pressed(way, v3(0.0, 1.0, 0.0), -lead.y, body.radius);
            stopped |= b.t.push(body, m.density, m.toughness, b.t.sunk(body, v3(0.0, 1.0, 0.0), -lead.y, 1.0), fine);
            if !stopped {
                b.t.throw_back(body, m.toughness * m.rind, b.slope, -lead.y, 1.0, SPRING_BACK * b.dug, 1.0, fine);
            }
            stopped |= b.t.speed.length() < STUCK;
            // It does not go in any more but lies on the surface: nothing slides along for
            // metres there. The next bump throws it up again.
            if !stopped && -lead.y < SHALLOW * body.radius && b.t.speed.y > -1.0 && b.t.speed.y < rebound(v3(0.0, 1.0, 0.0), b.slope, b.dug, b.t.speed) {
                b.under = None;
                b.t.bounce_off(body, v3(0.0, 1.0, 0.0), b.dug, rebound(v3(0.0, 1.0, 0.0), b.slope, b.dug, b.t.speed));
                b.t.at.y += 0.0005 - lead.y.min(0.0);
                b.trail.push((lead, b.t.speed.length()));
            }
        } else if b.under.is_some() && next.y > 0.002 {
            b.under = None;
            b.t.bounce_off(body, v3(0.0, 1.0, 0.0), b.dug, rebound(v3(0.0, 1.0, 0.0), b.slope, b.dug, b.t.speed));
            b.trail.push((lead, b.t.speed.length()));
        }
        if !touched {
            if b.upset {
                b.t.push(body, self.air_density, 0.0, 1.0, fine);
                b.t.drift(fine);
            } else {
                b.t.fly_straight(&round.flyer(), self.air_density, fine);
            }
        } else if !stopped {
            b.dent.skew(&mut b.t, body, was, round.opening);
            b.t.drift(fine);
        }
        b.dent.follow(b.t.axis);
        // Every hit leaves its mark, on the side that is pressed.
        if squeeze > 0.0 && round.opens.is_finite() {
            b.dent.press(&b.t, against, squeeze, round.opens, had - b.t.energy(body));
            let stage = (dent::share(b.dent.tip, round.opening) * STAGES as f64) as usize;
            let part = STAGES / SHEDS;
            let breaks = stage / part > b.stage / part;
            b.stage = stage.max(b.stage);
            if breaks {
                // It never flattens evenly, and that sets it turning.
                let mut luck = Chance::new((id.0 as u64) << 8 ^ b.stage as u64);
                let lean = v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5).cross(b.t.axis);
                b.t.turn += lean * (b.t.speed.length() * 12.0);
                if round.sheds > 0.0 {
                    self.shed.push((b.t.at, b.t.speed));
                }
            }
        }
        if stopped {
            b.fate = Fate::Stuck;
            b.trail.push((b.t.at, 0.0));
        }
        if !b.contacts.is_empty() {
            self.close_contacts(id, fine);
        }
    }

    /// Cut the holes behind the bullet, and finish solids that it has left.
    fn close_contacts(&mut self, id: BulletId, fine: f64) {
        let mut i = 0;
        while i < self.bullets[id.0].contacts.len() {
            let b = &mut self.bullets[id.0];
            let stuck = b.fate == Fate::Stuck;
            let k = &mut b.contacts[i];
            let seen = std::mem::take(&mut k.seen);
            k.away = if seen { 0.0 } else { k.away + b.t.speed.length() * fine };
            let round = &self.rounds[b.round.0];
            let body = &round.bodies[b.stage];
            let c = b.t.straightness().abs();
            let front = body.length * 0.5 * c + body.radius * (1.0 - c * c).max(0.0).sqrt();
            // It lies on the surface and does not go in any more: the next bump throws it off.
            let (deep, out) = ((k.entry - b.t.at - b.t.speed.unit() * front).dot(k.facing), b.t.speed.dot(k.facing));
            let lies = seen && !stuck && !k.front_done && deep.abs() < SHALLOW * body.radius && out > -1.0 && out < rebound(k.facing, k.grain, k.closing, b.t.speed);
            if lies {
                b.t.at += k.facing * (deep.max(0.0) + 0.0005);
            }
            let left = lies || k.away > LEFT_BEHIND || (stuck && !seen);
            let done = left || stuck;
            // Out on the side where it came in, or through?
            if left && !stuck && (k.entry - b.t.at - b.t.speed.unit() * front).dot(k.facing) < 0.5 * k.thick.min(2.0 * body.radius) {
                b.t.bounce_off(body, k.facing, k.closing, rebound(k.facing, k.grain, k.closing, b.t.speed));
            }
            // In something that is full of holes already, longer straight ones will do.
            let every = if self.scene.pieces(k.solid).len() > FULL { CUT_EVERY * 5.0 } else { CUT_EVERY };
            if done || (k.last - k.cut_to).length() > every {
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
        let b = &mut self.bullets[id.0];
        let body = &self.rounds[b.round.0].bodies[b.stage];
        let (wide, narrow, along) = b.t.opening(body);
        let after = b.t.energy(body);
        let pace = b.t.speed.length();
        let k = &mut b.contacts[n];
        let solid = k.solid;
        let (from, to, entry, before, facing) = (k.cut_to, k.last, k.entry, k.energy, k.facing);
        let (push, thick) = (k.push, k.thick);
        let first = !std::mem::replace(&mut k.front_done, true);
        k.cut_to = to;
        let deep = (to - entry).length();
        if deep <= 0.0 {
            return;
        }
        // A splinter that stays in the surface only leaves a scratch.
        if self.rounds[b.round.0].muzzle_speed <= 0.0 && before < 30.0 && !left {
            if done {
                self.hits.push(Hit { bullet: id, solid, entry, exit: to, facing, before, after, stuck: true });
            }
            return;
        }
        // From here on everything is measured where the solid was built.
        let s = &self.scene.solids[solid.0];
        let loose = s.body.map(|n| &self.loose.bodies[n]);
        let built = |p: V3| loose.map_or(p, |l| l.to_built(p)) - s.at;
        let turned = |w: V3| loose.map_or(w, |l| l.way_to_built(w));
        let (a, z, c) = (built(from), built(to), built(entry));
        let way = (z - c).unit();
        let flat = turned(facing);
        let along = turned(along);
        let m = self.scene.stuff_of(solid).clone();
        let stuff = self.scene.forms[s.form.0].stuff;
        let force = (before - after).max(0.0) / deep;
        let mut luck = Chance::new((id.0 as u64) << 24 ^ (solid.0 as u64) << 4 ^ first as u64);
        // The tunnel reaches past the surface, so slanted surfaces open fully.
        let start = a - way * if first { 0.012 } else { 0.0005 };
        // But not into more of the same solid behind a crack.
        let push = turned(push);
        let clear = left && self.scene.rows(solid).share(self.scene.pieces(solid), z + way * 0.001, z + way * 0.012) == 0.0;
        let end = if clear { z + way * 0.012 } else { z };

        let mut pieces = self.scene.pieces(solid).to_vec();
        // Rounder holes cost more. Tiny bits and things full of holes get simple ones.
        let bit = self.is_splinter(id);
        let full = pieces.len() > FULL;
        let sides = match (bit, full) { (false, false) => 8, (false, true) | (true, false) => 6, (true, true) => 4 };
        let old: f64 = pieces.iter().map(|p| p.volume).sum();
        // Brittle materials crumble at the edges, metal does not.
        let brittle = m.tension > 0.0;
        let dust = if brittle { CRUMBS } else { pierce::DUST };
        let mut chips: Vec<(Vec<pierce::Piece>, V3)> = vec![];
        // What the cuts take out, to know where it lost something.
        let mut cores: Vec<pierce::Piece> = vec![];
        let mut all_over = brittle;
        let ductile = !brittle && m.toughness > 1e9;
        // Thin metal dents, and tears open into petals where something came out.
        let mut shaped = false;
        if ductile && first && done && thick < SHEET && pieces.len() < MANY_PIECES && way.dot(flat) < -0.35 {
            let slow = 1.0 - (pace / 700.0).min(1.0);
            let shape = pierce::Punch {
                at: c, way, facing: flat, along, wide, narrow, thick,
                dent: 0.007 + 0.022 * slow * slow, deep: if left { 0.4 } else { 0.62 }, open: left, bare: true,
            };
            shaped = pierce::punch(&mut pieces, &shape);
            all_over |= shaped;
        }
        if !shaped {
            pierce::cut_out(&mut pieces, &pierce::tunnel(start, end, wide * m.closes, narrow * m.closes, along, sides), dust, &mut cores);
        }
        if brittle {
            let depth = |share: f64| pierce::breakout_depth(force * share, m.tension).min(deep * 0.8);
            let mut craters = vec![];
            if first && !(bit && full) {
                let d = depth(m.front) * 0.75;
                craters.push((c, flat, d, d * FLAKE, if bit { 6 } else { 9 }));
            }
            if clear {
                let d = depth(1.0);
                craters.push((z, way, d, d * CONE, sides));
            }
            for (mouth, out, d, r, sides) in craters {
                if d > 0.001 {
                    let mut bits = vec![];
                    pierce::cut_out(&mut pieces, &pierce::crater(mouth, out, d, r, sides, &mut luck), dust, &mut bits);
                    chips.push((bits, out));
                }
            }
        }
        // Soft tissue stretches around the path and tears open at the ends, the
        // more so the more energy it takes.
        if m.bursts > 0.0 && done {
            let r = (force / (PI * m.bursts)).sqrt().min(0.06);
            for (on, mouth, out, r) in [(first, c, flat, r * 0.4), (clear, z, way, r)] {
                if on && r > 0.004 {
                    let mut bits = vec![];
                    pierce::cut_out(&mut pieces, &pierce::crater(mouth, out, r * 0.8, r, sides, &mut luck), dust, &mut bits);
                    chips.push((bits, out));
                }
            }
        }
        let gone = (old - pieces.iter().map(|p| p.volume).sum::<f64>()).max(0.0);
        let mut puff = None;
        let mut say = |what, at, way, size| {
            self.events.push(Event { what, at, way, size, stuff, solid: Some(solid) });
        };
        if gone > 0.0 {
            puff = Some(gone);
            if first {
                say(Happening::Chips, entry, (facing - (to - entry).unit() * 0.4).unit(), gone * 0.4e6);
            }
            if left {
                say(Happening::Chips, to, (to - entry).unit(), gone * 0.6e6);
            }
        }
        // Brittle things crack: thin panes in a star, blocks right through.
        let mut shatter = false;
        if brittle && done {
            let s = &mut self.scene.solids[solid.0];
            s.worn += (before - after).max(0.0);
            let size = s.high - s.low;
            shatter = m.shatters;
            if thick < 0.012 && m.cracks > 0 && !shatter {
                shatter = pieces.len() > MANY_PIECES;
                if !shatter {
                    pierce::crack_star(&mut pieces, c, flat, m.cracks, 0.02 + 0.0007 * pace.min(60.0), &mut luck);
                }
            } else if m.cracks > 0 && s.cracked < 6 && s.worn > 500.0 * (1.0 + s.cracked as f64) {
                s.cracked += 1;
                let across = if size.x > size.y.max(size.z) { v3(1.0, 0.0, 0.0) } else if size.z > size.y { v3(0.0, 0.0, 1.0) } else { v3(0.0, 1.0, 0.0) };
                let lean = v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5);
                pierce::crack_through(&mut pieces, (c + z) * 0.5, (across + lean * 0.9).unit());
            }
        }
        // Wood tears out along the grain, most of all where the bullet leaves.
        if m.grain && !self.is_splinter(id) && way.dot(flat).abs() > 0.2 {
            let s = &mut self.scene.solids[solid.0];
            let size = s.high - s.low;
            let grain = mechanics::timber::Grain::of(&self.scene.forms[s.form.0].pieces).along;
            let hard = ((before - after).max(0.0) / 120.0).sqrt().clamp(0.0, 1.8);
            for (at, out, k) in [(first, c, flat, 0.45), (clear, z, way, 1.0)].into_iter().filter(|s| s.0).map(|s| (s.1, s.2, s.3)) {
                let d = (0.009 * hard * k).min(size.x.min(size.y).min(size.z) * 0.45);
                if d > 0.0008 && pieces.len() < 160 {
                    for tool in pierce::slivers(at, out, grain, d, d * 16.0, 2, &mut luck) {
                        pierce::cut_out(&mut pieces, &tool, dust, &mut cores);
                    }
                }
            }
            if done {
                s.worn += (before - after).max(0.0);
                if s.cracked == 2 && s.worn > 2100.0 && thick < 0.12 {
                    // Shot to pieces here: what is left of it gives way.
                    s.cracked += 1;
                    self.snaps.push((solid, (c + z) * 0.5, way * (pace * 0.02).min(8.0)));
                } else if s.cracked < 8 && s.worn > 700.0 * (1.0 + s.cracked as f64) {
                    // Enough: it splits along the grain.
                    s.cracked += 1;
                    let lean = v3(luck.next() - 0.5, luck.next() - 0.5, luck.next() - 0.5) * 0.12;
                    pierce::crack_through(&mut pieces, (c + z) * 0.5, (way.cross(grain) + lean).unit());
                    all_over = true;
                }
            }
        }
        let mut torn = self.bullets[id.0].contacts[n].lost;
        for p in cores.iter().chain(chips.iter().flat_map(|c| &c.0)) {
            torn = (torn.0.min(p.low), torn.1.max(p.high));
        }
        if full {
            let r = v3(1.0, 1.0, 1.0) * (wide * 2.0);
            pierce::fuse(&mut pieces, c.min(z) - r, c.max(z) + r, 3e-4);
            // Shot to shreds: the smallest bits between the holes crumble away.
            let size = self.scene.solids[solid.0].high - self.scene.solids[solid.0].low;
            let skin = 2.0 * (size.x * size.y + size.y * size.z + size.z * size.x);
            let most = (MOST_PIECES.0 + skin * MOST_PIECES.1).min(MOST_PIECES.2) as usize;
            if pieces.len() > most {
                pierce::crumble(&mut pieces, most * 4 / 5);
                all_over = true;
            }
        }
        if all_over {
            torn = (v3(-1e9, -1e9, -1e9), v3(1e9, 1e9, 1e9));
        }
        self.bullets[id.0].contacts[n].lost = torn;
        self.scene.reshape(solid, pieces);
        self.touch_up(solid);
        if let Some(gone) = puff {
            let (front, back) = (facing, (to - entry).unit());
            self.dust(stuff, entry, front, gone * if left { 0.4 } else { 1.0 });
            if left {
                self.dust(stuff, to, back, gone * 0.6);
            }
        }
        // Bits of what was hit fly on, and some come back.
        let lost = (before - after).max(0.0);
        if done && !self.is_splinter(id) {
            let out = (to - entry).unit();
            if left {
                self.throw_splinters(stuff, to, out, lost, pace, &mut luck);
            } else if lost > 600.0 {
                self.throw_splinters(stuff, entry, facing, lost * 0.4, pace.max(150.0), &mut luck);
            }
        }
        for (bits, out) in chips {
            self.throw_chips(solid, bits, out, (before - after).max(0.0), &mut luck);
        }
        if !done {
            return;
        }
        if ductile {
            self.spark(entry, before - after, &mut luck);
        }
        self.blows.push(Blow { solid, at: (c + z) * 0.5, push, shatter, lost: (torn.1.x < 1e8).then_some(torn) });
        self.hits.push(Hit { bullet: id, solid, entry, exit: to, facing, before, after, stuck: !left });
        if left {
            let b = &mut self.bullets[id.0];
            b.trail.push((to, b.t.speed.length()));
            self.open_tank(solid, (c + z) * 0.5, way, PI * wide * narrow);
        }
    }

    /// A hole in the wall of a tank, given where the tank was built.
    pub(crate) fn open_tank(&mut self, solid: SolidId, at: V3, way: V3, size: f64) {
        let Some(t) = self.scene.solids[solid.0].wall_of else { return };
        let v = &mut self.scene.vessels[t.0];
        if at.y > v.tank.floor && at.y < v.tank.ceiling {
            let out = if (at - v.middle).dot(way) > 0.0 { way } else { -way };
            self.leaks.push(Leak { tank: t, hole: v.tank.holes.len(), at, way: out, free: SPRAY, solid });
            v.tank.pierce(at.y, size);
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
            for i in 0..self.leaks.len() {
                let l = &self.leaks[i];
                let (at, way) = self.now_at(l.solid, l.at, l.way);
                let seen = self.look(at + way * 0.012, way, SPRAY);
                self.leaks[i].free = seen.map_or(SPRAY - 0.01, |s| s.0 + 0.012);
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
            let body = self.scene.solids[l.solid.0].body.map(|b| &self.loose.bodies[b]);
            let (at, way) = body.map_or((l.at, l.way), |b| (b.to_world(l.at), b.table.of(l.way)));
            let out = way * h.speed;
            let fall = (out.y + (out.y * out.y + 2.0 * flight::GRAVITY * at.y.max(0.0)).sqrt()) / flight::GRAVITY;
            // Sprays break up in the air and do not go further than this.
            let reach = v3(out.x, 0.0, out.z) * fall;
            let reach = reach * (1.0 / (1.0 + 0.45 * reach.length()));
            let reach = if l.free < 2.0 { v3(way.x, 0.0, way.z) * l.free } else { reach };
            wet.push((v.liquid, v3(at.x + reach.x, 0.0, at.z + reach.z), h.flow * dt * (1.0 - v.splash)));
        }
        for (liquid, at, volume) in wet {
            let name = &self.scene.stuff[liquid.0].name;
            if let Some(kind) = SPILLS.iter().position(|s| s.0 == name) {
                self.flood.add(at.x, at.z, kind, volume);
            }
        }
        if (self.time + TICK) % FLOOD_TICK == 0 {
            self.flood.step(FLOOD_TICK as f64 * 1e-6);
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
            f.add(&[b.dent.tip, b.dent.flank, b.dent.base]);
        }
        for h in &self.hits {
            f.add(&[h.solid.0 as f64, h.before, h.after]);
        }
        for b in &self.loose.bodies {
            f.add(&b.at.array());
            f.add(&b.speed.array());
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
