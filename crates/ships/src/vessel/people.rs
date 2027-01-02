//! The people aboard: where they run, what fright does to them, and how they
//! help each other and the ship.

use super::*;
use mechanics::crew::safety;
use mechanics::minds::{Nature, Urge};
use mechanics::plug::{Plug, Stuff};
use mechanics::trained::Work;

/// Something that somebody does for others or for the ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Help {
    /// Closes a hole. Which hole, with what, seconds of work, and seconds still to go.
    Patch(u32, Stuff, f64, f64),
    /// Turns a door by hand. Which door, open or shut, and seconds still to go.
    Crank(u32, bool, f64),
    /// Takes somebody along who has fainted. Who, and seconds to pick them up.
    Carry(u32, f64),
    /// Fights a fire. How much of it reaches the foot of the flames.
    Douse(f64),
}

/// What the crew did, for the report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deeds {
    pub patched: usize,
    pub doused: usize,
    pub carried: usize,
    /// People who lost their head at some time, and stupid things they did.
    pub shaken: usize,
    pub crazy: usize,
    /// Plugs that were blown out or burned, doors turned by hand, holes and fires and doors
    /// that beat somebody, and people who died while they were at it.
    pub blown: usize,
    pub cranked: usize,
    pub failed: usize,
    pub brave_lost: usize,
}

/// Widest hole that anybody tries to close, half its width in metres.
const COVERS: f64 = 0.45;
/// Kilograms of fuel in a can of foam, and of gas without oxygen per second from an extinguisher.
const FOAM_BURNS: f64 = 1.5;
const SMOTHERS: f64 = 0.4;
/// Seconds to turn a door by hand, and what a wet blanket does compared to an extinguisher.
const CRANKS: f64 = 3.0;
const BLANKET: f64 = 0.15;
/// Seconds to pick somebody up, and how many times longer the way then takes.
const PICKS_UP: f64 = 1.5;
const LADEN: f64 = 2.0;
/// Watt that one person with an extinguisher takes out of a fire, and the
/// biggest fire that anybody walks up to.
const EXTINGUISHER: f64 = 2e6;
const DARES: f64 = 6e6;
/// Seconds to run to the next room without thinking.
const DASH: f64 = 1.4;

impl Vessel {
    /// The quickest ways to pods and suits as they are now.
    pub(super) fn quickest(&self) -> Ways {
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
    /// Who hears the alarm takes along everybody in the room.
    fn hear(&mut self) {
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

    /// Fright of everybody, from what happens in their room.
    fn frighten(&mut self, seconds: f64) {
        let n = self.kinds.len();
        let (mut calm, mut gone) = (vec![0usize; n], vec![0usize; n]);
        for (b, m) in self.crew.iter().zip(&self.minds) {
            let Some(r) = Some(self.things[b.thing as usize].room as usize).filter(|r| *r < n) else { continue };
            gone[r] += b.lost() as usize;
            calm[r] += (b.state == State::Well && m.steady() && matches!(m.nature, Nature::Calm | Nature::Helper)) as usize;
        }
        let mut fright = vec![0.0; n];
        for r in 0..n {
            let room = &self.rooms.rooms[r];
            let pressure = room.pressure() / NORMAL;
            // A bang, or somebody who dies here, counts as a second of the worst.
            let shock = (pressure - self.was_like[r].0).abs() > 0.15 || gone[r] > self.was_like[r].1;
            self.was_like[r] = (pressure, gone[r]);
            fright[r] = if room.burning { 1.0 } else { 0.0 } + if room.breathable() { 0.0 } else { 0.7 }
                + if self.powered[r] { 0.0 } else { 0.1 } + if shock { 1.0 / seconds } else { 0.0 };
        }
        for (b, m) in self.crew.iter().zip(&mut self.minds) {
            let r = self.things[b.thing as usize].room as usize;
            if r >= n || b.pod.is_some() || !matches!(b.state, State::Well | State::Gasping) {
                continue;
            }
            let own = m.steady() && matches!(m.nature, Nature::Calm | Nature::Helper);
            let before = m.steady();
            m.feel(fright[r], calm[r] > own as usize, seconds);
            self.deeds.shaken += (before && !m.steady()) as usize;
        }
    }

    /// Cut cables that still carry current. Where the computer still reaches the
    /// room a breaker trips after a moment, elsewhere they stay deadly.
    fn shocks(&mut self, seconds: f64) {
        let mut live = std::mem::take(&mut self.live);
        live.retain_mut(|(end, room, left)| {
            if self.obeys[*room as usize] {
                *left -= seconds;
            }
            *left > 0.0 && self.reactor_on && self.power.as_ref().is_some_and(|p| p.net.fed[*end as usize]) && self.built.shell.joints[*end as usize].plates > 0
        });
        for (end, room, _) in &live {
            let at = self.built.shell.joints[*end as usize].at;
            for n in 0..self.crew.len() {
                let t = self.things[self.crew[n].thing as usize];
                if t.room != *room || self.crew[n].pod.is_some() {
                    continue;
                }
                if self.crew[n].near_current((t.at - at).length() - 1.0, &self.rooms.rooms[*room as usize]) {
                    let lost = self.crew[n].lost();
                    self.helping[n] = None;
                    self.say(Kind::Shock, Some(*room), lost as u8 as f64);
                    if lost {
                        self.say(Kind::PersonLost, Some(*room), 1.0);
                    }
                }
            }
        }
        self.live = live;
    }

    /// What somebody does who has lost their head. Some of it is only useless,
    /// some of it kills.
    fn go_crazy(&mut self, n: usize, body: &mut Body, here: u32, doors: &[u32]) {
        let draw = self.minds[n].any(100);
        if self.kinds[here as usize].kind == "pods" && draw < 50 {
            // Into a pod, and away without the others.
            if let Some(p) = self.pods.iter().position(|p| p.room == here && p.free()) {
                self.pods[p].board(n as u32);
                self.pods[p].hurry = true;
                body.pod = Some(p as u32);
                self.things[body.thing as usize].leave(&mut self.built.shell, OUTSIDE);
                self.deeds.crazy += 1;
                self.say(Kind::Panic, Some(here), 2.0);
            }
        } else if draw < 6 && self.hatch_of(here).is_some() && !self.hatches[here as usize] {
            self.hatches[here as usize] = true;
            self.deeds.crazy += 1;
            self.say(Kind::Panic, Some(here), 1.0);
        } else if !doors.is_empty() {
            let to = doors[self.minds[n].any(doors.len())];
            let door = self.doors_of(here).find(|d| d.1 == to).map(|d| d.0);
            self.step_into(body.thing, to);
            if let (Some(d), true) = (door, draw > 85) {
                self.shut[d] = true;
                self.deeds.crazy += 1;
                self.say(Kind::Panic, Some(here), 3.0);
            }
        }
    }

    /// Finds or goes on with something useful. True when that takes this moment.
    /// People only know what they see from where they stand, so it can go wrong.
    fn help(&mut self, n: usize, body: &mut Body, seconds: f64) -> bool {
        let here = self.things[body.thing as usize].room;
        let room = &self.rooms.rooms[here as usize];
        let (kind, stress, skill) = (self.minds[n].nature, self.minds[n].stress, self.skills[n]);
        let danger = if room.burning { 0.2 + 0.6 * room.fire / DARES } else { 0.0 } + ((room.heat - 310.0) / 60.0).clamp(0.0, 1.0)
            + if room.breathable() { 0.0 } else if body.suit { 0.1 } else { 0.7 };
        let able = body.state == State::Well || (body.state == State::Gasping && skill.courage > 0.6);
        match self.helping[n] {
            Some(Help::Patch(h, stuff, all, left)) => {
                let plate = self.strike.holes[h as usize].plate;
                if !able || !self.built.shell.plates[plate as usize].alive || !self.built.sides[plate as usize].contains(&here) {
                    self.helping[n] = None;
                } else if left > seconds {
                    self.helping[n] = Some(Help::Patch(h, stuff, all, left - seconds));
                    return true;
                } else {
                    let draw = self.minds[n].any(1000) as f64 / 1000.0;
                    let plug = Plug { stuff, radius: self.strike.holes[h as usize].radius, care: skill.care(Work::Holes, stress, draw), age: all };
                    self.patched.insert(h, plug);
                    self.deeds.patched += 1;
                    self.helping[n] = None;
                    self.say(Kind::Patched, Some(here), 1.0 + stuff as u8 as f64);
                    return true;
                }
            }
            Some(Help::Crank(d, open, left)) => {
                let door = self.built.doors[d as usize];
                if !able || ![door.a, door.b].contains(&here) || self.shut[d as usize] != open || !self.built.shell.plates[door.plate as usize].alive {
                    self.helping[n] = None;
                } else if left > seconds {
                    self.helping[n] = Some(Help::Crank(d, open, left - seconds));
                    return true;
                } else {
                    self.helping[n] = None;
                    if open && (self.rooms.pressure(door.a) - self.rooms.pressure(door.b)).abs() > BY_HAND {
                        // The air pushes harder than anybody can.
                        self.futile.insert((n as u32, d));
                        self.deeds.failed += 1;
                        self.say(Kind::DoorStuck, Some(here), 0.0);
                    } else {
                        self.shut[d as usize] = !open;
                        self.ajar[d as usize] = open as u8 as f64;
                        self.futile.insert((n as u32, d));
                        self.deeds.cranked += 1;
                        self.say(Kind::DoorByHand, Some(here), open as u8 as f64);
                    }
                    return true;
                }
            }
            Some(Help::Carry(who, left)) => {
                let other = self.crew[who as usize];
                if other.state != State::Fainted || self.things[other.thing as usize].room != here {
                    self.helping[n] = None;
                } else if left > 0.0 {
                    self.helping[n] = Some(Help::Carry(who, left - seconds));
                    return true;
                } else {
                    return false;
                }
            }
            Some(Help::Douse(aim)) => {
                if able && room.burning && skill.dares(Work::Fire, 0.7 * danger, stress) {
                    let left = &mut self.agent[here as usize];
                    let strength = if *left > 0.0 { *left -= seconds; aim } else { BLANKET * aim };
                    if strength > BLANKET {
                        self.rooms.rooms[here as usize].gas += SMOTHERS * seconds;
                    }
                    self.rooms.douse(here, strength * EXTINGUISHER * seconds, seconds);
                    if !self.rooms.rooms[here as usize].burning {
                        self.deeds.doused += 1;
                        self.helping[n] = None;
                        self.say(Kind::Doused, Some(here), 0.0);
                    }
                    return true;
                }
                self.deeds.failed += room.burning as usize;
                self.helping[n] = None;
            }
            None => {}
        }
        if !able {
            return false;
        }
        let room = &self.rooms.rooms[here as usize];
        let lies = |r: u32| {
            (0..self.crew.len() as u32).find(|k| {
                let o = &self.crew[*k as usize];
                o.state == State::Fainted && self.things[o.thing as usize].room == r && self.things[o.thing as usize].floor.is_some()
                    && !self.helping.iter().any(|h| matches!(h, Some(Help::Carry(w, _)) if w == k))
            })
        };
        if kind == Nature::Helper || skill.skill(Work::Aid) > 0.6 {
            if let Some(who) = lies(here).filter(|_| safety(room) < 0.85 && skill.dares(Work::Aid, 0.5 * danger, stress)) {
                self.helping[n] = Some(Help::Carry(who, skill.takes(Work::Aid, PICKS_UP, stress)));
                return true;
            }
            // Into the next room for somebody who lies there, even without air.
            let next = self.doors_of(here).filter(|(d, r)| self.ajar[*d] > 0.3 && !self.rooms.rooms[*r as usize].burning).map(|d| d.1).find(|r| lies(*r).is_some());
            if let (Some(next), true) = (next, room.breathable()) {
                if body.goes(DASH, seconds) {
                    self.step_into(body.thing, next);
                }
                return true;
            }
        }
        // Behind a shut door without air, or in a fire: out, whatever is behind it.
        let bad = |r: u32| { let q = &self.rooms.rooms[r as usize]; q.burning || !q.breathable() };
        let crank = |open: bool| Help::Crank(0, open, skill.takes(Work::Doors, CRANKS, stress));
        let doors: Vec<(usize, u32)> = self.doors_of(here).filter(|(d, r)| {
            !self.kinds[*r as usize].is_tank() && !self.futile.contains(&(n as u32, *d as u32))
                && !self.helping.iter().any(|h| matches!(h, Some(Help::Crank(x, ..)) if *x == *d as u32))
        }).collect();
        let mut wish = None;
        if bad(here) && !body.suit {
            let free = self.doors_of(here).any(|(d, r)| self.ajar[d] > 0.3 && !bad(r));
            wish = doors.iter().find(|(d, _)| !free && self.shut[*d]).map(|(d, _)| (*d, crank(true)));
        } else if !bad(here) && !body.called {
            for (d, r) in &doors {
                let inside = self.crew.iter().filter(|b| matches!(b.state, State::Well | State::Gasping | State::Fainted) && self.things[b.thing as usize].room == *r).count();
                if !bad(*r) {
                    continue;
                }
                if self.shut[*d] && inside > 0 && kind == Nature::Helper && skill.dares(Work::Doors, 0.6, stress) {
                    // They knock on the door: let them out.
                    wish = Some((*d, crank(true)));
                } else if !self.shut[*d] && self.ajar[*d] > 0.3 && !self.obeys[here as usize] && !self.obeys[*r as usize]
                    && (inside == 0 || kind != Nature::Helper) && skill.dares(Work::Doors, 0.2, stress) {
                    // No computer shuts it, so somebody has to, whoever is behind it.
                    wish = Some((*d, crank(false)));
                }
            }
        }
        if let Some((d, Help::Crank(_, open, left))) = wish {
            self.helping[n] = Some(Help::Crank(d as u32, open, left));
            return true;
        }
        if body.called && skill.courage < 0.85 {
            return false;
        }
        if room.burning {
            if !skill.dares(Work::Fire, danger, stress) {
                return false;
            }
            let aims = skill.aims(self.minds[n].any(1000) as f64 / 1000.0);
            self.helping[n] = Some(Help::Douse(if aims { 0.6 + 0.4 * skill.skill(Work::Fire) } else { 0.25 }));
            return true;
        }
        let busy = |h: u32| self.helping.iter().any(|o| matches!(o, Some(Help::Patch(x, ..)) if *x == h));
        let hole = (0..self.strike.holes.len() as u32).filter(|h| {
            let hole = &self.strike.holes[*h as usize];
            let sides = self.built.sides[hole.plate as usize];
            hole.radius > 0.008 && hole.radius < COVERS && sides.contains(&here) && sides.contains(&OUTSIDE)
                && self.built.shell.plates[hole.plate as usize].alive && !self.patched.contains_key(h) && !busy(*h)
        }).max_by(|a, b| self.strike.holes[*a as usize].radius.total_cmp(&self.strike.holes[*b as usize].radius).then(b.cmp(a)));
        let Some(h) = hole else { return false };
        let radius = self.strike.holes[h as usize].radius;
        // The stream of air by a big hole is dangerous by itself.
        if !skill.dares(Work::Holes, danger + radius, stress) {
            return false;
        }
        // Who has learned it knows what fits. Others take what they find first.
        let knows = self.minds[n].any(1000) as f64 / 1000.0 < 0.2 + skill.skill(Work::Holes);
        let first = self.minds[n].any(3);
        let kit = &mut self.kits[here as usize];
        let stuff = match if knows { if radius < 0.08 { 1 } else { 2 } } else { first } {
            1 if kit[0] > 0 => { kit[0] -= 1; Stuff::Foam }
            2 if kit[1] > 0 => { kit[1] -= 1; Stuff::Balloon }
            _ => Stuff::Plate,
        };
        let work = skill.takes(Work::Holes, Plug::takes(stuff, self.timing.patch), stress);
        self.helping[n] = Some(Help::Patch(h, stuff, work, work));
        true
    }

    /// Plugs give way when the pressure or the heat is too much for them. Foam burns.
    pub(super) fn hold_plugs(&mut self, seconds: f64) {
        let mut gone = vec![];
        for (h, plug) in &mut self.patched {
            plug.age += seconds;
            let sides = self.built.sides[self.strike.holes[*h as usize].plate as usize];
            let Some(room) = sides.into_iter().find(|r| *r != OUTSIDE) else { continue };
            let push = (self.rooms.pressure(sides[0]) - self.rooms.pressure(sides[1])).abs();
            if !plug.holds(push, self.rooms.rooms[room as usize].heat) {
                gone.push((*h, plug.stuff, room));
            }
        }
        for (h, stuff, room) in gone {
            self.patched.remove(&h);
            self.deeds.blown += 1;
            let r = &mut self.rooms.rooms[room as usize];
            if stuff == Stuff::Foam && r.heat > 480.0 {
                r.fuel += FOAM_BURNS;
            }
            self.say(Kind::PlugGone, Some(room), 1.0 + stuff as u8 as f64);
        }
    }

    /// How many people are on their way to the pods in this bay.
    pub fn coming(&self, bay: u32) -> u32 {
        let ways = self.quickest();
        if !ways.on {
            return 0;
        }
        self.crew.iter().filter(|b| b.called && b.pod.is_none() && matches!(b.state, State::Well | State::Gasping)).filter(|b| {
            let mut at = self.things[b.thing as usize].room;
            for _ in 0..40 {
                match ways.walk.get(at as usize) {
                    Some(w) if w.0.is_finite() && w.1 != at => at = w.1,
                    _ => break,
                }
            }
            at == bay
        }).count() as u32
    }

    /// Puts somebody on the nearest floor of another room.
    fn step_into(&mut self, thing: u32, to: u32) {
        let shell = &mut self.built.shell;
        let at = self.things[thing as usize].at;
        let far = |b: &&[u32; 8]| (shell.joints[b[0] as usize].at - at).length();
        if let Some(b) = self.built.spaces[to as usize].boxes.iter().min_by(|a, b| far(a).total_cmp(&far(b))) {
            self.things[thing as usize].walk(to, [b[0], b[1], b[5], b[4]], shell);
        }
    }

    pub(super) fn move_crew(&mut self, seconds: f64) {
        if self.alarm {
            self.hear();
        }
        self.frighten(seconds);
        self.hold_plugs(seconds);
        self.shocks(seconds);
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
                if !body.lost() {
                    self.live(n, &mut body, &ways, seconds);
                }
            }
            if body.lost() {
                self.deeds.brave_lost += self.helping[n].is_some() as usize;
                self.helping[n] = None;
                self.say(Kind::PersonLost, if t.room == OUTSIDE { None } else { Some(t.room) }, 1.0);
            }
            self.crew[n] = body;
        }
    }

    /// One moment of somebody inside the ship.
    fn live(&mut self, n: usize, body: &mut Body, ways: &Ways, seconds: f64) {
        let t = self.things[body.thing as usize];
        let here = t.room as usize;
        if t.floor.is_none() && t.half.z >= 0.2 * t.half.x {
            // Knocked over or floating: takes a moment to get hold of something.
            let shell = &mut self.built.shell;
            let far = |b: &&[u32; 8]| (shell.joints[b[0] as usize].at - t.at).length();
            let near = self.built.spaces[here].boxes.iter().min_by(|a, b| far(a).total_cmp(&far(b))).copied();
            let near = near.filter(|b| (shell.joints[b[0] as usize].speed - t.speed).length() < GRABS);
            if let (Some(b), true) = (near, body.goes(GETS_UP, seconds)) {
                self.things[body.thing as usize].stand([b[0], b[1], b[5], b[4]], shell);
            }
            return;
        }
        let doors: Vec<u32> = self.doors_of(t.room).filter(|(d, r)| self.ajar[*d] > 0.3 && !self.kinds[*r as usize].is_tank()).map(|(_, r)| r).collect();
        let called = body.called && self.minds[n].believes(seconds);
        // Who stands next to a suit does what has been practised, unless in panic.
        let suits = !body.suit && !self.rooms.rooms[here].breathable() && self.lockers.iter().any(|l| l.1 > 0 && self.things[l.0 as usize].room == t.room);
        let urge = match self.minds[n].urge() {
            Urge::Bolt => Urge::Bolt,
            u if t.floor.is_some() && !suits => u,
            _ => Urge::Think,
        };
        match urge {
            Urge::Freeze => return,
            Urge::Bolt => {
                if body.goes(DASH, seconds) {
                    self.go_crazy(n, body, t.room, &doors);
                }
                return;
            }
            Urge::Follow => {
                if let Some(to) = self.followed[here].filter(|to| doors.contains(to)) {
                    if body.goes(DASH, seconds) {
                        self.step_into(body.thing, to);
                    }
                    return;
                }
            }
            _ => {}
        }
        // Who commands stays at the helm as long as something comes and there is air.
        if self.commands(n) && self.rooms.rooms[here].breathable() {
            return;
        }
        if t.floor.is_some() && self.help(n, body, seconds) {
            return;
        }
        // Wading through deep water takes twice as long.
        let seconds = if self.rooms.rooms[here].filled() > 0.2 { 0.5 * seconds } else { seconds };
        // On foot to a pod, or first to a spacesuit: what is quicker counts.
        let none = (f64::INFINITY, OUTSIDE);
        let (walk, dress) = if !ways.on || t.floor.is_none() { (none, none) } else if body.suit {
            (if called { ways.suited[here] } else { none }, none)
        } else if called {
            (ways.walk[here], ways.dress[here])
        } else {
            // Without the alarm people only want a suit when they cannot breathe.
            (none, if self.rooms.rooms[here].breathable() || ways.suits[here].0 > BREATH { none } else { ways.suits[here] })
        };
        let dresses = dress.0 < walk.0;
        let way = Some(if dresses { dress } else { walk }).filter(|w| w.0.is_finite());
        if dresses && dress.1 == t.room {
            if body.dresses(self.timing.suit_on, seconds) {
                let things = &self.things;
                if let Some(l) = self.lockers.iter_mut().find(|l| l.1 > 0 && things[l.0 as usize].room == t.room) {
                    l.1 -= 1;
                    body.suit = true;
                    self.things[body.thing as usize].kind = self.suit_kind;
                }
            }
            return;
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
            return;
        }
        if way.is_some_and(|w| w.1 == t.room) {
            if body.goes(BOARDING, seconds) {
                if let Some(p) = self.pods.iter().position(|p| p.room == t.room && p.free()) {
                    self.pods[p].board(n as u32);
                    body.pod = Some(p as u32);
                    self.things[body.thing as usize].leave(&mut self.built.shell, OUTSIDE);
                }
            }
            return;
        }
        let load = match self.helping[n] { Some(Help::Carry(who, _)) => Some(who), _ => None };
        // Somebody on the shoulders makes everything slower.
        let pace = if load.is_some() { seconds / LADEN } else { seconds };
        let to = if let Some((_, next)) = way {
            let takes = ways.passages.iter().filter(|p| (p.a, p.b) == (t.room, next) || (p.b, p.a) == (t.room, next)).map(|p| p.seconds).fold(f64::MAX, f64::min);
            body.goes(takes, pace).then_some(next)
        } else if t.floor.is_some() { body.flee(&self.rooms.rooms, t.room, doors.into_iter(), pace) } else { None };
        if let Some(to) = to {
            self.followed[here] = Some(to);
            self.step_into(body.thing, to);
            if let Some(who) = load {
                self.step_into(self.crew[who as usize].thing, to);
                self.deeds.carried += (safety(&self.rooms.rooms[to as usize]) > 0.7) as usize;
            }
        }
    }
}
