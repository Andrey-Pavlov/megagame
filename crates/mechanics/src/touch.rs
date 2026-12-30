//! Two thin-walled structures pressing into each other. Every corner of one is
//! held off by the plates of the other, with friction. Nothing decides what
//! breaks: the push goes into the metal, and the metal gives way or not.

use crate::shell::Shell;
use crate::space::{V3, ZERO};
use std::collections::HashMap;

/// Metal starts to push at this distance, in metres.
const NEAR: f64 = 0.35;
/// Extra distance that is searched, so that a search serves many steps.
const SPARE: f64 = 1.0;
/// Size of the squares in which corners are sorted, to find neighbours quickly.
const SQUARE: f64 = 4.0;
const FRICTION: f64 = 0.3;

#[derive(Clone, Debug, Default)]
pub struct Touch {
    /// Joint and plate: corners of the first at the second, then the other way.
    pairs: [Vec<(u32, u32)>; 2],
    left: f64,
    pub contacts: usize,
    /// Heat from rubbing, in joule.
    pub rubbed: f64,
    /// Where metal rubs hardest now: place, and heat in watt.
    pub hot: Vec<(V3, V3, f64)>,
}

fn square(p: V3) -> [i32; 3] {
    [(p.x / SQUARE).floor() as i32, (p.y / SQUARE).floor() as i32, (p.z / SQUARE).floor() as i32]
}

/// Space around the joints that still belong to something.
pub fn bounds(s: &Shell) -> (V3, V3) {
    let far = V3 { x: 1e18, y: 1e18, z: 1e18 };
    s.joints.iter().filter(|j| j.plates > 0).fold((far, -far), |(l, h), j| (l.min(j.at), h.max(j.at)))
}

impl Touch {
    /// Pushes the two apart where they touch. Call once per step.
    pub fn press(&mut self, a: &mut Shell, b: &mut Shell, dt: f64) {
        // How far anything can have moved since the last search.
        if self.left <= 0.0 {
            self.search(a, b, dt);
        }
        self.left -= 1.0;
        self.contacts = 0;
        self.hot.clear();
        let pairs = std::mem::take(&mut self.pairs);
        self.sums(&pairs[0], a, b, dt);
        self.sums(&pairs[1], b, a, dt);
        self.pairs = pairs;
    }

    pub fn search_again(&mut self) {
        self.left = 0.0;
    }

    pub fn busy(&self) -> bool {
        self.pairs.iter().any(|p| !p.is_empty())
    }

    fn search(&mut self, a: &Shell, b: &Shell, dt: f64) {
        let reach = NEAR + SPARE;
        let (al, ah) = bounds(a);
        let (bl, bh) = bounds(b);
        let wide = V3 { x: reach, y: reach, z: reach };
        let (low, high) = (al.max(bl) - wide, ah.min(bh) + wide);
        self.pairs = [vec![], vec![]];
        // Fastest approach, from the fastest joint seen from the other's average.
        let common = |s: &Shell| {
            let (m, p) = s.motion();
            p * (1.0 / m.max(1.0))
        };
        if low.x > high.x || low.y > high.y || low.z > high.z {
            // Too far apart to touch. Look again before that can change.
            let gap = [al.x - bh.x, bl.x - ah.x, al.y - bh.y, bl.y - ah.y, al.z - bh.z, bl.z - ah.z];
            let gap = gap.into_iter().fold(0.0, f64::max);
            let speed = fastest(a, ZERO) + fastest(b, ZERO);
            self.left = ((gap - NEAR).max(0.0) / (speed * dt).max(1e-9)).clamp(1.0, 2000.0).floor();
            return;
        }
        let inside = |p: V3| p.x > low.x && p.y > low.y && p.z > low.z && p.x < high.x && p.y < high.y && p.z < high.z;
        let base = common(a);
        let mut speed = 0.0f64;
        for s in [a, b] {
            speed = s.joints.iter().filter(|j| j.plates > 0 && inside(j.at)).fold(speed, |m, j| m.max((j.speed - base).length()));
        }
        let (this, a, b) = (&*self, &*a, &*b);
        let pairs = std::thread::scope(|s| {
            let other = s.spawn(|| this.find(b, a, &inside, reach));
            [this.find(a, b, &inside, reach), other.join().unwrap()]
        });
        self.pairs = pairs;
        self.left = (SPARE / (2.0 * speed * dt).max(1e-9)).clamp(1.0, 60.0).floor();
    }

    fn find(&self, points: &Shell, walls: &Shell, inside: &(dyn Fn(V3) -> bool + Sync), reach: f64) -> Vec<(u32, u32)> {
        let mut squares: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (i, j) in points.joints.iter().enumerate() {
            if j.plates > 0 && inside(j.at) {
                squares.entry(square(j.at)).or_default().push(i as u32);
            }
        }
        let mut found = vec![];
        if squares.is_empty() {
            return found;
        }
        let wide = V3 { x: reach, y: reach, z: reach };
        for (i, p) in walls.plates.iter().enumerate() {
            if !p.alive {
                continue;
            }
            let c = p.corners.map(|c| walls.joints[c as usize].at);
            let (l, h) = (c[0].min(c[1]).min(c[2]).min(c[3]) - wide, c[0].max(c[1]).max(c[2]).max(c[3]) + wide);
            if !(inside(l) || inside(h) || inside((l + h) * 0.5)) {
                continue;
            }
            let normal = (c[2] - c[0]).cross(c[3] - c[1]).unit();
            let middle = (l + h) * 0.5;
            let (sl, sh) = (square(l), square(h));
            for x in sl[0]..=sh[0] {
                for y in sl[1]..=sh[1] {
                    for z in sl[2]..=sh[2] {
                        let Some(list) = squares.get(&[x, y, z]) else { continue };
                        for &j in list {
                            let q = points.joints[j as usize].at;
                            let (d, m) = ((q - middle).dot(normal), q.max(l) == q && q.min(h) == q);
                            if m && d.abs() < reach {
                                found.push((j, i as u32));
                            }
                        }
                    }
                }
            }
        }
        // Squares come out in no fixed order; sorting makes every run equal.
        found.sort_unstable();
        found
    }

    fn sums(&mut self, pairs: &[(u32, u32)], points: &mut Shell, walls: &mut Shell, dt: f64) {
        for &(j, p) in pairs {
            let joint = points.joints[j as usize];
            let plate = walls.plates[p as usize];
            if !plate.alive || joint.plates == 0 {
                continue;
            }
            let c = plate.corners.map(|c| walls.joints[c as usize]);
            let (u, v) = ((c[1].at + c[2].at - c[0].at - c[3].at) * 0.5, (c[2].at + c[3].at - c[0].at - c[1].at) * 0.5);
            let across = u.cross(v);
            let from = joint.at - (c[0].at + c[1].at + c[2].at + c[3].at) * 0.25;
            // Most pairs are not close enough. This finds out without a root.
            let far = from.dot(across);
            if far * far >= NEAR * NEAR * across.dot(across) {
                continue;
            }
            let normal = across.unit();
            let far = from.dot(normal);
            let (s, t) = (from.dot(u) / u.dot(u).max(1e-6), from.dot(v) / v.dot(v).max(1e-6));
            if s.abs() > 0.55 || t.abs() > 0.55 {
                continue;
            }
            let (s, t) = (s.clamp(-0.5, 0.5), t.clamp(-0.5, 0.5));
            let share = [(0.5 - s) * (0.5 - t), (0.5 + s) * (0.5 - t), (0.5 + s) * (0.5 + t), (0.5 - s) * (0.5 + t)];
            let (mut wall, mut light) = (ZERO, 1.0 / joint.mass);
            for k in 0..4 {
                wall += c[k].speed * share[k];
                light += share[k] * share[k] / c[k].mass;
            }
            let way = if far < 0.0 { -normal } else { normal };
            let past = joint.speed - wall;
            let parting = past.dot(way);
            let deep = NEAR - far.abs();
            // Stiff enough to matter and soft enough for the step; it only
            // takes speed away and never throws things apart.
            let most = 0.08 / (light * dt * dt);
            let push = (most * deep * if parting > 0.0 { 0.2 } else { 1.0 } - 0.25 * parting.min(0.0) / (light * dt)).max(0.0);
            let slide = past - way * parting;
            let speed = slide.length();
            let grip = (FRICTION * push).min(0.25 * speed / (light * dt));
            let force = way * push - slide * (grip / speed.max(1e-9));
            points.joints[j as usize].push += force;
            for k in 0..4 {
                walls.joints[plate.corners[k] as usize].push -= force * share[k];
            }
            self.contacts += 1;
            self.rubbed += grip * speed * dt;
            if grip * speed > 2e6 {
                self.hot.push((joint.at, wall + slide * 0.5, grip * speed));
            }
        }
    }
}

fn fastest(s: &Shell, base: V3) -> f64 {
    s.joints.iter().filter(|j| j.plates > 0).fold(0.0, |m, j| m.max((j.speed - base).length()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::Metal;
    use crate::space::v3;

    /// A square sheet of 6 by 6 plates, standing upright at x.
    fn sheet(x: f64, shift: f64) -> Shell {
        let mut s = Shell { rib_height: 0.25, ..Shell::default() };
        s.metals.push(Metal { name: "steel".into(), density: 7850.0, yields: 355e6, stiffness: 18e9, tears: 0.15, necks: 0.0, quickens: 0.0, shatters: false });
        for i in 0..7 {
            for k in 0..7 {
                s.add_joint(v3(x, i as f64 * 2.0 + shift, k as f64 * 2.0 + shift));
            }
        }
        for i in 0..6 {
            for k in 0..6 {
                let a = i * 7 + k;
                s.add_plate([a, a + 7, a + 8, a + 1], 0, 0.02);
            }
        }
        s.finish(1e-3);
        s
    }

    /// A sheet that flies into another one pushes it along, never passes
    /// through unharmed, and the total movement stays the same.
    #[test]
    fn sheets_do_not_pass_through_each_other() {
        let (mut a, mut b) = (sheet(0.0, 0.0), sheet(3.0, 0.7));
        for j in &mut a.joints {
            j.speed.x = 10.0;
        }
        let before = a.motion().1;
        let mut touch = Touch::default();
        for _ in 0..1000 {
            a.pull();
            b.pull();
            touch.press(&mut a, &mut b, 1e-3);
            a.go(1e-3);
            b.go(1e-3);
        }
        let after = a.motion().1 + b.motion().1;
        assert!((after - before).length() < 1e-6 * before.length(), "{after:?}");
        assert!(b.motion().1.x > 0.4 * before.x);
        let middle = |s: &Shell| s.joints.iter().map(|j| j.at.x).sum::<f64>() / 49.0;
        assert!(middle(&a) < middle(&b));
    }
}
