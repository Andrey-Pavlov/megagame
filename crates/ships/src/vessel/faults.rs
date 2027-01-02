//! Troubles that a ship can start with: a hole, a fire, a room without air, a
//! cut cable, a sensor that lies. They only set how it begins. What comes of
//! it follows from the same rules as in every other game.

use super::*;
use mechanics::sensors::Fault;
use mechanics::strike::Hole;

/// The nets of pipes and cables, as numbered for the map.
pub const NETS: [&str; 6] = ["computers", "power", "fuel", "cooling", "air", "water"];

impl Vessel {
    /// A room by its letter in the plan and a number: "Q3" is the third one with a Q.
    pub fn named(&self, name: &str) -> Option<u32> {
        let (letter, n) = (name.chars().next()?, name.get(1..)?.parse::<usize>().ok()?);
        self.kinds.iter().enumerate().filter(|(_, k)| k.letter == letter).nth(n.checked_sub(1)?).map(|(r, _)| r as u32)
    }

    /// A round hole in an outer wall, each time in another plate. False if there is none left.
    pub fn hole(&mut self, room: u32, radius: f64) -> bool {
        let shell = &self.built.shell;
        let plate = self.plates_of_room[room as usize].iter().copied().rev()
            .find(|p| self.built.sides[*p as usize].contains(&OUTSIDE) && shell.plates[*p as usize].alive && !self.strike.holes.iter().any(|h| h.plate == *p));
        if let Some(plate) = plate {
            self.strike.holes.push(Hole { plate, u: 0.5, v: 0.5, radius, time: 0.0 });
            // Nothing flew in, so nothing else is damaged.
            self.seen_holes = self.strike.holes.len();
        }
        plate.is_some()
    }

    /// So many people there bleed.
    pub fn wound(&mut self, room: u32, people: usize, bad: f64) {
        let things = &self.things;
        self.crew.iter_mut().filter(|b| things[b.thing as usize].room == room).take(people).for_each(|b| b.wound.tear(bad));
    }

    /// Everybody who bleeds there has a medic at their side, or it has stopped.
    pub fn tended(&self, room: u32) -> bool {
        use crate::vessel::people::{Help, MEDIC};
        (0..self.crew.len() as u32).filter(|n| { let b = &self.crew[*n as usize]; b.wound.open() && !b.lost() && self.things[b.thing as usize].room == room }).all(|n| {
            self.helping.iter().zip(&self.skills).any(|(h, s)| matches!(h, Some(Help::Aid(w, _)) if *w == n) && s.skill(mechanics::trained::Work::Aid) > MEDIC)
        })
    }

    /// So much fuel on the floor, in kilograms, and this share of it in flames.
    pub fn kindle(&mut self, room: u32, fuel: f64, flames: f64) {
        let r = &mut self.rooms.rooms[room as usize];
        (r.fuel, r.burning, r.flames) = (r.fuel + fuel, true, flames);
    }

    /// Lets only this share of the air stay.
    pub fn thin(&mut self, room: u32, share: f64) {
        let r = &mut self.rooms.rooms[room as usize];
        (r.gas, r.oxygen) = (r.gas * share, r.oxygen * share);
    }

    /// Cuts one of the `NETS` where it runs through a room, or for cables and ducts
    /// where it reaches that room. False if there is nothing to cut.
    pub fn cut(&mut self, net: usize, room: u32) -> bool {
        let hub = self.built.spaces[room as usize].hub;
        let Some(line) = [&mut self.data, &mut self.power, &mut self.fuel, &mut self.coolant, &mut self.ducts, &mut self.main].into_iter().nth(net).and_then(|l| l.as_mut()) else { return false };
        let mut found = false;
        for (s, (_, runs)) in line.net.stretches.iter_mut().zip(&line.bars) {
            // A pipe breaks at one place.
            if if net == 2 || net == 3 { *runs == room && !found } else { s.a == hub || s.b == hub } {
                (s.cut, found) = (true, true);
            }
        }
        line.net.refresh();
        found
    }

    /// The sensor keeps showing what it shows now, or nothing at all.
    pub fn spoil(&mut self, room: u32, silent: bool) {
        self.sensors[room as usize].fault = if silent { Fault::Silent } else { Fault::Stuck };
    }

    /// Makes a sensor stick at these values: times normal pressure, kelvin, megawatt of fire, people with and without air.
    pub fn lie(&mut self, room: u32, shown: [f64; 5]) {
        let s = &mut self.sensors[room as usize];
        (s.shown, s.fault) = (shown, Fault::Stuck);
    }

    /// The end of a cable hangs there and carries current.
    pub fn wire(&mut self, room: u32) {
        self.live.push((self.built.spaces[room as usize].hub, room, BREAKER));
    }

    /// The reactor is off, and the batteries last this many seconds.
    pub fn run_down(&mut self, battery: f64) {
        self.reactor_heat = 1001.0;
        self.computers.iter_mut().for_each(|c| c.battery = c.battery.min(battery));
    }

    /// The doors of a room, or the fuel valve, as if they had been shut long ago.
    pub fn was_shut(&mut self, room: u32) {
        self.seal(room, true);
        let doors: Vec<usize> = self.doors_of(room).map(|d| d.0).collect();
        doors.into_iter().for_each(|d| self.ajar[d] = 0.0);
    }

    /// The pods of a bay are not there any more.
    pub fn without_pods(&mut self, bay: u32) {
        self.pods.iter_mut().filter(|p| p.room == bay).for_each(|p| p.berth = Berth::Lost);
    }

    pub fn was_closed(&mut self) {
        (self.valves_shut, self.valve_open) = (true, 0.0);
    }

    /// Rooms that lose their air through the holes in `from`, doors, ducts and all.
    pub fn drains(&self, from: &[u32]) -> Vec<bool> {
        let mut out = vec![false; self.kinds.len()];
        let mut todo = from.to_vec();
        let on_duct = |r: u32| self.ducts.as_ref().is_some_and(|d| d.net.fed[self.built.spaces[r as usize].hub as usize]) && !self.sealed(r) && !self.kinds[r as usize].is_tank();
        while let Some(r) = todo.pop() {
            if std::mem::replace(&mut out[r as usize], true) {
                continue;
            }
            let wide = self.rooms.openings.iter().filter(|o| o.area > 0.05 && o.b != OUTSIDE && o.a != OUTSIDE);
            todo.extend(wide.filter_map(|o| if o.a == r { Some(o.b) } else if o.b == r { Some(o.a) } else { None }));
            if self.fans && on_duct(r) {
                todo.extend((0..self.kinds.len() as u32).filter(|q| on_duct(*q)));
            }
        }
        out
    }

    /// No pipe sprays fuel now.
    pub fn fuel_stopped(&self) -> bool {
        self.valve_open <= 0.0 || !self.fuel_leaks()
    }

    /// Nothing presses on the walls harder than they were built for, and nothing flies.
    pub(crate) fn calm(&self) -> bool {
        self.loads.is_empty() && self.strike.done() && self.built.shell.torn.is_empty()
    }
}
