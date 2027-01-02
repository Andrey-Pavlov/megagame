//! Medics, fire and damage control and engineers: what they hear of trouble
//! elsewhere, and where they go. Nobody has to order that. An order only tells
//! them at once, and which place comes first.

use super::people::{COVERS, DARES, MEDIC};
use super::*;
use mechanics::duty::{goals, Reach};
use mechanics::trained::Work;

/// The work of each team. Its place here is its number everywhere else.
pub const TEAMS: [Work; 4] = [Work::Aid, Work::Fire, Work::Holes, Work::Mend];
/// The crew looks for trouble and the ways there once in so many of its steps.
const WAYS_LAST: u32 = 16;
/// Most people of one team that one place needs.
const ENOUGH: usize = 4;
/// Hotter than this nobody walks in to help, in kelvin.
const TOO_HOT: f64 = 370.0;
/// The reactor starts again below this, in kelvin.
const RESTARTS: f64 = 800.0;

impl Vessel {
    /// Somebody has reported that a room loses its air.
    fn leaks_known(&self, r: usize) -> bool {
        self.losing.known(r)
    }

    /// What is to be done in every room, per team: how many hands it takes.
    pub fn troubles(&self) -> Vec<[usize; 4]> {
        self.troubles_with(&self.cuts())
    }

    fn troubles_with(&self, cuts: &[(usize, u32, u32)]) -> Vec<[usize; 4]> {
        let mut out = vec![[0; 4]; self.kinds.len()];
        for b in self.crew.iter().filter(|b| !b.lost() && b.pod.is_none() && b.wound.serious()) {
            if let Some(o) = out.get_mut(self.things[b.thing as usize].room as usize) {
                // Whoever still walks finds the sick bay alone.
                o[0] += (b.wound.open() || b.helpless()) as usize;
            }
        }
        for (r, room) in self.rooms.rooms.iter().enumerate() {
            out[r][1] = if room.burning && room.fire < DARES && room.heat < TOO_HOT { 1 + (room.fire / 1e6) as usize } else { 0 };
        }
        for h in 0..self.strike.holes.len() as u32 {
            if let Some(r) = self.hole_in(h) {
                out[r as usize][2] += 1;
            }
        }
        for (_, _, r) in cuts {
            out[*r as usize][3] = 1;
        }
        for (o, k) in out.iter_mut().zip(&self.kinds) {
            *o = if k.is_tank() { [0; 4] } else { o.map(|n| n.min(ENOUGH)) };
        }
        out
    }

    /// The room that loses air through a hole that somebody could close.
    pub(super) fn hole_in(&self, h: u32) -> Option<u32> {
        let hole = &self.strike.holes[h as usize];
        let sides = self.built.sides[hole.plate as usize];
        let open = hole.radius > 0.008 && hole.radius < COVERS && sides.contains(&OUTSIDE) && self.built.shell.plates[hole.plate as usize].alive && !self.patched.contains_key(&h);
        sides.into_iter().find(|r| open && *r != OUTSIDE)
    }

    /// Cuts that are worth mending: on one side the line still works, and the ends are near
    /// enough. Which net (as in `lines`), which stretch, and the room.
    pub(super) fn cuts(&self) -> Vec<(usize, u32, u32)> {
        let joints = &self.built.shell.joints;
        let mut out = vec![];
        for (which, line) in [&self.power, &self.data, &self.fuel, &self.coolant, &self.ducts, &self.main].into_iter().enumerate() {
            let Some(line) = line else { continue };
            for (i, (s, (bar, room))) in line.net.stretches.iter().zip(&line.bars).enumerate() {
                if s.cut && *room != OUTSIDE && line.net.fed[s.a as usize] != line.net.fed[s.b as usize]
                    && joints[s.a as usize].plates > 0 && joints[s.b as usize].plates > 0
                    && (joints[s.a as usize].at - joints[s.b as usize].at).length() < DANGLES * self.built.shell.bars[*bar as usize].made {
                    // A cut where a line comes into a room is mended from in there.
                    let ends = |r: &u32| { let h = self.built.spaces[*r as usize].hub; (h == s.a || h == s.b) && !self.kinds[*r as usize].is_tank() };
                    out.push((which, i as u32, (0..self.kinds.len() as u32).find(ends).unwrap_or(*room)));
                }
            }
        }
        out
    }

    /// A loose cable or hose goes around the cut.
    pub(super) fn splice(&mut self, which: usize, stretch: u32) {
        let line = [&mut self.power, &mut self.data, &mut self.fuel, &mut self.coolant, &mut self.ducts, &mut self.main].into_iter().nth(which).and_then(|l| l.as_mut());
        if let Some(line) = line {
            line.net.stretches[stretch as usize].cut = false;
            line.spliced.insert(stretch);
            line.net.refresh();
            // What the batteries reach has to be worked out again.
            self.batteries = usize::MAX;
        }
    }

    /// Sucks water and fuel off the floors, and out of the ship.
    pub(super) fn pump(&mut self, seconds: f64) {
        for r in (0..self.pumping.len()).filter(|r| self.pumping[*r]).collect::<Vec<_>>() {
            let room = &mut self.rooms.rooms[r];
            let wet = room.water + room.fuel;
            if wet < 1.0 {
                self.pumping[r] = false;
            } else if self.powered[r] || self.battery_power[r] {
                let stays = 1.0 - (self.timing.pump * seconds / wet).min(1.0);
                (room.water, room.fuel) = (room.water * stays, room.fuel * stays);
            }
        }
    }

    /// Kilograms of water and fuel on the floor.
    pub fn puddle(&self, r: u32) -> f64 {
        let room = &self.rooms.rooms[r as usize];
        if self.kinds[r as usize].is_tank() { 0.0 } else { room.water + room.fuel }
    }

    /// Takes the current from one room, or gives it back.
    pub fn unplug(&mut self, r: u32, on: bool) {
        self.unplugged[r as usize] = on;
    }

    /// A cut cable there still carries current.
    pub fn live_in(&self, r: u32) -> bool {
        self.live.iter().any(|l| l.1 == r)
    }

    /// The reactor is off, whole and cool enough, and cooled.
    pub fn restarts(&self) -> bool {
        let Some(r) = self.rooms_of("reactor").next() else { return false };
        let water = self.coolant.as_ref().is_some_and(|l| l.net.fed[self.built.spaces[r as usize].hub as usize] && self.rooms.rooms[l.source_room as usize].water > 100.0);
        !self.reactor_on && self.cooled && water && self.reactor_heat < RESTARTS
    }

    pub fn run_reactor(&mut self, on: bool) {
        let Some(r) = self.rooms_of("reactor").next() else { return };
        if on && !self.restarts() {
            return;
        }
        self.reactor_on = on;
        let hub = self.built.spaces[r as usize].hub;
        if let Some(line) = &mut self.power {
            line.net.sources = if on { vec![hub] } else { vec![] };
            line.net.refresh();
        }
        // What the batteries reach has to be worked out again.
        self.batteries = usize::MAX;
        self.say(if on { Kind::ReactorOn } else { Kind::ReactorOff }, Some(r), 0.0);
    }

    /// Whether a team knows that it is needed there.
    pub fn heard(&self, team: usize, room: u32) -> bool {
        self.news[team].known(room as usize)
    }

    /// Work for the repair crews: fires, holes, and cut cables and pipes.
    pub fn broken(&self, room: u32) -> bool {
        self.troubles()[room as usize][1..].iter().any(|n| *n > 0)
    }

    /// The player sends a team to a room first, or lets it go where it likes.
    pub fn send(&mut self, medics: bool, room: u32, on: bool) {
        (if medics { &mut self.tending } else { &mut self.mending })[room as usize] = on;
        self.ordered = true;
    }

    /// What the teams hear, and the ways there and to the beds, through doors that are open.
    pub(super) fn find_ways(&mut self, seconds: f64) {
        self.looked_for_beds += 1;
        let due = self.looked_for_beds.is_multiple_of(WAYS_LAST);
        // An order counts at once.
        if !due && !self.ordered {
            return;
        }
        self.ordered = false;
        let passed = if due { WAYS_LAST as f64 * seconds } else { 0.0 };
        self.to_bed.clear();
        self.ways_to.iter_mut().for_each(|w| w.clear());
        self.found_cuts = self.cuts();
        let troubles = self.troubles_with(&self.found_cuts);
        let many = self.kinds.len();
        let (mut awake, mut there) = (vec![false; many], vec![[0; 4]; many]);
        for (b, s) in self.crew.iter().zip(&self.skills) {
            let r = self.things[b.thing as usize].room as usize;
            if r < many && b.state == State::Well && b.pod.is_none() {
                awake[r] = true;
                for (t, work) in TEAMS.into_iter().enumerate() {
                    there[r][t] += (s.skill(work) > MEDIC && !b.wound.lame) as usize;
                }
            }
        }
        let mut wide = vec![false; many];
        for o in self.rooms.openings.iter().filter(|o| o.b == OUTSIDE && o.area > 0.05 && !self.kinds[o.a as usize].is_tank()) {
            wide[o.a as usize] = true;
        }
        for r in 0..many {
            let reach = Reach::new(awake[r], self.obeys[r]);
            self.losing.look(r, wide[r], reach, passed);
            for t in 0..4 {
                self.news[t].look(r, troubles[r][t] > 0, reach, passed);
            }
            self.tending[r] &= troubles[r][0] > 0;
            self.mending[r] &= troubles[r][1..].iter().any(|n| *n > 0);
        }
        // Whoever has the watch on the bridge stops the ventilation when they hear of a leak.
        let bridge = self.rooms_of("bridge").next();
        let watch = bridge.is_some_and(|b| awake[b as usize] && self.obeys[b as usize]);
        if self.fans && watch && !self.watch_stopped && (0..many).any(|r| self.leaks_known(r)) {
            (self.fans, self.watch_stopped) = (false, true);
            self.say(Kind::FansOff, bridge, 0.0);
        }
        if troubles.iter().all(|t| *t == [0; 4]) {
            return;
        }
        let rooms = &self.rooms.rooms;
        let passages: Vec<Passage> = self.passages.iter().enumerate().filter(|(d, _)| self.ajar[*d] > 0.3 && self.passable(*d)).map(|(_, p)| *p).collect();
        if troubles.iter().any(|t| t[0] > 0) {
            let beds: Vec<(u32, f64)> = (0..many as u32).filter(|r| self.beds[*r as usize] > 0 && self.ward(*r)).map(|r| (r, 0.0)).collect();
            self.to_bed = ways_out(rooms, &beds, &passages, false);
        }
        for t in 0..4 {
            let sent = if t == 0 { &self.tending } else { &self.mending };
            let places: Vec<(u32, usize, usize, bool)> = (0..many).filter(|r| {
                troubles[*r][t] > 0 && (sent[*r] || self.news[t].known(*r) && rooms[*r].breathable() && (t == 1 || !rooms[*r].burning))
            }).map(|r| (r as u32, troubles[r][t], there[r][t], sent[r])).collect();
            let mut ends = goals(&places);
            if ends.is_empty() {
                continue;
            }
            // Ways do not lead through fire, so those to a fire end at the doors around it.
            let mut beside = vec![];
            if t == 1 {
                for (fire, more) in std::mem::take(&mut ends) {
                    for p in passages.iter().filter(|p| p.a == fire || p.b == fire) {
                        let by = if p.a == fire { p.b } else { p.a };
                        if by != OUTSIDE && !rooms[by as usize].burning {
                            ends.push((by, more + p.seconds));
                            beside.push((by, fire));
                        }
                    }
                }
            }
            let mut ways = ways_out(rooms, &ends, &passages, false);
            for (by, fire) in beside {
                if ways[by as usize].1 == by {
                    ways[by as usize].1 = fire;
                }
            }
            self.ways_to[t] = ways;
        }
    }

    /// The next room on the way to where this person's team is needed.
    pub(super) fn needed(&self, n: usize, here: u32, medics: bool) -> Option<u32> {
        let (skill, stress) = (self.skills[n], self.minds[n].stress);
        TEAMS.into_iter().enumerate().filter(|(t, work)| (*t == 0) == medics && skill.skill(*work) > MEDIC && (medics || skill.dares(*work, 0.2, stress)))
            .filter_map(|(t, _)| self.ways_to[t].get(here as usize)).filter(|w| w.0.is_finite())
            .min_by(|a, b| a.0.total_cmp(&b.0)).filter(|w| w.1 != here).map(|w| w.1)
    }
}
