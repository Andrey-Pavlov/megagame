//! Lets the pieces of a `lattice` lie on the ground and bump into each other.

use crate::blade::contact;
use crate::lattice::{shares, Lattice, Spot};
use crate::space::{v3, V3};

/// Everything feels this much thicker than it is, so that thin sheets can hold
/// something, and a point may be this far through before it is let go (metres).
const SKIN: f64 = 0.012;
const THROUGH: f64 = 0.05;
/// Deeper than this they do not part any faster (metres).
const EASE: f64 = 0.012;

/// A point of one piece that is close to a surface of another.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub point: Spot,
    pub face: Spot,
    /// Out of the surface, in the world.
    out: V3,
    /// Several touches on one light thing share the work, or it would be flung away.
    part: f64,
    grip: f64,
    /// Between two things that lie still: nothing to do.
    pub idle: bool,
}

/// Pushes against the ground at height 0, with grip.
pub fn ground(l: &mut Lattice, s: &Spot, grip: f64, dt: f64) -> bool {
    let at = l.place(s);
    if at.y >= 0.0 {
        return false;
    }
    let (speed, light) = (l.speed(s), l.lightness(s));
    let up = contact(-at.y, speed.y, light, dt);
    let flat = v3(speed.x, 0.0, speed.z);
    let rub = (grip * up).min(0.2 * flat.length() / (light * dt));
    l.push(s, v3(0.0, up, 0.0) - flat.unit() * rub);
    up > 0.0
}

/// Looks for places where separate pieces touch. Do this now and then. Outer
/// points of one piece are held against the real parts of the other, so things
/// can lie inside a hollow car.
pub fn find(l: &Lattice) -> Vec<Touch> {
    if l.bodies < 2 {
        return vec![];
    }
    let alive: Vec<u32> = (0..l.cells.len() as u32).filter(|i| l.cells[*i as usize].alive).collect();
    let edge = v3(SKIN, SKIN, SKIN);
    let boxes: Vec<(V3, V3)> = alive.iter().map(|i| l.bounds(*i)).map(|b| (b.0 - edge, b.1 + edge)).collect();
    let apart = |a: &(V3, V3), b: &(V3, V3)| {
        a.0.x > b.1.x || a.0.y > b.1.y || a.0.z > b.1.z || b.0.x > a.1.x || b.0.y > a.1.y || b.0.z > a.1.z
    };
    let mut found = vec![];
    // Neighbours in a line along x, so that most pairs are never looked at.
    let mut line: Vec<usize> = (0..alive.len()).collect();
    line.sort_by(|a, b| boxes[*a].0.x.total_cmp(&boxes[*b].0.x).then(a.cmp(b)));
    let mut pairs: Vec<Vec<usize>> = vec![vec![]; alive.len()];
    for (n, &i) in line.iter().enumerate() {
        for &k in line[n + 1..].iter().take_while(|k| boxes[**k].0.x <= boxes[i].1.x) {
            if l.body[alive[i] as usize] != l.body[alive[k] as usize] && !apart(&boxes[i], &boxes[k]) {
                pairs[i].push(k);
                pairs[k].push(i);
            }
        }
    }
    let grips: Vec<f64> = alive.iter().zip(&pairs).map(|(a, p)| if p.is_empty() { 0.0 } else { l.grip(*a) }).collect();
    let mut ways: Vec<(V3, f64)> = vec![];
    for (i, &b) in alive.iter().enumerate() {
        if pairs[i].is_empty() {
            continue;
        }
        pairs[i].sort_unstable();
        let (middle, table) = l.stretch(b);
        let back = table.undo();
        let out_of = back.flipped();
        for &k in &pairs[i] {
            let a = alive[k];
            let cell = &l.cells[b as usize];
            let local = |p: V3| back.of(p - middle) + v3(0.5, 0.5, 0.5);
            let other = &l.cells[a as usize];
            // The furthest a point can count as touching, in box lengths.
            let near = v3(1.0 / cell.size.x, 1.0 / cell.size.y, 1.0 / cell.size.z) * ((SKIN + 0.005) * 1.5);
            let from = local(l.world(a, (other.low + other.high) * 0.5));
            for p in &other.touch {
                let point = Spot { cell: a, share: shares(*p) };
                let at = l.place(&point);
                // Outside the box around the other one: no need to look closer.
                let (low, high) = &boxes[i];
                if at.x < low.x || at.y < low.y || at.z < low.z || at.x > high.x || at.y > high.y || at.z > high.z {
                    continue;
                }
                let q = local(at);
                let mut best = (THROUGH + SKIN, None);
                let mut stuff = 0;
                for (s, (low, high)) in cell.scraps.iter().zip(&cell.boxes) {
                    if q.x < low.x - near.x || q.y < low.y - near.y || q.z < low.z - near.z || q.x > high.x + near.x || q.y > high.y + near.y || q.z > high.z + near.z {
                        continue;
                    }
                    let centre = (*low + *high) * 0.5;
                    ways.clear();
                    ways.extend(s.shape.faces.iter().map(|f| {
                        let way = out_of.of(f.normal);
                        let steep = way.length();
                        (way * (1.0 / steep), (f.limit - f.normal.dot(q)) / steep)
                    }));
                    for (f, (out, deep)) in s.shape.faces.iter().zip(&ways) {
                        // Only sides that face the other piece push it back, so
                        // nothing is pulled through a thin sheet.
                        let deep = deep + SKIN;
                        if deep <= 0.0 || deep >= best.0 || f.normal.dot(from - centre) <= 0.0 {
                            continue;
                        }
                        let holds = ways.iter().all(|(o, d)| *d > if o.dot(*out) < -0.5 { -THROUGH } else { -0.005 });
                        if holds {
                            let up = f.limit - f.normal.dot(q);
                            best = (deep, Some((*out, q + f.normal * up)));
                            stuff = s.stuff;
                        }
                    }
                }
                if let Some((out, on)) = best.1 {
                    found.push(Touch { point, face: Spot { cell: b, share: shares(on) }, out, part: 1.0, grip: (l.friction.get(stuff as usize).copied().unwrap_or(0.3) + grips[k]) / 2.0, idle: false });
                }
            }
        }
    }
    let mut count = vec![0u32; l.cells.len()];
    for t in &found {
        count[t.point.cell as usize] += 1;
        count[t.face.cell as usize] += 1;
    }
    for t in &mut found {
        t.part = 3.0 / count[t.point.cell as usize].max(count[t.face.cell as usize]).max(3) as f64;
    }
    found
}

pub fn press(l: &mut Lattice, touches: &[Touch], dt: f64) {
    for t in touches {
        if t.idle || !l.cells[t.point.cell as usize].alive || !l.cells[t.face.cell as usize].alive {
            continue;
        }
        let deep = (l.place(&t.face) - l.place(&t.point)).dot(t.out) + SKIN;
        if deep <= 0.0 {
            continue;
        }
        let speed = l.speed(&t.point) - l.speed(&t.face);
        let light = l.lightness(&t.point) + l.lightness(&t.face);
        // Things that lie on each other are eased apart, never popped.
        let push = contact(deep.min(EASE), speed.dot(t.out), light, dt) * t.part;
        let slide = speed - t.out * speed.dot(t.out);
        let rub = (t.grip * push).min(0.2 * t.part * slide.length() / (light * dt));
        let force = t.out * push - slide.unit() * rub;
        l.push(&t.point, force);
        l.push(&t.face, -force);
    }
}
