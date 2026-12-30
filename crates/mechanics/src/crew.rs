//! People aboard something with rooms: they need air, run from danger through
//! open doors, faint without oxygen, and get hurt by heat, blasts and crushing.
//! A person is also a solid object (`stowed`), so a draught can take them along;
//! this part only knows what a body can stand.
//!
//! The limits are rounded, from general knowledge, with no source checked yet.

use crate::compartments::{Room, NORMAL};

/// Seconds of clear thinking without air, and until it is too late.
const FAINTS: f64 = 12.0;
const DIES: f64 = 90.0;
/// Pressure of a blast, in times normal, that nobody survives.
const BLAST: f64 = 4.0;
/// Air this hot, in kelvin, burns; and for this many seconds.
pub const BURNS: f64 = 420.0;
const BURNS_FOR: f64 = 1.5;
/// This many times longer in a spacesuit.
const SUIT: f64 = 6.0;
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
    /// Heard the alarm: goes to the pods.
    pub called: bool,
    /// Wears a spacesuit: needs no air, and stands heat for longer.
    pub suit: bool,
    /// Number of the pod it sits in.
    pub pod: Option<u32>,
}

/// A room as somebody who wants to live sees it. Higher is better.
pub fn safety(r: &Room) -> f64 {
    let air = (r.pressure() / NORMAL).min(1.0) * if r.breathable() { 1.0 } else { 0.5 };
    air - if r.burning || r.heat > 340.0 { 1.0 } else { 0.0 }
}

impl Body {
    pub fn new(thing: u32) -> Body {
        Body { thing, state: State::Well, without: 0.0, scorched: 0.0, running: 0.0, called: false, suit: false, pod: None }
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
        // Recovering goes faster than running out.
        self.without = if self.suit || r.breathable() { (self.without - 3.0 * seconds).max(0.0) } else { self.without + seconds };
        self.scorched = if r.heat > BURNS && r.gas / r.free() > 0.1 { self.scorched + seconds } else { 0.0 };
        self.state = if r.pressure() > BLAST * NORMAL {
            State::Lost(Cause::Blast)
        } else if self.scorched > BURNS_FOR * if self.suit { SUIT } else { 1.0 } {
            State::Lost(Cause::Burnt)
        } else if r.volume < CRUSHED * r.built {
            State::Lost(Cause::Crushed)
        } else if self.without > DIES {
            State::Lost(Cause::NoAir)
        } else if self.without > FAINTS {
            State::Fainted
        } else if self.without > 0.0 {
            State::Gasping
        } else {
            State::Well
        };
    }

    /// Goes on with something that takes some seconds, such as walking to the
    /// next room. True when that is done. Who has fainted does nothing.
    pub fn goes(&mut self, takes: f64, seconds: f64) -> bool {
        if !matches!(self.state, State::Well | State::Gasping) {
            return false;
        }
        self.running += seconds;
        let there = self.running >= takes;
        if there {
            self.running = 0.0;
        }
        there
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
        self.running += seconds;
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
