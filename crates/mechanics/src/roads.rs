//! Finding the way on foot over a flat map of squares. What a square costs is up
//! to the game, so people can avoid open ground or lines of fire.

#[derive(Clone, Debug, Default)]
pub struct Roads {
    pub low: [f64; 2],
    pub cell: f64,
    pub size: [usize; 2],
    /// Per square: how high something stands there that is in the way (metres).
    pub walls: Vec<f32>,
    /// Per square with a wall: how many metres of walking it is worth to climb over
    /// here, or 0 when nobody can. Empty: nobody climbs anywhere.
    pub over: Vec<f32>,
}

const STEPS: [(i64, i64, f64); 8] = [(1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, 1.414), (1, -1, 1.414), (-1, 1, 1.414), (-1, -1, 1.414)];
/// More squares than this are not worth looking at for one way.
const MOST: usize = 6000;

impl Roads {
    pub fn new(low: [f64; 2], cell: f64, size: [usize; 2]) -> Roads {
        Roads { low, cell, size, walls: vec![0.0; size[0] * size[1]], over: vec![] }
    }

    pub fn at(&self, x: f64, z: f64) -> Option<usize> {
        let (i, k) = (((x - self.low[0]) / self.cell).floor(), ((z - self.low[1]) / self.cell).floor());
        (i >= 0.0 && k >= 0.0 && i < self.size[0] as f64 && k < self.size[1] as f64).then(|| k as usize * self.size[0] + i as usize)
    }

    pub fn middle(&self, i: usize) -> [f64; 2] {
        let (x, z) = (i % self.size[0], i / self.size[0]);
        [self.low[0] + (x as f64 + 0.5) * self.cell, self.low[1] + (z as f64 + 0.5) * self.cell]
    }

    pub fn free(&self, i: usize) -> bool {
        self.walls[i] <= 0.0
    }

    /// The squares around one, and how far they are.
    pub fn around(&self, i: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let (x, z) = ((i % self.size[0]) as i64, (i / self.size[0]) as i64);
        STEPS.iter().filter_map(move |&(dx, dz, far)| {
            let (nx, nz) = (x + dx, z + dz);
            (nx >= 0 && nz >= 0 && nx < self.size[0] as i64 && nz < self.size[1] as i64).then(|| (nz as usize * self.size[0] + nx as usize, far * self.cell))
        })
    }

    /// The free square nearest to a place, within a few squares.
    pub fn nearest(&self, x: f64, z: f64) -> Option<usize> {
        for ring in 0..6i64 {
            let mut best: Option<(f64, usize)> = None;
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs().max(dz.abs()) != ring {
                        continue;
                    }
                    let Some(i) = self.at(x + dx as f64 * self.cell, z + dz as f64 * self.cell).filter(|&i| self.free(i)) else { continue };
                    let m = self.middle(i);
                    let d = (m[0] - x).powi(2) + (m[1] - z).powi(2);
                    if best.map_or(true, |b| d < b.0) {
                        best = Some((d, i));
                    }
                }
            }
            if let Some(b) = best {
                return Some(b.1);
            }
        }
        None
    }

    /// True when a straight walk meets nothing.
    pub fn open(&self, a: [f64; 2], b: [f64; 2]) -> bool {
        let far = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let n = (far / (self.cell * 0.4)).ceil().max(1.0);
        (0..=n as usize).all(|k| {
            let t = k as f64 / n;
            self.at(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t).is_some_and(|i| self.free(i))
        })
    }

    /// The cheapest way, as corners to walk to. `extra` adds metres to a square.
    pub fn way(&self, from: [f64; 2], to: [f64; 2], extra: impl Fn(usize) -> f64) -> Option<Vec<[f64; 2]>> {
        use std::{cmp::Reverse, collections::{BinaryHeap, HashMap}};
        let (start, goal) = (self.nearest(from[0], from[1])?, self.nearest(to[0], to[1])?);
        let end = self.middle(goal);
        let guess = |i: usize| {
            let m = self.middle(i);
            ((m[0] - end[0]).powi(2) + (m[1] - end[1]).powi(2)).sqrt()
        };
        // Costs in millimetres, so that sorting is exact.
        let mm = |v: f64| (v * 1000.0) as u64;
        let mut known: HashMap<usize, (f64, usize)> = HashMap::from([(start, (0.0, start))]);
        let mut open = BinaryHeap::from([Reverse((mm(guess(start)), start))]);
        let mut looked = 0;
        while let Some(Reverse((rank, i))) = open.pop() {
            if i == goal {
                let mut squares = vec![goal];
                while *squares.last()? != start {
                    squares.push(known[squares.last()?].1);
                }
                squares.reverse();
                // Corners only: skip every square that a straight walk makes needless.
                let mut out = vec![];
                let mut at = 0;
                while at + 1 < squares.len() {
                    let mut next = at + 1;
                    while next + 1 < squares.len() && next < at + 40 && extra(squares[next]) < 0.5 && self.open(self.middle(squares[at]), self.middle(squares[next + 1])) {
                        next += 1;
                    }
                    out.push(self.middle(squares[next]));
                    at = next;
                }
                return Some(if out.is_empty() { vec![end] } else { out });
            }
            let cost = known[&i].0;
            if rank > mm(cost + guess(i)) {
                continue;
            }
            looked += 1;
            if looked > MOST {
                return None;
            }
            let (x, z) = (i % self.size[0], i / self.size[0]);
            for (j, far) in self.around(i) {
                let climb = if self.free(j) { 0.0 } else { self.over.get(j).copied().unwrap_or(0.0) as f64 };
                if !self.free(j) && climb <= 0.0 {
                    continue;
                }
                // Not between two corners that touch.
                let (nx, nz) = (j % self.size[0], j / self.size[0]);
                if nx != x && nz != z && !(self.free(z * self.size[0] + nx) && self.free(nz * self.size[0] + x)) {
                    continue;
                }
                let c = cost + far + climb + extra(j).max(0.0) * far;
                if known.get(&j).map_or(true, |k| c < k.0) {
                    known.insert(j, (c, i));
                    open.push(Reverse((mm(c + guess(j)), j)));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody finds the gap in a wall, and takes a longer way around when the
    /// short one is under fire.
    #[test]
    fn finds_the_gap_and_avoids_danger() {
        let mut r = Roads::new([0.0, 0.0], 0.5, [40, 40]);
        for x in 0..40 {
            if x != 5 && x != 30 {
                r.walls[20 * 40 + x] = 2.0;
            }
        }
        let long = |w: &[[f64; 2]]| w.iter().fold((0.0, [4.0, 4.0]), |(l, p): (f64, [f64; 2]), q| (l + ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt(), *q)).0;
        let w = r.way([4.0, 4.0], [4.0, 16.0], |_| 0.0).unwrap();
        assert!(w.iter().any(|p| (p[0] - 2.75).abs() < 0.6) && long(&w) < 14.0, "{w:?}");
        let w = r.way([4.0, 4.0], [4.0, 16.0], |i| if i % 40 < 8 && i / 40 == 20 { 200.0 } else { 0.0 }).unwrap();
        assert!(w.iter().any(|p| p[0] > 14.0), "{w:?}");
        // A low place in the wall is climbed when that is shorter than the gap.
        let mut low = r.clone();
        low.over = vec![0.0; 1600];
        low.over[20 * 40 + 18] = 2.0;
        let w = low.way([9.0, 4.0], [9.0, 16.0], |_| 0.0).unwrap();
        assert!(w.iter().any(|p| (p[0] - 9.25).abs() < 0.1 && (p[1] - 10.25).abs() < 0.1), "{w:?}");
        r.walls[20 * 40 + 5] = 2.0;
        r.walls[20 * 40 + 30] = 2.0;
        assert!(r.way([4.0, 4.0], [4.0, 16.0], |_| 0.0).is_none());
    }
}
