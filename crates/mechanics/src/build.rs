//! Turns a list of simple shapes from a content file into cells. Later shapes
//! replace earlier ones, and "air" takes cells away, so a door is a box of air.
//!
//!   part = box brick  x y z  length height depth
//!   part = gable tiles  x y z  length height depth  thickness
//!
//! A gable is a roof with its ridge along z.

use crate::breakable::Stuff;
use crate::cells::{bit, Grid, SIDE};
use crate::datafile::Entry;

pub type Plan = (Grid, Vec<([i32; 3], u64, [u8; 64])>);

pub fn read(e: &Entry, stuffs: &[Stuff]) -> Result<Plan, String> {
    let cell = e.above_zero("cell")?;
    let mut parts = vec![];
    let mut size = [0i32; 3];
    for line in e.all("part") {
        let bad = |why: &str| format!("[{}] part '{line}': {why}", e.name);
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
        let cells = |v: f64| (v / cell).round() as i32;
        let low = [cells(n[0]), cells(n[1]), cells(n[2])];
        let long = [cells(n[3]), cells(n[4]), cells(n[5])];
        for i in 0..3 {
            size[i] = size[i].max(low[i] + long[i]);
        }
        match words[0] {
            "box" => parts.push((stuff, low, long, 0)),
            "gable" => parts.push((stuff, low, long, cells(n[6]).max(1))),
            _ => return Err(bad("unknown shape")),
        }
    }
    let blocks = size.map(|s| (s + SIDE - 1) / SIDE);
    if blocks.iter().map(|b| *b as i64).product::<i64>() > 2_000_000 || blocks.contains(&0) {
        return Err(format!("[{}] is empty or too big", e.name));
    }
    let place = |b: [i32; 3]| ((b[2] * blocks[1] + b[1]) * blocks[0] + b[0]) as usize;
    let mut all = vec![(0u64, [0u8; 64]); (blocks[0] * blocks[1] * blocks[2]) as usize];
    for (stuff, low, long, thick) in parts {
        for z in 0..long[2] {
            for y in 0..long[1] {
                for x in 0..long[0] {
                    if thick > 0 {
                        // Height of the roof here, rising from both edges to the ridge.
                        let edge = x.min(long[0] - 1 - x);
                        let top = (edge + 1) * long[1] * 2 / long[0];
                        if y >= top.max(thick) || y < top - thick {
                            continue;
                        }
                    }
                    let p = [low[0] + x, low[1] + y, low[2] + z];
                    let b = &mut all[place(p.map(|v| v / SIDE))];
                    let c = bit(p[0] % SIDE, p[1] % SIDE, p[2] % SIDE);
                    match stuff {
                        Some(s) => {
                            b.0 |= 1 << c;
                            b.1[c] = s;
                        }
                        None => b.0 &= !(1 << c),
                    }
                }
            }
        }
    }
    let mut list = vec![];
    for z in 0..blocks[2] {
        for y in 0..blocks[1] {
            for x in 0..blocks[0] {
                let (mask, stuff) = all[place([x, y, z])];
                if mask != 0 {
                    list.push(([x, y, z], mask, stuff));
                }
            }
        }
    }
    Ok((Grid::new(cell, blocks), list))
}

pub fn read_stuffs(text: &str) -> Result<Vec<Stuff>, String> {
    crate::datafile::read(text)?.iter().map(|e| {
        Ok(Stuff {
            name: e.name.clone(),
            density: e.above_zero("density")?,
            stiffness: e.above_zero("stiffness")?,
            pull_strength: e.above_zero("pull_strength")?,
            crush_strength: e.above_zero("crush_strength")?,
            shear_strength: e.above_zero("shear_strength")?,
            grip: e.number("grip")?,
        })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wall with a door has exactly the cells of the wall minus those of the door.
    #[test]
    fn door_is_cut_out() {
        let stuffs = read_stuffs("[brick]\ndensity=1\nstiffness=1\npull_strength=1\ncrush_strength=1\nshear_strength=1\ngrip=1").unwrap();
        let text = "[wall]\ncell = 0.1\npart = box brick 0 0 0 3 2.5 0.2\npart = box air 1 0 0 0.9 2 0.2";
        let (_, list) = read(&crate::datafile::read(text).unwrap()[0], &stuffs).unwrap();
        let cells: u32 = list.iter().map(|b| b.1.count_ones()).sum();
        assert_eq!(cells, 30 * 25 * 2 - 9 * 20 * 2);
        assert!(read(&crate::datafile::read("[w]\ncell=0.1\npart = box jelly 0 0 0 1 1 1").unwrap()[0], &stuffs).is_err());
    }
}
