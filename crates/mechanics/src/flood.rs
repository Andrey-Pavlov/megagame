//! Thin liquids on uneven ground: they run downhill, fill hollows, join and mix.
//! How fast follows from depth, slope and how thick the liquid is. The last
//! thin film stays behind, and a small puddle holds together at its edge.
//!
//! Only the wet squares that still move are worked out.

const GRAVITY: f64 = 9.81;
/// This much sticks to the ground, and less than this does not wet a dry square.
const FILM: f64 = 0.00025;
const EDGE: f64 = 0.0011;
/// Slower than this per step and a square goes to sleep, in metres.
const ASLEEP: f64 = 4e-8;

pub struct Flood {
    pub low: [f64; 2],
    pub cell: f64,
    pub size: [usize; 2],
    ground: Vec<f64>,
    /// Depth in metres, per liquid.
    pub depth: Vec<Vec<f64>>,
    /// Square metres per second: water 1e-6, engine oil about 1e-4.
    thick: Vec<f64>,
    moving: Vec<u32>,
    awake: Vec<bool>,
    /// Squares that changed since the last look, as a block. Empty: none.
    pub changed: Option<([usize; 2], [usize; 2])>,
}

impl Flood {
    pub fn new(low: [f64; 2], cell: f64, size: [usize; 2], thick: Vec<f64>, height: impl Fn(f64, f64) -> f64) -> Flood {
        let n = size[0] * size[1];
        let ground = (0..n).map(|i| {
            let (x, z) = ((i % size[0]) as f64 + 0.5, (i / size[0]) as f64 + 0.5);
            height(low[0] + x * cell, low[1] + z * cell)
        }).collect();
        Flood {
            low, cell, size, ground, depth: vec![vec![0.0; n]; thick.len()], thick,
            moving: vec![], awake: vec![false; n], changed: None,
        }
    }

    /// The square at a place. What falls outside lands on the nearest one.
    pub fn index(&self, x: f64, z: f64) -> usize {
        let at = |v: f64, k: usize| (((v - self.low[k]) / self.cell).max(1.0) as usize).min(self.size[k] - 2);
        at(z, 1) * self.size[0] + at(x, 0)
    }

    pub fn add(&mut self, x: f64, z: f64, kind: usize, volume: f64) {
        let i = self.index(x, z);
        self.depth[kind][i] += volume / (self.cell * self.cell);
        self.wake(i);
    }

    pub fn wake(&mut self, i: usize) {
        if !std::mem::replace(&mut self.awake[i], true) {
            self.moving.push(i as u32);
        }
    }

    pub fn deep(&self, i: usize) -> f64 {
        self.depth.iter().map(|d| d[i]).sum()
    }

    fn mark(&mut self, i: usize) {
        let p = [i % self.size[0], i / self.size[0]];
        let (a, b) = self.changed.unwrap_or((p, p));
        self.changed = Some(([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]));
    }

    pub fn step(&mut self, dt: f64) {
        if self.moving.is_empty() {
            return;
        }
        let nx = self.size[0];
        let list = std::mem::take(&mut self.moving);
        let mut goes: Vec<(u32, u32, f64)> = vec![];
        for &i in &list {
            let i = i as usize;
            self.awake[i] = false;
            let d = self.deep(i);
            let (x, z) = (i % nx, i / nx);
            if d <= FILM || x == 0 || z == 0 || x + 1 == nx || z + 1 == self.size[1] {
                self.mark(i);
                continue;
            }
            let thick: f64 = self.depth.iter().zip(&self.thick).map(|(k, t)| k[i] * t).sum::<f64>() / d;
            let mut left = d - FILM;
            // The steepest way first would need sorting; a fixed order repeats exactly.
            for j in [i + 1, i - 1, i + nx, i - nx] {
                let other = self.deep(j);
                let fall = self.ground[i] + d - self.ground[j] - other;
                if fall <= 0.0 || other <= 0.0 && d < EDGE {
                    continue;
                }
                let speed = GRAVITY * d * d * d / (3.0 * thick) * fall / self.cell;
                let much = (speed * dt / self.cell).min(0.2 * fall).min(left * 0.4);
                left -= much;
                if much > ASLEEP {
                    goes.push((i as u32, j as u32, much));
                }
            }
            self.mark(i);
        }
        for (i, j, much) in goes {
            let (i, j) = (i as usize, j as usize);
            let share = (much / self.deep(i).max(1e-12)).min(1.0);
            for k in &mut self.depth {
                let part = k[i] * share;
                k[i] -= part;
                k[j] += part;
            }
            self.wake(i);
            self.wake(j);
        }
    }

    /// Takes this depth of one liquid away.
    pub fn empty(&mut self, kind: usize, i: usize, depth: f64) {
        self.depth[kind][i] = (self.depth[kind][i] - depth).max(0.0);
        self.mark(i);
    }

    pub fn still(&self) -> bool {
        self.moving.is_empty()
    }

    /// Cubic metres of one liquid on the ground.
    pub fn volume(&self, kind: usize) -> f64 {
        self.depth[kind].iter().sum::<f64>() * self.cell * self.cell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spilled water runs downhill into a hollow and stays there, none is lost,
    /// and oil on the same slope is still on its way by then.
    #[test]
    fn water_finds_the_hollow() {
        let run = |thick: f64| {
            // A slope of two in a hundred, with a hollow at x = 2.
            let mut f = Flood::new([0.0, 0.0], 0.05, [60, 40], vec![thick], |x, z| {
                let r = ((x - 2.0).powi(2) + (z - 1.0).powi(2)).sqrt();
                -0.02 * x.min(2.0) + 0.02 * (x - 2.0).max(0.0) - 0.01 * (1.0 - r / 0.4).max(0.0)
            });
            for _ in 0..100 {
                f.add(0.5, 1.0, 0, 1e-5);
                f.step(0.02);
            }
            for _ in 0..1500 {
                f.step(0.02);
            }
            assert!((f.volume(0) - 1e-3).abs() < 1e-9);
            let near: f64 = (0..2400).filter(|i| ((i % 60) as f64 * 0.05 - 2.0).abs() < 0.45).map(|i| f.deep(i)).sum::<f64>() * 0.0025;
            near / 1e-3
        };
        let (water, oil) = (run(1e-6), run(1e-4));
        assert!(water > 0.55 && oil < 0.3 * water, "{water} {oil}");
    }
}
