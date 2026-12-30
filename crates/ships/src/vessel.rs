//! One vessel: its metal, its rooms and what runs through them.

use mechanics::compartments::{Room, Rooms, FUEL_DENSITY, NORMAL, OUTSIDE, WATER_DENSITY};
use mechanics::crew::{Body, Cause, State};
use mechanics::datafile::Entry;
use mechanics::deckplan::{self, box_volume, Built, Part, Rules, Space};
use mechanics::math::{sin_cos, PI};
use mechanics::network::Network;
use mechanics::shell::{Metal, Shell};
use mechanics::chance::Chance;
use mechanics::control::{turn, Computer};
use mechanics::evacuate::{ways_out, Berth, Passage, Pod, BOARDING};
use mechanics::strike::{Rock, Shot, Strike};
use mechanics::stowed::{faces, Draught, Face, Thing};
use mechanics::space::{v3, V3, ZERO};
use std::collections::BTreeMap;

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
}

impl RoomType {
    pub fn is_tank(&self) -> bool {
        self.flags.contains("closed")
    }
}

impl Content {
    pub fn read(entries: Vec<Entry>) -> Result<Content, String> {
        let (mut metals, mut types, mut items, mut attacks, mut ship, mut can) = (vec![], vec![], vec![], vec![], None, None);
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
                }),
                Some(("ship", _)) => ship = Some(e),
                Some(("can", _)) => can = Some(e),
                _ => return Err(format!("[{}] is not a metal, room, item, attack, ship or can", e.name)),
            }
        }
        let (Some(ship), Some(can)) = (ship, can) else { return Err("ships.txt needs a ship and a can".into()) };
        Ok(Content { metals, items, types, ship, can, attacks })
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

struct Line {
    net: Network,
    /// The bar under each stretch and the room it runs through.
    bars: Vec<(u32, u32)>,
    source_room: u32,
}

/// For every room the quickest way: on foot to a pod, first to a suit and then
/// to a pod, only to a suit, and to a pod in a suit.
#[derive(Default)]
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
}

pub struct Vessel {
    pub built: Built,
    /// Where each corner was when it was built, in the ship's own space.
    pub homes: Vec<V3>,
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
    /// Solid objects, and the plates around each room that they can bump into.
    pub things: Vec<Thing>,
    pub thing_homes: Vec<V3>,
    plates_of_room: Vec<Vec<u32>>,
    pub overboard: usize,
    pub crew: Vec<Body>,
    /// What is flying at it, and the cables and pipes that a shot has cut.
    pub strike: Strike,
    severed: std::collections::BTreeSet<u32>,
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
    battery_power: Vec<bool>,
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
/// Square metres of a hatch to space.
const HATCH: f64 = 3.0;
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
            valve: e.above_zero("valve_moves")?, pod_speed: e.above_zero("pod_speed")?, suit_on: e.above_zero("suit_on")?,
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
            fuel: 0.0, water: 0.0, flags: String::new(), wall: None, crew: 0,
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
            homes: built.shell.joints.iter().map(|j| j.at).collect(),
            built, kinds, rooms, carries, ways: BTreeMap::new(), gaps: vec![], loads: vec![], kicks: vec![], holds: vec![], jets: vec![],
            things: vec![], thing_homes: vec![], plates_of_room: vec![], overboard: 0, crew: vec![], strike: Strike::new(11), severed: Default::default(), seen_holes: 0, seen_bursts: 0, shut: vec![], sections: vec![0; n], walls: vec![], hatches: vec![false; n], power: None, fuel: None, coolant: None, powered: vec![true; n],
            obeys: vec![true; n], computers: vec![], data: None, battery_power: vec![true; n], batteries: usize::MAX, ajar: vec![], hatch_ajar: vec![0.0; n], valve_open: 1.0,
            timing: Timing::default(), alarm: false, pods: vec![], lockers: vec![], suit_kind: 0, flown: 0, recoils: vec![], passages: vec![], doors_shut: false, valves_shut: false,
            engines: true, engine_runs: true, reactor_heat: 600.0, reactor_on: true, engine_push: 0.0,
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
        self.move_pods(0.0);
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

    /// Number of the computer that is in charge: the first that works.
    pub fn working(&self) -> Option<usize> {
        self.computers.iter().position(|c| c.works)
    }

    /// How long that computer takes for one order.
    pub fn thinks(&self) -> f64 {
        if self.working() == Some(0) { self.timing.thinks } else { self.timing.backup_thinks }
    }

    /// The control cables for the screen: both ends in squares, decks and share
    /// of the width, and 0 cut, 1 reached by a computer, 2 not reached.
    pub fn cables(&self) -> Vec<[f64; 7]> {
        let Some(line) = &self.data else { return vec![] };
        let far = v3(1e9, 1e9, 1e9);
        let (l, h) = self.homes.iter().fold((far, -far), |(l, h), p| (l.min(*p), h.max(*p)));
        let place = |j: u32| {
            let p = self.homes[j as usize] - l;
            [p.x / 2.0, p.y / 3.0, p.z / (h.z - l.z)]
        };
        line.net.stretches.iter().map(|s| {
            let (a, b) = (place(s.a), place(s.b));
            let state = if s.cut { 0.0 } else if line.net.fed[s.a as usize] { 1.0 } else { 2.0 };
            [a[0], a[1], a[2], b[0], b[1], b[2], state]
        }).collect()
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
                if p.leaves(&self.rooms.rooms[p.room as usize], free - empty >= coming, seconds) {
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
            if self.built.parts[i] == Part::Hull {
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
            sources.first().map(|&source_room| Line { net, bars, source_room })
        };
        let (mut power, fuel, coolant) =
            (line("reactor", all), line("fuel", self.rooms_of("engine").collect()), line("water", self.rooms_of("reactor").collect()));
        // The batteries feed the same cables from both ends.
        if let (Some(p), false) = (&mut power, computers.is_empty()) {
            let sources = p.net.sources.clone();
            p.net.join(Network::lay(shell.joints.len(), &ways, computers.iter().map(|c| hub(*c)).collect(), &hubs));
            p.net.sources = sources;
            p.net.refresh();
            p.bars = bars_of(&p.net);
        }
        let data = data.map(|net| Line { bars: bars_of(&net), net, source_room: computers[0] });
        (self.power, self.fuel, self.coolant, self.data) = (power, fuel, coolant, data);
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
        }
        if turn % 8 == 1 {
            self.lines(8.0 * ROOM_STEP);
            self.built.shell.tidy();
        }
        self.controls(ROOM_STEP);
        self.move_things(ROOM_STEP);
        self.move_pods(ROOM_STEP);
        self.leaking_pipes(ROOM_STEP);
        self.rooms.step(ROOM_STEP);
        self.spread_fire();
        self.weigh_pressure();
        self.streams();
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
            if !plate.alive || front == back {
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
        for (which, line) in [&mut self.power, &mut self.data, &mut self.fuel, &mut self.coolant].into_iter().enumerate() {
            let Some(line) = line else { continue };
            let mut changed = false;
            for (s, (bar, room)) in line.net.stretches.iter_mut().zip(&line.bars) {
                if s.cut {
                    continue;
                }
                let b = shell.bars[*bar as usize];
                let bent = (b.rest / b.made - 1.0).abs();
                let hot = rooms.rooms.get(*room as usize).is_some_and(|r| r.burning && r.heat > 900.0);
                // Cables burn through; pipes only break when the metal around them does.
                if b.stiff <= 0.0 || bent > 0.12 || self.severed.contains(bar) || (hot && which <= 1) {
                    s.cut = true;
                    changed = true;
                    cut_in.push((which, *room));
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
                self.powered[r] = line.net.fed[hub(r)];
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
                self.obeys[r] = (self.powered[r] || self.battery_power[r]) && self.data.as_ref().is_some_and(|d| d.net.fed[hub(r)]);
            }
        }
        // Without cooling water the reactor heats up and shuts itself down.
        if let (Some(line), Some(reactor)) = (&self.coolant, reactor) {
            let cooled = line.net.fed[hub(reactor as usize)] && self.rooms.rooms[line.source_room as usize].water > 100.0;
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
        let mut sums: BTreeMap<u32, V3> = BTreeMap::new();
        for (i, [front, back]) in self.built.sides.iter().enumerate() {
            let more = of(*back) - of(*front);
            let extra = more - self.carries[i];
            if extra.abs() > UNNOTICED && more * extra > 0.0 && self.built.shell.plates[i].alive {
                let load = extra - UNNOTICED.copysign(extra);
                self.loads.push((i as u32, load));
                let normal = self.built.shell.normal(&self.built.shell.plates[i]);
                *sums.entry(if more > 0.0 { *back } else { *front }).or_insert(ZERO) += normal * load;
            }
        }
        if self.kinds[0].kind == "can" {
            return;
        }
        // Gas pushes a closed room equally to all sides. Walls that carry their
        // share without notice are left out above, so the room holds the rest;
        // else pressure alone would move the ship. Only what streams out may do that.
        let shell = &self.built.shell;
        for (room, sum) in sums {
            let list = || self.plates_of_room.get(room as usize).into_iter().flatten().filter(|p| shell.plates[**p as usize].alive);
            let area: f64 = list().map(|p| shell.plates[*p as usize].size).sum();
            for p in list() {
                let plate = &shell.plates[*p as usize];
                for c in plate.corners {
                    self.holds.push((c, sum * (-0.25 * plate.size / area)));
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
        if !self.engine_runs {
            return;
        }
        let Some(engine) = self.rooms_of("engine").next() else { return };
        let boxes = &self.built.spaces[engine as usize].boxes;
        let at = |j: u32| self.built.shell.joints[j as usize];
        // Box corners 0 and 1 differ only in the length direction.
        let way = boxes.iter().fold(ZERO, |s, b| s + at(b[1]).at - at(b[0]).at).unit();
        let each = way * (self.engine_push * self.mass / (8 * boxes.len()) as f64);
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
            return;
        }
        self.strike.step(&mut self.built.shell, &self.built.sides, dt);
        for n in 0..self.crew.len() {
            let t = self.things[self.crew[n].thing as usize];
            if self.crew[n].lost() || t.room == OUTSIDE || self.crew[n].pod.is_some() {
                continue;
            }
            let hit = self.strike.paths.iter().any(|(a, b, room)| {
                let (line, from) = (*b - *a, t.at - *a);
                *room == t.room && (from - line * (from.dot(line) / line.dot(line).max(1e-9)).clamp(0.0, 1.0)).length() < 0.4
            });
            if hit {
                self.crew[n].lose(Cause::Hit);
                self.say(Kind::PersonLost, Some(t.room), 1.0);
            }
        }
        for c in &mut self.computers {
            let things = &mut self.things;
            let paths = &self.strike.paths;
            c.racks.retain(|n| {
                let t = things[*n as usize];
                !paths.iter().any(|(a, b, room)| {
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

    /// What happens to the people, and where they run.
    /// The quickest ways to pods and suits as they are now.
    fn quickest(&self) -> Ways {
        let gasping = self.crew.iter().any(|b| !b.suit && matches!(b.state, State::Gasping));
        if !self.alarm && !gasping {
            return Ways::default();
        }
        let shell = &self.built.shell;
        let mut passages: Vec<Passage> = self.passages.iter().enumerate().filter(|(d, _)| self.passable(*d))
            .map(|(d, p)| Passage { seconds: p.seconds + if self.ajar[d] > 0.3 { 0.0 } else { OPENS }, ..*p }).collect();
        // Torn walls are ways too. Outside, a suit flies on to the nearest pod on that side.
        for (i, o) in self.rooms.openings.iter().enumerate() {
            let Some(g) = self.gaps.get(i).and_then(|g| g.iter().max_by(|a, b| a.area.total_cmp(&b.area))).filter(|g| g.area > FITS) else { continue };
            let from = |r: u32| (shell.joints[self.built.spaces[r as usize].hub as usize].at - g.at).length();
            if o.b == OUTSIDE {
                if let Some((_, far)) = self.pod_near(g.at, g.at - shell.joints[self.built.spaces[o.a as usize].hub as usize].at) {
                    passages.push(Passage { a: o.a, b: OUTSIDE, seconds: 2.0 + from(o.a) / RUNS + far / FLIES });
                }
            } else if !self.kinds[o.a as usize].is_tank() && !self.kinds[o.b as usize].is_tank() {
                passages.push(Passage { a: o.a, b: o.b, seconds: (from(o.a) + from(o.b)).max(3.0) / RUNS });
            }
        }
        let rooms = &self.rooms.rooms;
        let pods: Vec<(u32, f64)> = if self.alarm { self.pods.iter().filter(|p| p.free()).map(|p| (p.room, 0.0)).collect() } else { vec![] };
        let suited = ways_out(rooms, &pods, &passages, self.alarm);
        let lockers: Vec<u32> = self.lockers.iter().filter(|l| l.1 > 0).map(|l| &self.things[l.0 as usize]).filter(|t| t.floor.is_some()).map(|t| t.room).collect();
        let on = self.timing.suit_on;
        let suits: Vec<(u32, f64)> = lockers.iter().map(|r| (*r, on)).collect();
        let dress: Vec<(u32, f64)> = lockers.iter().map(|r| (*r, on + suited[*r as usize].0)).collect();
        Ways {
            on: true, walk: ways_out(rooms, &pods, &passages, false), dress: ways_out(rooms, &dress, &passages, false),
            suits: ways_out(rooms, &suits, &passages, false), suited, passages,
        }
    }

    /// The nearest pod with a free seat on this side of the ship, and how far it is.
    fn pod_near(&self, at: V3, side: V3) -> Option<(usize, f64)> {
        self.pods.iter().enumerate().filter(|(_, p)| p.free() && p.way.dot(side) >= -0.2 * side.length())
            .map(|(n, p)| (n, (p.at - at).length())).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Someone in a spacesuit outside flies to a pod with little gas jets.
    fn fly_to_pod(&mut self, n: usize, body: &mut Body, seconds: f64) {
        let t = self.things[body.thing as usize];
        if !body.called {
            return;
        }
        let Some((p, _)) = self.pod_near(t.at, ZERO) else { return };
        let pod = &mut self.pods[p];
        let off = t.at - pod.at;
        if off.length() < 2.0 {
            pod.board(n as u32);
            body.pod = Some(p as u32);
            return;
        }
        // First to a point in front of it, so that nobody flies through the hull.
        let along = off.dot(pod.way);
        let beside = (off - pod.way * along).length();
        let line = if beside > 3.0 { pod.way * 5.0 - off } else { -off };
        let far = line.length().max(1e-6);
        // Slows down in time.
        let wanted = pod.speed + line * ((2.0 * 0.5 * JETS * far).sqrt().min(FLIES) / far);
        let more = wanted - t.speed;
        let most = JETS * seconds;
        let push = more * (most / more.length().max(most));
        let thing = &mut self.things[body.thing as usize];
        thing.speed += push;
        // The jets blow the other way, so this does not come from the ship.
        self.given += push * thing.mass;
    }

    fn move_crew(&mut self, seconds: f64) {
        if self.alarm {
            // Who hears the alarm takes along everybody in the room.
            let mut called = self.obeys.clone();
            for b in self.crew.iter().filter(|b| b.called && !b.lost()) {
                if let Some(c) = called.get_mut(self.things[b.thing as usize].room as usize) {
                    *c = true;
                }
            }
            for b in &mut self.crew {
                b.called |= called.get(self.things[b.thing as usize].room as usize) == Some(&true);
            }
        }
        let ways = self.quickest();
        for n in 0..self.crew.len() {
            let mut body = self.crew[n];
            if body.lost() || body.state == State::Away || body.pod.is_some() {
                continue;
            }
            let t = self.things[body.thing as usize];
            if t.room == OUTSIDE && body.suit {
                self.fly_to_pod(n, &mut body, seconds);
            } else if t.room == OUTSIDE {
                body.lose(Cause::SuckedOut);
            } else {
                body.feel(&self.rooms.rooms[t.room as usize], seconds);
                let doors: Vec<u32> = self.doors_of(t.room).filter(|(d, r)| self.ajar[*d] > 0.3 && !self.kinds[*r as usize].is_tank()).map(|(_, r)| r).collect();
                if t.floor.is_none() && t.half.z >= 0.2 * t.half.x {
                    // Knocked over or floating: takes a moment to get hold of something.
                    let shell = &mut self.built.shell;
                    let far = |b: &&[u32; 8]| (shell.joints[b[0] as usize].at - t.at).length();
                    let near = self.built.spaces[t.room as usize].boxes.iter().min_by(|a, b| far(a).total_cmp(&far(b))).copied();
                    let near = near.filter(|b| (shell.joints[b[0] as usize].speed - t.speed).length() < GRABS);
                    if let (Some(b), true) = (near, body.goes(GETS_UP, seconds)) {
                        self.things[body.thing as usize].stand([b[0], b[1], b[5], b[4]], shell);
                    }
                    self.crew[n] = body;
                    if !body.lost() {
                        continue;
                    }
                }
                // On foot to a pod, or first to a spacesuit: what is quicker counts.
                let here = t.room as usize;
                let none = (f64::INFINITY, OUTSIDE);
                let (walk, dress) = if !ways.on || t.floor.is_none() { (none, none) } else if body.suit {
                    (if body.called { ways.suited[here] } else { none }, none)
                } else if body.called {
                    (ways.walk[here], ways.dress[here])
                } else {
                    // Without the alarm people only want a suit when they cannot breathe.
                    (none, if self.rooms.rooms[here].breathable() || ways.suits[here].0 > BREATH { none } else { ways.suits[here] })
                };
                let dresses = dress.0 < walk.0;
                let way = Some(if dresses { dress } else { walk }).filter(|w| w.0.is_finite());
                if dresses && dress.1 == t.room {
                    if body.goes(self.timing.suit_on, seconds) {
                        let things = &self.things;
                        if let Some(l) = self.lockers.iter_mut().find(|l| l.1 > 0 && things[l.0 as usize].room == t.room) {
                            l.1 -= 1;
                            body.suit = true;
                            self.things[body.thing as usize].kind = self.suit_kind;
                        }
                    }
                    self.crew[n] = body;
                    continue;
                }
                if way.is_some_and(|w| w.1 == OUTSIDE) {
                    // Out through the biggest hole.
                    if body.goes(2.0, seconds) {
                        let gap = self.ways.get(&(t.room, OUTSIDE)).and_then(|i| self.gaps[*i].iter().max_by(|a, b| a.area.total_cmp(&b.area)));
                        if let Some(g) = gap {
                            let at = g.at + (g.at - t.at).unit() * 1.5;
                            let thing = &mut self.things[body.thing as usize];
                            thing.leave(&mut self.built.shell, OUTSIDE);
                            thing.at = at;
                            self.flown += 1;
                        }
                    }
                    self.crew[n] = body;
                    continue;
                }
                if way.is_some_and(|w| w.1 == t.room) {
                    if body.goes(BOARDING, seconds) {
                        if let Some(p) = self.pods.iter().position(|p| p.room == t.room && p.free()) {
                            self.pods[p].board(n as u32);
                            body.pod = Some(p as u32);
                            self.things[body.thing as usize].leave(&mut self.built.shell, OUTSIDE);
                        }
                    }
                    self.crew[n] = body;
                    continue;
                }
                let to = if let Some((_, next)) = way {
                    let takes = ways.passages.iter().filter(|p| (p.a, p.b) == (t.room, next) || (p.b, p.a) == (t.room, next)).map(|p| p.seconds).fold(f64::MAX, f64::min);
                    body.goes(takes, seconds).then_some(next)
                } else if t.floor.is_some() { body.flee(&self.rooms.rooms, t.room, doors.into_iter(), seconds) } else { None };
                if let Some(to) = to {
                    let shell = &mut self.built.shell;
                    let far = |b: &&[u32; 8]| (shell.joints[b[0] as usize].at - t.at).length();
                    if let Some(b) = self.built.spaces[to as usize].boxes.iter().min_by(|a, b| far(a).total_cmp(&far(b))) {
                        self.things[body.thing as usize].walk(to, [b[0], b[1], b[5], b[4]], shell);
                    }
                }
            }
            if body.lost() {
                self.say(Kind::PersonLost, if t.room == OUTSIDE { None } else { Some(t.room) }, 1.0);
            }
            self.crew[n] = body;
        }
    }

    /// Working doors of a room: number of the door, and the room behind it.
    pub fn doors_of(&self, room: u32) -> impl Iterator<Item = (usize, u32)> + '_ {
        self.built.doors.iter().enumerate().filter(move |(_, d)| (d.a == room || d.b == room) && self.built.shell.plates[d.plate as usize].alive)
            .map(move |(n, d)| (n, if d.a == room { d.b } else { d.a }))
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

    /// The plate in its outer wall where a hatch can open.
    pub fn hatch_of(&self, room: u32) -> Option<u32> {
        let shell = &self.built.shell;
        self.plates_of_room.get(room as usize)?.iter().copied()
            .find(|p| self.built.sides[*p as usize].contains(&OUTSIDE) && shell.plates[*p as usize].alive)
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
