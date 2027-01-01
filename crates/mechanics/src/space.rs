//! Points, directions and rotations in 3D. Only uses operations that give the
//! same answer on every PC.

use crate::math::sin_cos;
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const ZERO: V3 = v3(0.0, 0.0, 0.0);

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// Same direction with length one. Zero stays zero.
    pub fn unit(self) -> V3 {
        let l = self.length();
        if l > 1e-12 { self * (1.0 / l) } else { ZERO }
    }
    pub fn array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
    pub fn from_array(a: [f64; 3]) -> V3 {
        v3(a[0], a[1], a[2])
    }
    pub fn axis(n: usize) -> V3 {
        [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)][n]
    }
    pub fn min(self, o: V3) -> V3 {
        v3(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    pub fn max(self, o: V3) -> V3 {
        v3(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}
impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}
impl SubAssign for V3 {
    fn sub_assign(&mut self, o: V3) {
        *self = *self - o;
    }
}

/// Some direction at right angles to this one.
pub fn side(way: V3) -> V3 {
    let other = if way.y.abs() < 0.9 * way.length() { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) };
    other.cross(way).unit()
}

/// A 3 by 3 table of numbers, by rows. Used for rotations and turning weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M3(pub [V3; 3]);

impl M3 {
    pub const ONE: M3 = M3([v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)]);
    pub const NONE: M3 = M3([ZERO; 3]);

    pub fn of(self, v: V3) -> V3 {
        v3(self.0[0].dot(v), self.0[1].dot(v), self.0[2].dot(v))
    }
    pub fn flipped(self) -> M3 {
        let [a, b, c] = self.0;
        M3([v3(a.x, b.x, c.x), v3(a.y, b.y, c.y), v3(a.z, b.z, c.z)])
    }
    pub fn times(self, o: M3) -> M3 {
        let f = o.flipped();
        M3([f.of(self.0[0]), f.of(self.0[1]), f.of(self.0[2])])
    }
    /// The table that undoes this one, or zeros when nothing can.
    pub fn undo(self) -> M3 {
        let [a, b, c] = self.0;
        let (p, q, r) = (b.cross(c), c.cross(a), a.cross(b));
        let d = a.dot(p);
        if d.abs() < 1e-300 {
            return M3::NONE;
        }
        M3([p * (1.0 / d), q * (1.0 / d), r * (1.0 / d)]).flipped()
    }
    /// How hard a point of mass m at r is to turn around the origin.
    pub fn turning_weight(m: f64, r: V3) -> M3 {
        let q = r.dot(r);
        let row = |axis: V3, along: f64| axis * (m * q) - r * (m * along);
        M3([row(V3::axis(0), r.x), row(V3::axis(1), r.y), row(V3::axis(2), r.z)])
    }
    pub fn plus(self, o: M3) -> M3 {
        M3([self.0[0] + o.0[0], self.0[1] + o.0[1], self.0[2] + o.0[2]])
    }
}

/// A rotation (unit quaternion).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub w: f64,
    pub v: V3,
}

impl Turn {
    pub const NONE: Turn = Turn { w: 1.0, v: ZERO };

    pub fn about(axis: V3, angle: f64) -> Turn {
        let (s, c) = sin_cos(angle / 2.0);
        Turn { w: c, v: axis.unit() * s }
    }
    pub fn then(self, o: Turn) -> Turn {
        Turn { w: o.w * self.w - o.v.dot(self.v), v: self.v * o.w + o.v * self.w + o.v.cross(self.v) }
    }
    /// Turn on for a moment at a given spin (radians per second).
    pub fn spun(self, spin: V3, dt: f64) -> Turn {
        let d = Turn { w: 0.0, v: spin * (dt / 2.0) };
        let q = self.then(d);
        let (w, v) = (self.w + q.w, self.v + q.v);
        let l = (w * w + v.dot(v)).sqrt();
        Turn { w: w / l, v: v * (1.0 / l) }
    }
    /// Part of the way from one to the other, the short way round.
    pub fn blend(self, o: Turn, t: f64) -> Turn {
        let s = if self.w * o.w + self.v.dot(o.v) < 0.0 { -1.0 } else { 1.0 };
        let (w, v) = (self.w * (1.0 - t) + o.w * t * s, self.v * (1.0 - t) + o.v * (t * s));
        let l = (w * w + v.dot(v)).sqrt().max(1e-9);
        Turn { w: w / l, v: v * (1.0 / l) }
    }
    pub fn table(self) -> M3 {
        let (w, V3 { x, y, z }) = (self.w, self.v);
        M3([
            v3(1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)),
            v3(2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)),
            v3(2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turning by a quarter, step by step or at once, points the same way.
    #[test]
    fn turning_adds_up() {
        let mut t = Turn::NONE;
        for _ in 0..1000 {
            t = t.spun(v3(0.0, 0.0, crate::math::PI / 2.0), 0.001);
        }
        let once = Turn::about(v3(0.0, 0.0, 1.0), crate::math::PI / 2.0);
        for q in [t, once] {
            assert!((q.table().of(v3(1.0, 0.0, 0.0)) - v3(0.0, 1.0, 0.0)).length() < 1e-5);
        }
        let m = M3([v3(2.0, 1.0, 0.0), v3(1.0, 3.0, 0.5), v3(0.0, 0.5, 4.0)]);
        let v = v3(0.3, -2.0, 1.0);
        assert!((m.undo().of(m.of(v)) - v).length() < 1e-12);
    }
}
