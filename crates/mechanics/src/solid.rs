//! A solid round body, such as a bullet, worked out from its outline. Weight
//! balance and the push of a material on it all follow from the shape.

use crate::math::{sin_cos, PI};

/// How hard a fast stream pushes on a flat plate, as a share of density x
/// speed squared / 2. Standard value for a plate that leaves a cavity behind it.
const PLATE: f64 = 0.82;
const RINGS_PER_LENGTH: f64 = 16.0;
const SIDES: usize = 6;

/// A small piece of the surface. Positions are measured from the centre of mass.
struct Panel {
    along: f64,
    across: f64,
    face_along: f64,
    face_across: f64,
    area: f64,
}

pub struct Body {
    panels: Vec<Panel>,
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
            self.panels.push(Panel {
                along: (a.0 + b.0) / 2.0,
                across: radius * cos,
                face_along: -dr / slant,
                face_across: dx / slant * cos,
                area,
            });
        }
    }

    /// Push of a material on every piece of surface that moves into it. Pieces
    /// that move away from it lie in the cavity and feel nothing.
    pub fn push(&self, density: f64, toughness: f64, along: f64, across: f64, turn: f64) -> Push {
        let speed = (along * along + across * across).sqrt();
        let mut sum = Push::default();
        for p in &self.panels {
            let into = p.face_along * (along - turn * p.across)
                + p.face_across * (across + turn * p.along);
            if into > 0.0 {
                let pressure = PLATE * 0.5 * density * into * into + toughness * into / speed;
                let force = pressure * p.area;
                sum.along -= force * p.face_along;
                sum.across -= force * p.face_across;
                sum.torque -= force * (p.along * p.face_across - p.across * p.face_along);
            }
        }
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
}
