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

/// Keeps a wheel upright in its holder, like the arms of a suspension: it goes
/// up and down and rolls, but does not fall over. The wheel fills one box, with
/// its axle along z.
pub fn level(l: &mut Lattice, t: &Tie, dt: f64) {
    if t.torn {
        return;
    }
    let up = l.stretch(t.holder.cell).1.flipped().0[1].unit();
    let (middle, table) = l.stretch(t.wheel.cell);
    let across = table.flipped().0;
    let axle = (across[2] - up * across[2].dot(up)).unit();
    let radius = (across[0].length() + across[1].length()) / 4.0;
    // The top and the bottom of the wheel, whichever part of it is there now.
    let in_plane = (up - across[2].unit() * across[2].unit().dot(up)).unit();
    let (wheel, holder) = (l.local(t.wheel.cell), l.local(t.holder.cell));
    let ends = [1.0, -1.0].map(|way| {
        let p = middle + in_plane * (radius * way);
        (Spot { cell: t.wheel.cell, share: shares(wheel(p)) }, Spot { cell: t.holder.cell, share: shares(holder(p)) })
    });
    // How far the top is outside the bottom, and how fast that grows.
    let off = in_plane.dot(axle) * 2.0 * radius;
    let speed = |i: usize| (l.speed(&ends[i].0) - l.speed(&ends[i].1)).dot(axle);
    let light: f64 = ends.iter().map(|(w, h)| l.lightness(w) + l.lightness(h)).sum();
    let force = axle * ((off * 40.0 + speed(0) - speed(1)) * 0.15 / (light * dt));
    // Opposite pairs at the same places: no push and no turn for the whole.
    for ((w, h), f) in ends.iter().zip([-force, force]) {
        l.push(w, f);
        l.push(h, -f);
    }
}

/// A stiff beam between the two wheels of one axle: they cannot lean towards or
/// away from each other, whatever happens to the body above them.
pub fn beam(l: &mut Lattice, a: &Tie, b: &Tie, dt: f64) {
    if a.torn || b.torn {
        return;
    }
    let line = (l.stretch(b.wheel.cell).0 - l.stretch(a.wheel.cell).0).unit();
    // Top and bottom of each wheel, and how far the top is outside the bottom.
    let end = |t: &Tie| {
        let (middle, table) = l.stretch(t.wheel.cell);
        let across = table.flipped().0;
        let turn = across[2].unit();
        let up = (V3::axis(1) - turn * turn.y).unit();
        let radius = (across[0].length() + across[1].length()) / 4.0;
        let local = l.local(t.wheel.cell);
        let at = |way: f64| Spot { cell: t.wheel.cell, share: shares(local(middle + up * (radius * way))) };
        let (top, low) = (at(1.0), at(-1.0));
        let off = up.dot(line) * 2.0 * radius;
        (off, (l.speed(&top) - l.speed(&low)).dot(line), top, low)
    };
    let (p, q) = (end(a), end(b));
    let light: f64 = [&p.2, &p.3, &q.2, &q.3].iter().map(|s| l.lightness(s)).sum();
    let force = line * (((p.0 - q.0) * 40.0 + p.1 - q.1) * 0.15 / (light * dt));
    for (s, f) in [(&p.2, -force), (&p.3, force), (&q.2, force), (&q.3, -force)] {
        l.push(s, f);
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
