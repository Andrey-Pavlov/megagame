//! The quick way to push a long object through a material: a handful of
//! measured numbers instead of its real shape. About five times cheaper than
//! `solid`, but every object needs its own tuned numbers.
//! Good for crowds of small debris. The gel test used this first.

use crate::math::PI;
use crate::solid::Push;

pub struct Simple {
    pub diameter: f64,
    pub length: f64,
    pub drag_nose: f64,
    pub drag_side: f64,
    pub drag_base: f64,
    /// How strongly the material turns it over, calms its turning, and pushes
    /// it sideways when tilted.
    pub tumble: f64,
    pub turn_drag: f64,
    pub lift: f64,
}

/// The values once tuned to published gel tests for a 7.62x39 steel core bullet.
pub const RIFLE_BULLET_IN_GEL: Simple = Simple {
    diameter: 0.00792,
    length: 0.0268,
    drag_nose: 0.11,
    drag_side: 0.45,
    drag_base: 0.6,
    tumble: 0.40,
    turn_drag: 0.004,
    lift: 0.35,
};

impl Simple {
    /// Same meaning as `Body::push`: speeds and forces along and across the object.
    pub fn push(&self, density: f64, toughness: f64, along: f64, across: f64, turn: f64) -> Push {
        let v = (along * along + across * across).sqrt();
        // Tilt between where it points and where it goes.
        let (s, c) = (-across / v, along / v);
        let front = PI * 0.25 * self.diameter * self.diameter;
        let side = 0.8 * self.diameter * self.length;
        let end = if c >= 0.0 { self.drag_nose } else { self.drag_base };
        let push = 0.5 * density * v * v;
        let drag = push * (end * front * c * c + self.drag_side * side * s * s)
            + toughness * (front * c.abs() + side * s.abs());
        let lift = push * self.lift * side * 2.0 * s * c;
        let l2 = self.length * self.length;
        Push {
            along: -drag * c + lift * s,
            across: drag * s + lift * c,
            torque: push * front * self.length * self.tumble * s
                - self.turn_drag * density * v * l2 * l2 * turn,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pushed straight it only slows down; tilted, it is turned further over.
    #[test]
    fn slows_and_tips_over() {
        let b = &RIFLE_BULLET_IN_GEL;
        let straight = b.push(1040.0, 0.0, 700.0, 0.0, 0.0);
        assert!(straight.along < 0.0 && straight.across == 0.0 && straight.torque == 0.0);
        let tilted = b.push(1040.0, 0.0, 690.0, -100.0, 0.0);
        // Force along the path, not along the object.
        let v = (690.0f64 * 690.0 + 100.0 * 100.0).sqrt();
        let slowing = (tilted.along * 690.0 - tilted.across * 100.0) / v;
        assert!(tilted.torque > 0.0 && slowing < straight.along);
    }
}
