//! Hangs one part of a `lattice` on another so that it can turn: wheels on
//! springs, doors on hinges, propellers. It is held at two points on its axle.
//! Whether a wheel rolls, slides or stands still follows from its grip.

use crate::blade::contact;
use crate::lattice::{shares, Lattice, Spot};
use crate::space::{v3, V3};

/// One point of an axle in its holder.
#[derive(Clone, Copy, Debug)]
pub struct Tie {
    pub wheel: Spot,
    pub holder: Spot,
    /// Push at rest, newton per metre and newton per m/s along the holder's upright.
    pub carries: f64,
    pub spring: f64,
    pub damper: f64,
    /// Tears off when it is pulled this far out of place, in metres.
    pub tears: f64,
    pub torn: bool,
}

impl Tie {
    pub fn pull(&mut self, l: &mut Lattice, dt: f64) {
        if self.torn {
            return;
        }
        let up = l.stretch(self.holder.cell).1.flipped().0[1].unit();
        let gap = l.place(&self.wheel) - l.place(&self.holder);
        // Both push at the same place in the world, or the pair would make things spin.
        let here = Spot { cell: self.holder.cell, share: shares(l.local(self.holder.cell)(l.place(&self.wheel))) };
        let speed = l.speed(&self.wheel) - l.speed(&here);
        let (rise, sink) = (gap.dot(up), speed.dot(up));
        let off = gap - up * rise;
        if off.length() > self.tears || rise.abs() > 0.25 {
            self.torn = true;
            return;
        }
        let light = l.lightness(&self.wheel) + l.lightness(&here);
        // Bump stops at the end of the spring.
        let stop = if rise > 0.09 { contact(rise - 0.09, -sink, light, dt) } else { 0.0 };
        let along = (self.carries + self.spring * rise).max(0.0) + self.damper.min(0.25 / (light * dt)) * sink + stop;
        let across = (off * 60.0 + (speed - up * sink)) * (0.25 / (light * dt));
        let force = up * along + across;
        l.push(&self.wheel, -force);
        l.push(&here, force);
    }

    /// Moves both ends to the right half after `cell` was divided into two.
    pub fn divided(&mut self, l: &Lattice, cell: u32, other: u32, wheel_at: V3, holder_at: V3) {
        for (spot, at) in [(&mut self.wheel, wheel_at), (&mut self.holder, holder_at)] {
            if spot.cell == cell {
                let past = |c: u32| l.cells[c as usize].sides.iter().map(|(n, limit)| n.dot(at) - limit).fold(f64::MIN, f64::max);
                spot.cell = if past(cell) <= past(other) { cell } else { other };
                *spot = Spot { cell: spot.cell, share: shares(at) };
                // Nothing left there to hang on to.
                self.torn |= !l.cells[spot.cell as usize].alive;
            }
        }
    }
}

/// Keeps the two points of one axle equally high in the holder, so that a wheel
/// goes up and down without falling over.
pub fn level(l: &mut Lattice, a: &Tie, b: &Tie, dt: f64) {
    if a.torn || b.torn {
        return;
    }
    let up = l.stretch(a.holder.cell).1.flipped().0[1].unit();
    let rise = |t: &Tie| (l.place(&t.wheel) - l.place(&t.holder)).dot(up);
    let speed = |t: &Tie| (l.speed(&t.wheel) - l.speed(&t.holder)).dot(up);
    let light = l.lightness(&a.wheel) + l.lightness(&b.wheel) + l.lightness(&a.holder) + l.lightness(&b.holder);
    let force = up * (((rise(a) - rise(b)) * 60.0 + speed(a) - speed(b)) * 0.12 / (light * dt));
    // Opposite pairs at the same places: no push and no turn for the whole.
    for (t, f) in [(a, force), (b, -force)] {
        let here = Spot { cell: t.holder.cell, share: shares(l.local(t.holder.cell)(l.place(&t.wheel))) };
        l.push(&t.wheel, -f);
        l.push(&here, f);
    }
}

/// The lowest points of a round wheel that fills one box, axle along z, on both rims.
pub fn lowest(l: &Lattice, cell: u32) -> [Spot; 2] {
    let (_, table) = l.stretch(cell);
    let across = table.flipped();
    let axle = across.0[2].unit();
    let radius = (across.0[0].length() + across.0[1].length()) / 4.0;
    let down = (axle * axle.y - v3(0.0, 1.0, 0.0)).unit();
    let local = l.local(cell);
    [0.15, 0.85].map(|z| Spot { cell, share: shares(local(l.world(cell, v3(0.5, 0.5, z)) + down * radius)) })
}
