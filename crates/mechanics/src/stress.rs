//! Works out how weight travels through a structure: every part leans a little
//! until all forces are in balance, and that gives the strain on each joint.
//! It can be done a few rounds at a time, so a big building never stops the game.

/// Marks the solid ground.
pub const GROUND: u32 = u32::MAX;

/// Joins part a to part b, which is next to it along one axis.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub a: u32,
    pub b: u32,
    pub axis: usize,
    /// From the middle of a part to the joint. Negative when b is on the low side.
    pub arm: f64,
    /// Newton per metre in x, y, z and newton-metre per radian around x, y, z.
    pub stiff: [f64; 6],
}

/// Force and twist passed through a joint. `along` is above zero when pulled apart.
#[derive(Clone, Copy, Debug, Default)]
pub struct Strain {
    pub along: f64,
    pub sideways: f64,
    /// Bending around the two axes after `axis`.
    pub bend: [f64; 2],
    pub twist: f64,
}

type Six = [f64; 6];

#[derive(Clone, Debug, Default)]
pub struct Stress {
    pub links: Vec<Link>,
    load: Vec<Six>,
    pub lean: Vec<Six>,
    rest: Vec<Six>,
    way: Vec<Six>,
    out: Vec<Six>,
    ease: Vec<Six>,
    left: f64,
    goal: f64,
    pub rounds: u32,
}

fn through(l: &Link, a: &Six, b: &Six) -> Six {
    let (n, m, k) = (l.axis, (l.axis + 1) % 3, (l.axis + 2) % 3);
    let mut d = [0.0; 6];
    for i in 0..3 {
        d[i] = b[i] - a[i];
        d[3 + i] = (b[3 + i] - a[3 + i]) * l.stiff[3 + i];
    }
    d[m] -= l.arm * (a[3 + k] + b[3 + k]);
    d[k] += l.arm * (a[3 + m] + b[3 + m]);
    d[n] *= l.stiff[n];
    d[m] *= l.stiff[m];
    d[k] *= l.stiff[k];
    d
}

fn push(links: &[Link], x: &[Six], out: &mut [Six]) {
    out.iter_mut().for_each(|o| *o = [0.0; 6]);
    for l in links {
        let a = x[l.a as usize];
        let b = if l.b == GROUND { [0.0; 6] } else { x[l.b as usize] };
        let f = through(l, &a, &b);
        let (m, k) = ((l.axis + 1) % 3, (l.axis + 2) % 3);
        let mut lever = [0.0; 3];
        lever[m] = -l.arm * f[k];
        lever[k] = l.arm * f[m];
        let o = &mut out[l.a as usize];
        for i in 0..3 {
            o[i] -= f[i];
            o[3 + i] -= lever[i] + f[3 + i];
        }
        if l.b != GROUND {
            let o = &mut out[l.b as usize];
            for i in 0..3 {
                o[i] += f[i];
                o[3 + i] -= lever[i] - f[3 + i];
            }
        }
    }
}

fn dot(a: &[Six], b: &[Six]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (0..6).map(|i| a[i] * b[i]).sum::<f64>()).sum()
}

impl Stress {
    /// `load` is force and twist on each part. `lean` is an earlier answer to start from.
    pub fn start(links: Vec<Link>, load: Vec<Six>, lean: Vec<Six>) -> Stress {
        let n = load.len();
        let mut ease = vec![[0.0; 6]; n];
        for l in &links {
            let (m, k) = ((l.axis + 1) % 3, (l.axis + 2) % 3);
            let mut add = l.stiff;
            add[3 + m] += l.arm * l.arm * l.stiff[k];
            add[3 + k] += l.arm * l.arm * l.stiff[m];
            for part in [l.a, l.b] {
                if part != GROUND {
                    for i in 0..6 {
                        ease[part as usize][i] += add[i];
                    }
                }
            }
        }
        ease.iter_mut().flatten().for_each(|e| *e = if *e > 0.0 { 1.0 / *e } else { 0.0 });
        let mut s = Stress { links, load, lean, ease, ..Stress::default() };
        s.out = vec![[0.0; 6]; n];
        push(&s.links, &s.lean, &mut s.out);
        s.rest = (0..n).map(|p| std::array::from_fn(|i| s.load[p][i] - s.out[p][i])).collect();
        s.way = s.eased();
        s.left = dot(&s.rest, &s.way);
        s.goal = (0..n).map(|p| (0..6).map(|i| s.load[p][i] * s.load[p][i] * s.ease[p][i]).sum::<f64>()).sum();
        s
    }

    fn eased(&self) -> Vec<Six> {
        self.rest.iter().zip(&self.ease).map(|(r, e)| std::array::from_fn(|i| r[i] * e[i])).collect()
    }

    /// How far the forces still are from balance: 0 is perfect.
    pub fn error(&self) -> f64 {
        if self.goal > 0.0 { (self.left / self.goal).max(0.0).sqrt() } else { 0.0 }
    }

    /// Do some rounds (conjugate gradient), and stop early when good enough.
    pub fn work(&mut self, rounds: u32, good_enough: f64) {
        for _ in 0..rounds {
            if self.error() <= good_enough {
                return;
            }
            self.rounds += 1;
            push(&self.links, &self.way, &mut self.out);
            let down = dot(&self.way, &self.out);
            if down <= 0.0 {
                self.left = 0.0;
                return;
            }
            let go = self.left / down;
            let mut left = 0.0;
            for p in 0..self.lean.len() {
                for i in 0..6 {
                    self.lean[p][i] += go * self.way[p][i];
                    let r = self.rest[p][i] - go * self.out[p][i];
                    self.rest[p][i] = r;
                    left += r * r * self.ease[p][i];
                }
            }
            let keep = left / self.left;
            self.left = left;
            for p in 0..self.lean.len() {
                for i in 0..6 {
                    self.way[p][i] = self.rest[p][i] * self.ease[p][i] + keep * self.way[p][i];
                }
            }
        }
    }

    pub fn strain(&self, link: usize) -> Strain {
        let l = &self.links[link];
        let b = if l.b == GROUND { [0.0; 6] } else { self.lean[l.b as usize] };
        let f = through(l, &self.lean[l.a as usize], &b);
        let (m, k) = ((l.axis + 1) % 3, (l.axis + 2) % 3);
        Strain {
            along: f[l.axis] * l.arm.signum(),
            sideways: (f[m] * f[m] + f[k] * f[k]).sqrt(),
            bend: [f[3 + m], f[3 + k]],
            twist: f[3 + l.axis],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shelf held at one end carries exactly the forces a textbook gives.
    #[test]
    fn shelf_matches_the_textbook() {
        let (n, size, weight) = (10usize, 0.4, 1000.0);
        let mut links = vec![];
        for i in 0..n {
            let stiff = [1e9, 1e9, 1e9, 1e7, 1e7, 1e7];
            let arm = size / 2.0;
            links.push(if i == 0 {
                Link { a: 0, b: GROUND, axis: 0, arm: -arm, stiff }
            } else {
                Link { a: i as u32 - 1, b: i as u32, axis: 0, arm, stiff }
            });
        }
        let load = vec![[0.0, -weight, 0.0, 0.0, 0.0, 0.0]; n];
        let mut s = Stress::start(links, load, vec![[0.0; 6]; n]);
        s.work(2000, 1e-9);
        let root = s.strain(0);
        let bend = n as f64 * weight * n as f64 * size / 2.0;
        assert!((root.sideways - n as f64 * weight).abs() < 1.0, "{root:?}");
        assert!((root.bend[1].abs() - bend).abs() < bend * 1e-3, "{root:?} {bend}");
        assert!(root.along.abs() < 1.0);
    }
}
