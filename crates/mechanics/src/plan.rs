//! Turns a list of simple shapes from a content file into true solids. Later
//! shapes replace earlier ones, and "air" only takes away, so a door is a box
//! of air.
//!
//!   part = box brick    x y z  length height depth
//!   part = wedge brick  x y z  length height depth             triangle, ridge along z
//!   part = gable tiles  x y z  length height depth  thickness  roof, ridge along z
//!
//! Ending a part with "times 12 0 0 0.8" makes a row of 12, each 0.8 further along z.

use crate::breakable::Stuff;
use crate::carve::{cuboid, Shape, Tool};
use crate::datafile::Entry;
use crate::space::{v3, V3};

/// Cuts a long solid into equal parts, so that it can bend and break there.
pub fn divide(shape: Shape, longest: f64) -> Vec<Shape> {
    let mut list = vec![shape];
    for axis in 0..3 {
        let mut next = vec![];
        for s in list {
            let (low, high) = s.bounds();
            let (low, high) = (low.array()[axis], high.array()[axis]);
            let parts = ((high - low) / longest).ceil().max(1.0) as i32;
            let mut rest = Some(s);
            for n in 1..parts {
                let Some(r) = rest else { break };
                let (below, above) = r.split(V3::axis(axis), low + (high - low) * n as f64 / parts as f64, false);
                next.extend(below);
                rest = above;
            }
            next.extend(rest);
        }
        list = next;
    }
    list
}

pub fn read(e: &Entry, stuffs: &[Stuff]) -> Result<Vec<(Shape, u8)>, String> {
    let mut list: Vec<(Shape, u8)> = vec![];
    let longest = e.above_zero("longest_piece")?;
    for line in e.all("part") {
        let bad = |why: &str| format!("[{}] part '{line}': {why}", e.name);
        let (line, row) = line.split_once("times").unwrap_or((line, "1 0 0 0"));
        let row: Vec<f64> = row.split_whitespace().filter_map(|w| w.parse().ok()).filter(|v| (0.0..=500.0).contains(v)).collect();
        let [count, step_x, step_y, step_z] = row[..] else { return Err(bad("needs four numbers after 'times'")) };
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() < 2 {
            return Err(bad("needs a shape and a material"));
        }
        let n: Vec<f64> = words[2..].iter().map(|w| w.parse::<f64>().ok().filter(|v| (0.0..=500.0).contains(v)))
            .collect::<Option<_>>().ok_or(bad("needs numbers from 0 to 500"))?;
        if n.len() != if words[0] == "gable" { 7 } else { 6 } {
            return Err(bad("has the wrong count of numbers"));
        }
        let stuff = match words[1] {
            "air" => None,
            name => Some(stuffs.iter().position(|s| s.name == name).ok_or(bad("has an unknown material"))? as u8),
        };
        for turn in 0..count as i32 {
        let low = v3(n[0], n[1], n[2]) + v3(step_x, step_y, step_z) * turn as f64;
        let size = v3(n[3], n[4], n[5]);
        // One slope: everything below a line that starts at `edge` and rises towards the ridge.
        let slope = |way: f64, up: f64, height: f64| {
            let normal = v3(-way * height, size.x / 2.0, 0.0).unit();
            let edge = v3(if way > 0.0 { low.x } else { low.x + size.x }, low.y + up, low.z);
            (normal, normal.dot(edge))
        };
        let flip = |(n, l): (V3, f64)| (-n, -l);
        let tools: Vec<Tool> = match words[0] {
            "box" => vec![cuboid(low, low + size)],
            "wedge" => {
                let mut t = cuboid(low, low + size);
                t.extend([slope(1.0, 0.0, size.y), slope(-1.0, 0.0, size.y)]);
                vec![t]
            }
            "gable" => [1.0, -1.0].iter().map(|way| {
                let rise = size.y - n[6];
                let mut t = cuboid(low, low + size);
                let ridge = low.x + size.x / 2.0;
                t.extend([slope(*way, n[6], rise), flip(slope(*way, 0.0, rise)), (v3(*way, 0.0, 0.0), way * ridge)]);
                t
            }).collect(),
            _ => return Err(bad("unknown shape")),
        };
        for tool in tools {
            let shape = Shape::from_sides(&tool).ok_or(bad("has no size"))?;
            list = list.into_iter().flat_map(|(s, stuff)| match s.minus(&tool) {
                Some(rest) => rest.into_iter().filter(|r| r.volume() > 1e-6).map(|r| (r, stuff)).collect(),
                None => vec![(s, stuff)],
            }).collect();
            if let Some(stuff) = stuff {
                list.push((shape, stuff));
            }
        }
        }
    }
    let mut list: Vec<(Shape, u8)> = list.into_iter()
        .flat_map(|(s, stuff)| divide(s, longest).into_iter().map(move |s| (s, stuff))).collect();
    if list.is_empty() || list.len() > 50_000 {
        return Err(format!("[{}] is empty or too big", e.name));
    }
    list.iter_mut().flat_map(|(s, _)| &mut s.faces).for_each(|f| f.raw = false);
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall with a door has exactly the volume of the wall minus the door.
    #[test]
    fn door_is_cut_out() {
        let stuffs = crate::build::read_stuffs("[brick]\ndensity=1\nstiffness=1\npull_strength=1\ncrush_strength=1\nshear_strength=1\ngrip=1").unwrap();
        let read = |t: &str| read(&crate::datafile::read(t).unwrap()[0], &stuffs);
        let volume = |t: &str| read(t).unwrap().iter().map(|p| p.0.volume()).sum::<f64>();
        let wall = "[wall]\nlongest_piece = 1\npart = box brick 0 0 0 3 2.5 0.2\npart = box air 1 0 0 0.9 2 0.2";
        assert!((volume(wall) - (3.0 * 2.5 - 0.9 * 2.0) * 0.2).abs() < 1e-9);
        assert!((volume("[w]\nlongest_piece = 1\npart = wedge brick 0 0 0 4 2 1") - 4.0).abs() < 1e-9);
        assert!((volume("[r]\nlongest_piece = 1\npart = gable brick 0 0 0 4 2 1 0.5") - 2.0).abs() < 1e-9);
        assert!(read("[w]\nlongest_piece = 1\npart = box jelly 0 0 0 1 1 1").is_err());
    }
}
