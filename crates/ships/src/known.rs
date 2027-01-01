//! What the ship's computer can know about a room, and from whom: sensors,
//! cameras in the rooms that everybody uses, and people who call. The sources
//! can contradict each other; nothing here tells which one is right.

use crate::rescue::{Ask, Rescue};
use crate::{Vessel, World};
use mechanics::camera::View;
use mechanics::compartments::OUTSIDE;
use mechanics::crew::State;
use crate::vessel::people::Help;
use mechanics::minds::Urge;

/// What a camera tells about a room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watched {
    pub view: View,
    /// On their feet, fainted, and dead.
    pub up: u32,
    pub down: u32,
    pub dead: u32,
    /// Of those on their feet: out of their mind, closing a hole, fighting the fire.
    pub panic: u32,
    pub patching: u32,
    pub dousing: u32,
    /// Metres wide, all holes to space taken together.
    pub hole: f64,
    /// Megawatt.
    pub fire: f64,
}

/// Share of the smoke that is soot, and metres that a camera has to look.
const SOOT: f64 = 0.25;
const FAR: f64 = 5.0;

/// Ways in which the sources contradict each other.
pub const ABOUT_FIRE: u8 = 1;
pub const ABOUT_PEOPLE: u8 = 2;
pub const CALLER_COUNTS: u8 = 4;
pub const CALLER_AIR: u8 = 8;

impl Vessel {
    /// What the camera in a room shows, if it has one.
    pub fn watched(&self, r: usize) -> Option<Watched> {
        let camera = self.cameras.get(r)?.as_ref()?;
        let room = &self.rooms.rooms[r];
        let view = camera.view(self.obeys[r], room.smoke * SOOT / room.free(), FAR);
        let mut w = Watched { view, up: 0, down: 0, dead: 0, panic: 0, patching: 0, dousing: 0, hole: 0.0, fire: 0.0 };
        if matches!(view, View::Clear | View::Smoke) {
            w.fire = room.fire / 1e6;
        }
        if view != View::Clear {
            return Some(w);
        }
        for (n, b) in self.crew.iter().enumerate() {
            if self.things[b.thing as usize].room as usize != r || b.pod.is_some() {
                continue;
            }
            match b.state {
                State::Well | State::Gasping => {
                    w.up += 1;
                    w.panic += (self.minds[n].urge() != Urge::Think) as u32;
                    w.patching += matches!(self.helping[n], Some(Help::Patch(..))) as u32;
                    w.dousing += matches!(self.helping[n], Some(Help::Douse(_))) as u32;
                }
                State::Fainted => w.down += 1,
                State::Lost(_) => w.dead += 1,
                State::Away => {}
            }
        }
        let area: f64 = self.rooms.openings.iter().filter(|o| o.b == OUTSIDE && o.a as usize == r).map(|o| o.area).sum();
        w.hole = 2.0 * (area / std::f64::consts::PI).sqrt();
        Some(w)
    }

    /// The best that is known: pressure and kelvin from the sensors, fire and
    /// people from the camera if that can see, else from the sensors too.
    pub fn known(&self, r: usize) -> [f64; 5] {
        let mut k = self.sensors[r].shown;
        if let Some(w) = self.watched(r).filter(|w| w.view == View::Clear) {
            k[2] = w.fire;
            // Who has fainted or fights for breath does not have air.
            let gasping = self.crew.iter().filter(|b| b.state == State::Gasping && b.pod.is_none() && self.things[b.thing as usize].room as usize == r).count() as u32;
            k[3] = (w.up - gasping) as f64;
            k[4] = (w.down + gasping) as f64;
        }
        k
    }
}

impl Rescue {
    /// About what the sources contradict each other in a room.
    pub fn doubts(&self, world: &World, r: usize) -> u8 {
        let s = &world.ships[self.ship];
        let sensor = &s.sensors[r];
        let camera = s.watched(r).filter(|w| w.view == View::Clear);
        let mut out = 0;
        let measured = (sensor.shown[3] + sensor.shown[4]).round();
        if let Some(w) = camera.filter(|_| !sensor.silent()) {
            if (w.fire > 0.5) != (sensor.shown[2] > 0.5) {
                out |= ABOUT_FIRE;
            }
            if (w.up + w.down) as f64 != measured {
                out |= ABOUT_PEOPLE;
            }
        }
        for c in self.calls.iter().filter(|c| c.open && c.room as usize == r && matches!(c.ask, Ask::Trapped | Ask::Vent)) {
            let others = camera.map(|w| (w.up + w.down) as f64).or((!sensor.silent()).then_some(measured));
            if others.is_some_and(|n| n != c.says as f64) {
                out |= CALLER_COUNTS;
            }
            if c.ask == Ask::Trapped && !sensor.silent() && sensor.shown[0] > 0.85 && sensor.shown[2] < 0.5 {
                out |= CALLER_AIR;
            }
        }
        out
    }
}
