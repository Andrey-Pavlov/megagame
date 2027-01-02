//! One vessel: its metal, its rooms and what runs through them.

pub mod bridge;
pub mod faults;
pub mod people;
pub mod teams;

use mechanics::compartments::{Room, Rooms, FUEL_DENSITY, NORMAL, OUTSIDE, WATER_DENSITY};
use mechanics::crew::{Body, Cause, State};
use mechanics::datafile::Entry;
use mechanics::deckplan::{self, box_volume, Built, Part, Rules, Space};
use mechanics::math::{sin_cos, PI};
use mechanics::network::Network;
use mechanics::shell::{Metal, Shell};
use mechanics::chance::Chance;
use mechanics::minds::{Mind, Urge};
use mechanics::control::{turn, Computer};
use mechanics::ducts::share;
use mechanics::duty::News;
use mechanics::plug::Plug;
use mechanics::trained::{Job, Trained};
use mechanics::steady::{brakes, spin, twist};
use mechanics::evacuate::{ways_out, Berth, Passage, Pod, BOARDING};
use mechanics::camera::Camera;
use mechanics::sensors::Sensor;
use mechanics::strike::{Rock, Shot, Strike};
use mechanics::stowed::{faces, Draught, Face, Thing};
use mechanics::space::{v3, V3, ZERO};
use std::collections::{BTreeMap, BTreeSet};
pub use people::{Deeds, Help};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hit,
    Breached,
    NoAir,
    Fire,
    FireOut,
    Blast,
    Crushed,
    Split,
    PowerCut,
    NoPower,
    FuelLeak,
    EngineStopped,
    ReactorHot,
    ReactorOff,
    ReactorOn,
    FansOff,
    TankTorn,
    DoorsClosed,
    DoorsOpened,
    BreaksLoose,
    Overboard,
    Bursts,
    PersonLost,
    Pierced,
    ShellBursts,
    ComputerStops,
    NoComputer,
    Alarm,
    PodLeaves,
    PodLost,
    Patched,
    AirOn,
    AirOff,
    DuctCut,
    WaterMainCut,
    RadiatorsGone,
    JetStuck,
    PlugGone,
    DoorByHand,
    DoorStuck,
    Doused,
    /// A cable or pipe works again. Which net.
    Mended,
    /// Somebody has dressed a wound (1 it holds, 0 it still bleeds), or brought somebody to a bed.
    Dressed,
    Bedded,
    /// Somebody in panic: 1 opens a hatch, 2 leaves in a pod alone, 3 slams a door.
    Panic,
    Shock,
    /// The bridge: seconds until it is here; an order to the helm (see `bridge::code`).
    Spotted,
    Helm,
    NoAnswer,
    /// No cable goes from the bridge to the engine room any more.
    HelmCut,
    CaptainFreezes,
    CaptainGone,
    TakesOver,
    /// The next attack is on its way; the last of it went past, at so many metres.
    MoreComes,
    Missed,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub ship: usize,
    pub kind: Kind,
    pub room: Option<u32>,
    pub time: f64,
    pub value: f64,
}

/// What a letter on the map stands for.
#[derive(Clone, Debug)]
pub struct RoomType {
    pub letter: char,
    pub name: String,
    pub kind: String,
    load: f64,
    air: f64,
    oxygen: f64,
    fuel: f64,
    water: f64,
    flags: String,
    wall: Option<String>,
    /// People in every room of this kind.
    crew: usize,
    /// Beds for the wounded.
    pub beds: usize,
}

/// An object that stands in rooms.
#[derive(Clone, Debug)]
pub struct ItemType {
    pub name: String,
    pub size: V3,
    pub colour: [f64; 3],
    mass: f64,
    /// Acceleration that its fastening holds, in m/s2.
    holds: f64,
    rooms: String,
    /// Share of the squares of a room that have one. Zero: one per room, in the middle.
    share: f64,
    /// Sealed: the pressure difference it holds, in pascal.
    sealed: Option<f64>,
}

pub struct Content {
    metals: Vec<Metal>,
    pub items: Vec<ItemType>,
    pub types: Vec<RoomType>,
    ship: Entry,
    can: Entry,
    pub attacks: Vec<Attack>,
    pub jobs: Vec<Job>,
}

/// Something that comes flying at a ship.
#[derive(Clone, Debug)]
pub struct Attack {
    pub name: String,
    /// Size in metres for a rock, number of shots for the rest.
    pub levels: Vec<f64>,
    rock: bool,
    speed: f64,
    /// Of a shot in kilograms; of a rock per cubic metre.
    mass: f64,
    wide: f64,
    charge: f64,
    fuse: f64,
    strength: f64,
    /// Seconds between the first and the last, and metres to each side of the aim.
    over: f64,
    spread: f64,
    /// Lies in the way of the ship, seen so many seconds before, at this speed of the ship.
    pub ahead: Option<(f64, f64)>,
    /// How many times it comes, seconds between them, and seconds that it is under way.
    salvos: usize,
    every: f64,
    flight: f64,
    /// Every time at the same place.
    same: bool,
}

impl RoomType {
    pub fn has_camera(&self) -> bool {
        self.flags.contains("camera")
    }

    pub fn is_tank(&self) -> bool {
        self.flags.contains("closed")
    }
}

impl Content {
    /// What a captain wants to keep safe.
    /// Names of captains.
    pub fn captains(&self) -> Vec<String> {
        self.ship.text("captains").unwrap_or("").split_whitespace().map(str::to_string).collect()
    }

    pub fn worth(&self) -> &str {
        self.ship.text("worth").unwrap_or("")
    }

    pub fn read(entries: Vec<Entry>) -> Result<Content, String> {
        let (mut metals, mut types, mut items, mut attacks, mut jobs, mut ship, mut can) = (vec![], vec![], vec![], vec![], vec![], None, None);
        for e in entries {
            let or = |key: &str, other: f64| if e.text(key).is_ok() { e.number(key) } else { Ok(other) };
            match e.name.split_once(' ') {
                Some(("metal", name)) => metals.push(Metal {
                    name: name.into(),
                    density: e.above_zero("density")?,
                    yields: e.above_zero("yields")?,
                    stiffness: e.above_zero("stiffness")?,
                    tears: e.above_zero("tears")?,
                    necks: e.number("necks").unwrap_or(0.0),
                    quickens: e.number("quickens").unwrap_or(0.0),
                    shatters: e.text("shatters").is_ok(),
                }),
                Some(("room", letter)) => types.push(RoomType {
                    letter: letter.chars().next().unwrap_or('?'),
                    name: e.text("name")?.into(),
                    kind: e.text("kind")?.into(),
                    load: e.number("load")?,
                    air: or("air", 1.0)?,
                    oxygen: or("oxygen", 0.23)?.min(1.0),
                    fuel: or("fuel", 0.0)?.min(0.95),
                    water: or("water", 0.0)?.min(0.95),
                    flags: e.text("flags").unwrap_or("").into(),
                    wall: e.text("wall").ok().map(str::to_string),
                    crew: or("crew", 0.0)?.max(0.0) as usize,
                    beds: or("beds", 0.0)?.max(0.0) as usize,
                }),
                Some(("item", name)) => {
                    let three = |key: &str| {
                        let v: Vec<f64> = e.text(key)?.split_whitespace().filter_map(|w| w.parse().ok()).filter(|v| *v > 0.0).collect();
                        <[f64; 3]>::try_from(v).map_err(|_| format!("[{}] '{key}' must be three numbers", e.name))
                    };
                    items.push(ItemType {
                        name: name.into(),
                        size: V3::from_array(three("size")?),
                        colour: three("colour")?,
                        mass: e.above_zero("mass")?,
                        holds: e.above_zero("holds")? * 9.81,
                        rooms: e.text("rooms")?.into(),
                        share: e.number("share")?,
                        sealed: if e.text("sealed").is_ok() { Some(e.above_zero("sealed")? * NORMAL) } else { None },
                    })
                }
                Some(("attack", name)) => attacks.push(Attack {
                    name: name.into(),
                    levels: e.text("levels")?.split_whitespace().filter_map(|w| w.parse().ok()).filter(|v| *v > 0.0).collect(),
                    rock: e.text("rock").is_ok(),
                    speed: e.above_zero("speed")?,
                    mass: e.above_zero("mass")?,
                    wide: or("wide", 1.0)?,
                    charge: or("charge", 0.0)?,
                    fuse: or("fuse", 0.0)?,
                    strength: or("strength", 1e6)?,
                    over: or("over", 0.0)?,
                    spread: or("spread", 0.0)?,
                    ahead: if e.text("ahead").is_ok() { Some((e.above_zero("ahead")?, e.above_zero("ship_speed")?)) } else { None },
                    salvos: or("salvos", 1.0)? as usize,
                    every: or("every", 0.0)?,
                    flight: or("flight", 1.0)?,
                    same: e.text("same").is_ok(),
                }),
                Some(("job", name)) => jobs.push(Job {
                    name: name.into(),
                    knows: e.text("knows")?.split_whitespace().filter_map(|w| w.parse().ok()).collect::<Vec<f64>>().try_into()
                        .map_err(|_| format!("[{}] 'knows' must be five numbers", e.name))?,
                    share: e.above_zero("share")?,
                    rooms: e.text("rooms").unwrap_or("").split_whitespace().map(str::to_string).collect(),
                }),
                Some(("ship", _)) => ship = Some(e),
                Some(("can", _)) => can = Some(e),
                _ => return Err(format!("[{}] is not a metal, room, item, attack, job, ship or can", e.name)),
            }
        }
        let (Some(ship), Some(can)) = (ship, can) else { return Err("ships.txt needs a ship and a can".into()) };
        Ok(Content { metals, items, types, ship, can, attacks, jobs })
    }

    fn flagged(&self, flag: &str) -> String {
        self.types.iter().filter(|t| t.flags.contains(flag)).map(|t| t.letter).collect()
    }
}

/// A stream of something into space, for the screen.
#[derive(Clone, Copy, Debug)]
pub struct Jet {
    pub at: V3,
    pub way: V3,
    /// Kilograms per second, and what: 0 air, 1 fuel, 2 water, 3 burning gas.
    pub flow: f64,
    pub what: u8,
}

/// A hole or crack in one plate.
#[derive(Clone, Copy, Debug)]
struct Gap {
    plate: u32,
    area: f64,
    at: V3,
    /// Points from the front room to the back room.
    way: V3,
}

/// How many times its length a loose cable or hose around a cut can bridge.
const DANGLES: f64 = 1.5;

#[derive(Clone)]
struct Line {
    net: Network,
    /// The bar under each stretch and the room it runs through.
    bars: Vec<(u32, u32)>,
    /// Stretches with a loose cable or hose around the cut.
    spliced: BTreeSet<u32>,
    source_room: u32,
}

/// For every room the quickest way: on foot to a pod, first to a suit and then
/// to a pod, only to a suit, and to a pod in a suit.
#[derive(Clone, Default)]
struct Ways {
    on: bool,
    walk: Vec<(f64, u32)>,
    dress: Vec<(f64, u32)>,
    suits: Vec<(f64, u32)>,
    suited: Vec<(f64, u32)>,
    passages: Vec<Passage>,
}

/// Seconds that things take, from the file.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub thinks: f64,
    pub backup_thinks: f64,
    doors: f64,
    valve: f64,
    pod_speed: f64,
    suit_on: f64,
    patch: f64,
    mend: f64,
    duct: f64,
    sprinkler: f64,
    pump: f64,
    radiators: f64,
    jet_push: f64,
    astern: f64,
    answers: f64,
    most_turn: f64,
    slips: f64,
}

/// A steering jet with its own tank.
#[derive(Clone, Copy, Debug)]
pub struct SteeringJet {
    pub plate: u32,
    pub room: u32,
    /// Seconds that it can still fire.
    pub left: f64,
    pub on: bool,
    /// Its cable is cut while it fires, so nobody can stop it.
    pub stuck: bool,
}

#[derive(Clone)]
pub struct Vessel {
    pub built: Built,
    /// Lowest corner of the hull as it was built, without wings.
    low: V3,
    /// Where each corner was when it was built, in the ship's own space.
    pub homes: Vec<V3>,
    /// Where each plate was built, for the map, and what it faces. Torn plates get new corners, this stays.
    spots: Vec<[f64; 4]>,
    /// The two sides of each plate as built, in squares and decks.
    spans: Vec<[[f64; 3]; 2]>,
    /// The middle of the ship across, in squares.
    middle: f64,
    pub kinds: Vec<RoomType>,
    pub rooms: Rooms,
    /// Pressure difference that each plate was built to carry.
    carries: Vec<f64>,
    ways: BTreeMap<(u32, u32), usize>,
    gaps: Vec<Vec<Gap>>,
    loads: Vec<(u32, f64)>,
    kicks: Vec<(u32, V3)>,
    /// What walls hold that carry pressure without notice.
    holds: Vec<(u32, V3)>,
    pub jets: Vec<Jet>,
    power: Option<Line>,
    fuel: Option<Line>,
    coolant: Option<Line>,
    /// Ventilation, which also carries oxygen from the stores, and the water main.
    ducts: Option<Line>,
    main: Option<Line>,
    /// Whether the ventilation is on, and rooms where the sprinklers run.
    pub fans: bool,
    pub sprinklers: Vec<bool>,
    radiators: Vec<u32>,
    pub cooled: bool,
    pub steering: Vec<SteeringJet>,
    pub spin: V3,
    /// Solid objects, and the plates around each room that they can bump into.
    pub things: Vec<Thing>,
    pub thing_homes: Vec<V3>,
    plates_of_room: Vec<Vec<u32>>,
    pub overboard: usize,
    pub crew: Vec<Body>,
    /// One for each of the crew: character and fright, and what they do for others.
    pub minds: Vec<Mind>,
    pub helping: Vec<Option<Help>>,
    /// Per room where the last clear-headed person went.
    followed: Vec<Option<u32>>,
    /// Per room the pressure and the dead of a moment ago.
    was_like: Vec<(f64, usize)>,
    /// Holes that somebody has covered.
    pub patched: BTreeMap<u32, Plug>,
    /// What everybody has learned. Doors that somebody has already tried by hand.
    pub skills: Vec<Trained>,
    futile: BTreeSet<(u32, u32)>,
    /// Per room: cans of foam and balloons, and seconds left in the extinguisher.
    pub kits: Vec<[u8; 2]>,
    pub agent: Vec<f64>,
    pub deeds: Deeds,
    /// Rooms that get gas from the oxygen store, and bays whose pods wait until they are full.
    /// One per room: pressure (1 is normal), kelvin, fire in megawatt, people with
    /// air and people without. This is all that the computer knows of a room.
    pub sensors: Vec<Sensor<5>>,
    /// Cameras, in the rooms that everybody uses.
    pub cameras: Vec<Option<Camera>>,
    /// Ends of cut cables: the corner, the room, and seconds that it stays live.
    live: Vec<(u32, u32, f64)>,
    pub airing: Vec<bool>,
    pub holding: Vec<bool>,
    /// Rooms that the player has sent the medics to, and the repair crews. And free beds per room.
    pub tending: Vec<bool>,
    pub mending: Vec<bool>,
    /// Rooms whose floor is pumped dry, and rooms that the computer has taken the current from.
    pub pumping: Vec<bool>,
    pub unplugged: Vec<bool>,
    /// What the teams have heard, and for each the way to where it is needed: first aid, fire, holes, cables and pipes.
    news: [News; 4],
    ways_to: [Vec<(f64, u32)>; 4],
    ordered: bool,
    /// Who has the watch on the bridge: rooms that are reported to lose air, and whether they stopped the ventilation for it.
    losing: News,
    watch_stopped: bool,
    /// Cuts worth mending as of the last look.
    found_cuts: Vec<(usize, u32, u32)>,
    pub beds: Vec<usize>,
    /// Speed of every room a moment ago.
    before: Vec<V3>,
    looked_for_beds: u32,
    /// The way to the nearest bed.
    to_bed: Vec<(f64, u32)>,
    /// What is flying at it, and the cables and pipes that a shot has cut.
    pub strike: Strike,
    severed: BTreeSet<u32>,
    seen_holes: usize,
    seen_bursts: usize,
    /// For each door whether it is shut, and for each room whether its hatch to space is open.
    shut: Vec<bool>,
    /// Lengthwise part of the ship that each room is in, counted from the stern.
    pub sections: Vec<usize>,
    /// Squares from the stern where the bulkheads are.
    pub walls: Vec<usize>,
    pub hatches: Vec<bool>,
    pub powered: Vec<bool>,
    /// Reached by a working computer and by electricity, if only from a battery.
    pub obeys: Vec<bool>,
    /// The first is the main one, the others are backups.
    pub computers: Vec<Computer>,
    /// Cables between the computers and every room.
    data: Option<Line>,
    pub battery_power: Vec<bool>,
    batteries: usize,
    /// How far each door, hatch and the fuel valve are open, from 0 to 1.
    ajar: Vec<f64>,
    hatch_ajar: Vec<f64>,
    valve_open: f64,
    pub timing: Timing,
    /// The alarm is on: who hears it goes to the escape pods.
    pub alarm: bool,
    pub pods: Vec<Pod>,
    /// Suit lockers: the solid object, and how many suits are left.
    pub lockers: Vec<(u32, usize)>,
    suit_kind: u16,
    /// People who left the ship through a hole in a suit.
    pub flown: usize,
    /// Kicks of pods that leave: the pod bay, the force and the seconds it still lasts.
    recoils: Vec<(u32, V3, f64)>,
    passages: Vec<Passage>,
    pub doors_shut: bool,
    pub valves_shut: bool,
    pub engines: bool,
    pub engine_runs: bool,
    pub reactor_heat: f64,
    pub reactor_on: bool,
    pub engine_push: f64,
    /// Where the lever of the engine is, from -1 to 1.
    pub throttle: f64,
    /// Somebody commands the ship. Without a bridge it pushes on, as fast as it can.
    pub bridge: Option<bridge::Bridge>,
    breached: Vec<bool>,
    airless: Vec<bool>,
    was_burning: Vec<f64>,
    crushed: Vec<bool>,
    pub pieces: Vec<f64>,
    seen_torn: usize,
    torn_from: BTreeMap<u32, usize>,
    pub events: Vec<Event>,
    pub mass: f64,
    /// All that gas, liquids and engines have added to the movement, for checks.
    pub given: V3,
    /// Highest pressure that any room had, in times normal.
    pub worst_pressure: f64,
}

/// Rooms are worked out this often, and slower things less often still.
pub const ROOM_STEP: f64 = 0.004;
/// Heat of a kilogram of explosive, in joule.
const EXPLODES: f64 = 4.2e6;
/// Seconds that an extinguisher lasts (WPI and EKU study).
const EMPTIES: f64 = 13.4;
/// Joule that a kilogram of sprayed water takes out of a fire: most of it turns to steam.
const STEAM: f64 = 1.4e6;
/// Chance that a hole in a wall of a room breaks the sensors there.
const SPLINTERED: f64 = 0.02;
/// Seconds until a breaker takes the current off a cut cable. It needs the computer.
const BREAKER: f64 = 1.0;
/// Square metres of the pipe from the oxygen stores to a room.
const AIR_PIPE: f64 = 0.012;
/// Square metres of a hatch to space.
const HATCH: f64 = 3.0;
/// Metres from somebody at which a splinter and a whole shot kill, and up to which they wound.
/// In wars about three are wounded for each one killed by splinters; the rest is an estimate.
const DEADLY: ((f64, f64), (f64, f64)) = ((0.2, 0.45), (0.4, 0.9));
/// Stretch of a wall that one can see as a dent.
const BENT: f64 = 0.08;
/// Metres per second that people run inside a ship.
const RUNS: f64 = 3.0;
/// Speed at which somebody who floats can still get hold of the floor, and the seconds that takes.
const GRABS: f64 = 4.0;
const GETS_UP: f64 = 1.5;
/// Pressure difference at which a shut door can still be pushed open, and the seconds that takes.
const BY_HAND: f64 = 0.1 * NORMAL;
const OPENS: f64 = 1.5;
/// Square metres of a hole that somebody in a suit fits through, the speed that
/// they fly at (m/s) and how fast they speed up (m/s2).
const FITS: f64 = 0.6;
const FLIES: f64 = 5.0;
const JETS: f64 = 2.5;
/// Nobody starts on a way to a suit that takes longer than they can think without air.
const BREATH: f64 = 14.0;
/// Weight of a pod with people, in kilograms.
const POD: f64 = 3000.0;
/// Seconds in which a pod speeds up.
const LAUNCH: f64 = 0.4;
/// Metal carries this much more pressure than it was built for without notice.
const UNNOTICED: f64 = 0.3 * NORMAL;

impl Vessel {
    pub fn ship(content: &Content, fine: usize, dt: f64) -> Result<Vessel, String> {
        let rules = Rules {
            tall: content.flagged("tall"),
            closed: content.flagged("closed"),
            windows: content.flagged("windows"),
            halls: content.flagged("hall"),
            walls: content.types.iter().filter_map(|t| Some((t.letter, t.wall.clone()?))).collect(),
        };
        let built = deckplan::build(&content.ship, &rules, content.metals.clone(), fine, dt)?;
        let mut kinds = vec![];
        for s in &built.spaces {
            let t = content.types.iter().find(|t| t.letter == s.letter);
            kinds.push(t.ok_or(format!("no [room {}]", s.letter))?.clone());
        }
        let mut v = Vessel::with(built, kinds);
        v.engine_push = content.ship.number("engine")?;
        v.lay_lines();
        v.fix_doors();
        let e = &content.ship;
        v.timing = Timing {
            thinks: e.above_zero("thinks")?, backup_thinks: e.above_zero("backup_thinks")?, doors: e.above_zero("door_moves")?,
            valve: e.above_zero("valve_moves")?, pod_speed: e.above_zero("pod_speed")?, suit_on: e.above_zero("suit_on")?, patch: e.above_zero("patch")?, mend: e.above_zero("mend")?, duct: e.above_zero("duct")?, sprinkler: e.above_zero("sprinkler")?, pump: e.above_zero("pump")?,
            radiators: e.above_zero("radiators_needed")?, jet_push: e.above_zero("jet_push")?,
            astern: e.above_zero("astern")?, answers: e.above_zero("engine_answers")?, most_turn: e.above_zero("most_turn")?, slips: if e.text("slips").is_ok() { 1.0 } else { 0.0 },
        };
        let walls: Vec<usize> = content.ship.text("bulkheads").unwrap_or("").split_whitespace().filter_map(|w| w.parse().ok()).collect();
        v.walls = walls.clone();
        for (s, to) in v.built.spaces.iter().zip(&mut v.sections) {
            let first = s.squares.iter().map(|q| q[0]).min().unwrap_or(0);
            *to = walls.iter().filter(|w| **w <= first).count();
        }
        v.furnish(content);
        v.fit_out(content)?;
        v.widths();
        Ok(v)
    }

    /// A closed can: a round wall with a lid and a bottom.
    pub fn can(content: &Content, dt: f64, powder: f64) -> Result<Vessel, String> {
        let e = &content.can;
        let (radius, height) = (e.above_zero("radius")?, e.above_zero("height")?);
        let round = e.above_zero("squares_round")? as u32 / 4 * 4;
        let up = e.above_zero("squares_up")? as u32;
        let metal = content.metals.iter().position(|m| Ok(m.name.as_str()) == e.text("metal")).ok_or("can: unknown metal")? as u8;
        let (wall, lid) = (e.above_zero("wall")?, e.above_zero("lid")?);
        let mut shell = Shell { metals: content.metals.clone(), rib_height: wall, ..Shell::default() };
        for k in 0..=up {
            for i in 0..round {
                let (s, c) = sin_cos(2.0 * PI * i as f64 / round as f64);
                shell.add_joint(v3(c * radius, (k as f64 / up as f64 - 0.5) * height, s * radius));
            }
        }
        let mut sides = vec![];
        for k in 0..up {
            for i in 0..round {
                let (a, b) = (k * round + i, k * round + (i + 1) % round);
                // Real sheet is never equally thick everywhere; that decides where it splits.
                let odd = 1.0 + 0.06 * sin_cos(i as f64 * 2.4 + k as f64 * 1.7).0;
                shell.add_plate([a, a + round, b + round, b], metal, wall * odd);
                sides.push([OUTSIDE, 0]);
            }
        }
        // Lids: a square net whose rim is the ring of the wall.
        let side = round / 4;
        for top in [false, true] {
            let ring = if top { up * round } else { 0 };
            let y = if top { 0.5 } else { -0.5 } * height;
            let mut at = BTreeMap::new();
            for a in 0..=side {
                for b in 0..=side {
                    // Walk around the edge of the square to find the joint of the ring.
                    let rim = if b == 0 { Some(a) } else if a == side { Some(side + b) }
                        else if b == side { Some(3 * side - a) } else if a == 0 { Some(4 * side - b) } else { None };
                    let id = rim.map_or_else(|| {
                        let (u, w) = (2.0 * a as f64 / side as f64 - 1.0, 2.0 * b as f64 / side as f64 - 1.0);
                        // The square is turned so that its corner (0, 0) lies at angle zero.
                        let far = u.abs().max(w.abs()) / (u * u + w * w).sqrt().max(1e-9);
                        let soft = far + (1.0 - far) * 0.35;
                        let (x, z) = (u * soft, w * soft);
                        let (s, c) = sin_cos(0.75 * PI);
                        shell.add_joint(v3((x * c - z * s) * radius * 0.96, y, (x * s + z * c) * radius * 0.96))
                    }, |r| ring + r % round);
                    at.insert((a, b), id);
                }
            }
            for a in 0..side {
                for b in 0..side {
                    let four = [at[&(a, b)], at[&(a + 1, b)], at[&(a + 1, b + 1)], at[&(a, b + 1)]];
                    let id = shell.add_plate(four, metal, lid);
                    let out = shell.normal(&shell.plates[id as usize]).y * y > 0.0;
                    sides.push(if out { [OUTSIDE, 0] } else { [0, OUTSIDE] });
                }
            }
        }
        let count = sides.len();
        shell.finish(dt);
        let volume = PI * radius * radius * height;
        let built = Built {
            shell, sides, parts: vec![Part::Hull; count], doors: vec![],
            spaces: vec![Space { letter: 'c', squares: vec![], boxes: vec![], volume, hub: 0 }],
            length: 2.0 * radius, width: 2.0 * radius, height,
        };
        let kind = RoomType {
            letter: 'c', name: "can".into(), kind: "can".into(), load: 0.0, air: 1.0, oxygen: 0.23,
            fuel: 0.0, water: 0.0, flags: String::new(), wall: None, crew: 0, beds: 0,
        };
        let mut v = Vessel::with(built, vec![kind]);
        // The powder turns into hot gas at once.
        let grams = powder.clamp(0.0, 20.0) / 1000.0;
        let r = &mut v.rooms.rooms[0];
        let heat = (r.gas * 718.0 * r.heat + grams * e.above_zero("powder_heat")?) / ((r.gas + grams) * 718.0);
        r.gas += grams;
        r.heat = heat.min(3000.0);
        r.smoke = grams;
        v.engines = false;
        Ok(v)
    }

    fn with(mut built: Built, kinds: Vec<RoomType>) -> Vessel {
        let mut rooms = Rooms::default();
        let cameras = kinds.iter().enumerate().map(|(r, k)| k.has_camera().then(|| Camera::new(r as u64))).collect();
        for (s, t) in built.spaces.iter().zip(&kinds) {
            let wet = t.fuel + t.water;
            let mut r = Room::with_gas(s.volume * (1.0 - wet), t.air * NORMAL, t.oxygen);
            (r.volume, r.built) = (s.volume, s.volume);
            r.fuel = t.fuel * s.volume * FUEL_DENSITY;
            r.water = t.water * s.volume * WATER_DENSITY;
            // Machines, cargo and liquid rest on the corners of the room.
            let each = (t.load * s.volume + r.fuel + r.water) / (8 * s.boxes.len()).max(1) as f64;
            for c in s.boxes.iter().flatten() {
                built.shell.load(*c, each);
            }
            rooms.rooms.push(r);
        }
        built.shell.loaded();
        let carries = built.sides.iter().map(|[f, b]| rooms.pressure(*b) - rooms.pressure(*f)).collect();
        let n = kinds.len();
        Vessel {
            mass: built.shell.joints.iter().map(|j| j.mass).sum(),
            spots: vec![],
            spans: vec![],
            middle: 0.0,
            homes: built.shell.joints.iter().map(|j| j.at).collect(),
            built, kinds, rooms, carries, ways: BTreeMap::new(), gaps: vec![], loads: vec![], kicks: vec![], holds: vec![], jets: vec![],
            low: ZERO, things: vec![], thing_homes: vec![], plates_of_room: vec![], overboard: 0, crew: vec![], minds: vec![], helping: vec![], followed: vec![None; n], was_like: vec![(1.0, 0); n], patched: BTreeMap::new(), skills: vec![], futile: BTreeSet::new(), kits: vec![[2, 1]; n], agent: vec![EMPTIES; n], deeds: Deeds::default(), sensors: (0..n as u64).map(Sensor::new).collect(), cameras, live: vec![], airing: vec![false; n], holding: vec![false; n], tending: vec![false; n], mending: vec![false; n], pumping: vec![false; n], unplugged: vec![false; n], news: Default::default(), ways_to: Default::default(), ordered: false, losing: News::default(), watch_stopped: false, found_cuts: vec![], beds: vec![0; n], before: vec![], looked_for_beds: 0, to_bed: vec![], strike: Strike::new(11), severed: Default::default(), seen_holes: 0, seen_bursts: 0, shut: vec![], sections: vec![0; n], walls: vec![], hatches: vec![false; n], power: None, fuel: None, coolant: None, ducts: None, main: None, fans: true, sprinklers: vec![false; n], radiators: vec![], cooled: true, steering: vec![], spin: ZERO, powered: vec![true; n],
            obeys: vec![true; n], computers: vec![], data: None, battery_power: vec![true; n], batteries: usize::MAX, ajar: vec![], hatch_ajar: vec![0.0; n], valve_open: 1.0,
            timing: Timing::default(), alarm: false, pods: vec![], lockers: vec![], suit_kind: 0, flown: 0, recoils: vec![], passages: vec![], doors_shut: false, valves_shut: false,
            engines: true, engine_runs: true, reactor_heat: 600.0, reactor_on: true, engine_push: 0.0, throttle: 1.0, bridge: None,
            breached: vec![false; n], airless: vec![false; n], was_burning: vec![0.0; n], crushed: vec![false; n],
            pieces: vec![1.0], seen_torn: 0, torn_from: BTreeMap::new(), events: vec![], worst_pressure: 1.0, given: ZERO,
        }
    }

    /// Puts objects in the rooms, always the same way.
    fn furnish(&mut self, content: &Content) {
        let mut chance = Chance::new(7);
        let shell = &mut self.built.shell;
        for (r, s) in self.built.spaces.iter().enumerate() {
            let suits: Vec<(usize, &ItemType)> = content.items.iter().enumerate().filter(|(_, i)| i.rooms.contains(s.letter)).collect();
            // The lower four corners of a box, going around.
            let floor = |b: &[u32; 8]| [b[0], b[1], b[5], b[4]];
            let mut put = |kind: usize, i: &ItemType, b: &[u32; 8]| {
                let mut t = Thing::fixed(kind as u16, r as u32, i.size, i.mass, i.holds, floor(b), shell);
                t.sealed = i.sealed.map(|holds| (NORMAL, holds));
                self.things.push(t);
            };
            let mut busy = vec![];
            for (kind, i) in suits.iter().filter(|(_, i)| i.share == 0.0) {
                let middle = s.boxes.iter().fold(ZERO, |m, b| m + self.homes[b[0] as usize]) * (1.0 / s.boxes.len() as f64);
                let low = s.boxes.iter().map(|b| self.homes[b[0] as usize].y).fold(f64::MAX, f64::min);
                let far = |b: &&[u32; 8]| {
                    let d = self.homes[b[0] as usize] - v3(middle.x, low, middle.z);
                    v3(d.x, 10.0 * d.y, d.z).length()
                };
                if let Some(b) = s.boxes.iter().min_by(|a, b| far(a).total_cmp(&far(b))) {
                    put(*kind, i, b);
                    let at = self.homes[b[0] as usize];
                    busy.push((at, i.size));
                }
            }
            for b in &s.boxes {
                let at = self.homes[b[0] as usize];
                let near = |(m, size): &(V3, V3)| (at.x - m.x).abs() < size.x / 2.0 + 2.0 && (at.z - m.z).abs() < size.z / 2.0 + 2.0;
                let mut draw = chance.next();
                if busy.iter().any(near) {
                    continue;
                }
                for (kind, i) in suits.iter().filter(|(_, i)| i.share > 0.0) {
                    if draw < i.share {
                        put(*kind, i, b);
                        break;
                    }
                    draw -= i.share;
                }
            }
        }
        // People stand spread over their room.
        if let Some(kind) = content.items.iter().position(|i| i.name == "person") {
            for (r, s) in self.built.spaces.iter().enumerate() {
                let boxes: Vec<&[u32; 8]> = s.boxes.iter().collect();
                let count = self.kinds[r].crew.min(boxes.len());
                for n in 0..count {
                    let b = boxes[(2 * n + 1) * boxes.len() / (2 * count)];
                    let i = &content.items[kind];
                    self.crew.push(Body::new(self.things.len() as u32));
                    self.things.push(Thing::fixed(kind as u16, r as u32, i.size, i.mass, i.holds, [b[0], b[1], b[5], b[4]], &mut self.built.shell));
                }
            }
        }
        self.minds = (0..self.crew.len() as u64).map(Mind::new).collect();
        self.skills = self.crew.iter().zip(&self.minds).enumerate().map(|(n, (b, m))| {
            Trained::new(n as u64, m.nature, &content.jobs, &self.kinds[self.things[b.thing as usize].room as usize].kind)
        }).collect();
        self.helping = vec![None; self.crew.len()];
        self.beds = self.kinds.iter().map(|k| k.beds).collect();
        let hull = self.built.parts.iter().zip(&self.built.shell.plates).filter(|p| *p.0 != Part::Wing).flat_map(|p| p.1.corners);
        self.low = hull.map(|c| self.homes[c as usize]).fold(v3(1e9, 1e9, 1e9), |l, p| l.min(p));
        self.spots = self.built.shell.plates.iter().map(|p| {
            let c = p.corners.map(|c| self.homes[c as usize] - self.low);
            let (at, out) = ((c[0] + c[1] + c[2] + c[3]) * 0.25, (c[2] - c[0]).cross(c[3] - c[1]).array().map(f64::abs));
            let faces = (0..3).max_by(|a, b| out[*a].total_cmp(&out[*b])).unwrap_or(0);
            [at.x / 2.0, at.y / 3.0, at.z / 2.0, faces as f64]
        }).collect();
        self.spans = self.built.shell.plates.iter().map(|p| {
            let c = p.corners.map(|c| self.homes[c as usize]);
            [(c[1] - c[0] + c[2] - c[3]) * 0.5, (c[3] - c[0] + c[2] - c[1]) * 0.5].map(|s| [s.x / 2.0, s.y / 3.0, s.z / 2.0])
        }).collect();
        let across = self.spots.iter().map(|s| s[2]);
        self.middle = (across.clone().fold(f64::MAX, f64::min) + across.fold(f64::MIN, f64::max)) * 0.5;
        self.thing_homes = self.things.iter().map(|t| t.at).collect();
        self.plates_of_room = vec![vec![]; self.kinds.len()];
        for (p, [front, back]) in self.built.sides.iter().enumerate().filter(|(_, s)| s[0] != s[1]) {
            for r in [front, back] {
                if *r != OUTSIDE {
                    self.plates_of_room[*r as usize].push(p as u32);
                }
            }
        }
        self.mass = self.built.shell.joints.iter().map(|j| j.mass).sum();
    }

    /// Computers, escape pods and the ways to walk.
    fn fit_out(&mut self, content: &Content) -> Result<(), String> {
        let rack = content.items.iter().position(|i| i.name == "computer rack");
        for room in self.rooms_of("computer").collect::<Vec<_>>() {
            let racks = (0..self.things.len() as u32).filter(|t| {
                let t = &self.things[*t as usize];
                t.room == room && Some(t.kind as usize) == rack
            }).collect();
            self.computers.push(Computer { room, racks, battery: content.ship.above_zero("battery")?, works: true });
        }
        let kind = |name: &str| content.items.iter().position(|i| i.name == name).map(|k| k as u16);
        let suits = content.ship.above_zero("suits")? as usize;
        let locker = content.items.iter().find(|i| i.name == "suit locker").ok_or("no [item suit locker]")?;
        for w in content.ship.text("suit_lockers")?.split_whitespace() {
            let (letter, count) = (w.chars().next().unwrap_or(' '), w[1..].parse::<usize>().map_err(|_| format!("suit_lockers: '{w}'"))?);
            // Spread over the rooms of this kind.
            let rooms: Vec<usize> = (0..self.kinds.len()).filter(|r| self.kinds[*r].letter == letter).collect();
            for n in 0..count.min(100) {
                let Some(&r) = rooms.get((2 * n + 1) * rooms.len() / (2 * count)) else { return Err(format!("suit_lockers: no room {letter}")) };
                let boxes = &self.built.spaces[r].boxes;
                let b = boxes[(3 * n + 1) % boxes.len()];
                self.things.push(Thing::fixed(kind("suit locker").unwrap_or(0), r as u32, locker.size, locker.mass, locker.holds, [b[0], b[1], b[5], b[4]], &mut self.built.shell));
                self.thing_homes.push(self.things[self.things.len() - 1].at);
            }
        }
        self.lockers = self.things.iter().enumerate().filter(|(_, t)| Some(t.kind) == kind("suit locker")).map(|(n, _)| (n as u32, suits)).collect();
        self.suit_kind = kind("spacesuit").ok_or("no [item spacesuit]")?;
        let seats = content.ship.above_zero("pod_seats")? as usize;
        let shell = &self.built.shell;
        for room in self.rooms_of("pods").collect::<Vec<_>>() {
            for p in &self.plates_of_room[room as usize] {
                let normal = shell.normal(&shell.plates[*p as usize]).unit();
                // On the sides of the hull, not on a roof.
                if self.built.sides[*p as usize].contains(&OUTSIDE) && self.built.parts[*p as usize] == Part::Hull && normal.z.abs() > 0.7 {
                    self.pods.push(Pod::new(room, *p, seats, ZERO, ZERO));
                }
            }
        }
        for d in &self.built.doors {
            let at = |r: u32| self.homes[self.built.spaces[r as usize].hub as usize];
            self.passages.push(Passage { a: d.a, b: d.b, seconds: (at(d.a) - at(d.b)).length().max(3.0) / RUNS });
        }
        self.radiators = (0..self.built.parts.len() as u32).filter(|p| {
            let plate = &self.built.shell.plates[*p as usize];
            self.built.parts[*p as usize] == Part::Wing && self.built.shell.metals[plate.metal as usize].name == "aluminium"
        }).collect();
        let lasts = content.ship.above_zero("jet_lasts")?;
        for x in content.ship.text("jets_at")?.split_whitespace().filter_map(|w| w.parse::<f64>().ok()) {
            // The plates that lie farthest out in each of four directions.
            let shell = &self.built.shell;
            let goal = (x - self.built.length / 4.0) * 2.0;
            for way in [v3(0.0, 1.0, 0.0), v3(0.0, -1.0, 0.0), v3(0.0, 0.0, 1.0), v3(0.0, 0.0, -1.0)] {
                let best = (0..self.built.parts.len()).filter(|p| self.built.parts[*p] == Part::Hull && shell.normal(&shell.plates[*p]).unit().dot(way).abs() > 0.8)
                    .map(|p| (shell.middle(&shell.plates[p]), p)).filter(|(m, _)| (m.x - goal).abs() < 2.0).max_by(|a, b| a.0.dot(way).total_cmp(&b.0.dot(way)).then(b.1.cmp(&a.1)));
                if let Some((_, p)) = best {
                    let room = self.built.sides[p][0].min(self.built.sides[p][1]);
                    self.steering.push(SteeringJet { plate: p as u32, room, left: lasts, on: false, stuck: false });
                }
            }
        }
        self.move_pods(0.0);
        self.sense(0.0);
        Ok(())
    }

    /// Doors, hatches and the valve turn, computers live or stop.
    pub fn controls(&mut self, seconds: f64) {
        for n in 0..self.ajar.len() {
            let d = self.built.doors[n];
            let power = [d.a, d.b].iter().any(|r| self.powered[*r as usize] || self.battery_power[*r as usize]);
            turn(&mut self.ajar[n], !self.shut[n], power, self.timing.doors, seconds);
        }
        for r in 0..self.hatches.len() {
            turn(&mut self.hatch_ajar[r], self.hatches[r], self.powered[r] || self.battery_power[r], self.timing.doors, seconds);
        }
        turn(&mut self.valve_open, !self.valves_shut, true, self.timing.valve, seconds);
        // Gas from the oxygen stores: air for who is trapped, and food for a fire.
        for r in (0..self.airing.len() as u32).filter(|r| self.airing[*r as usize]).collect::<Vec<_>>() {
            let store = self.store();
            let there = self.ducts.as_ref().is_some_and(|d| d.net.fed[self.built.spaces[r as usize].hub as usize]);
            let given = store.filter(|_| there).map_or(0.0, |s| self.rooms.pipe(s, r, AIR_PIPE, 0.95 * NORMAL, seconds));
            if store.is_none() {
                self.airing[r as usize] = false;
                self.say(Kind::AirOff, Some(r), given);
            }
        }
        self.ventilate(seconds);
        self.sprinkle(seconds);
        self.pump(seconds);
        let any = self.working().is_some();
        for n in 0..self.computers.len() {
            let c = &mut self.computers[n];
            let r = &self.rooms.rooms[c.room as usize];
            c.racks.retain(|t| self.things[*t as usize].floor.is_some());
            let fit = r.volume > 0.4 * r.built && r.heat < 420.0;
            if c.step(fit, self.powered[c.room as usize], seconds) {
                let room = c.room;
                if let Some(line) = &mut self.data {
                    line.net.sources.retain(|s| *s != self.built.spaces[room as usize].hub);
                    line.net.refresh();
                }
                self.say(Kind::ComputerStops, Some(room), n as f64);
            }
        }
        if any && self.working().is_none() {
            self.say(Kind::NoComputer, None, 0.0);
        }
    }

    /// The fans join all rooms that the duct still reaches. Where the doors are
    /// shut a flap closes the duct too; a shut bulkhead does not do that.
    fn ventilate(&mut self, seconds: f64) {
        let Some(line) = self.ducts.as_ref().filter(|_| self.fans) else { return };
        // Looking through the doors once is enough for all rooms, see `sealed`.
        let (mut doors, mut open) = (vec![false; self.kinds.len()], vec![false; self.kinds.len()]);
        for (n, d) in self.built.doors.iter().enumerate().filter(|(_, d)| self.built.shell.plates[d.plate as usize].alive) {
            for r in [d.a, d.b] {
                if let Some(has) = doors.get_mut(r as usize) {
                    *has = true;
                    open[r as usize] |= !self.shut[n];
                }
            }
        }
        let rooms: Vec<u32> = (0..self.kinds.len())
            .filter(|r| !self.kinds[*r].is_tank() && line.net.fed[self.built.spaces[*r].hub as usize] && (open[*r] || !doors[*r])).map(|r| r as u32).collect();
        share(&mut self.rooms, &rooms, self.timing.duct, seconds);
    }

    /// Water from the tank into rooms: it takes heat away, and it stays there.
    fn sprinkle(&mut self, seconds: f64) {
        let Some(line) = &self.main else { return };
        let source = line.source_room as usize;
        for r in (0..self.sprinklers.len()).filter(|r| self.sprinklers[*r] && line.net.fed[self.built.spaces[*r].hub as usize]) {
            let water = (self.timing.sprinkler * seconds).min(self.rooms.rooms[source].water);
            self.rooms.rooms[source].water -= water;
            self.rooms.rooms[r].water += water;
            self.rooms.douse(r as u32, water * STEAM, seconds);
        }
    }

    /// Steering jets brake the spin of the ship as long as the computer reaches them,
    /// or turn and push it the way the captain wants.
    fn steer(&mut self, look: bool) {
        if self.steering.is_empty() {
            return;
        }
        let craft = if self.bridge.is_some() && look { Some(self.craft()) } else { None };
        let (turn, slip) = craft.map_or((ZERO, ZERO), |c| self.wanted(c.up, c.starboard()));
        let shell = &self.built.shell;
        let along = |r: usize| self.built.spaces[r].boxes.first().map(|b| (shell.joints[b[1] as usize].at - shell.joints[b[0] as usize].at).unit());
        let points: Vec<(V3, V3, f64)> = if look { shell.joints.iter().filter(|j| j.plates > 0).map(|j| (j.at, j.speed, j.mass)).collect() } else { vec![] };
        let mass: f64 = points.iter().map(|p| p.2).sum();
        let middle = points.iter().fold(ZERO, |s, p| s + p.0 * (p.2 / mass));
        if look {
            let ahead = along(self.steering[0].room as usize).unwrap_or(V3::axis(0));
            let side = ahead.cross(V3::axis(1)).unit();
            self.spin = spin(&points, [ahead, side, side.cross(ahead)]);
        }
        let mut news = vec![];
        for n in 0..self.steering.len() {
            let mut j = self.steering[n];
            let plate = shell.plates[j.plate as usize];
            if !plate.alive || j.left <= 0.0 {
                j.on = false;
            } else {
                let out = shell.normal(&plate).unit() * if self.built.sides[j.plate as usize][0] == OUTSIDE { 1.0 } else { -1.0 };
                if self.obeys[j.room as usize] {
                    if look {
                        let (arm, more) = (shell.middle(&plate) - middle, self.spin - turn);
                        j.on = self.pieces.iter().filter(|p| **p > 0.08).count() < 2
                            && (brakes(more, arm, -out) || -out.dot(slip) > 0.7 && !brakes(-more, arm, -out));
                    }
                    j.stuck = false;
                } else if j.on && !j.stuck {
                    j.stuck = true;
                    news.push(j.room);
                }
                if j.on {
                    j.left -= ROOM_STEP;
                    let push = out * -self.timing.jet_push;
                    self.recoils.push((j.room, push, ROOM_STEP));
                    self.jets.push(Jet { at: shell.middle(&plate), way: out, flow: 60.0, what: 3 });
                }
            }
            self.steering[n] = j;
        }
        for r in news {
            self.say(Kind::JetStuck, Some(r), 0.0);
        }
    }

    /// The oxygen store that has the most pressure left.
    pub fn store(&self) -> Option<u32> {
        self.rooms_of("oxygen").filter(|r| self.rooms.pressure(*r) > 1.5 * NORMAL).max_by(|a, b| self.rooms.pressure(*a).total_cmp(&self.rooms.pressure(*b)).then(b.cmp(a)))
    }

    /// Number of the computer that is in charge: the first that works.
    pub fn working(&self) -> Option<usize> {
        self.computers.iter().position(|c| c.works)
    }

    /// How long that computer takes for one order.
    pub fn thinks(&self) -> f64 {
        if self.working() == Some(0) { self.timing.thinks } else { self.timing.backup_thinks }
    }

    /// Cables and pipes for the map: 0 control, 1 power, 2 fuel, 3 cooling water,
    /// 4 air ducts, 5 water main. Per stretch both ends in squares from the stern,
    /// decks from below and squares across; then 0 cut, 1 fed, 2 not fed; then how many
    /// stretches the first end lies behind the source. It flows from the first end to the other.
    pub fn system(&self, which: usize) -> Vec<[f64; 8]> {
        let Some(line) = [&self.data, &self.power, &self.fuel, &self.coolant, &self.ducts, &self.main].get(which).and_then(|l| l.as_ref()) else { return vec![] };
        let place = |j: u32| {
            let p = self.homes[j as usize] - self.low;
            [p.x / 2.0, p.y / 3.0, p.z / 2.0]
        };
        let behind = line.net.behind();
        line.net.stretches.iter().map(|s| {
            let far = |j: u32| behind[j as usize].unwrap_or(u32::MAX);
            let (from, to) = if far(s.a) <= far(s.b) { (s.a, s.b) } else { (s.b, s.a) };
            let (a, b) = (place(from), place(to));
            let state = if s.cut { 0.0 } else if line.net.fed[s.a as usize] { 1.0 } else { 2.0 };
            [a[0], a[1], a[2], b[0], b[1], b[2], state, behind[from as usize].unwrap_or(0) as f64]
        }).collect()
    }

    /// Damage to walls, decks and the hull, for the map. Each: 0 torn away, 1 shot through,
    /// 2 a hole that the crew closed or 3 bent; its room, the room behind it (-1 is space), its
    /// middle in squares from the stern, decks from below and squares across, what it faces as in
    /// `openings`, and how wide it is in squares.
    pub fn damage(&self) -> Vec<[f64; 8]> {
        let shell = &self.built.shell;
        let row = |kind: f64, n: usize, off: (f64, f64), wide: f64| {
            let [a, b] = self.built.sides[n];
            let (room, behind) = if a == OUTSIDE { (b, -1.0) } else { (a, if b == OUTSIDE { -1.0 } else { b as f64 }) };
            let (s, [u, v]) = (self.spots[n], self.spans[n]);
            let at = |k: usize| s[k] + u[k] * off.0 + v[k] * off.1;
            [kind, room as f64, behind, at(0), at(1), at(2), s[3], wide]
        };
        let mut out = vec![];
        for n in (0..self.spots.len()).filter(|n| self.built.sides[*n][0] != self.built.sides[*n][1]) {
            let wide = self.spans[n].iter().map(|s| s[0].abs().max(s[2].abs())).fold(0.0, f64::max);
            if !shell.plates[n].alive {
                out.push(row(0.0, n, (0.0, 0.0), wide));
            } else if shell.plates[n].bars.iter().any(|b| (shell.bars[*b as usize].rest / shell.bars[*b as usize].made - 1.0).abs() > BENT) {
                out.push(row(3.0, n, (0.0, 0.0), wide));
            }
        }
        for (n, h) in self.strike.holes.iter().enumerate() {
            let p = h.plate as usize;
            if shell.plates[p].alive && self.built.sides[p][0] != self.built.sides[p][1] && !self.spots.is_empty() {
                out.push(row(if self.patched.contains_key(&(n as u32)) { 2.0 } else { 1.0 }, p, (h.u - 0.5, h.v - 0.5), h.radius));
            }
        }
        out
    }

    /// Where a pod hangs, for the map: its room, and its place in squares and decks.
    pub fn pod_place(&self, pod: &Pod) -> [f64; 4] {
        let s = self.spots[pod.plate as usize];
        [pod.room as f64, s[0], s[1], s[2]]
    }

    /// Every door, and every hatch to space that an order can open, for the map: 0 door or 1 hatch,
    /// its room, the room behind it (-1 is space), its middle in squares from the stern, decks from
    /// below and squares across, what it faces (0 along the ship, 1 up, 2 across), how far it is open
    /// (0 to 1), and 1 if it obeys + 2 if it is still there.
    pub fn openings(&self) -> Vec<[f64; 9]> {
        // A can has no map.
        if self.spots.is_empty() {
            return vec![];
        }
        let shell = &self.built.shell;
        let row = |kind: f64, a: u32, b: f64, n: u32, open: f64, obeys: bool| {
            let [x, y, z, faces] = self.spots[n as usize];
            [kind, a as f64, b, x, y, z, faces, open, obeys as u8 as f64 + 2.0 * shell.plates[n as usize].alive as u8 as f64]
        };
        let doors = self.built.doors.iter().enumerate().map(|(n, d)| row(0.0, d.a, d.b as f64, d.plate, self.ajar[n], self.obeys[d.a as usize] || self.obeys[d.b as usize]));
        let hatches = (0..self.kinds.len()).filter(|r| !self.kinds[*r].is_tank())
            .filter_map(|r| Some(row(1.0, r as u32, -1.0, self.hatch_of(r as u32)?, self.hatch_ajar[r], self.obeys[r])));
        doors.chain(hatches).collect()
    }

    /// Escape pods hang on the hull, leave, or are lost with the wall they hang on.
    fn move_pods(&mut self, seconds: f64) {
        // Seats that are free, and people who may still come.
        let mut free: usize = self.pods.iter().filter(|p| p.berth == Berth::Docked).map(|p| p.seats - p.aboard.len()).sum();
        let coming = self.crew.iter().filter(|b| b.pod.is_none() && matches!(b.state, State::Well | State::Gasping)).count();
        for n in 0..self.pods.len() {
            let p = &mut self.pods[n];
            if p.berth == Berth::Away {
                p.at += p.speed * seconds;
            } else if p.berth == Berth::Docked {
                let shell = &mut self.built.shell;
                let plate = shell.plates[p.plate as usize];
                if !plate.alive {
                    p.berth = Berth::Lost;
                    free -= p.seats - p.aboard.len();
                    let aboard = p.aboard.clone();
                    for b in &aboard {
                        self.crew[*b as usize].lose(Cause::Crushed);
                    }
                    self.say(Kind::PodLost, Some(self.pods[n].room), aboard.len() as f64);
                    continue;
                }
                let out = if self.built.sides[p.plate as usize][0] == OUTSIDE { 1.0 } else { -1.0 };
                let c = plate.corners.map(|c| shell.joints[c as usize].speed);
                p.way = shell.normal(&plate).unit() * out;
                p.at = shell.middle(&plate) + p.way * 1.3;
                p.speed = (c[0] + c[1] + c[2] + c[3]) * 0.25;
                let empty = p.seats - p.aboard.len();
                let behind = &self.rooms.rooms[p.room as usize];
                let goes = if self.holding[p.room as usize] { p.waits_full() } else { p.leaves(behind, free - empty >= coming, seconds) };
                if goes {
                    free -= empty;
                    p.berth = Berth::Away;
                    let push = p.way * self.timing.pod_speed;
                    p.speed += push;
                    // The pod bay takes the kick, while the pod speeds up.
                    self.recoils.push((p.room, push * (-POD / LAUNCH), LAUNCH));
                    let (room, aboard) = (p.room, p.aboard.clone());
                    for b in &aboard {
                        if !self.crew[*b as usize].lost() {
                            self.crew[*b as usize].state = State::Away;
                        }
                    }
                    self.say(Kind::PodLeaves, Some(room), aboard.len() as f64);
                }
            }
            let p = &self.pods[n];
            for b in &p.aboard {
                let t = &mut self.things[self.crew[*b as usize].thing as usize];
                (t.at, t.speed) = (p.at, p.speed);
            }
        }
    }

    /// Whether somebody could push this door open by hand: it is open already,
    /// or the air on both sides is about the same.
    fn passable(&self, door: usize) -> bool {
        let d = self.built.doors[door];
        self.built.shell.plates[d.plate as usize].alive
            && (self.ajar[door] > 0.3 || (self.rooms.pressure(d.a) - self.rooms.pressure(d.b)).abs() < BY_HAND)
    }

    /// Streams of gas in and out of every room, for the objects there.
    fn draughts(&self) -> Vec<Vec<Draught>> {
        let mut list = vec![vec![]; self.kinds.len()];
        for (i, o) in self.rooms.openings.iter().enumerate() {
            let Some(gaps) = self.gaps.get(i).filter(|g| !g.is_empty() && o.gas != 0.0) else { continue };
            let all: f64 = gaps.iter().map(|g| g.area).sum();
            for g in gaps.iter().filter(|g| g.area > 0.05 * all) {
                let flow = o.gas * g.area / all;
                for (room, flow) in [(o.a, flow), (o.b, -flow)] {
                    if room != OUTSIDE {
                        list[room as usize].push(Draught { at: g.at, flow, area: g.area });
                    }
                }
            }
        }
        list
    }

    /// Everything that solid objects do in one moment.
    fn move_things(&mut self, dt: f64) {
        let mut things = std::mem::take(&mut self.things);
        let draughts = if things.iter().any(|t| t.floor.is_none()) { self.draughts() } else { vec![] };
        let mut news = vec![];
        let mut pieces = vec![];
        let mut walls: Vec<Vec<Face>> = vec![vec![]; self.kinds.len()];
        for t in &mut things {
            if t.hold_on(&mut self.built.shell, dt) && t.mass > 5000.0 {
                news.push((Kind::BreaksLoose, t.room, t.mass));
            }
            if t.floor.is_some() {
                continue;
            }
            if t.room == OUTSIDE {
                t.fly(&[], 0.0, 0.0, ZERO, dt);
            } else {
                let r = t.room as usize;
                let room = &self.rooms.rooms[r];
                let base = self.built.shell.joints[self.built.spaces[r].hub as usize].speed;
                let sound = (1.4 * 287.0 * room.heat).sqrt();
                let list = draughts.get(r).map_or(&[][..], |d| &d[..]);
                self.given += t.fly(list, room.gas / room.free(), sound, base, dt);
                if walls[r].is_empty() {
                    faces(&self.built.shell, &self.plates_of_room[r], &self.built.sides, &mut walls[r]);
                }
                t.bump(&mut self.built.shell, &walls[r]);
                if t.room == OUTSIDE {
                    self.overboard += 1;
                    news.push((Kind::Overboard, r as u32, self.overboard as f64));
                }
            }
            let around = self.rooms.pressure(t.room);
            if let Some([a, b, c]) = t.burst(around) {
                news.push((Kind::Bursts, t.room, around / NORMAL));
                *t = a;
                pieces.extend([b, c]);
            }
        }
        things.extend(pieces);
        self.things = things;
        for (kind, room, value) in news {
            self.say(kind, if room == OUTSIDE { None } else { Some(room) }, value);
        }
    }

    pub fn place(&mut self, turn: f64, at: V3, speed: V3) {
        let (s, c) = sin_cos(turn);
        for j in &mut self.built.shell.joints {
            j.at = v3(j.at.x * c - j.at.z * s, j.at.y, j.at.x * s + j.at.z * c) + at;
            j.speed = speed;
        }
        self.ride();
    }

    /// Solid objects go along with the floor they stand on.
    pub fn ride(&mut self) {
        for t in &mut self.things {
            t.settle(&self.built.shell);
        }
        self.move_pods(0.0);
    }

    pub fn velocity(&self) -> V3 {
        let (m, p) = self.built.shell.motion();
        p * (1.0 / m.max(1e-9))
    }

    pub fn rooms_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = u32> + 'a {
        self.kinds.iter().enumerate().filter(move |(_, k)| k.kind == kind).map(|(i, _)| i as u32)
    }

    fn lay_lines(&mut self) {
        let shell = &self.built.shell;
        // Lines run along the edges of floors and walls, not over the hull.
        let (mut ways, mut bars) = (vec![], BTreeMap::new());
        for (i, p) in shell.plates.iter().enumerate() {
            if matches!(self.built.parts[i], Part::Hull | Part::Wing) {
                continue;
            }
            let room = self.built.sides[i][0].min(self.built.sides[i][1]);
            for n in 0..4 {
                let (a, b) = (p.corners[n], p.corners[(n + 1) % 4]);
                let pair = (a.min(b), a.max(b));
                bars.entry(pair).or_insert_with(|| {
                    ways.push(pair);
                    (p.bars[n], room)
                });
            }
        }
        // A room is connected at the corner nearest to its middle that a line can reach.
        let known: std::collections::BTreeSet<u32> = ways.iter().flat_map(|w| [w.0, w.1]).collect();
        for s in &mut self.built.spaces {
            let corners: Vec<u32> = s.boxes.iter().flatten().copied().filter(|c| known.contains(c)).collect();
            let middle = corners.iter().fold(ZERO, |sum, c| sum + shell.joints[*c as usize].at) * (1.0 / corners.len().max(1) as f64);
            let far = |c: &u32| (shell.joints[*c as usize].at - middle).length();
            s.hub = corners.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b)).then(a.cmp(b))).unwrap_or(s.hub);
        }
        let hub = |r: u32| self.built.spaces[r as usize].hub;
        let all: Vec<u32> = (0..self.kinds.len() as u32).collect();
        let hubs: Vec<u32> = all.iter().map(|r| hub(*r)).collect();
        let bars_of = |net: &Network| net.stretches.iter().map(|s| bars[&(s.a.min(s.b), s.a.max(s.b))]).collect::<Vec<_>>();
        // Every computer has its own cable to every room, along other walls
        // than the cable of the one before.
        let computers: Vec<u32> = self.rooms_of("computer").collect();
        let mut data: Option<Network> = None;
        for c in &computers {
            let taken: std::collections::BTreeSet<(u32, u32)> = data.iter().flat_map(|d| &d.stretches).map(|s| (s.a.min(s.b), s.a.max(s.b))).collect();
            let free: Vec<(u32, u32)> = ways.iter().copied().filter(|w| !taken.contains(w)).collect();
            let net = Network::lay(shell.joints.len(), &free, vec![hub(*c)], &hubs);
            match &mut data {
                Some(d) => d.join(net),
                None => data = Some(net),
            }
        }
        let line = |from: &str, to: Vec<u32>| {
            let sources: Vec<u32> = self.rooms_of(from).collect();
            let users: Vec<u32> = to.iter().map(|r| hub(*r)).collect();
            let net = Network::lay(shell.joints.len(), &ways, sources.iter().map(|r| hub(*r)).collect(), &users);
            let bars = bars_of(&net);
            sources.first().map(|&source_room| Line { net, bars, spliced: BTreeSet::new(), source_room })
        };
        let (mut power, fuel, coolant) =
            (line("reactor", all), line("fuel", self.rooms_of("engine").collect()), line("water", self.rooms_of("reactor").collect()));
        let lived: Vec<u32> = (0..self.kinds.len() as u32).filter(|r| !self.kinds[*r as usize].is_tank()).collect();
        let (ducts, main) = (line("oxygen", lived.clone()), line("water", lived));
        // The batteries feed the same cables from both ends.
        if let (Some(p), false) = (&mut power, computers.is_empty()) {
            let sources = p.net.sources.clone();
            p.net.join(Network::lay(shell.joints.len(), &ways, computers.iter().map(|c| hub(*c)).collect(), &hubs));
            p.net.sources = sources;
            p.net.refresh();
            p.bars = bars_of(&p.net);
        }
        let data = data.map(|net| Line { bars: bars_of(&net), net, spliced: BTreeSet::new(), source_room: computers[0] });
        (self.power, self.fuel, self.coolant, self.data, self.ducts, self.main) = (power, fuel, coolant, data, ducts, main);
    }

    fn say(&mut self, kind: Kind, room: Option<u32>, value: f64) {
        self.events.push(Event { ship: 0, kind, room, time: 0.0, value });
    }

    /// Adds the push of gas and engines. The amounts are refreshed by `systems`.
    pub fn push(&mut self, dt: f64) {
        let mut sum = ZERO;
        let shell = &mut self.built.shell;
        for &(p, pressure) in &self.loads {
            let plate = shell.plates[p as usize];
            if plate.alive {
                let push = shell.normal(&plate) * (pressure / 4.0);
                for c in plate.corners {
                    shell.joints[c as usize].push += push;
                }
                sum += push * 4.0;
            }
        }
        for &(j, push) in self.kicks.iter().chain(&self.holds) {
            if shell.joints[j as usize].plates > 0 {
                shell.joints[j as usize].push += push;
                sum += push;
            }
        }
        self.given += sum * dt;
    }

    /// Air, liquids, fire, cables and engines.
    pub fn systems(&mut self, step: u64, dt: f64) {
        if self.kinds[0].kind == "can" {
            // So small that everything happens in the same instant.
            self.widths();
            self.rooms.step(dt);
            self.weigh_pressure();
            self.streams();
            return;
        }
        let each = (ROOM_STEP / dt).round() as u64;
        if step % each != 0 {
            return;
        }
        let turn = step / each;
        self.new_holes();
        if turn % 4 == 0 {
            self.widths();
            self.measure();
            self.move_crew(4.0 * ROOM_STEP);
            self.sense(4.0 * ROOM_STEP);
        }
        if turn % 8 == 1 {
            self.lines(8.0 * ROOM_STEP);
            self.built.shell.tidy();
        }
        self.controls(ROOM_STEP);
        self.watch(ROOM_STEP);
        self.move_things(ROOM_STEP);
        self.move_pods(ROOM_STEP);
        self.leaking_pipes(ROOM_STEP);
        self.rooms.step(ROOM_STEP);
        self.spread_fire();
        self.weigh_pressure();
        self.streams();
        self.steer(turn % 8 == 3);
        self.thrust();
        self.notice();
        if turn % 25 == 2 {
            let whole = self.pieces.iter().filter(|p| **p > 0.08).count();
            let (_, weights) = self.built.shell.parts();
            let sum: f64 = weights.iter().sum();
            self.pieces = weights.iter().map(|w| w / sum).take_while(|w| *w > 0.01).collect();
            let now = self.pieces.iter().filter(|p| **p > 0.08).count();
            if now > whole {
                self.say(Kind::Split, None, now as f64);
            }
        }
    }

    /// What the sensors tell the computer. Heat and blasts damage them; holes do in `struck`.
    pub fn sense(&mut self, seconds: f64) {
        let mut people = vec![[0.0; 2]; self.kinds.len()];
        for b in self.crew.iter().filter(|b| !b.lost() && b.pod.is_none()) {
            if let Some(p) = people.get_mut(self.things[b.thing as usize].room as usize) {
                p[(b.state != State::Well) as usize] += 1.0;
            }
        }
        for (r, s) in self.sensors.iter_mut().enumerate() {
            let room = &self.rooms.rooms[r];
            let pressure = room.pressure() / NORMAL;
            let harm = if pressure > self.kinds[r].air + 1.5 { 1.5 } else if room.heat > 700.0 { 0.6 } else if room.volume < 0.6 * room.built { 0.5 } else { 0.0 };
            if harm > 0.0 {
                s.harm(harm * seconds);
                if let Some(c) = &mut self.cameras[r] {
                    c.harm(harm * seconds);
                }
            }
            s.measure([pressure, room.heat, room.fire / 1e6, people[r][0], people[r][1]], self.obeys[r], seconds);
        }
    }

    /// Tearing metal is hot enough to light fuel.
    fn new_holes(&mut self) {
        while self.seen_torn < self.built.shell.torn.len() {
            let plate = self.built.shell.torn[self.seen_torn].plate;
            self.torn_from.insert(plate, self.seen_torn);
            self.seen_torn += 1;
            for r in self.built.sides[plate as usize] {
                self.rooms.spark(r);
                if r != OUTSIDE && ["fuel", "water", "oxygen"].contains(&self.kinds[r as usize].kind.as_str()) && !self.breached[r as usize] {
                    self.breached[r as usize] = true;
                    self.say(Kind::TankTorn, Some(r), 0.0);
                }
            }
        }
    }

    fn way(&mut self, a: u32, b: u32) -> usize {
        let pair = (a.min(b), a.max(b));
        if let Some(&i) = self.ways.get(&pair) {
            return i;
        }
        let i = self.rooms.open(a, b, 0.0);
        self.ways.insert(pair, i);
        self.gaps.resize(self.rooms.openings.len(), vec![]);
        i
    }

    /// How wide every way between rooms is now: doors, cracks and holes.
    fn widths(&mut self) {
        self.rooms.openings.iter_mut().for_each(|o| o.area = 0.0);
        self.gaps.iter_mut().for_each(|g| g.clear());
        {
            for (n, d) in self.built.doors.clone().into_iter().enumerate() {
                let wide = 2.0 * self.ajar[n];
                if wide > 0.0 && self.built.shell.plates[d.plate as usize].alive {
                    let i = self.way(d.a, d.b);
                    self.rooms.openings[i].area += wide;
                    let plate = self.built.shell.plates[d.plate as usize];
                    let (at, way) = (self.built.shell.middle(&plate), -self.built.shell.normal(&plate).unit());
                    self.gaps[i].push(Gap { plate: d.plate, area: wide, at, way });
                }
            }
        }
        for r in (0..self.kinds.len() as u32).filter(|r| self.hatch_ajar[*r as usize] > 0.0).collect::<Vec<_>>() {
            let Some(p) = self.hatch_of(r) else { continue };
            let i = self.way(r, OUTSIDE);
            let wide = HATCH * self.hatch_ajar[r as usize];
            self.rooms.openings[i].area += wide;
            let plate = self.built.shell.plates[p as usize];
            let way = -self.built.shell.normal(&plate).unit();
            self.gaps[i].push(Gap { plate: p, area: wide, at: self.built.shell.middle(&plate), way });
        }
        let small = self.kinds[0].kind == "can";
        for n in 0..self.built.shell.torn.len() {
            let t = self.built.shell.torn[n];
            let [front, back] = self.built.sides[t.plate as usize];
            if front == back {
                continue;
            }
            let i = self.way(front, back);
            let plate = self.built.shell.plates[t.plate as usize];
            self.rooms.openings[i].area += plate.size * t.part;
            // The rim of the hole moves with the ship.
            let rim: Vec<V3> = plate.corners.iter().map(|c| self.built.shell.joints[*c as usize])
                .filter(|j| j.plates > 0).map(|j| j.at).collect();
            if rim.is_empty() && !small {
                continue;
            }
            let at = if rim.is_empty() { t.corners[0] } else { rim.iter().fold(ZERO, |s, p| s + *p) * (1.0 / rim.len() as f64) };
            let way = (t.corners[2] - t.corners[0]).cross(t.corners[3] - t.corners[1]).unit();
            self.gaps[i].push(Gap { plate: t.plate, area: plate.size * t.part, at, way: -way });
        }
        for n in 0..self.strike.holes.len() {
            let h = self.strike.holes[n];
            let plate = self.built.shell.plates[h.plate as usize];
            let [front, back] = self.built.sides[h.plate as usize];
            if !plate.alive || front == back || self.patched.contains_key(&(n as u32)) {
                continue;
            }
            let i = self.way(front, back);
            let area = PI * h.radius * h.radius;
            self.rooms.openings[i].area += area;
            if h.radius > 0.05 {
                let c = plate.corners.map(|c| self.built.shell.joints[c as usize].at);
                let at = (c[0] * (1.0 - h.u) + c[1] * h.u) * (1.0 - h.v) + (c[3] * (1.0 - h.u) + c[2] * h.u) * h.v;
                let way = -self.built.shell.normal(&plate).unit();
                self.gaps[i].push(Gap { plate: h.plate, area, at, way });
            }
        }
        for n in 0..self.built.shell.cracks.len() {
            let c = self.built.shell.cracks[n];
            let shell = &self.built.shell;
            let plate = shell.plates[c.plates[0] as usize];
            if !plate.alive || !shell.plates[c.plates[1] as usize].alive {
                continue;
            }
            let (a, b) = (shell.joints[c.a as usize].at, shell.joints[c.b as usize].at);
            let gap = (a - b).length();
            let side = plate.size.sqrt();
            if gap < 0.01 * side {
                continue;
            }
            let area = (0.5 * gap * side).min(0.5 * plate.size);
            let way = -shell.normal(&plate).unit();
            let [front, back] = self.built.sides[c.plates[0] as usize];
            if front == back {
                continue;
            }
            let i = self.way(front, back);
            self.rooms.openings[i].area += area;
            self.gaps[i].push(Gap { plate: c.plates[0], area, at: (a + b) * 0.5, way });
        }
    }

    /// Crushed rooms have less space.
    fn measure(&mut self) {
        for i in 0..self.kinds.len() {
            let s = &self.built.spaces[i];
            let part = s.squares.len() as f64 / s.boxes.len() as f64;
            let now = s.boxes.iter().map(|b| box_volume(&self.built.shell, b)).sum::<f64>() * part;
            let r = &mut self.rooms.rooms[i];
            r.squeeze(now.min(1.05 * r.built));
        }
    }

    fn lines(&mut self, seconds: f64) {
        let shell = &self.built.shell;
        let rooms = &mut self.rooms;
        let mut cut_in = vec![];
        let mut rewired = false;
        for (which, line) in [&mut self.power, &mut self.data, &mut self.fuel, &mut self.coolant, &mut self.ducts, &mut self.main].into_iter().enumerate() {
            let Some(line) = line else { continue };
            let mut changed = false;
            for (i, (s, (bar, room))) in line.net.stretches.iter_mut().zip(&line.bars).enumerate() {
                if s.cut {
                    continue;
                }
                let b = shell.bars[*bar as usize];
                let bent = (b.rest / b.made - 1.0).abs();
                let hot = rooms.rooms.get(*room as usize).is_some_and(|r| r.burning && r.heat > 900.0);
                // Cables burn through; pipes only break when the metal around them does.
                let torn = if !line.spliced.is_empty() && line.spliced.contains(&(i as u32)) {
                    // A loose cable or hose does not mind bent metal, only ends that drift apart.
                    (shell.joints[s.a as usize].at - shell.joints[s.b as usize].at).length() > DANGLES * b.made
                } else {
                    b.stiff <= 0.0 || bent > 0.12 || self.severed.contains(bar)
                };
                if torn || (hot && which <= 1) {
                    line.spliced.remove(&(i as u32));
                    s.cut = true;
                    changed = true;
                    cut_in.push((which, *room));
                    if which == 0 && *room != OUTSIDE {
                        // The end that still hangs on the reactor.
                        for end in [s.a, s.b].into_iter().filter(|e| line.net.fed[*e as usize]).take(1) {
                            self.live.push((end, *room, BREAKER));
                        }
                    }
                }
            }
            if changed {
                line.net.refresh();
                rewired |= which == 0;
            }
        }
        for (which, room) in cut_in {
            if which == 0 {
                self.rooms.spark(room);
                self.say(Kind::PowerCut, Some(room), 0.0);
            } else if which == 2 {
                self.say(Kind::FuelLeak, Some(room), 0.0);
            } else if which >= 4 {
                self.say(if which == 4 { Kind::DuctCut } else { Kind::WaterMainCut }, Some(room), 0.0);
            }
        }
        let hubs: Vec<u32> = self.built.spaces.iter().map(|s| s.hub).collect();
        let hub = |r: usize| hubs[r] as usize;
        let (reactor, engine) = (self.rooms_of("reactor").next(), self.rooms_of("engine").next());
        let mut news = vec![];
        if let Some(line) = &mut self.power {
            if !self.reactor_on && !line.net.sources.is_empty() {
                line.net.sources.clear();
                line.net.refresh();
            }
            for r in 0..self.powered.len() {
                self.powered[r] = line.net.fed[hub(r)] && !self.unplugged[r];
            }
            // The same cables, but fed by the batteries that still have charge.
            let batteries: Vec<u32> = self.computers.iter().filter(|c| c.battery > 0.0 && !c.racks.is_empty()).map(|c| hubs[c.room as usize]).collect();
            if rewired || batteries.len() != self.batteries {
                self.batteries = batteries.len();
                let reactor = std::mem::replace(&mut line.net.sources, batteries);
                line.net.refresh();
                for r in 0..self.battery_power.len() {
                    self.battery_power[r] = line.net.fed[hub(r)];
                }
                line.net.sources = reactor;
                line.net.refresh();
            }
            for r in 0..self.obeys.len() {
                self.obeys[r] = (self.powered[r] || self.battery_power[r] && !self.unplugged[r]) && self.data.as_ref().is_some_and(|d| d.net.fed[hub(r)]);
            }
        }
        // Without cooling water the reactor heats up and shuts itself down.
        if let (Some(line), Some(reactor)) = (&self.coolant, reactor) {
            let shell = &self.built.shell;
            let good = self.radiators.iter().filter(|p| shell.plates[**p as usize].alive).count() as f64;
            let radiates = good >= self.timing.radiators * self.radiators.len() as f64;
            if self.cooled && !radiates {
                news.push((Kind::RadiatorsGone, None, 0.0));
            }
            self.cooled = radiates;
            let cooled = radiates && line.net.fed[hub(reactor as usize)] && self.rooms.rooms[line.source_room as usize].water > 100.0;
            let before = self.reactor_heat;
            self.reactor_heat = if cooled || !self.reactor_on { (before - 30.0 * seconds).max(600.0) } else { before + 40.0 * seconds };
            if before <= 640.0 && self.reactor_heat > 640.0 {
                news.push((Kind::ReactorHot, Some(reactor), self.reactor_heat));
            }
            if self.reactor_on && self.reactor_heat > 1000.0 {
                self.reactor_on = false;
                news.push((Kind::ReactorOff, Some(reactor), 0.0));
            }
        }
        if let (Some(line), Some(engine)) = (&self.fuel, engine) {
            let e = engine as usize;
            let runs = self.engines && !self.valves_shut && self.powered[e] && line.net.fed[hub(e)]
                && self.rooms.rooms[line.source_room as usize].fuel > 100.0;
            if self.engine_runs && !runs {
                news.push((Kind::EngineStopped, Some(engine), 0.0));
            }
            self.engine_runs = runs;
        }
            for (kind, room, value) in news {
            self.say(kind, room, value);
        }
    }

    /// A cut pipe sprays until the valve is shut or the tank is empty.
    fn leaking_pipes(&mut self, seconds: f64) {
        for (line, rate) in [(&self.fuel, 40.0 * self.valve_open), (&self.coolant, 60.0 * self.valve_open)] {
            let Some(line) = line else { continue };
            for (s, (_, room)) in line.net.stretches.iter().zip(&line.bars) {
                if !s.cut || line.net.fed[s.a as usize] == line.net.fed[s.b as usize] || *room == line.source_room || *room == OUTSIDE {
                    continue;
                }
                let tank = &self.rooms.rooms[line.source_room as usize];
                if tank.fuel + tank.water > 100.0 && self.rooms.rooms[*room as usize].filled() < 0.5 {
                    self.rooms.carry(line.source_room, *room, 0.0, rate * seconds);
                }
            }
        }
    }

    /// Burning gas that streams into the next room lights what is there.
    fn spread_fire(&mut self) {
        for i in 0..self.rooms.openings.len() {
            let o = self.rooms.openings[i];
            let (from, to) = if o.gas > 0.0 { (o.a, o.b) } else { (o.b, o.a) };
            // It takes a while before enough hot gas has come in.
            let warm = to != OUTSIDE && self.rooms.rooms[to as usize].heat > 400.0;
            if o.gas != 0.0 && warm && from != OUTSIDE && self.rooms.rooms[from as usize].burning {
                self.rooms.spark(to);
            }
        }
    }

    /// Finds plates with more pressure on them than they were built for.
    fn weigh_pressure(&mut self) {
        self.loads.clear();
        self.holds.clear();
        let pressure: Vec<f64> = self.rooms.rooms.iter().map(Room::pressure).collect();
        let high = pressure.iter().zip(&self.kinds).any(|(p, k)| *p > k.air * NORMAL + UNNOTICED);
        self.worst_pressure = pressure.iter().map(|p| p / NORMAL).fold(self.worst_pressure, f64::max);
        if !high {
            return;
        }
        let of = |r: u32| if r == OUTSIDE { 0.0 } else { pressure[r as usize] };
        let mut sums: BTreeMap<u32, (V3, V3)> = BTreeMap::new();
        for (i, [front, back]) in self.built.sides.iter().enumerate() {
            let more = of(*back) - of(*front);
            let extra = more - self.carries[i];
            if extra.abs() > UNNOTICED && more * extra > 0.0 && self.built.shell.plates[i].alive {
                let load = extra - UNNOTICED.copysign(extra);
                self.loads.push((i as u32, load));
                let normal = self.built.shell.normal(&self.built.shell.plates[i]);
                let sum = sums.entry(if more > 0.0 { *back } else { *front }).or_insert((ZERO, ZERO));
                sum.0 += normal * load;
                sum.1 += self.built.shell.middle(&self.built.shell.plates[i]).cross(normal * load);
            }
        }
        if self.kinds[0].kind == "can" {
            return;
        }
        // Gas pushes a closed room equally to all sides. Walls that carry their
        // share without notice are left out above, so the room holds the rest;
        // else pressure alone would move the ship. Only what streams out may do that.
        let shell = &self.built.shell;
        for (room, (sum, turning)) in sums {
            let list = || self.plates_of_room.get(room as usize).into_iter().flatten().filter(|p| shell.plates[**p as usize].alive);
            let area: f64 = list().map(|p| shell.plates[*p as usize].size).sum();
            // Nor does it turn it.
            let points: Vec<(V3, f64)> = list().flat_map(|p| {
                let plate = &shell.plates[*p as usize];
                plate.corners.map(|c| (shell.joints[c as usize].at, 0.25 * plate.size))
            }).collect();
            let middle = points.iter().fold(ZERO, |s, p| s + p.0 * (p.1 / area.max(1e-9)));
            let (_, turn) = twist(&points, middle.cross(sum) - turning);
            for p in list() {
                let plate = &shell.plates[*p as usize];
                for c in plate.corners {
                    let at = shell.joints[c as usize].at;
                    self.holds.push((c, sum * (-0.25 * plate.size / area) + turn.cross(at - middle) * (0.25 * plate.size)));
                }
            }
        }
    }

    /// Streams into space push the ship the other way.
    fn streams(&mut self) {
        self.kicks.clear();
        self.jets.clear();
        for (i, o) in self.rooms.openings.iter().enumerate() {
            if o.b != OUTSIDE || o.gas + o.liquid <= 0.0 || self.gaps.get(i).is_none_or(|g| g.is_empty()) {
                continue;
            }
            let gaps = &self.gaps[i];
            let all: f64 = gaps.iter().map(|g| g.area).sum();
            let r = &self.rooms.rooms[o.a as usize];
            // In a can, high pressure already pushes on the wall opposite the hole; count that once.
            let pushed = if self.kinds[0].kind != "can" { 0.0 } else { (r.pressure() - self.kinds[o.a as usize].air * NORMAL - UNNOTICED).max(0.0) * o.area };
            let kick = (o.kick - pushed).max(0.0);
            let mut shown: Vec<&Gap> = gaps.iter().collect();
            shown.sort_by(|a, b| b.area.total_cmp(&a.area).then(a.plate.cmp(&b.plate)));
            for (n, g) in shown.into_iter().enumerate() {
                let part = g.area / all;
                // The gap's direction points from front to back room.
                let way = if self.built.sides[g.plate as usize][1] == OUTSIDE { g.way } else { -g.way };
                for c in self.built.shell.plates[g.plate as usize].corners {
                    if self.built.shell.joints[c as usize].plates > 0 {
                        self.kicks.push((c, way * (-kick * part / 4.0)));
                    }
                }
                if n < 4 {
                    let wet = if r.fuel > r.water { 1 } else { 2 };
                    for (flow, what) in [(o.gas, if r.burning || r.heat > 900.0 { 3 } else { 0 }), (o.liquid, wet)] {
                        if flow * part > 0.02 * self.mass / 8e6 {
                            self.jets.push(Jet { at: g.at, way, flow: flow * part, what });
                        }
                    }
                }
            }
        }
        self.jets.sort_by(|a, b| b.flow.total_cmp(&a.flow));
        self.jets.truncate(40);
    }

    fn thrust(&mut self) {
        for (room, force, left) in &mut self.recoils {
            let shell = &self.built.shell;
            let joints: Vec<u32> = self.plates_of_room[*room as usize].iter().filter(|p| shell.plates[**p as usize].alive)
                .flat_map(|p| shell.plates[*p as usize].corners).collect();
            let each = *force * (1.0 / joints.len().max(1) as f64);
            self.kicks.extend(joints.into_iter().map(|j| (j, each)));
            *left -= ROOM_STEP;
        }
        self.recoils.retain(|r| r.2 > 0.0);
        let force = self.engine_force();
        if force == 0.0 {
            return;
        }
        let Some(engine) = self.rooms_of("engine").next() else { return };
        let boxes = &self.built.spaces[engine as usize].boxes;
        let at = |j: u32| self.built.shell.joints[j as usize];
        // Box corners 0 and 1 differ only in the length direction.
        let way = boxes.iter().fold(ZERO, |s, b| s + at(b[1]).at - at(b[0]).at).unit();
        let each = way * (force * self.mass / (8 * boxes.len()) as f64);
        for c in boxes.iter().flatten() {
            if at(*c).plates > 0 {
                self.kicks.push((*c, each));
            }
        }
    }

    /// Turns what happened into messages for the crew.
    fn notice(&mut self) {
        for i in 0..self.kinds.len() {
            let r = &self.rooms.rooms[i];
            let (pressure, burning, fire, free) = (r.pressure() / NORMAL, r.burning, r.fire, r.volume / r.built);
            let normal = self.kinds[i].air;
            let id = Some(i as u32);
            let tank = self.kinds[i].is_tank();
            if !tank && !self.breached[i] && pressure < 0.8 {
                self.breached[i] = true;
                self.say(Kind::Breached, id, pressure);
            }
            if !tank && !self.airless[i] && pressure < 0.3 {
                self.airless[i] = true;
                self.say(Kind::NoAir, id, pressure);
            }
            let burning = burning && (fire > 2e6 || self.was_burning[i] > 0.0);
            if burning && self.was_burning[i] == 0.0 {
                self.say(Kind::Fire, id, fire);
            }
            if burning && pressure > normal + 3.0 && self.was_burning[i] < 3.0 {
                self.say(Kind::Blast, id, pressure);
                self.was_burning[i] = 3.0;
            }
            if !burning && self.was_burning[i] > 0.0 {
                self.say(Kind::FireOut, id, 0.0);
            }
            self.was_burning[i] = if burning { self.was_burning[i].max(1.0) } else { 0.0 };
            if !self.crushed[i] && free < 0.5 {
                self.crushed[i] = true;
                self.say(Kind::Crushed, id, free);
            }
        }
    }

    /// Sends something at the ship. `aim` is from the stern (-1) to the bow (1).
    /// The first one touches the hull after about `lead` seconds.
    pub fn attack(&mut self, a: &Attack, level: usize, aim: f64, height: f64, lead: f64) {
        let mut chance = Chance::new(level as u64 * 97 + (aim * 1000.0) as i64 as u64);
        let size = a.levels.get(level).or(a.levels.last()).copied().unwrap_or(1.0);
        let shell = &self.built.shell;
        let (mass, moved) = shell.motion();
        let (own, middle) = (moved * (1.0 / mass), shell.joints.iter().fold(ZERO, |s, j| s + j.at) * (1.0 / shell.joints.len() as f64));
        // Towards the bow, whichever way the ship lies.
        let boxes = &self.built.spaces.iter().flat_map(|s| &s.boxes).next().copied();
        let along = boxes.map_or(V3::axis(2), |b| (shell.joints[b[1] as usize].at - shell.joints[b[0] as usize].at).unit());
        let way = V3::axis(1).cross(along).unit();
        let half = self.built.width / 2.0;
        let goal = |lengthwise: f64, up: f64, after: f64| middle + along * (lengthwise * 0.5 * self.built.length) + v3(0.0, up, 0.0) + own * after - way * half;
        if a.rock {
            let r = size / 2.0;
            if a.ahead.is_some() {
                // It lies there, and the ship comes. Nobody steers exactly at the middle of it.
                let side = along.cross(V3::axis(1));
                let at = middle + own * lead + along * (0.5 * self.built.length + r) + side * (aim * 0.5 * self.built.width) + v3(0.0, height, 0.0);
                let mass = a.mass * 4.0 / 3.0 * PI * r * r * r;
                self.strike.rocks.push(Rock { at, speed: way * (0.02 * a.speed), turn: v3(0.01, 0.03, 0.02), radius: r, mass, strength: a.strength });
                return;
            }
            let speed = way * a.speed;
            let volume = 4.0 / 3.0 * PI * r * r * r;
            self.strike.rocks.push(Rock {
                at: goal(aim, height, lead) - way * r - speed * lead, speed, turn: v3(0.3, 0.7, 0.2), radius: r, mass: a.mass * volume, strength: a.strength,
            });
            return;
        }
        let count = size.round().clamp(1.0, 200.0) as usize;
        for n in 0..count {
            let after = lead + if count > 1 { a.over * (n as f64 + 0.6 * chance.next()) / count as f64 } else { 0.0 };
            let place = (aim + (chance.next() * 2.0 - 1.0) * a.spread / (0.5 * self.built.length)).clamp(-0.85, 0.75);
            let up = height + (chance.next() * 2.0 - 1.0) * 5.0;
            // Not all from exactly the same side.
            let speed = (way + along * (0.12 * chance.bell()) + v3(0.0, 0.10 * chance.bell(), 0.0)).unit() * a.speed;
            self.strike.shots.push(Shot {
                at: goal(place, up, after) - speed * after, speed, mass: a.mass, wide: a.wide, charge: a.charge, fuse: a.fuse,
                since: None, room: OUTSIDE, splinter: false,
            });
        }
    }

    /// Everything that flies through the ship during one step.
    pub fn struck(&mut self, dt: f64) {
        if self.strike.done() {
            self.strike.wait(dt);
            return;
        }
        self.strike.step(&mut self.built.shell, &self.built.sides, dt);
        for n in 0..self.crew.len() {
            let t = self.things[self.crew[n].thing as usize];
            if self.crew[n].lost() || t.room == OUTSIDE || self.crew[n].pod.is_some() {
                continue;
            }
            // How close each one came: a shot kills and sprays splinters, a splinter mostly wounds.
            let (mut dead, mut bad) = (false, 0.0f64);
            for (a, b, room, splinter) in self.strike.paths.iter().filter(|p| p.2 == t.room) {
                debug_assert_eq!(*room, t.room);
                let (line, from) = (*b - *a, t.at - *a);
                let far = (from - line * (from.dot(line) / line.dot(line).max(1e-9)).clamp(0.0, 1.0)).length();
                let (kills, wounds) = if *splinter { DEADLY.0 } else { DEADLY.1 };
                dead |= far < kills;
                bad = bad.max((wounds - far) / (wounds - kills));
            }
            if bad > 0.0 && !dead {
                self.crew[n].wound.tear(bad);
            }
            if dead {
                self.crew[n].lose(Cause::Hit);
                self.say(Kind::PersonLost, Some(t.room), 1.0);
            }
        }
        for c in &mut self.computers {
            let things = &mut self.things;
            let paths = &self.strike.paths;
            c.racks.retain(|n| {
                let t = things[*n as usize];
                !paths.iter().any(|(a, b, room, _)| {
                    let (line, from) = (*b - *a, t.at - *a);
                    *room == t.room && (from - line * (from.dot(line) / line.dot(line).max(1e-9)).clamp(0.0, 1.0)).length() < 0.7
                })
            });
        }
        while self.seen_holes < self.strike.holes.len() {
            let h = self.strike.holes[self.seen_holes];
            self.seen_holes += 1;
            let plate = self.built.shell.plates[h.plate as usize];
            // Edge n runs from corner n to the next. A cable or pipe on it is hit when the hole reaches it.
            let side = plate.size.sqrt();
            for (n, far) in [h.v, 1.0 - h.u, 1.0 - h.v, h.u].into_iter().enumerate() {
                if far * side < h.radius + 0.05 {
                    self.severed.insert(plate.bars[n]);
                }
            }
            let sides = self.built.sides[h.plate as usize];
            for r in sides {
                if let Some(s) = self.sensors.get_mut(r as usize) {
                    s.harm(SPLINTERED);
                }
                if let Some(Some(c)) = self.cameras.get_mut(r as usize) {
                    c.harm(SPLINTERED);
                }
                self.rooms.spark(r);
            }
            if h.radius > 0.03 && sides.contains(&OUTSIDE) {
                self.say(Kind::Pierced, Some(sides[0].min(sides[1])), 2.0 * h.radius);
            }
        }
        while self.seen_bursts < self.strike.bursts.len() {
            let b = self.strike.bursts[self.seen_bursts];
            self.seen_bursts += 1;
            if let Some(r) = self.rooms.rooms.get_mut(b.room as usize) {
                // The charge turns into hot gas and smoke.
                r.heat = ((r.gas * r.heat + b.charge * EXPLODES / 718.0) / (r.gas + b.charge)).min(3500.0);
                r.gas += b.charge;
                r.smoke += b.charge;
                self.rooms.spark(b.room);
            }
            self.say(Kind::ShellBursts, if b.room == OUTSIDE { None } else { Some(b.room) }, b.charge);
        }
    }

    /// Working doors of a room: number of the door, and the room behind it.
    pub fn doors_of(&self, room: u32) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.built.doors.iter().enumerate().filter(move |(_, d)| (d.a == room || d.b == room) && self.built.shell.plates[d.plate as usize].alive)
            .map(move |(n, d)| (n, if d.a == room { d.b } else { d.a }))
    }

    pub fn shut_now(&self, door: usize) -> bool {
        self.shut[door]
    }

    pub fn set_door(&mut self, door: usize, shut: bool) {
        self.shut[door] = shut;
    }

    /// All its doors are shut.
    pub fn sealed(&self, room: u32) -> bool {
        let mut doors = self.doors_of(room).peekable();
        doors.peek().is_some() && doors.all(|(d, _)| self.shut[d])
    }

    pub fn seal(&mut self, room: u32, shut: bool) {
        let doors: Vec<usize> = self.doors_of(room).map(|(d, _)| d).collect();
        doors.into_iter().for_each(|d| self.shut[d] = shut);
    }

    /// Working doors through the bulkhead behind section n.
    pub fn through(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        self.built.doors.iter().enumerate().filter(move |(_, d)| {
            let (a, b) = (self.sections[d.a as usize], self.sections[d.b as usize]);
            a.min(b) <= n && a.max(b) > n && self.built.shell.plates[d.plate as usize].alive
        }).map(|(i, _)| i)
    }

    /// Whether a bulkhead has doors and all of them are shut.
    pub fn parted(&self, n: usize) -> bool {
        self.through(n).next().is_some() && self.through(n).all(|d| self.shut[d])
    }

    pub fn part(&mut self, n: usize, shut: bool) {
        self.through(n).collect::<Vec<_>>().into_iter().for_each(|d| self.shut[d] = shut);
    }

    /// The plate in its outer wall where a hatch can open: in the side of the ship, as far out as it
    /// goes. A room without such a wall has it at the end or in the roof.
    pub fn hatch_of(&self, room: u32) -> Option<u32> {
        let shell = &self.built.shell;
        let middle = self.middle;
        let inward = |p: u32| {
            let Some(s) = self.spots.get(p as usize) else { return 0.0 };
            if s[3] == 2.0 { -(s[2] - middle).abs() } else { 100.0 - s[3] }
        };
        self.plates_of_room.get(room as usize)?.iter().copied()
            .filter(|p| self.built.sides[*p as usize].contains(&OUTSIDE) && shell.plates[*p as usize].alive)
            .min_by(|a, b| inward(*a).total_cmp(&inward(*b)))
    }

    pub fn fuel_leaks(&self) -> bool {
        self.fuel.as_ref().is_some_and(|l| l.net.stretches.iter().any(|s| s.cut && l.net.fed[s.a as usize] != l.net.fed[s.b as usize]))
    }

    pub fn sound_alarm(&mut self) {
        if !self.alarm {
            self.alarm = true;
            self.say(Kind::Alarm, None, 0.0);
        }
    }

    /// Whether a door still has to move to where it was told.
    pub fn moving(&self, doors: impl Iterator<Item = usize>) -> bool {
        doors.into_iter().any(|d| self.ajar[d] != if self.shut[d] { 0.0 } else { 1.0 })
    }

    pub fn order(&mut self, doors_shut: bool, valves_shut: bool, engines: bool) {
        if doors_shut != self.doors_shut {
            self.say(if doors_shut { Kind::DoorsClosed } else { Kind::DoorsOpened }, None, 0.0);
            self.shut.fill(doors_shut);
        }
        (self.doors_shut, self.valves_shut, self.engines) = (doors_shut, valves_shut, engines);
    }

    /// Doors that ended up in tanks or outside make no sense; none should.
    fn fix_doors(&mut self) {
        self.built.doors.retain(|d| d.a != OUTSIDE && d.b != OUTSIDE);
        self.shut = vec![false; self.built.doors.len()];
        self.ajar = vec![1.0; self.built.doors.len()];
    }

    /// Share of all living space that still has air to breathe.
    pub fn air(&self) -> f64 {
        let (mut all, mut good) = (0.0, 0.0);
        for (r, k) in self.rooms.rooms.iter().zip(&self.kinds) {
            if !k.is_tank() {
                all += r.built;
                good += if r.breathable() { r.built } else { 0.0 };
            }
        }
        good / all
    }

    /// Share left in all tanks of a kind.
    pub fn tank(&self, kind: &str) -> f64 {
        let (mut now, mut full) = (0.0, 0.0);
        for (r, k) in self.rooms.rooms.iter().zip(&self.kinds).filter(|(_, k)| k.kind == kind) {
            now += r.fuel + r.water;
            full += r.built * (k.fuel * FUEL_DENSITY + k.water * WATER_DENSITY);
        }
        if full > 0.0 { now / full } else { 0.0 }
    }
}
