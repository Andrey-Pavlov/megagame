//! A solid round body, such as a bullet, worked out from its outline. Weight
//! balance and the push of a material on it all follow from the shape.

use crate::math::{sin_cos, PI};

/// How hard a fast stream pushes on a flat plate, as a share of density x
/// speed squared / 2. Standard value for a plate that leaves a cavity behind it.
const PLATE: f64 = 0.82;
const RINGS_PER_LENGTH: f64 = 16.0;
const SIDES: usize = 6;

/// Small pieces of the surface, four at a time so that the processor handles them together:
/// this is the work that every bullet in the air does most.
struct Panels {
    /// Which way they face.
    along: [f64; 4],
    across: [f64; 4],
    /// How much turning carries them forward; also the lever of a push on them.
    lever: [f64; 4],
    area: [f64; 4],
}

pub struct Body {
    panels: Vec<Panels>,
    count: usize,
    pub mass: f64,
    pub length: f64,
    pub radius: f64,
    /// Resistance to turning end over end, and to spinning.
    pub turn_inertia: f64,
    pub spin_inertia: f64,
    /// Overturning torque per (density x speed squared) per radian of tilt.
    overturn: f64,
}

/// Force along and across the body, and torque that turns it.
#[derive(Default)]
pub struct Push {
    pub along: f64,
    pub across: f64,
    pub torque: f64,
}

impl Body {
    /// Outline: (distance from the base, radius) pairs, from base to tip.
    /// The mass is spread evenly through the volume.
    pub fn new(outline: &[(f64, f64)], mass: f64) -> Body {
        // Thin discs give volume, centre of mass and inertia.
        let (mut volume, mut moment, mut second, mut spin) = (0.0, 0.0, 0.0, 0.0);
        for w in outline.windows(2) {
            let (a, b) = (w[0], w[1]);
            let n = 200;
            let dx = (b.0 - a.0) / n as f64;
            for i in 0..n {
                let t = (i as f64 + 0.5) / n as f64;
                let (x, r) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                let v = PI * r * r * dx;
                volume += v;
                moment += v * x;
                second += v * (x * x + r * r / 4.0);
                spin += v * r * r / 2.0;
            }
        }
        let density = mass / volume;
        let centre = moment / volume;
        let length = outline[outline.len() - 1].0;
        let mut body = Body {
            panels: vec![],
            count: 0,
            mass,
            length,
            radius: outline.iter().fold(0.0, |m, p| m.max(p.1)),
            turn_inertia: density * second - mass * centre * centre,
            spin_inertia: density * spin,
            overturn: 0.0,
        };
        // Flat ends, then the sides.
        body.ring((-centre, 0.0), (outline[0].0 - centre, outline[0].1));
        for w in outline.windows(2) {
            let steps = ((w[1].0 - w[0].0) / length * RINGS_PER_LENGTH).ceil().max(1.0);
            let at = |i: f64| {
                let t = i / steps;
                (w[0].0 + (w[1].0 - w[0].0) * t - centre, w[0].1 + (w[1].1 - w[0].1) * t)
            };
            for i in 0..steps as usize {
                body.ring(at(i as f64), at(i as f64 + 1.0));
            }
        }
        let tip = outline[outline.len() - 1];
        body.ring((tip.0 - centre, tip.1), (tip.0 - centre, 0.0));
        let (s, c) = sin_cos(0.01);
        body.overturn = body.push(1.0, 0.0, c, -s, 0.0).torque / 0.01;
        body
    }

    fn ring(&mut self, a: (f64, f64), b: (f64, f64)) {
        let (dx, dr) = (b.0 - a.0, b.1 - a.1);
        let slant = (dx * dx + dr * dr).sqrt();
        if slant == 0.0 {
            return;
        }
        let radius = (a.1 + b.1) / 2.0;
        // Half the circle is enough: the other half mirrors it.
        let area = 2.0 * PI * radius * slant / SIDES as f64;
        for i in 0..SIDES {
            let (_, cos) = sin_cos(PI * (i as f64 + 0.5) / SIDES as f64);
            let (x, y) = ((a.0 + b.0) / 2.0, radius * cos);
            let (face_x, face_y) = (-dr / slant, dx / slant * cos);
            if self.count % 4 == 0 {
                self.panels.push(Panels { along: [0.0; 4], across: [0.0; 4], lever: [0.0; 4], area: [0.0; 4] });
            }
            let p = self.panels.last_mut().unwrap();
            let k = self.count % 4;
            (p.along[k], p.across[k], p.lever[k], p.area[k]) = (face_x, face_y, x * face_y - y * face_x, area);
            self.count += 1;
        }
    }

    /// Push of a material on every piece of surface that moves into it. Pieces
    /// that move away from it lie in the cavity and feel nothing.
    pub fn push(&self, density: f64, toughness: f64, along: f64, across: f64, turn: f64) -> Push {
        let speed = (along * along + across * across).sqrt();
        let mut sum = Push::default();
        let (quad, line) = (PLATE * 0.5 * density, toughness / speed);
        let (mut x, mut y, mut t) = ([0.0; 4], [0.0; 4], [0.0; 4]);
        for p in &self.panels {
            for i in 0..4 {
                let into = (p.along[i] * along + p.across[i] * across + p.lever[i] * turn).max(0.0);
                let force = (quad * into + line) * into * p.area[i];
                x[i] += force * p.along[i];
                y[i] += force * p.across[i];
                t[i] += force * p.lever[i];
            }
        }
        let all = |v: [f64; 4]| -(v[0] + v[1] + v[2] + v[3]);
        (sum.along, sum.across, sum.torque) = (all(x), all(y), all(t));
        sum
    }

    /// Is spin strong enough to keep the point forward in this material? This is
    /// the standard stability rule for spinning tops and bullets: above 1 it is.
    pub fn stability(&self, density: f64, speed: f64, spin: f64) -> f64 {
        let hold = self.spin_inertia * spin;
        let upset = 4.0 * self.turn_inertia * self.overturn * density * speed * speed;
        if upset <= 0.0 { f64::INFINITY } else { hold * hold / upset }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Weight balance of a plain rod matches the school formulas.
    #[test]
    fn rod_matches_school_formulas() {
        let b = Body::new(&[(0.0, 0.01), (0.2, 0.01)], 3.0);
        assert!((b.turn_inertia / (3.0 * (3.0 * 0.0001 + 0.04) / 12.0) - 1.0).abs() < 1e-3);
        assert!((b.spin_inertia / (3.0 * 0.0001 / 2.0) - 1.0).abs() < 1e-9);
    }

    /// A pointed body meets far less push point first than sideways.
    #[test]
    fn point_first_is_easier() {
        let b = Body::new(&[(0.0, 0.01), (0.03, 0.01), (0.07, 0.0)], 0.1);
        let nose = -b.push(1000.0, 0.0, 100.0, 0.0, 0.0).along;
        let side = -b.push(1000.0, 0.0, 0.0, 100.0, 0.0).across;
        assert!(nose > 0.0 && side > 5.0 * nose, "{nose} {side}");
    }

    /// Nothing pushes from behind: backwards it meets as much as its flat end does, and
    /// twice the speed means four times the push.
    #[test]
    fn push_grows_with_the_square() {
        let b = Body::new(&[(0.0, 0.01), (0.03, 0.01), (0.07, 0.0)], 0.1);
        let at = |v: f64| b.push(1000.0, 0.0, v, 0.0, 0.0).along;
        assert!((at(200.0) / at(100.0) - 4.0).abs() < 1e-9);
        assert!(at(-100.0) > -2.0 * at(100.0));
        // Flying straight, it is pushed neither sideways nor around.
        let p = b.push(1000.0, 1e6, 300.0, 0.0, 0.0);
        assert!(p.across.abs() < 1e-9 * p.along.abs() && p.torque.abs() < 1e-9 * p.along.abs());
    }
}
