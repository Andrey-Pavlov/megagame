//! Two space ships that hit each other. This crate only puts mechanics
//! together: thin metal (`shell`), touching (`touch`), rooms with gas and
//! liquid (`compartments`) and cables and pipes (`network`). Nothing here
//! decides what breaks, burns or explodes.

mod calls;
pub mod lawful;
pub mod drill;
pub mod known;
pub mod rescue;
pub mod review;
pub mod tips;
mod vessel;

use mechanics::datafile;
use mechanics::fingerprint::Fingerprint;
use mechanics::math::{sin_cos, PI};
use mechanics::space::{v3, V3};
use mechanics::touch::Touch;
pub use vessel::bridge;
pub use vessel::{Attack, Content, Event, ItemType, Jet, Kind, Vessel};

/// How a run starts. Angles in radians, speeds in m/s.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub speed: f64,
    pub other_speed: f64,
    /// Heading of the second ship: 0 the same way, PI/2 across, PI head-on.
    pub angle: f64,
    /// Where on the second ship the first one is aimed: -1 stern, 1 bow.
    pub aim: f64,
    /// How much higher the first ship flies, in metres.
    pub height: f64,
    /// 1 or 2: how finely every square of metal is split.
    pub fine: usize,
    /// Instead of a ship, something from the list of attacks: which one, and which level.
    pub attack: Option<(usize, usize)>,
    /// Somebody commands the ship, and then the attack may go on. The same number is the same person.
    pub captain: Option<u64>,
}

pub const START: Start = Start { speed: 80.0, other_speed: 15.0, angle: PI / 2.0, aim: 0.1, height: 1.5, fine: 1, attack: None, captain: None };

/// Metres around a heavy machine that are searched, so that one search serves a while.
const SPARE: f64 = 3.0;
/// Seconds of flight before the bows would meet.
const LEAD: f64 = 1.5;

#[derive(Clone)]
pub struct World {
    pub ships: Vec<Vessel>,
    pub touch: Touch,
    pub dt: f64,
    pub steps: u64,
    pub events: Vec<Event>,
    /// Nothing has touched yet: everything flies straight.
    pub cruising: bool,
    pub first_hit: f64,
    /// Everything went past without touching: nothing more happens.
    pub missed: bool,
    /// Nothing strains the metal yet, so it need not be worked out. Once something does, it is from then on.
    pub asleep: bool,
    /// Which corners of which ship are near the heavy machines: owner, machine, ship.
    close: Vec<(usize, usize, usize, Vec<u32>)>,
}

impl World {
    pub fn new(content: &Content, start: Start) -> Result<World, String> {
        let fine = start.fine.clamp(1, 2);
        let dt = 0.001 / fine as f64;
        if let Some((which, level)) = start.attack {
            let attack = content.attacks.get(which).ok_or("no such attack")?;
            let mut ship = Vessel::ship(content, fine, dt)?;
            let ahead = v3(sin_cos(start.angle).1, 0.0, sin_cos(start.angle).0);
            let lead = attack.ahead.map_or(LEAD, |a| a.0);
            let speed = ahead * attack.ahead.map_or(start.other_speed.clamp(0.0, 300.0), |a| a.1);
            ship.place(start.angle, -speed * lead, speed);
            let (aim, height) = (start.aim.clamp(-0.85, 0.75), start.height);
            if let Some(seed) = start.captain {
                ship.command(seed, content.worth());
                ship.expect(attack, level, aim, height, lead);
            } else {
                ship.attack(attack, level, aim, height, lead);
            }
            return Ok(World { ships: vec![ship], touch: Touch::default(), dt, steps: 0, events: vec![], cruising: true, first_hit: 0.0, missed: false, asleep: false, close: vec![] });
        }
        let mut ships = vec![Vessel::ship(content, fine, dt)?, Vessel::ship(content, fine, dt)?];
        let (s, c) = sin_cos(start.angle);
        let ahead = v3(c, 0.0, s);
        let (long, wide) = (ships[0].built.length, ships[0].built.width);
        let other_velocity = ahead * start.other_speed.clamp(0.0, 300.0);
        let velocity = v3(start.speed.clamp(1.0, 300.0), 0.0, 0.0);
        // At the meeting time the bow is at the side of the second ship.
        let reach = (wide / 2.0 * s.abs() + long / 2.0 * c.abs()) * 1.02;
        let aim = ahead * (start.aim.clamp(-1.0, 1.0) * long / 2.0 * s.abs());
        ships[0].place(0.0, v3(-long / 2.0 - reach, start.height.clamp(-15.0, 15.0), 0.0) - velocity * LEAD, velocity);
        ships[1].place(start.angle, -aim - other_velocity * LEAD, other_velocity);
        Ok(World { ships, touch: Touch::default(), dt, steps: 0, events: vec![], cruising: true, first_hit: 0.0, missed: false, asleep: false, close: vec![] })
    }

    /// One whole ship that lies still, and nothing that comes. For lessons and tests.
    pub fn alone(content: &Content) -> Result<World, String> {
        let dt = 0.001;
        let mut ship = Vessel::ship(content, 1, dt)?;
        ship.place(0.0, V3::default(), V3::default());
        ship.ride();
        Ok(World { ships: vec![ship], touch: Touch::default(), dt, steps: 0, events: vec![], cruising: false, first_hit: 0.0, missed: false, asleep: true, close: vec![] })
    }

    /// A can with a firecracker in it. The same rules, a thousand times smaller.
    pub fn can(content: &Content, powder: f64) -> Result<World, String> {
        let dt = 1e-6;
        let can = Vessel::can(content, dt, powder)?;
        Ok(World { ships: vec![can], touch: Touch::default(), dt, steps: 0, events: vec![], cruising: false, first_hit: 0.0, missed: false, asleep: false, close: vec![] })
    }

    /// The ship that gets hit: the last one.
    pub fn target(&self) -> usize {
        self.ships.len() - 1
    }

    pub fn time(&self) -> f64 {
        self.steps as f64 * self.dt
    }

    pub fn step(&mut self) {
        if let [a, b] = &mut self.ships[..] {
            self.touch.press(&mut a.built.shell, &mut b.built.shell, self.dt);
            if self.cruising && self.touch.contacts > 0 {
                self.cruising = false;
                self.first_hit = self.steps as f64 * self.dt;
                let speed = (a.velocity() - b.velocity()).length();
                self.events.push(Event { ship: 0, kind: Kind::Hit, room: None, time: self.first_hit, value: speed });
            }
        }
        if let [ship] = &mut self.ships[..] {
            ship.struck(self.dt);
            if self.cruising && ship.strike.touched {
                self.cruising = false;
                self.first_hit = self.steps as f64 * self.dt;
            }
        }
        let each = (vessel::ROOM_STEP / self.dt).round() as u64;
        self.asleep = self.asleep && self.ships.iter().all(|s| s.calm());
        let asleep = self.asleep;
        // Not for the can, whose steps are far shorter.
        if !self.cruising && !asleep && self.dt > 1e-5 && self.steps % each == 0 {
            self.big_things(self.steps % (8 * each) == 0 || self.close.is_empty());
        }
        self.steps += 1;
        let time = self.time();
        let (steps, dt, cruising) = (self.steps, self.dt, self.cruising);
        let work = |ship: &mut Vessel| {
            if asleep {
                return ship.systems(steps, dt);
            }
            if !cruising {
                ship.built.shell.pull();
                ship.systems(steps, dt);
                ship.push(dt);
            }
            ship.built.shell.go(dt);
            if cruising && steps % each == 0 {
                ship.sail(vessel::ROOM_STEP);
                ship.ride();
                ship.controls(vessel::ROOM_STEP);
            }
        };
        // Between contacts a ship needs nothing of the other one, so each gets its
        // own processor core. The order of the work cannot change the result.
        match &mut self.ships[..] {
            [a, b] if !cruising => std::thread::scope(|s| {
                s.spawn(|| work(b));
                work(a);
            }),
            all => all.iter_mut().for_each(work),
        }
        self.missed |= self.cruising && steps % each == 0 && self.ships.iter().any(|s| s.bridge.as_ref().is_some_and(|b| b.safe()));
        for (i, ship) in self.ships.iter_mut().enumerate() {
            for mut e in ship.events.drain(..) {
                (e.ship, e.time) = (i, time);
                self.events.push(e);
            }
        }
    }

    /// Heavy machines do not give way: the metal of both ships has to go around.
    fn big_things(&mut self, refresh: bool) {
        if refresh {
            self.close.clear();
            for (owner, s) in self.ships.iter().enumerate() {
                for (n, t) in s.things.iter().enumerate().filter(|(_, t)| t.half.x > 1.2) {
                    for (i, ship) in self.ships.iter().enumerate() {
                        let near = t.near(&ship.built.shell, SPARE);
                        if !near.is_empty() {
                            self.close.push((owner, n, i, near));
                        }
                    }
                }
            }
        }
        for (owner, n, i, near) in &self.close {
            let mut t = self.ships[*owner].things[*n];
            let before = t.speed;
            if let Some(turning) = t.block(&mut self.ships[*i].built.shell, near, i == owner) {
                t.lean(before, turning, &mut self.ships[*owner].built.shell);
                self.ships[*owner].things[*n] = t;
            }
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut f = Fingerprint::default();
        for s in &self.ships {
            for j in &s.built.shell.joints {
                f.add(&j.at.array());
            }
            for t in &s.things {
                f.add(&t.at.array());
            }
            for k in &s.strike.shots {
                f.add(&k.at.array());
            }
            for r in &s.rooms.rooms {
                f.add(&[r.gas, r.heat, r.fuel]);
            }
        }
        f.number()
    }
}

/// Middle of all that has not torn off.
pub fn centre(world: &World) -> V3 {
    let (mut m, mut at) = (0.0, V3::default());
    for s in &world.ships {
        for j in s.built.shell.joints.iter().filter(|j| j.plates > 0) {
            m += j.mass;
            at += j.at * j.mass;
        }
    }
    at * (1.0 / f64::max(m, 1e-9))
}

impl Content {
    pub fn load(text: &str) -> Result<Content, String> {
        Content::read(datafile::read(text)?)
    }
}
