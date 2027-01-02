//! Cloth: a net of points that keep their distance. It hangs, swings in moving
//! air, tears where it is pulled too hard, and gets real holes. A cloth that
//! hangs still costs nothing.

use crate::{flight::GRAVITY, space::{v3, V3, ZERO}};

/// Kilograms per cubic metre of air, and how well cloth catches it.
const AIR: f64 = 1.2;
const ROUNDS: usize = 5;

pub struct Cloth {
    /// Points along the width and down the height.
    pub size: [usize; 2],
    pub at: Vec<V3>,
    before: Vec<V3>,
    /// Points that something holds. The game moves them.
    pub held: Vec<bool>,
    /// Whether the square to the right of and below each point is still there.
    pub whole: Vec<bool>,
    /// Links to the right and down: length, or 0 once torn.
    right: Vec<f64>,
    down: Vec<f64>,
    /// Kilograms per square metre.
    pub weight: f64,
    /// Tears when a link is stretched to this many times its length.
    pub gives: f64,
    calm: f64,
    /// The air at every square, looked up again every few steps.
    wind: Vec<V3>,
    beat: u8,
    pub asleep: bool,
    /// Squares that went since the last look.
    pub lost: Vec<usize>,
}

impl Cloth {
    /// `corner` is the top left; `across` and `drop` reach to the other sides.
    /// `folds` is how much wider the cloth is than the place it hangs in.
    pub fn new(corner: V3, across: V3, drop: V3, size: [usize; 2], folds: f64, weight: f64) -> Cloth {
        let (n, m) = (size[0], size[1]);
        let out = across.cross(drop).unit();
        let step = across.length() / (n - 1) as f64;
        let wave = step * (folds * folds - 1.0).max(0.0).sqrt();
        let mut at = vec![];
        for y in 0..m {
            for x in 0..n {
                let side = if x % 2 == 0 { 0.5 } else { -0.5 };
                at.push(corner + across * (x as f64 / (n - 1) as f64) + drop * (y as f64 / (m - 1) as f64) + out * (wave * side));
            }
        }
        let far = |a: usize, b: usize| (at[a] - at[b]).length();
        let right = (0..n * m).map(|i| if i % n + 1 < n { far(i, i + 1) } else { 0.0 }).collect();
        let down = (0..n * m).map(|i| if i + n < n * m { far(i, i + n) } else { 0.0 }).collect();
        Cloth {
            size, before: at.clone(), held: vec![false; n * m], whole: (0..n * m).map(|i| i % n + 1 < n && i + n < n * m).collect(),
            at, right, down, weight, gives: 1.35, calm: 0.0, wind: vec![], beat: 0, asleep: false, lost: vec![],
        }
    }

    pub fn wake(&mut self) {
        self.asleep = false;
        self.calm = 0.0;
    }

    pub fn bounds(&self) -> (V3, V3) {
        let n = self.size[0];
        (0..self.at.len()).filter(|&i| self.whole[i]).flat_map(|i| [i, i + 1, i + n, i + n + 1])
            .fold((v3(1e9, 1e9, 1e9), v3(-1e9, -1e9, -1e9)), |(l, h), i| (l.min(self.at[i]), h.max(self.at[i])))
    }

    pub fn drop_square(&mut self, i: usize) {
        if std::mem::replace(&mut self.whole[i], false) {
            self.lost.push(i);
        }
    }

    /// Takes one point out, with all that hangs on it.
    pub fn burn(&mut self, i: usize) {
        let n = self.size[0];
        self.right[i] = 0.0;
        self.down[i] = 0.0;
        self.drop_square(i);
        if i % n > 0 {
            self.right[i - 1] = 0.0;
            self.drop_square(i - 1);
        }
        if i >= n {
            self.down[i - n] = 0.0;
            self.drop_square(i - n);
            if i % n > 0 {
                self.drop_square(i - n - 1);
            }
        }
        // Nothing hangs on it any more, so it need not move.
        self.held[i] = true;
        self.wake();
    }

    /// Where a line goes through: which square, how far along it and down it.
    pub fn pierced(&self, a: V3, b: V3) -> Option<(usize, f64, f64)> {
        let n = self.size[0];
        let way = b - a;
        for i in (0..self.at.len()).filter(|&i| self.whole[i]) {
            let (p, q, r, s) = (self.at[i], self.at[i + 1], self.at[i + n], self.at[i + n + 1]);
            for (o, u, v, flip) in [(p, q - p, r - p, false), (s, r - s, q - s, true)] {
                let face = u.cross(v);
                let slope = way.dot(face);
                if slope.abs() < 1e-15 {
                    continue;
                }
                let t = (o - a).dot(face) / slope;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let d = a + way * t - o;
                let k = face.dot(face);
                let (x, y) = (d.cross(v).dot(face) / k, u.cross(d).dot(face) / k);
                if x >= 0.0 && y >= 0.0 && x + y <= 1.0 {
                    return Some(if flip { (i, 1.0 - x, 1.0 - y) } else { (i, x, y) });
                }
            }
        }
        None
    }

    /// Pushes the corners of a square, in metres per second. `dt` as in `step`.
    pub fn kick(&mut self, i: usize, speed: V3, dt: f64) {
        for j in [i, i + 1, i + self.size[0], i + self.size[0] + 1] {
            if !self.held[j] {
                self.before[j] = self.before[j] - speed * dt;
            }
        }
        self.wake();
    }

    /// `air` gives how fast the air moves at a place, `solid` pushes a point out
    /// of whatever it is in.
    pub fn step(&mut self, dt: f64, air: impl Fn(V3) -> V3, solid: impl Fn(V3) -> V3) {
        if self.asleep {
            return;
        }
        let (n, m) = (self.size[0], self.size[1]);
        let mut push = vec![ZERO; self.at.len()];
        let look = self.wind.is_empty() || self.beat == 0;
        self.wind.resize(self.at.len(), ZERO);
        self.beat = (self.beat + 1) % 3;
        // Moving air presses on every square, most when it blows straight at it.
        for i in (0..self.at.len()).filter(|&i| self.whole[i]) {
            let c = [i, i + 1, i + n, i + n + 1];
            let face = (self.at[c[3]] - self.at[c[0]]).cross(self.at[c[2]] - self.at[c[1]]) * 0.5;
            let size = face.length();
            let mine = c.iter().fold(ZERO, |s, &j| s + self.at[j] - self.before[j]) * (0.25 / dt);
            if look {
                self.wind[i] = air((self.at[c[0]] + self.at[c[3]]) * 0.5);
            }
            let v = self.wind[i] - mine;
            if size > 1e-9 {
                let flat = face * (1.0 / size);
                let hit = v.dot(flat);
                // Per kilogram, shared by the four corners.
                let k = flat * (0.65 * AIR * hit * hit.abs() / self.weight) + v * (0.02 * AIR * v.length() / self.weight);
                c.iter().for_each(|&j| push[j] += k * 0.25);
            }
        }
        let mut most = 0.0f64;
        for i in 0..self.at.len() {
            if self.held[i] {
                self.before[i] = self.at[i];
                continue;
            }
            let v = self.at[i] - self.before[i];
            let v = v * (1.0 - 0.6 * dt);
            let v = v * (0.4 / v.length().max(0.4));
            let a = push[i] * (30.0 * 9.81 / push[i].length().max(30.0 * 9.81)) - v3(0.0, GRAVITY, 0.0);
            self.before[i] = self.at[i];
            self.at[i] += v + a * (dt * dt);
        }
        for round in 0..ROUNDS {
            for y in 0..m {
                for x in 0..n {
                    let i = y * n + x;
                    for (j, l) in [(i + 1, self.right[i]), (i + n, self.down[i])] {
                        if l > 0.0 {
                            self.pull(i, j, l, 1.0);
                        }
                    }
                    if self.whole[i] {
                        let l = (self.right[i] * self.right[i] + self.down[i] * self.down[i]).sqrt();
                        self.pull(i, i + n + 1, l, 0.25);
                        self.pull(i + 1, i + n, l, 0.25);
                    }
                }
            }
            if round + 1 == ROUNDS {
                for i in 0..self.at.len() {
                    for (j, l, across) in [(i + 1, self.right[i], true), (i + n, self.down[i], false)] {
                        if l > 0.0 && (self.at[i] - self.at[j]).length() > l * self.gives {
                            self.tear(i, across);
                        }
                    }
                }
            }
        }
        for i in 0..self.at.len() {
            if !self.held[i] {
                let p = solid(self.at[i]);
                if p != self.at[i] {
                    // Rubs where it touches.
                    self.before[i] = self.before[i] + (p - self.before[i]) * 0.5;
                    self.at[i] = p;
                }
                most = most.max((self.at[i] - self.before[i]).length() / dt);
            }
        }
        self.calm = if most < 0.05 { self.calm + dt } else { 0.0 };
        self.asleep = self.calm > 1.0;
    }

    fn tear(&mut self, i: usize, across: bool) {
        let n = self.size[0];
        if across {
            self.right[i] = 0.0;
            if i >= n {
                self.drop_square(i - n);
            }
        } else {
            self.down[i] = 0.0;
            if i % n > 0 {
                self.drop_square(i - 1);
            }
        }
        self.drop_square(i);
    }

    fn pull(&mut self, i: usize, j: usize, length: f64, stiff: f64) {
        let d = self.at[j] - self.at[i];
        let far = d.length();
        // Cloth pulls, it never pushes.
        if far < 1e-9 || far < length {
            return;
        }
        let share = match (self.held[i], self.held[j]) {
            (true, true) => return,
            (true, false) => (0.0, 1.0),
            (false, true) => (1.0, 0.0),
            _ => (0.5, 0.5),
        };
        let fix = d * (stiff * (far - length) / far);
        self.at[i] += fix * share.0;
        self.at[j] = self.at[j] - fix * share.1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> Cloth {
        let mut c = Cloth::new(v3(0.0, 2.0, 0.0), v3(1.0, 0.0, 0.0), v3(0.0, -1.0, 0.0), [11, 11], 1.0, 0.2);
        c.held[..11].fill(true);
        c
    }

    /// A sheet hangs straight in still air and falls asleep, leans in the wind,
    /// lets a shot through, and drops to the floor when nothing holds it.
    #[test]
    fn cloth_hangs_blows_and_drops() {
        let still = |_: V3| ZERO;
        let floor = |p: V3| v3(p.x, p.y.max(0.0), p.z);
        let mut c = sheet();
        c.at[115].z += 0.03;
        for _ in 0..2000 {
            c.step(0.01, still, floor);
        }
        assert!(c.asleep && (c.at[115].y - 1.0).abs() < 0.05, "{:?}", c.at[115]);
        c.wake();
        for _ in 0..500 {
            c.step(0.01, |_| v3(0.0, 0.0, 5.0), floor);
        }
        assert!(c.at[115].z > 0.2 && c.whole.iter().filter(|w| **w).count() == 100, "{:?}", c.at[115]);
        assert!(c.pierced(v3(0.52, 1.8, -2.0), v3(0.52, 1.8, 2.0)).is_some());
        c.held.fill(false);
        for _ in 0..500 {
            c.step(0.01, still, floor);
        }
        assert!(c.at.iter().all(|p| p.y < 0.6), "{:?}", c.bounds());
    }

    /// The wind is looked up only every third step. Cloth still leans as far as it does
    /// when it is looked up every time.
    #[test]
    fn old_wind_is_good_enough() {
        let lean = |always: bool| {
            let mut c = sheet();
            for _ in 0..300 {
                if always {
                    c.beat = 0;
                }
                c.step(0.01, |_| v3(0.0, 0.0, 4.0), |p| p);
            }
            c.at[115].z
        };
        let (often, seldom) = (lean(true), lean(false));
        assert!(often > 0.1 && (often - seldom).abs() < 0.04, "{often} {seldom}");
    }
}
