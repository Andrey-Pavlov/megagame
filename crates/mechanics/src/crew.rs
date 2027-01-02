//! People aboard something with rooms: they need air, run from danger through
//! open doors, faint without oxygen, and get hurt by heat, blasts and crushing.
//! A person is also a solid object (`stowed`), so a draught can take them along;
//! this part only knows what a body can stand.
//!
//! The limits are rounded, from general knowledge, with no source checked yet.

use crate::compartments::{Room, NORMAL};
use crate::wounds::Wound;

/// Seconds of clear thinking without air, and until it is too late.
const FAINTS: f64 = 12.0;
const DIES: f64 = 90.0;
/// Pressure of a blast, in times normal, that nobody survives.
const BLAST: f64 = 4.0;
/// And from which it tears lungs.
const TEARS: f64 = 2.0;
/// How many times slower somebody crawls than walks.
const CRAWLS: f64 = 4.0;
/// Metres per second of a fall that hurts, and of one that hardly anybody survives.
const FALLS: (f64, f64) = (6.0, 18.0);
/// Air this hot, in kelvin, burns; and for this many seconds.
pub const BURNS: f64 = 420.0;
const BURNS_FOR: f64 = 1.5;
/// This many times longer in a spacesuit.
const SUIT: f64 = 6.0;
/// Share of a room under water from which there is nothing left to breathe.
pub const UNDER: f64 = 0.6;
/// Metres from the end of a live cable that are deadly: on dry floor and in water.
const REACHES: (f64, f64) = (0.8, 7.0);
/// Share of a room under water from which the floor carries current.
const WET: f64 = 0.01;
/// Seconds that somebody lies stunned by a shock that did not kill.
const STUNNED: f64 = 20.0;
/// Share of a room that is left when nobody fits in it any more.
const CRUSHED: f64 = 0.3;
/// Seconds to get to the next room.
const RUN: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Well,
    /// No air. Still helps itself for a few seconds.
    Gasping,
    Fainted,
    /// Left in an escape pod.
    Away,
    Lost(Cause),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    NoAir,
    Blast,
    Burnt,
    Crushed,
    SuckedOut,
    /// By a shot or a splinter.
    Hit,
    Drowned,
    /// Electricity.
    Shocked,
    /// Lost too much blood.
    Bled,
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    /// Number of the solid object that this person is.
    pub thing: u32,
    pub state: State,
    /// Seconds without air, in too much heat, and on the run.
    without: f64,
    scorched: f64,
    running: f64,
    stunned: f64,
    /// Seconds already spent on putting on a suit. A fall does not undo that.
    dressed: f64,
    /// Heard the alarm: goes to the pods.
    pub called: bool,
    /// Wears a spacesuit: needs no air, and stands heat for longer.
    pub suit: bool,
    /// Number of the pod it sits in.
    pub pod: Option<u32>,
    pub wound: Wound,
    /// The hardest it was thrown about since it last stood.
    pub thrown: f64,
}

/// A room as somebody who wants to live sees it. Higher is better.
pub fn safety(r: &Room) -> f64 {
    let air = (r.pressure() / NORMAL).min(1.0) * if r.breathable() { 1.0 } else { 0.5 };
    air - if r.burning || r.heat > 340.0 { 1.0 } else { 0.0 }
}

impl Body {
    pub fn new(thing: u32) -> Body {
        Body { thing, state: State::Well, without: 0.0, scorched: 0.0, running: 0.0, stunned: 0.0, dressed: 0.0, called: false, suit: false, pod: None, wound: Wound::default(), thrown: 0.0 }
    }

    /// Something else ended it, such as being dragged into space.
    pub fn lose(&mut self, cause: Cause) {
        if !self.lost() {
            self.state = State::Lost(cause);
        }
    }

    pub fn lost(&self) -> bool {
        matches!(self.state, State::Lost(_))
    }

    /// Some seconds in this room.
    pub fn feel(&mut self, r: &Room, seconds: f64) {
        if self.lost() {
            return;
        }
        self.wound.step(seconds);
        // Recovering goes faster than running out.
        let under = !self.suit && r.filled() > UNDER;
        self.stunned = (self.stunned - seconds).max(0.0);
        self.without = if self.suit || (r.breathable() && !under) { (self.without - 3.0 * seconds).max(0.0) } else { self.without + seconds };
        self.scorched = if r.heat > BURNS && r.gas / r.free() > 0.1 { self.scorched + seconds } else { 0.0 };
        self.state = if r.pressure() > BLAST * NORMAL {
            State::Lost(Cause::Blast)
        } else if self.scorched > BURNS_FOR * if self.suit { SUIT } else { 1.0 } {
            State::Lost(Cause::Burnt)
        } else if r.volume < CRUSHED * r.built {
            State::Lost(Cause::Crushed)
        } else if self.without > DIES {
            State::Lost(if under { Cause::Drowned } else { Cause::NoAir })
        } else if self.wound.dead() {
            State::Lost(Cause::Bled)
        } else if self.without > FAINTS || self.stunned > 0.0 || self.wound.fainted() {
            State::Fainted
        } else if self.without > 0.0 {
            State::Gasping
        } else {
            State::Well
        };
        if !self.lost() {
            self.wound.harm((r.pressure() / NORMAL - TEARS) / (BLAST - TEARS));
            self.wound.harm(self.scorched / (BURNS_FOR * if self.suit { SUIT } else { 1.0 }));
        }
    }

    /// The end of a live cable is this many metres away. Water on the floor
    /// carries the current through the whole room and kills; on a dry floor
    /// most people are thrown down. True if it hit.
    pub fn near_current(&mut self, far: f64, r: &Room) -> bool {
        let wet = r.water > 0.0 && r.filled() > WET;
        if self.lost() || self.suit || self.stunned > 0.0 || far > if wet { REACHES.1 } else { REACHES.0 } {
            return false;
        }
        if wet {
            self.lose(Cause::Shocked);
        } else {
            self.stunned = STUNNED;
            self.state = State::Fainted;
        }
        true
    }

    /// Stands up again after it was thrown about.
    pub fn lands(&mut self) {
        let bad = (self.thrown - FALLS.0) / (FALLS.1 - FALLS.0);
        if bad > 0.0 {
            // Broken bones more than blood.
            self.wound.harm(0.7 * bad);
            self.wound.tear(0.5 * bad);
        }
        self.thrown = 0.0;
    }

    /// Cannot get away without help.
    pub fn helpless(&self) -> bool {
        self.state == State::Fainted || (self.wound.lame && matches!(self.state, State::Well | State::Gasping))
    }

    /// Goes on with something that takes some seconds, such as walking to the
    /// next room. True when that is done. Who has fainted does nothing.
    pub fn goes(&mut self, takes: f64, seconds: f64) -> bool {
        if !matches!(self.state, State::Well | State::Gasping) {
            return false;
        }
        self.running += if self.wound.lame { seconds / CRAWLS } else { seconds };
        let there = self.running >= takes;
        if there {
            self.running = 0.0;
        }
        there
    }

    /// Goes on putting on a spacesuit. True when that is done.
    pub fn dresses(&mut self, takes: f64, seconds: f64) -> bool {
        self.dressed += if matches!(self.state, State::Well | State::Gasping) { seconds } else { 0.0 };
        self.dressed >= takes
    }

    /// Runs from room `here` to the best of the rooms next door, if that is
    /// better. Gives the room it arrives in.
    pub fn flee(&mut self, rooms: &[Room], here: u32, doors: impl Iterator<Item = u32>, seconds: f64) -> Option<u32> {
        let now = safety(&rooms[here as usize]);
        if now > 0.85 || !matches!(self.state, State::Well | State::Gasping) {
            self.running = 0.0;
            return None;
        }
        let best = doors.map(|r| (safety(&rooms[r as usize]), r)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))?;
        if best.0 < now + 0.05 {
            return None;
        }
        self.running += if self.wound.lame { seconds / CRAWLS } else { seconds };
        if self.running < RUN {
            return None;
        }
        self.running = 0.0;
        Some(best.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Heat that does not kill leaves burns, a hard fall breaks bones, and who bleeds too long dies of it.
    #[test]
    fn what_does_not_kill_wounds() {
        let mut hot = Room::with_gas(50.0, NORMAL, 0.23);
        hot.heat = 500.0;
        let mut b = Body::new(0);
        b.feel(&hot, 1.0);
        hot.heat = 293.0;
        b.feel(&hot, 1.0);
        assert!(!b.lost() && b.wound.harm > 0.5 && b.helpless());
        let mut f = Body::new(0);
        f.thrown = 5.0;
        f.lands();
        assert!(!f.wound.any());
        f.thrown = 15.0;
        f.lands();
        assert!(f.wound.harm > 0.3 && f.thrown == 0.0);
        let fine = Room::with_gas(50.0, NORMAL, 0.23);
        let mut c = Body::new(0);
        c.wound.tear(1.0);
        (0..400).for_each(|_| c.feel(&fine, 1.0));
        assert_eq!(c.state, State::Lost(Cause::Bled));
    }

    /// In a vacuum someone faints after 12 seconds and is lost after 90; with
    /// air again in time they come round.
    #[test]
    fn people_need_air() {
        let (empty, good) = (Room::with_gas(50.0, 0.0, 0.0), Room::with_gas(50.0, NORMAL, 0.23));
        let mut b = Body::new(0);
        (0..100).for_each(|_| b.feel(&empty, 0.1));
        assert_eq!(b.state, State::Gasping);
        (0..100).for_each(|_| b.feel(&empty, 0.1));
        assert_eq!(b.state, State::Fainted);
        let mut saved = b;
        (0..100).for_each(|_| saved.feel(&good, 0.1));
        assert_eq!(saved.state, State::Well);
        (0..720).for_each(|_| b.feel(&empty, 0.1));
        assert_eq!(b.state, State::Lost(Cause::NoAir));
    }

    /// The same live cable stuns somebody on a dry floor and kills on a wet one.
    /// Who is under water for long drowns.
    #[test]
    fn water_carries_current_and_drowns() {
        let (dry, mut wet) = (Room::with_gas(50.0, NORMAL, 0.23), Room::with_gas(50.0, NORMAL, 0.23));
        wet.water = 1000.0;
        let (mut a, mut b, mut c) = (Body::new(0), Body::new(1), Body::new(2));
        assert!(!a.near_current(3.0, &dry) && a.near_current(0.5, &dry) && b.near_current(3.0, &wet));
        assert_eq!((a.state, b.state), (State::Fainted, State::Lost(Cause::Shocked)));
        (0..220).for_each(|_| a.feel(&dry, 0.1));
        assert_eq!(a.state, State::Well);
        wet.water = 40_000.0;
        (wet.gas, wet.oxygen) = (0.2 * wet.gas, 0.2 * wet.oxygen);
        (0..1000).for_each(|_| c.feel(&wet, 0.1));
        assert_eq!(c.state, State::Lost(Cause::Drowned));
    }

    /// In a spacesuit somebody stays well without any air.
    #[test]
    fn a_suit_keeps_people_alive() {
        let mut b = Body::new(0);
        b.suit = true;
        (0..2000).for_each(|_| b.feel(&Room::with_gas(50.0, 0.0, 0.0), 0.1));
        assert_eq!(b.state, State::Well);
    }

    /// Somebody in a room without air runs through an open door to a room with
    /// air, and stays where they are when every door is shut.
    #[test]
    fn people_run_to_air() {
        let rooms = [Room::with_gas(50.0, 0.1 * NORMAL, 0.23), Room::with_gas(50.0, 0.5 * NORMAL, 0.23), Room::with_gas(50.0, NORMAL, 0.23)];
        let (mut b, mut shut) = (Body::new(0), Body::new(1));
        let mut went = None;
        for _ in 0..25 {
            went = went.or(b.flee(&rooms, 0, [1, 2].into_iter(), 0.1));
            assert_eq!(shut.flee(&rooms, 0, std::iter::empty(), 0.1), None);
        }
        assert_eq!(went, Some(2));
        assert_eq!(b.flee(&rooms, 2, [0, 1].into_iter(), 10.0), None);
    }
}
