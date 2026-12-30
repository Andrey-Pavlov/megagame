//! Works out how weight travels through solids of any shape that are joined face
//! to face. Every part leans a little until all forces are in balance, and that
//! gives the load on each joint. It works a few rounds at a time, so a big
//! building never stops the game. (`stress` is the simpler version for grids.)

use crate::space::{M3, V3, ZERO};

/// Marks the solid ground.
pub const GROUND: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub a: u32,
    pub b: u32,
    /// From the middle of a, and of b, to the joint.
    pub arm_a: V3,
    pub arm_b: V3,
    /// Force per metre of shift, and twist per radian of turning.
    pub push: M3,
    pub turn: M3,
}

/// Movement and turning, or force and twist.
#[derive(Clone, Copy, Debug, Default)]
pub struct Both {
    pub go: V3,
    pub turn: V3,
}

impl Both {
    fn dot(self, o: Both) -> f64 {
        self.go.dot(o.go) + self.turn.dot(o.turn)
    }
    fn plus(self, o: Both, k: f64) -> Both {
        Both { go: self.go + o.go * k, turn: self.turn + o.turn * k }
    }
}

type Table = [[f64; 6]; 6];

#[derive(Clone, Debug, Default)]
pub struct Balance {
    pub links: Vec<Link>,
    pub lean: Vec<Both>,
    rest: Vec<Both>,
    way: Vec<Both>,
    out: Vec<Both>,
    ease: Vec<Table>,
    left: f64,
    goal: f64,
    pub rounds: u32,
}

impl Link {
    /// How far the two sides of the joint have shifted and turned apart.
    pub fn apart(&self, lean: &[Both]) -> Both {
        let a = lean[self.a as usize];
        let b = if self.b == GROUND { Both::default() } else { lean[self.b as usize] };
        Both {
            go: b.go + b.turn.cross(self.arm_b) - a.go - a.turn.cross(self.arm_a),
            turn: b.turn - a.turn,
        }
    }
}

fn push(links: &[Link], x: &[Both], out: &mut [Both]) {
    out.iter_mut().for_each(|o| *o = Both::default());
    for l in links {
        let d = l.apart(x);
        let (f, m) = (l.push.of(d.go), l.turn.of(d.turn));
        let o = &mut out[l.a as usize];
        o.go -= f;
        o.turn -= l.arm_a.cross(f) + m;
        if l.b != GROUND {
            let o = &mut out[l.b as usize];
            o.go += f;
            o.turn += l.arm_b.cross(f) + m;
        }
    }
}

fn six(b: Both) -> [f64; 6] {
    [b.go.x, b.go.y, b.go.z, b.turn.x, b.turn.y, b.turn.z]
}

fn both(s: [f64; 6]) -> Both {
    Both { go: V3::from_array([s[0], s[1], s[2]]), turn: V3::from_array([s[3], s[4], s[5]]) }
}

/// Undoes a table that is the same along its diagonal. Zeros when it cannot.
fn undo(mut a: Table) -> Table {
    let mut b: Table = std::array::from_fn(|i| std::array::from_fn(|j| (i == j) as u8 as f64));
    let biggest = (0..6).fold(0.0_f64, |m, i| m.max(a[i][i]));
    for i in 0..6 {
        let p = a[i][i];
        if p <= biggest * 1e-14 {
            return [[0.0; 6]; 6];
        }
        for j in 0..6 {
            a[i][j] /= p;
            b[i][j] /= p;
        }
        for k in 0..6 {
            let f = a[k][i];
            if k != i && f != 0.0 {
                for j in 0..6 {
                    a[k][j] -= f * a[i][j];
                    b[k][j] -= f * b[i][j];
                }
            }
        }
    }
    b
}

fn total(a: &[Both], b: &[Both]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a.dot(*b)).sum()
}

impl Balance {
    /// `load` is force and twist on each part. `lean` is an earlier answer to start from.
    pub fn start(links: Vec<Link>, load: Vec<Both>, lean: Vec<Both>) -> Balance {
        let n = load.len();
        let mut own = vec![[[0.0; 6]; 6]; n];
        for l in &links {
            for (part, arm) in [(l.a, l.arm_a), (l.b, l.arm_b)] {
                if part == GROUND {
                    continue;
                }
                for i in 0..6 {
                    let unit = both(std::array::from_fn(|j| (i == j) as u8 as f64));
                    let f = l.push.of(unit.go + unit.turn.cross(arm));
                    let r = six(Both { go: f, turn: arm.cross(f) + l.turn.of(unit.turn) });
                    for j in 0..6 {
                        own[part as usize][i][j] += r[j];
                    }
                }
            }
        }
        let mut s = Balance { links, lean, ease: own.into_iter().map(undo).collect(), ..Balance::default() };
        s.out = vec![Both::default(); n];
        push(&s.links, &s.lean, &mut s.out);
        s.rest = load.iter().zip(&s.out).map(|(l, o)| l.plus(*o, -1.0)).collect();
        s.way = (0..n).map(|p| s.eased(p, s.rest[p])).collect();
        s.left = total(&s.rest, &s.way);
        s.goal = (0..n).map(|p| load[p].dot(s.eased(p, load[p]))).sum();
        s
    }

    fn eased(&self, part: usize, v: Both) -> Both {
        let (t, v) = (&self.ease[part], six(v));
        both(std::array::from_fn(|i| (0..6).map(|j| t[i][j] * v[j]).sum()))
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
            let down = total(&self.way, &self.out);
            if down <= 0.0 {
                self.left = 0.0;
                return;
            }
            let go = self.left / down;
            let mut left = 0.0;
            for p in 0..self.lean.len() {
                self.lean[p] = self.lean[p].plus(self.way[p], go);
                self.rest[p] = self.rest[p].plus(self.out[p], -go);
                let e = self.eased(p, self.rest[p]);
                left += self.rest[p].dot(e);
                self.out[p] = e;
            }
            let keep = left / self.left;
            self.left = left;
            for p in 0..self.lean.len() {
                self.way[p] = self.out[p].plus(self.way[p], keep);
            }
        }
    }
}

/// Where two solids touch: size, middle, and how it resists pulling, sliding,
/// bending and twisting.
#[derive(Clone, Debug)]
pub struct Joint {
    pub area: f64,
    pub at: V3,
    pub normal: V3,
    pub corners: Vec<V3>,
    pub push: M3,
    pub turn: M3,
    /// Pressure per metre of stretch.
    firm: f64,
    /// Resistance to twisting apart.
    twist: f64,
}

/// Strongest pull, press and slide at any point of a joint, in pascal.
#[derive(Clone, Copy, Debug, Default)]
pub struct Load {
    pub pull: f64,
    pub press: f64,
    pub slide: f64,
}

impl Joint {
    /// `normal` points from a to b, `length` is the distance between their middles.
    pub fn new(corners: Vec<V3>, normal: V3, stiffness: f64, length: f64) -> Option<Joint> {
        let o = corners[0];
        let (mut area, mut sum) = (0.0, ZERO);
        let mut parts = vec![];
        for i in 1..corners.len() - 1 {
            let (a, b) = (corners[i] - o, corners[i + 1] - o);
            let n = a.cross(b).dot(normal).abs() / 2.0;
            area += n;
            sum += (a + b) * (n / 3.0);
            parts.push((n, a, b));
        }
        // Slivers of contact do not hold anything.
        let long = corners.iter().map(|c| (*c - o).length()).fold(0.0, f64::max);
        if area < 1e-3 || area < 0.015 * long {
            return None;
        }
        let at = o + sum * (1.0 / area);
        let row = |m: V3, k: V3| M3([k * m.x, k * m.y, k * m.z]);
        let (mut bend, mut spin) = (M3::NONE, 0.0);
        for (n, a, b) in parts {
            let r = [o - at, o + a - at, o + b - at];
            let s = r[0] + r[1] + r[2];
            for v in [r[0], r[1], r[2], s] {
                let c = v.cross(normal);
                bend = bend.plus(row(c, c * (n / 12.0)));
                spin += v.dot(v) * n / 12.0;
            }
        }
        let firm = stiffness / length;
        let along = row(normal, normal);
        let scale = |m: M3, k: f64| M3([m.0[0] * k, m.0[1] * k, m.0[2] * k]);
        let far = corners.iter().map(|c| (*c - at).length()).fold(0.0, f64::max);
        Some(Joint {
            area, at, normal, corners, firm,
            push: scale(M3::ONE, 0.4 * firm * area).plus(scale(along, 0.6 * firm * area)),
            turn: scale(bend, firm).plus(scale(along, 0.4 * firm * spin)),
            twist: spin / far,
        })
    }

    pub fn load(&self, link: &Link, lean: &[Both]) -> Load {
        let d = link.apart(lean);
        let f = self.push.of(d.go);
        let slide = f - self.normal * f.dot(self.normal);
        let twist = self.turn.of(d.turn).dot(self.normal).abs();
        let mut load = Load { slide: slide.length() / self.area + twist / self.twist, ..Load::default() };
        for c in &self.corners {
            let s = self.firm * (d.go + d.turn.cross(*c - self.at)).dot(self.normal);
            load.pull = load.pull.max(s);
            load.press = load.press.max(-s);
        }
        load
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::v3;

    /// A shelf held at one end is loaded exactly as a textbook says.
    #[test]
    fn shelf_matches_the_textbook() {
        let (n, size, weight) = (10usize, 0.4, 1000.0);
        let (mut links, mut joints) = (vec![], vec![]);
        for i in 0..n {
            let x = i as f64 * size;
            let way = if i == 0 { -1.0 } else { 1.0 };
            let c = vec![v3(x, 0.0, 0.0), v3(x, 0.2, 0.0), v3(x, 0.2, 0.3), v3(x, 0.0, 0.3)];
            let j = Joint::new(c, v3(way, 0.0, 0.0), 1e10, size).unwrap();
            let arm = v3(size / 2.0, 0.0, 0.0);
            let (a, b) = if i == 0 { (0, GROUND) } else { (i as u32 - 1, i as u32) };
            links.push(Link { a, b, arm_a: arm * way, arm_b: -arm, push: j.push, turn: j.turn });
            joints.push(j);
        }
        let load = vec![Both { go: v3(0.0, -weight, 0.0), turn: ZERO }; n];
        let mut s = Balance::start(links, load, vec![Both::default(); n]);
        s.work(2000, 1e-10);
        let root = joints[0].load(&s.links[0], &s.lean);
        let all = n as f64 * weight;
        // bending moment divided by width * height² / 6
        let expected = all * n as f64 * size / 2.0 / (0.3 * 0.04 / 6.0);
        assert!((root.pull - expected).abs() < expected * 1e-3, "{root:?} {expected}");
        assert!((root.press - expected).abs() < expected * 1e-3);
        assert!((root.slide - all / 0.06).abs() < 1.0);
    }
}
