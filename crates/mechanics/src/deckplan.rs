//! Builds a structure with decks and rooms from a drawing in a text file: one
//! letter per square, one map per deck. Neighbouring squares with different
//! letters get a wall between them. Works for ships, stations, bunkers and
//! blocks of flats.

use crate::datafile::Entry;
use crate::shell::{Metal, Shell};
use crate::space::{v3, V3};
use std::collections::BTreeMap;

pub const OUTSIDE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Hull,
    Floor,
    Wall,
    /// Sticks out of the hull: solar wings, radiators, covers. Space on both sides.
    Wing,
}

#[derive(Clone, Debug)]
pub struct Space {
    pub letter: char,
    /// Squares it is made of, and their eight corners where those exist.
    pub squares: Vec<[usize; 3]>,
    pub boxes: Vec<[u32; 8]>,
    pub volume: f64,
    /// A corner near its middle, for cables and pipes.
    pub hub: u32,
}

/// A place in a wall or floor where people pass.
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub plate: u32,
    pub a: u32,
    pub b: u32,
}

#[derive(Clone, Debug)]
pub struct Built {
    pub shell: Shell,
    pub spaces: Vec<Space>,
    /// For each plate, the rooms on the side its normal points to and behind it.
    pub sides: Vec<[u32; 2]>,
    pub parts: Vec<Part>,
    pub doors: Vec<Door>,
    pub length: f64,
    pub width: f64,
    pub height: f64,
}

/// What a letter means for the building of walls.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// No floor between squares of this room that lie above each other.
    pub tall: String,
    /// Rooms without doors, such as tanks.
    pub closed: String,
    /// Rooms whose outer walls are windows.
    pub windows: String,
    /// Rooms that connect to everything next to them, and to each other up and down.
    pub halls: String,
    /// Rooms with their own kind of wall: metal and thickness, like "armour 0.04".
    pub walls: Vec<(char, String)>,
}

fn along(curve: &[(f64, f64)], x: f64) -> f64 {
    let after = curve.partition_point(|p| p.0 <= x);
    if after == 0 {
        return curve[0].1;
    }
    let Some(&(xb, b)) = curve.get(after) else { return curve[after - 1].1 };
    let (xa, a) = curve[after - 1];
    a + (b - a) * (x - xa) / (xb - xa)
}

/// Finds a sheet such as "armour 0.04": metal and thickness in metres.
fn sheet(e: &Entry, key: &str, metals: &[Metal]) -> Result<(u8, f64), String> {
    read_sheet(e.text(key)?, metals).map_err(|m| format!("[{}] '{key}' {m}", e.name))
}

fn read_sheet(text: &str, metals: &[Metal]) -> Result<(u8, f64), String> {
    let bad = || "must be a metal and a thickness".to_string();
    let (name, thick) = text.rsplit_once(' ').ok_or_else(bad)?;
    let metal = metals.iter().position(|m| m.name == name).ok_or_else(bad)?;
    Ok((metal as u8, thick.parse::<f64>().ok().filter(|t| *t > 0.0).ok_or_else(bad)?))
}

/// Thickness of the inner walls of an armoured part, compared with its outside.
const SPLINTER_WALL: f64 = 0.4;

/// `fine` splits every square into that many parts each way, for more detail.
/// `dt` is the step that will be used.
pub fn build(e: &Entry, rules: &Rules, metals: Vec<Metal>, fine: usize, dt: f64) -> Result<Built, String> {
    let (cell, tall) = (e.above_zero("square")?, e.above_zero("deck_height")?);
    let mut decks: Vec<Vec<Vec<char>>> = vec![];
    while let Some(rows) = Some(e.all(&format!("deck{}", decks.len() + 1)).map(|r| r.chars().collect()).collect::<Vec<Vec<char>>>()).filter(|r| !r.is_empty()) {
        decks.push(rows);
    }
    let (nx, nz, ny) = (decks.first().map_or(0, |d| d[0].len()), decks.first().map_or(0, |d| d.len()), decks.len());
    if nx == 0 || decks.iter().any(|d| d.len() != nz || d.iter().any(|r| r.len() != nx)) {
        return Err(format!("[{}] every deck needs equally many rows of equal length", e.name));
    }
    let taper = e.curve("width_along")?;
    let flare = e.curve("width_by_height")?;
    let thicker = e.curve("hull_thicker_along")?;
    let bulkheads: Vec<usize> = e.text("bulkheads")?.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    let bow = metals.iter().position(|m| m.name == e.text("bow_metal").unwrap_or("")).map(|m| m as u8);
    let bow_from = e.number("bow_from").unwrap_or(f64::MAX);
    let hull = sheet(e, "hull", &metals)?;
    let floor = sheet(e, "floor", &metals)?;
    let wall = sheet(e, "wall", &metals)?;
    let mut special = vec![];
    for (letter, text) in &rules.walls {
        special.push((*letter, read_sheet(text, &metals).map_err(|m| format!("wall of room {letter} {m}"))?));
    }
    // An outer belt of another material: "ceramic 0.05", from square to square.
    let belt = if e.text("belt").is_ok() { Some(sheet(e, "belt", &metals)?) } else { None };
    let belt_at: Vec<usize> = e.text("belt_at").unwrap_or("").split_whitespace().filter_map(|w| w.parse().ok()).collect();
    // Armour only over rooms that matter: "armour 0.1", and their letters.
    let armour = if e.text("armour").is_ok() { Some(sheet(e, "armour", &metals)?) } else { None };
    let armoured = e.text("armour_rooms").unwrap_or("").to_string();
    let window = sheet(e, "window", &metals)?;
    let letter = |x: usize, y: usize, z: usize| decks[y][z][x];

    // Squares with the same letter that touch are one room, up to a bulkhead.
    let at = |x: usize, y: usize, z: usize| (y * nz + z) * nx + x;
    let mut room = vec![OUTSIDE; nx * ny * nz];
    let mut spaces: Vec<Space> = vec![];
    for y in 0..ny {
        for z in 0..nz {
            for x in 0..nx {
                let l = letter(x, y, z);
                if l == '.' || room[at(x, y, z)] != OUTSIDE {
                    continue;
                }
                let id = spaces.len() as u32;
                let (mut squares, mut todo) = (vec![], vec![[x, y, z]]);
                room[at(x, y, z)] = id;
                while let Some([x, y, z]) = todo.pop() {
                    squares.push([x, y, z]);
                    let mut look = |xx: usize, yy: usize, zz: usize| {
                        if xx < nx && yy < ny && zz < nz && letter(xx, yy, zz) == l && room[at(xx, yy, zz)] == OUTSIDE {
                            room[at(xx, yy, zz)] = id;
                            todo.push([xx, yy, zz]);
                        }
                    };
                    if !bulkheads.contains(&(x + 1)) {
                        look(x + 1, y, z);
                    }
                    if !bulkheads.contains(&x) {
                        look(x.wrapping_sub(1), y, z);
                    }
                    look(x, y, z + 1);
                    look(x, y, z.wrapping_sub(1));
                    if rules.tall.contains(l) {
                        look(x, y + 1, z);
                        look(x, y.wrapping_sub(1), z);
                    }
                }
                squares.sort_unstable();
                spaces.push(Space { letter: l, squares, boxes: vec![], volume: 0.0, hub: 0 });
            }
        }
    }

    let mut shell = Shell { metals, rib_height: e.above_zero("rib_height")?, ..Shell::default() };
    let mut joints: BTreeMap<[usize; 3], u32> = BTreeMap::new();
    let f = fine as f64;
    let place = |[i, k, j]: [usize; 3]| -> V3 {
        let (x, y) = (i as f64 / f, k as f64 / f);
        let wide = along(&taper, x) * along(&flare, y);
        v3((x - nx as f64 / 2.0) * cell, (y - ny as f64 / 2.0) * tall, (j as f64 / f - nz as f64 / 2.0) * cell * wide)
    };
    let who = |x: isize, y: isize, z: isize| {
        if x < 0 || y < 0 || z < 0 || x >= nx as isize || y >= ny as isize || z >= nz as isize {
            OUTSIDE
        } else {
            room[at(x as usize, y as usize, z as usize)]
        }
    };
    let (mut sides, mut parts, mut doors) = (vec![], vec![], vec![]);
    let mut has_door = std::collections::BTreeSet::new();
    let is = |set: &str, r: u32| r != OUTSIDE && set.contains(spaces[r as usize].letter);
    for y in 0..=ny {
        for z in 0..=nz {
            for x in 0..=nx {
                let here = [x, y, z];
                for axis in 0..3 {
                    // Axis order here is x, y (up), z.
                    let limit = [nx, ny, nz];
                    if (0..3).any(|a| a != axis && here[a] >= limit[a]) {
                        continue;
                    }
                    let mut low = [x as isize, y as isize, z as isize];
                    let front = who(low[0], low[1], low[2]);
                    low[axis] -= 1;
                    let back = who(low[0], low[1], low[2]);
                    let split = axis == 1 && front != OUTSIDE && !is(&rules.tall, front);
                    if front == back && !split {
                        continue;
                    }
                    let outer = front == OUTSIDE || back == OUTSIDE;
                    let inner = if front == OUTSIDE { back } else { front };
                    let kind = if outer { Part::Hull } else if axis == 1 { Part::Floor } else { Part::Wall };
                    let (mut metal, mut thick) = match kind {
                        Part::Hull if axis != 1 && is(&rules.windows, inner) => window,
                        Part::Hull => hull,
                        Part::Floor => floor,
                        Part::Wall | Part::Wing => wall,
                    };
                    if kind != Part::Hull {
                        // The strongest wall that either room asks for.
                        for r in [front, back] {
                            let l = spaces[r as usize].letter;
                            for (_, own) in special.iter().filter(|s| s.0 == l) {
                                let hold = |(m, t): (u8, f64)| shell.metals[m as usize].yields * t;
                                if hold(*own) > hold((metal, thick)) || (metal, thick) == if axis == 1 { floor } else { wall } {
                                    (metal, thick) = *own;
                                }
                            }
                        }
                    }
                    // Inner walls of an armoured box stop splinters.
                    if let (Some((m, t)), true) = (armour, kind != Part::Hull && is(&armoured, front) != is(&armoured, back)) {
                        (metal, thick) = (m, t * SPLINTER_WALL);
                    }
                    if kind == Part::Hull {
                        thick *= along(&thicker, x as f64);
                        if let (Some(belt), [from, to, deck], true) = (belt, &belt_at[..], axis == 2) {
                            if (*from..*to).contains(&x) && y + 1 == *deck {
                                (metal, thick) = belt;
                            }
                        }
                        metal = bow.filter(|_| x as f64 >= bow_from).unwrap_or(metal);
                        if let (Some(plate), true) = (armour, is(&armoured, inner)) {
                            (metal, thick) = plate;
                        }
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let mut first = None;
                    for du in 0..fine {
                        for dv in 0..fine {
                            let corner = |cu: usize, cv: usize| {
                                let mut c = [x * fine, y * fine, z * fine];
                                c[u] += du + cu;
                                c[v] += dv + cv;
                                c
                            };
                            let four = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)]
                                .map(|c| *joints.entry(c).or_insert_with(|| shell.add_joint(place(c))));
                            let id = shell.add_plate(four, metal, thick);
                            if first.is_none() {
                                first = Some(id);
                            }
                            sides.push([front, back]);
                            parts.push(kind);
                        }
                    }
                    let pair = (front.min(back), front.max(back));
                    let hall = is(&rules.halls, front) && is(&rules.halls, back);
                    let pass = if axis == 1 { hall } else { is(&rules.halls, front) || is(&rules.halls, back) };
                    if !outer && pass && !is(&rules.closed, front) && !is(&rules.closed, back) && has_door.insert(pair) {
                        doors.push(Door { plate: first.unwrap(), a: front, b: back });
                    }
                }
            }
        }
    }
    // Wings: "solar cell 0.004 2 10 4 5" is metal (words), thickness, from and to
    // square, height in decks, and how many squares it sticks out on both sides.
    for text in e.all("wing") {
        let words: Vec<&str> = text.split_whitespace().collect();
        let bad = || format!("[{}] wing '{text}'", e.name);
        let (name, rest) = words.split_at(words.len().saturating_sub(5));
        let numbers: Vec<f64> = rest.iter().filter_map(|w| w.parse().ok()).collect();
        let (metal, &[thick, from, to, deck, long]) = (shell.metals.iter().position(|m| m.name == name.join(" ")).ok_or_else(bad)?, &numbers[..]) else { return Err(bad()) };
        let (from, to, k) = (from as usize * fine, to as usize * fine, deck as usize * fine);
        for low in [true, false] {
            // The outermost joint at every place along the ship.
            let edge = |i: usize| {
                let all = (0..=nz * fine).filter(|j| joints.contains_key(&[i, k, *j]));
                if low { all.min() } else { all.max() }.map(|j| joints[&[i, k, j]])
            };
            let mut row: Vec<u32> = (from..=to).map(|i| edge(i).ok_or_else(bad)).collect::<Result<_, _>>()?;
            for _ in 0..long as usize * fine {
                let out: Vec<u32> = row.iter().map(|j| {
                    let at = shell.joints[*j as usize].at + v3(0.0, 0.0, if low { -cell } else { cell } / f);
                    shell.add_joint(at)
                }).collect();
                for n in 0..row.len() - 1 {
                    shell.add_plate([row[n], row[n + 1], out[n + 1], out[n]], metal as u8, thick);
                    sides.push([OUTSIDE, OUTSIDE]);
                    parts.push(Part::Wing);
                }
                row = out;
            }
        }
    }
    for s in &mut spaces {
        for &[x, y, z] in &s.squares {
            let corner = |i: usize| joints.get(&[(x + (i & 1)) * fine, (y + (i >> 1 & 1)) * fine, (z + (i >> 2)) * fine]).copied();
            let all: Vec<u32> = (0..8).filter_map(corner).collect();
            if let Ok(eight) = <[u32; 8]>::try_from(all) {
                s.volume += box_volume(&shell, &eight);
                s.boxes.push(eight);
            }
        }
        if s.boxes.is_empty() {
            return Err(format!("[{}] room '{}' is too hollow", e.name, s.letter));
        }
        s.volume *= s.squares.len() as f64 / s.boxes.len() as f64;
        s.hub = s.boxes[s.boxes.len() / 2][0];
    }
    shell.finish(dt);
    let size = [nx as f64 * cell, nz as f64 * cell, ny as f64 * tall];
    Ok(Built { shell, spaces, sides, parts, doors, length: size[0], width: size[1], height: size[2] })
}

/// Volume of a box whose corners may have moved.
pub fn box_volume(shell: &Shell, corners: &[u32; 8]) -> f64 {
    let p = corners.map(|c| shell.joints[c as usize].at);
    let edge = |step: usize| {
        let mut sum = crate::space::ZERO;
        for i in (0..8).filter(|i| i & step == 0) {
            sum += p[i | step] - p[i];
        }
        sum * 0.25
    };
    edge(1).cross(edge(2)).dot(edge(4)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drawing of two decks gives the right rooms, walls, doors and volume.
    #[test]
    fn a_drawing_becomes_rooms() {
        let text = "[box]\nsquare = 2\ndeck_height = 3\nhull = steel 0.02\nfloor = steel 0.01\nwall = steel 0.01\nwindow = steel 0.01\n\
            width_along = 0:1\nwidth_by_height = 0:1\nhull_thicker_along = 0:1\nbulkheads = 4\nrib_height = 0.2\n\
            deck1 = aaaaaa\ndeck1 = hhhhhh\ndeck2 = bbb...\ndeck2 = hhh...";
        let e = crate::datafile::read(text).unwrap();
        let metal = Metal { name: "steel".into(), density: 7850.0, yields: 355e6, stiffness: 18e9, tears: 0.15, necks: 0.0, quickens: 0.0, shatters: false };
        let rules = Rules { halls: "h".into(), ..Rules::default() };
        for fine in [1, 2] {
            let b = build(&e[0], &rules, vec![metal.clone()], fine, 0.001).unwrap();
            // Below: a and h, each split by the bulkhead. Above: b and h.
            assert_eq!(b.spaces.len(), 6);
            assert!((b.spaces.iter().map(|s| s.volume).sum::<f64>() - 18.0 * 12.0).abs() < 1e-6);
            // Hall to room three times, hall to hall once along and once up.
            assert_eq!(b.doors.len(), 5);
            assert_eq!(b.shell.parts().1.len(), 1);
        }
    }
}
