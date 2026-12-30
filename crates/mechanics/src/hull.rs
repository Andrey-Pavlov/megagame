//! Builds a bendable vehicle body from a few outlines in a content file: a
//! lattice of joints and bars, its outer panels, and wheels on suspension.
//! A car, truck, bus or small ship only differs in the numbers.

use crate::bend::{BarKind, Frame};
use crate::datafile::Entry;
use crate::space::{v3, V3};
use std::collections::BTreeMap;

pub const BODY: u8 = 0;
pub const ARM: u8 = 1;
pub const SPRING: u8 = 2;

/// Eight joints around a piece of the body, numbered x + 2y + 4z.
#[derive(Clone, Debug)]
pub struct Cell {
    pub joints: [u32; 8],
    /// Part of the cabin, not of the lower body.
    pub cabin: bool,
    bars: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Panel {
    pub corners: [u32; 4],
    pub glass: bool,
    bars: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Wheel {
    pub joint: u32,
    pub radius: f64,
    pub width: f64,
    bars: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Hull {
    pub frame: Frame,
    pub cells: Vec<Cell>,
    pub panels: Vec<Panel>,
    pub wheels: Vec<Wheel>,
    /// Joints that show which way the body points: back, front, left, right.
    pub compass: [Vec<u32>; 4],
}

fn at(curve: &[(f64, f64)], x: f64) -> f64 {
    let n = curve.iter().position(|p| p.0 >= x).unwrap_or(curve.len() - 1);
    if n == 0 || curve[n].0 <= x {
        return curve[n].1;
    }
    let (a, b) = (curve[n - 1], curve[n]);
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

fn kind(e: &Entry, name: &str) -> Result<BarKind, String> {
    let words: Vec<f64> = e.text(name)?.split_whitespace().filter_map(|w| w.parse().ok()).collect();
    match words[..] {
        [stiffness, damping, springs_back, snaps, hardens] if words.iter().all(|w| *w >= 0.0) && stiffness > 0.0 => {
            Ok(BarKind { stiffness, damping, springs_back, snaps, hardens })
        }
        _ => Err(format!("[{}] '{name}' needs five numbers: stiffness damping springs_back snaps hardens", e.name)),
    }
}

impl Hull {
    /// x runs from the back (0) to the front, y is up, z is to the right.
    pub fn read(e: &Entry) -> Result<Hull, String> {
        let (bottom, deck, wide) = (e.curve("bottom")?, e.curve("deck")?, e.curve("half_width")?);
        let cabin = e.curve("cabin")?;
        let roof = e.curve("roof")?;
        let long = deck[deck.len() - 1].0;
        let count = |key: &str| e.above_zero(key).map(|v| (v as usize).clamp(1, 40));
        let (nx, ny, nz) = (count("cells_long")?, count("cells_high")?, count("cells_wide")?);
        let cabin_high = count("cabin_cells_high")?;
        let narrow = e.above_zero("roof_narrower")?;
        let wheel_radius = e.above_zero("wheel_radius")?;
        let axles = e.curve("wheels")?;
        let mut hull = Hull::default();
        hull.frame.kinds = vec![kind(e, "body")?, kind(e, "arms")?, kind(e, "springs")?];

        // Which boxes of the lattice are filled. The upper layers are the cabin.
        let station = |x: usize| long * x as f64 / nx as f64;
        let (from, to) = (cabin[0].0, cabin[cabin.len() - 1].0);
        let filled = |x: usize, y: usize, z: usize| {
            let middle = (station(x) + station(x + 1)) / 2.0;
            if y >= ny {
                return middle > from && middle < to;
            }
            let outside = z == 0 || z == nz - 1;
            let arch = axles.iter().any(|a| (middle - a.0).abs() < wheel_radius * 1.05);
            !(outside && y == 0 && arch)
        };
        let base: Vec<usize> = (0..=nx).filter(|x| {
            (*x > 0 && filled(x - 1, ny, 0)) || (*x < nx && filled(*x, ny, 0))
        }).collect();
        if base.len() < 2 {
            return Err(format!("[{}] 'cabin' is too short", e.name));
        }
        let (first, last) = (station(base[0]), station(base[base.len() - 1]));
        let place = |x: usize, y: usize, z: usize| {
            let (sx, side) = (station(x), z as f64 / nz as f64 * 2.0 - 1.0);
            let low = at(&bottom, sx);
            let top = at(&deck, sx);
            if y <= ny {
                return v3(sx, low + (top - low) * y as f64 / ny as f64, side * at(&wide, sx));
            }
            let up = (y - ny) as f64 / cabin_high as f64;
            let roof_x = roof[0].0 + (roof[roof.len() - 1].0 - roof[0].0) * (sx - first) / (last - first);
            v3(sx + (roof_x - sx) * up, top + (at(&roof, roof_x) - top) * up,
                side * at(&wide, sx) * (1.0 - up * (1.0 - narrow)))
        };
        let mut ids: BTreeMap<(usize, usize, usize), u32> = BTreeMap::new();
        let mut boxes = vec![];
        for x in 0..nx {
            for y in 0..ny + cabin_high {
                for z in 0..nz {
                    if !filled(x, y, z) {
                        continue;
                    }
                    let joints = std::array::from_fn(|n| {
                        let p = (x + (n & 1), y + (n >> 1 & 1), z + (n >> 2));
                        *ids.entry(p).or_insert_with(|| hull.frame.add_joint(place(p.0, p.1, p.2), 0.0))
                    });
                    boxes.push(((x, y, z), joints));
                }
            }
        }
        // Weight: the shell everywhere, plus heavy lumps such as an engine.
        let shell = e.above_zero("body_mass")?;
        let total: f64 = boxes.iter().map(|((_, y, _), _)| if *y >= ny { 0.4 } else { 1.0 }).sum();
        for ((_, y, _), joints) in &boxes {
            let m = shell * if *y >= ny { 0.4 } else { 1.0 } / total / 8.0;
            joints.iter().for_each(|j| hull.frame.joints[*j as usize].mass += m);
        }
        for lump in e.all("heavy") {
            let n: Vec<f64> = lump.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            let [mass, from, to] = n[..] else {
                return Err(format!("[{}] 'heavy' needs: mass from to", e.name));
            };
            let inside: Vec<u32> = ids.iter().filter(|(p, _)| {
                p.1 <= 1 && p.2 > 0 && p.2 < nz && station(p.0) >= from && station(p.0) <= to
            }).map(|(_, id)| *id).collect();
            for j in &inside {
                hull.frame.joints[*j as usize].mass += mass / inside.len() as f64;
            }
        }
        // Bars: every pair of corners within a box.
        let mut bars: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        let mut faces: BTreeMap<[u32; 4], (usize, [u32; 4], bool)> = BTreeMap::new();
        for ((_, y, _), joints) in &boxes {
            let mut mine = vec![];
            for i in 0..8 {
                for j in i + 1..8 {
                    let key = (joints[i].min(joints[j]), joints[i].max(joints[j]));
                    let id = *bars.entry(key).or_insert_with(|| {
                        hull.frame.add_bar(key.0, key.1, BODY);
                        hull.frame.bars.len() as u32 - 1
                    });
                    mine.push(id);
                }
            }
            // The six sides, corners in order around each, seen from outside.
            for (n, side) in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]].iter().enumerate() {
                let corners = side.map(|c: usize| joints[c]);
                let mut key = corners;
                key.sort_unstable();
                let glass = *y >= ny && n != 3;
                faces.entry(key).or_insert((0, corners, glass)).0 += 1;
            }
            hull.cells.push(Cell { joints: *joints, cabin: *y >= ny, bars: mine });
        }
        for (_, corners, glass) in faces.into_values().filter(|f| f.0 == 1) {
            let mut mine = vec![];
            for i in 0..4 {
                for j in i + 1..4 {
                    mine.push(bars[&(corners[i].min(corners[j]), corners[i].max(corners[j]))]);
                }
            }
            hull.panels.push(Panel { corners, glass, bars: mine });
        }
        // Wheels hang on the nearest joints: sideways bars are arms, upright ones are springs.
        let (mass, width) = (e.above_zero("wheel_mass")?, e.above_zero("wheel_width")?);
        let body = hull.frame.joints.len();
        for (x, side) in &axles {
            for z in [-side, *side] {
                let middle = v3(*x, wheel_radius, z);
                let joint = hull.frame.add_joint(middle, mass);
                let mut near: Vec<(f64, u32)> = (0..body)
                    .map(|j| ((hull.frame.joints[j].at - middle).length(), j as u32)).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let mut mine = vec![];
                let (mut arms, mut springs) = (0, 0);
                for (length, j) in near {
                    let up = (hull.frame.joints[j as usize].at.y - middle.y) / length;
                    let (which, left) = if up.abs() < 0.35 { (ARM, &mut arms) } else if up > 0.75 { (SPRING, &mut springs) } else { continue };
                    if *left >= if which == ARM { 5 } else { 3 } {
                        continue;
                    }
                    *left += 1;
                    mine.push(hull.frame.bars.len() as u32);
                    hull.frame.add_bar(joint, j, which);
                }
                hull.wheels.push(Wheel { joint, radius: wheel_radius, width, bars: mine });
            }
        }
        let pick = |test: &dyn Fn(&(usize, usize, usize)) -> bool| -> Vec<u32> {
            ids.iter().filter(|(p, _)| p.1 <= ny && test(p)).map(|(_, id)| *id).collect()
        };
        hull.compass = [
            pick(&|p| p.0 < nx / 2), pick(&|p| p.0 > nx - nx / 2),
            pick(&|p| p.2 < nz / 2), pick(&|p| p.2 > nz - nz / 2),
        ];
        Ok(hull)
    }

    fn middle_of(&self, joints: &[u32]) -> V3 {
        joints.iter().fold(v3(0.0, 0.0, 0.0), |s, j| s + self.frame.joints[*j as usize].at) * (1.0 / joints.len() as f64)
    }

    /// Directions of the body as it is now: forward, up, right.
    pub fn directions(&self) -> [V3; 3] {
        let [back, front, left, right] = &self.compass;
        let ahead = (self.middle_of(front) - self.middle_of(back)).unit();
        let side = self.middle_of(right) - self.middle_of(left);
        let up = side.cross(ahead).unit();
        [ahead, up, ahead.cross(up)]
    }

    fn held(&self, bars: &[u32], share: f64) -> bool {
        let snapped = bars.iter().filter(|b| self.frame.bars[**b as usize].snapped).count();
        (snapped as f64) < share * bars.len() as f64
    }

    pub fn cell_whole(&self, c: &Cell) -> bool {
        self.held(&c.bars, 0.5)
    }

    pub fn panel_whole(&self, p: &Panel) -> bool {
        self.held(&p.bars, if p.glass { 0.17 } else { 0.4 })
    }

    pub fn wheel_attached(&self, w: &Wheel) -> bool {
        self.held(&w.bars, 1.0)
    }

    /// Two tight solids around the hull as it is bent now: lower body with its
    /// wheels, and cabin. `along` is how far it will move in the next step, so
    /// that a row of cuts leaves a smooth edge.
    pub fn outline(&self, along: impl Fn(V3) -> V3) -> Vec<crate::carve::Tool> {
        let [ahead, up, right] = self.directions();
        let mut found = vec![];
        for cabin in [false, true] {
            let mut points = vec![];
            for c in self.cells.iter().filter(|c| c.cabin == cabin && self.cell_whole(c)) {
                points.extend(c.joints.iter().map(|j| self.frame.joints[*j as usize].at));
            }
            if !cabin {
                for w in self.wheels.iter().filter(|w| self.wheel_attached(w)) {
                    let at = self.frame.joints[w.joint as usize].at;
                    points.extend([at - up * w.radius, at + right * (w.width / 2.0), at - right * (w.width / 2.0)]);
                }
            }
            if points.is_empty() {
                continue;
            }
            let moved: Vec<V3> = points.iter().map(|p| along(*p)).collect();
            points.extend(moved);
            let mut ways = vec![ahead, -ahead, up, -up, right, -right];
            let slopes: &[(f64, f64)] = if cabin { &[(1.0, 1.0), (-1.0, 1.0)] } else { &[(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] };
            ways.extend(slopes.iter().map(|(a, u)| ahead * *a + up * *u));
            if cabin {
                ways.extend([up * 0.4 + right, up * 0.4 - right]);
            }
            found.push(crate::carve::wrap(&points, &ways));
        }
        found
    }

    /// Share of body bars that are bent or snapped.
    pub fn damage(&self) -> f64 {
        let body = self.frame.bars.iter().filter(|b| b.kind == BODY);
        let (mut all, mut bad) = (0, 0);
        for b in body {
            all += 1;
            bad += (b.snapped || b.bent() > 0.02) as usize;
        }
        bad as f64 / all as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAR: &str = include_str!("../../../content/vehicles.txt");

    /// The car from the content file has its full weight, four wheels, and a symmetric body.
    #[test]
    fn car_is_built_from_its_outline() {
        let e = &crate::datafile::read(CAR).unwrap()[0];
        let h = Hull::read(e).unwrap();
        let mut mass = e.number("body_mass").unwrap() + 4.0 * e.number("wheel_mass").unwrap();
        mass += e.all("heavy").map(|h| h.split(' ').next().unwrap().parse::<f64>().unwrap()).sum::<f64>();
        assert!((h.frame.mass() - mass).abs() < 1e-6);
        assert_eq!(h.wheels.len(), 4);
        let (middle, _, _) = h.frame.motion();
        assert!(middle.z.abs() < 1e-9 && middle.y > 0.4 && middle.y < 0.75, "{middle:?}");
        let [ahead, up, right] = h.directions();
        assert!(ahead.x > 0.99 && up.y > 0.99 && right.z > 0.99);
    }

    /// The solid used for cutting fits around every joint of the car.
    #[test]
    fn outline_wraps_the_car() {
        let h = Hull::read(&crate::datafile::read(CAR).unwrap()[0]).unwrap();
        let tools = h.outline(|p| p);
        for c in &h.cells {
            for j in c.joints {
                let p = h.frame.joints[j as usize].at;
                assert!(tools[c.cabin as usize].iter().all(|(n, l)| n.dot(p) <= l + 1e-9));
            }
        }
    }
}
