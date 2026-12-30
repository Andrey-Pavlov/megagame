//! Lets the pieces of a `lattice` lie on the ground and bump into each other.

use crate::blade::contact;
use crate::lattice::{shares, Lattice, Spot};
use crate::space::{v3, V3};

/// How deep pieces may sink before it counts as a mix-up instead of a bump.
const DEEPEST: f64 = 0.15;

/// A point of one piece that is close to a surface of another.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    point: Spot,
    face: Spot,
    /// Out of the surface, in the world.
    out: V3,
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

/// Looks for places where separate pieces touch. Do this now and then.
pub fn find(l: &Lattice) -> Vec<Touch> {
    if l.bodies < 2 {
        return vec![];
    }
    let alive: Vec<u32> = (0..l.cells.len() as u32).filter(|i| l.cells[*i as usize].alive).collect();
    let boxes: Vec<(V3, V3)> = alive.iter().map(|i| l.bounds(*i)).collect();
    let apart = |a: &(V3, V3), b: &(V3, V3)| {
        a.0.x > b.1.x || a.0.y > b.1.y || a.0.z > b.1.z || b.0.x > a.1.x || b.0.y > a.1.y || b.0.z > a.1.z
    };
    let mut found = vec![];
    for (i, &b) in alive.iter().enumerate() {
        let mut ready = None;
        for (k, &a) in alive.iter().enumerate() {
            if l.body[a as usize] == l.body[b as usize] || apart(&boxes[i], &boxes[k]) {
                continue;
            }
            let (middle, back, cell) = ready.get_or_insert_with(|| {
                let (middle, table) = l.stretch(b);
                (middle, table.undo(), &l.cells[b as usize])
            });
            for p in &l.cells[a as usize].touch {
                let point = Spot { cell: a, share: shares(*p) };
                let at = l.place(&point);
                let q = back.of(at - *middle) + v3(0.5, 0.5, 0.5);
                // The nearest free surface: a cut, or an outside without a neighbour.
                let mut best = (DEEPEST, None);
                let mut inside = true;
                for (n, limit) in &cell.sides {
                    let steep = back.flipped().of(*n);
                    let deep = (limit - n.dot(q)) / steep.length();
                    inside &= deep > 0.0;
                    if deep < best.0 {
                        best = (deep, Some((steep.unit(), *n, limit - n.dot(q))));
                    }
                }
                for side in 0..6 {
                    let axis = side / 2;
                    let n = V3::axis(axis) * if side % 2 == 1 { 1.0 } else { -1.0 };
                    let limit = if side % 2 == 1 { cell.high.array()[axis] } else { -cell.low.array()[axis] };
                    let steep = back.flipped().of(n);
                    let deep = (limit - n.dot(q)) / steep.length();
                    inside &= deep > 0.0;
                    if cell.open[side] && deep < best.0 {
                        best = (deep, Some((steep.unit(), n, limit - n.dot(q))));
                    }
                }
                if let (true, Some((out, n, off))) = (inside, best.1) {
                    found.push(Touch { point, face: Spot { cell: b, share: shares(q + n * off) }, out });
                }
            }
        }
    }
    found
}

pub fn press(l: &mut Lattice, touches: &[Touch], grip: f64, dt: f64) {
    for t in touches {
        if !l.cells[t.point.cell as usize].alive || !l.cells[t.face.cell as usize].alive {
            continue;
        }
        let deep = (l.place(&t.face) - l.place(&t.point)).dot(t.out);
        if deep <= 0.0 {
            continue;
        }
        let speed = l.speed(&t.point) - l.speed(&t.face);
        let light = l.lightness(&t.point) + l.lightness(&t.face);
        let push = contact(deep, speed.dot(t.out), light, dt);
        let slide = speed - t.out * speed.dot(t.out);
        let rub = (grip * push).min(0.2 * slide.length() / (light * dt));
        let force = t.out * push - slide.unit() * rub;
        l.push(&t.point, force);
        l.push(&t.face, -force);
    }
}
