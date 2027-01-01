//! Reads the car and the house from the content files and builds their solids.

use crate::scene::{read_stuff, FormId, Land, Link, Scene, SolidId, StuffId, TankId, Vessel};
use mechanics::{
    carve::{beam, cuboid, Shape}, datafile::{read, Entry}, leak::Tank, pierce::{cut, plate, Piece, DUST},
    space::{v3, V3, ZERO},
};

const DRUM_SIDES: usize = 20;

pub(crate) fn list(e: &Entry, key: &str) -> Result<Vec<Vec<f64>>, String> {
    let bad = || format!("[{}] cannot read '{key}'", e.name);
    e.text(key)?
        .split_whitespace()
        .map(|w| w.split([',', ':']).map(|n| n.parse::<f64>().map_err(|_| bad())).collect())
        .collect()
}

pub(crate) fn point(p: &[f64]) -> Option<V3> {
    (p.len() == 3).then(|| v3(p[0], p[1], p[2]))
}

fn drum(c: V3, radius: f64, half: f64) -> Vec<(V3, f64)> {
    beam(c - v3(0.0, 0.0, half), c + v3(0.0, 0.0, half), radius, DRUM_SIDES)
}

/// The solid pieces of one part, and the room inside it if it is hollow.
fn part(e: &Entry, flip: f64) -> Result<(Vec<Piece>, Option<Piece>), String> {
    let bad = |k: &str| format!("[{}] cannot build this '{k}'", e.name);
    let side = |p: V3| v3(p.x, p.y, p.z * flip);
    let mut inside = None;
    let mut pieces;
    if e.text("plate").is_ok() {
        let l = list(e, "plate")?;
        let c: Option<Vec<V3>> = l[1..].iter().map(|p| point(p).map(side)).collect();
        let c = c.filter(|c| c.len() > 2).ok_or(bad("plate"))?;
        pieces = vec![Piece::new(plate(l[0][0], &c).ok_or(bad("plate"))?)];
    } else if e.text("drum").is_ok() {
        let l = list(e, "drum")?;
        let (Some(c), [_, r, w, hole]) = (point(&l[0]).map(side), &l[..]) else { return Err(bad("drum")) };
        pieces = vec![Piece::new(Shape::from_sides(&drum(c, r[0], w[0] / 2.0)).ok_or(bad("drum"))?)];
        cut(&mut pieces, &drum(c, hole[0], w[0]), DUST);
    } else if e.text("pole").is_ok() {
        // Upright and round: bottles, plates, lamps. `pipe` is the radius of a
        // hole through it, `cup` a wall that leaves the top open.
        let l = list(e, "pole")?;
        let (Some(c), [_, r, h]) = (point(&l[0]).map(side), &l[..]) else { return Err(bad("pole")) };
        let round = |low: f64, high: f64, r: f64| beam(c + v3(0.0, low, 0.0), c + v3(0.0, high, 0.0), r, if r < 0.02 { 6 } else { 12 });
        let (r, h) = (r[0], h[0]);
        pieces = vec![Piece::new(Shape::from_sides(&round(0.0, h, r)).ok_or(bad("pole"))?)];
        for (key, high) in [("hollow", 1.0), ("cup", -1.0)] {
            if e.text(key).is_ok() {
                let t = e.above_zero(key)?;
                cut(&mut pieces, &round(t, h - high * t, r - t), DUST);
            }
        }
        if e.text("pipe").is_ok() {
            cut(&mut pieces, &round(-0.01, h + 0.01, e.above_zero("pipe")?), DUST);
        }
    } else {
        let l = list(e, "box")?;
        let (Some(a), Some(b)) = (l.first().and_then(|p| point(p)), l.get(1).and_then(|p| point(p))) else {
            return Err(bad("box"));
        };
        let (a, b) = (side(a), side(b));
        let (low, high) = (a.min(b), a.max(b));
        if low.x >= high.x || low.y >= high.y || low.z >= high.z {
            return Err(bad("box"));
        }
        pieces = vec![Piece::new(Shape::cuboid(low, high))];
        if e.text("hollow").is_ok() {
            let t = e.above_zero("hollow")?;
            let w = v3(t, t, t);
            inside = Some(Piece::new(Shape::cuboid(low + w, high - w)));
            cut(&mut pieces, &cuboid(low + w, high - w), DUST);
        }
        if e.text("ring").is_ok() {
            // A round wheel out of a flat box: outside first, then the middle.
            let (m, r) = ((low + high) * 0.5, e.above_zero("ring")?);
            let x = v3(high.x - low.x, 0.0, 0.0);
            pieces = vec![Piece::new(Shape::from_sides(&beam(v3(low.x, m.y, m.z), v3(high.x, m.y, m.z), (high.y - low.y) / 2.0, 14)).ok_or(bad("ring"))?)];
            cut(&mut pieces, &beam(m - x, m + x, r, 14), DUST);
        }
    }
    if e.text("arch").is_ok() {
        for a in list(e, "arch")? {
            let [x, y, r] = a[..] else { return Err(bad("arch")) };
            cut(&mut pieces, &drum(v3(x, y, 0.0), r, 5.0), DUST);
        }
    }
    // Only later damage counts as a fresh cut.
    for f in pieces.iter_mut().flat_map(|p| &mut p.change().faces) {
        f.raw = false;
    }
    Ok((pieces, inside))
}

/// Divides pieces along a grid that starts at their lowest corner.
fn panels(pieces: Vec<Piece>, size: V3) -> Vec<Vec<Piece>> {
    let far = v3(1e9, 1e9, 1e9);
    let (low, high) = pieces.iter().fold((far, -far), |(l, h), p| (l.min(p.low), h.max(p.high)));
    let mut all = pieces;
    for axis in 0..3 {
        let (from, long) = (low.array()[axis], (high - low).array()[axis]);
        // Whole panels: a bit larger rather than one narrow strip at the end.
        let many = (long / size.array()[axis]).round().max(1.0) as usize;
        for k in 1..many {
            let (n, at) = (V3::axis(axis), from + long * k as f64 / many as f64);
            all = all.into_iter().flat_map(|p| {
                if p.high.array()[axis] <= at + 1e-6 || p.low.array()[axis] >= at - 1e-6 {
                    return vec![p];
                }
                let (a, b) = p.shape.split(n, at, false);
                a.into_iter().chain(b).map(Piece::new).collect()
            }).collect();
        }
    }
    let cell = |p: &Piece| -> [usize; 3] {
        let m = (p.low + p.high) * 0.5;
        std::array::from_fn(|k| {
            let long = (high - low).array()[k];
            ((m.array()[k] - low.array()[k]) / long * (long / size.array()[k]).round().max(1.0)) as usize
        })
    };
    let mut cells: std::collections::BTreeMap<[usize; 3], Vec<Piece>> = Default::default();
    for p in all {
        cells.entry(cell(&p)).or_default().push(p);
    }
    cells.into_values().collect()
}

fn add_parts(s: &mut Scene, entries: &[Entry]) -> Result<(), String> {
    // Every tank with the room it has, so that levels can be worked out.
    let mut rooms: Vec<(String, Vec<Piece>)> = vec![];
    for e in entries.iter().filter(|e| e.name.starts_with("tank ")) {
        rooms.push((e.name[5..].to_string(), vec![]));
        let liquid = s.stuff_id(e.text("liquid")?)?;
        s.vessels.push(Vessel {
            name: e.name[5..].to_string(),
            liquid,
            tank: Tank {
                area: 0.0, floor: 0.0, ceiling: 0.0, level: e.number("full")?,
                density: s.stuff[liquid.0].density, pressure: e.number("pressure")?, holes: vec![],
            },
            middle: ZERO,
            splash: e.number("splash")?,
        });
    }
    for e in entries.iter().filter(|e| e.text("material").is_ok()) {
        let stuff = s.stuff_id(e.text("material")?)?;
        let sides: &[f64] = if e.text("mirror") == Ok("yes") { &[1.0, -1.0] } else { &[1.0] };
        for flip in sides {
            let (pieces, inside) = part(e, *flip)?;
            if e.text("panels").is_ok() {
                // Something big that is made of sheets or blocks of this size. A
                // hole then only changes the one it is in.
                let size = list(e, "panels")?;
                for cell in panels(pieces, point(&size[0]).filter(|p| p.x.min(p.y).min(p.z) > 0.0).ok_or(format!("[{}] 'panels' needs three sizes", e.name))?) {
                    let form = s.add_form(stuff, cell);
                    s.add(&e.name, form, ZERO);
                }
                continue;
            }
            let form = s.add_form(stuff, pieces);
            // The same part again and again, such as rafters and tiles.
            let mut places = vec![ZERO];
            if e.text("copies").is_ok() {
                for c in list(e, "copies")? {
                    let [many, x, y, z] = c[..] else { return Err(format!("[{}] cannot read 'copies'", e.name)) };
                    places = (0..many as usize).flat_map(|k| places.iter().map(move |p| *p + v3(x, y, z * flip) * k as f64)).collect();
                }
            }
            for p in &places[1..] {
                s.add(&e.name, form, *p);
            }
            let id = s.add(&e.name, form, ZERO);
            if let Ok(item) = e.text("item") {
                let item = if *flip > 0.0 { item.to_string() } else { format!("{item} b") };
                let n = s.items.iter().position(|i| *i == item).unwrap_or_else(|| {
                    s.items.push(item);
                    s.items.len() - 1
                });
                s.solids[id.0].item = n as u32 + 1;
                s.solids[id.0].grounded = false;
            }
            let (Ok(liquid), Some(room)) = (e.text("fill"), inside) else { continue };
            let wanted = e.text("tank")?;
            let t = rooms.iter().position(|r| r.0 == wanted).ok_or(format!("unknown tank '{wanted}'"))?;
            s.solids[id.0].wall_of = Some(TankId(t));
            let form = s.add_form(s.stuff_id(liquid)?, vec![room.clone()]);
            let id = s.add(liquid, form, ZERO);
            s.solids[id.0].liquid_of = Some(TankId(t));
            s.solids[id.0].inside = Some(SolidId(id.0 - 1));
            rooms[t].1.push(room);
        }
    }
    for (v, (name, rooms)) in s.vessels.iter_mut().zip(&rooms) {
        let far = v3(1e9, 1e9, 1e9);
        let (low, high) = rooms.iter().fold((far, -far), |(l, h), p| (l.min(p.low), h.max(p.high)));
        let volume: f64 = rooms.iter().map(|p| p.volume).sum();
        if volume <= 0.0 {
            return Err(format!("tank '{name}' has no part to hold it"));
        }
        v.tank.area = volume / (high.y - low.y);
        v.tank.floor = low.y;
        v.tank.ceiling = high.y;
        v.tank.level = low.y + (high.y - low.y) * v.tank.level.min(1.0);
        v.middle = (low + high) * 0.5;
    }
    Ok(())
}

/// Shapes that many bricks share: found again by material and size.
struct Kinds(Vec<(StuffId, [i64; 3], bool, FormId)>);

impl Kinds {
    /// A plain block, or the mortar under it and at its end: the space of
    /// block and joints, minus the block itself.
    fn form(&mut self, s: &mut Scene, stuff: StuffId, size: V3, joint: Option<V3>) -> FormId {
        let key = size.array().map(|v| (v * 1e5).round() as i64);
        if let Some(k) = self.0.iter().find(|k| k.0 == stuff && k.1 == key && k.2 == joint.is_some()) {
            return k.3;
        }
        let pieces = match joint {
            None => vec![Piece::new(Shape::cuboid(ZERO, size))],
            Some(j) => {
                let mut p = vec![Piece::new(Shape::cuboid(ZERO, size))];
                let more = v3(1.0, 1.0, 1.0);
                cut(&mut p, &cuboid(j, size + more), DUST);
                p.iter_mut().flat_map(|p| &mut p.change().faces).for_each(|f| f.raw = false);
                p
            }
        };
        let id = s.add_form(stuff, pieces);
        self.0.push((stuff, key, joint.is_some(), id));
        id
    }
}

struct Opening {
    from: f64,
    to: f64,
    bottom: f64,
    top: f64,
}

fn add_walls(s: &mut Scene, entries: &[Entry]) -> Result<(), String> {
    let layers = entries.iter().find(|e| e.name == "layers").ok_or("the house has no [layers]")?;
    let brick = point(&list(layers, "brick")?[0]).ok_or("a brick needs three sizes")?;
    let (joint, cavity) = (layers.above_zero("joint")?, layers.number("cavity")?);
    let lintel = layers.above_zero("lintel")?;
    let (mortar, concrete) = (s.stuff_id("mortar")?, s.stuff_id("concrete")?);
    let sorts = [s.stuff_id(layers.text("outer")?)?, s.stuff_id(layers.text("inner")?)?];
    let mut kinds = Kinds(vec![]);
    for e in entries.iter().filter(|e| e.name.starts_with("wall ")) {
        let (line, out) = (list(e, "line")?, list(e, "out")?);
        let along_x = out[0][0] == 0.0;
        let way = out[0][0] + out[0][1];
        let k = usize::from(!along_x);
        let (start, end, face) = (line[0][k], line[1][k], line[0][1 - k]);
        let (height, inset) = (e.above_zero("height")?, e.number("inset")?);
        let mut openings = vec![];
        if e.text("openings")? != "none" {
            for o in list(e, "openings")? {
                let [from, to, bottom, top] = o[..] else { return Err(format!("[{}] bad opening", e.name)) };
                openings.push(Opening { from, to, bottom, top });
            }
        }
        for (n, stuff) in sorts.into_iter().enumerate() {
            let (from, to) = if n == 0 { (start, end) } else { (start + inset, end - inset) };
            let deep = n as f64 * (brick.z + cavity);
            // From wall measures (along, up, depth from the outer face) to the world.
            let place = |u: f64, y: f64, len: f64, d: f64, thick: f64| {
                let near = if way > 0.0 { face - d - thick } else { face + d };
                if along_x { (v3(u, y, near), v3(len, 0.0, thick)) } else { (v3(near, y, u), v3(thick, 0.0, len)) }
            };
            for o in &openings {
                let (a, b) = ((o.from - 0.2).max(from), (o.to + 0.2).min(to));
                let (at, size) = place(a, o.top, b - a, deep, brick.z);
                let form = kinds.form(s, concrete, v3(size.x, lintel, size.z), None);
                s.add("lintel", form, at);
            }
            let course = brick.y + joint;
            for row in 0..(height / course).round() as usize {
                let y = row as f64 * course;
                // Free stretches of this row.
                let mut free = vec![(from, to)];
                let mut block = |a: f64, b: f64, low: f64, high: f64| {
                    if low < y + course - 1e-6 && high > y + 1e-6 {
                        free = free.iter().flat_map(|f| [(f.0, f.1.min(a)), (f.0.max(b), f.1)])
                            .filter(|f| f.1 - f.0 > 0.02).collect();
                    }
                };
                for o in &openings {
                    block(o.from, o.to, o.bottom, o.top);
                    block(o.from - 0.2, o.to + 0.2, o.top, o.top + lintel);
                }
                for (a, b) in free {
                    let pitch = brick.x + joint;
                    // Every other row starts half a brick further.
                    let first = from - if row % 2 == 1 { pitch / 2.0 } else { 0.0 };
                    let mut u = first + ((a - first) / pitch).floor() * pitch;
                    while u < b - 1e-6 {
                        let (l, r) = (u.max(a), (u + pitch).min(b));
                        u += pitch;
                        let len = r - l;
                        if len < joint * 2.5 {
                            continue;
                        }
                        let (at, size) = place(l + joint, y + joint, len - joint, deep, brick.z);
                        let form = kinds.form(s, stuff, v3(size.x, brick.y, size.z), None);
                        s.add("brick", form, at);
                        // Mortar lies 5 mm behind the face of the brick.
                        let (at, size) = place(l, y, len, deep + 0.005, brick.z - 0.01);
                        let j = if along_x { v3(joint, joint, -1.0) } else { v3(-1.0, joint, joint) };
                        let form = kinds.form(s, mortar, v3(size.x, course, size.z), Some(j));
                        s.add("mortar", form, at);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Houses out of concrete panels: walls with a window or a door per bay, a row of
/// columns inside, and a slab over every storey.
fn add_buildings(s: &mut Scene, entries: &[Entry]) -> Result<(), String> {
    const SLAB: f64 = 0.18;
    const SILL: f64 = 0.95;
    const HEAD: f64 = 2.15;
    let concrete = s.stuff_id("concrete")?;
    let mut kinds = Kinds(vec![]);
    for e in entries.iter().filter(|e| e.name.starts_with("building ")) {
        let bad = || format!("[{}] cannot build this", e.name);
        let f = list(e, "floor")?;
        let [a, b] = &f[..] else { return Err(bad()) };
        let (Some((&x0, &z0)), Some((&x1, &z1))) = (a.first().zip(a.get(1)), b.first().zip(b.get(1))) else { return Err(bad()) };
        let (storeys, high) = (e.above_zero("storeys")? as usize, e.above_zero("storey")?);
        let (thick, bay) = (e.above_zero("panel")?, e.above_zero("bay")?);
        let doors: Vec<(&str, usize)> = e.text("doors")?.split_whitespace().filter_map(|w| w.split_once(':')).filter_map(|(s, n)| Some((s, n.parse().ok()?))).collect();
        let mut block = |s: &mut Scene, name: &str, low: V3, high: V3| {
            let form = kinds.form(s, concrete, high - low, None);
            s.add(name, form, low);
        };
        let count = |l: f64| (l / bay).round().max(1.0) as usize;
        for floor in 0..storeys {
            let y = floor as f64 * high;
            let top = y + high - SLAB;
            for (side, along_x, face) in [("north", true, z0), ("south", true, z1 - thick), ("west", false, x0), ("east", false, x1 - thick)] {
                let (from, to) = if along_x { (x0, x1) } else { (z0 + thick, z1 - thick) };
                let n = count(to - from);
                let wide = (to - from) / n as f64;
                for k in 0..n {
                    let u = from + k as f64 * wide;
                    let mut part = |name: &str, a: f64, b: f64, l: f64, h: f64| {
                        let (p, q) = if along_x { (v3(a, l, face), v3(b, h, face + thick)) } else { (v3(face, l, a), v3(face + thick, h, b)) };
                        block(s, name, p, q);
                    };
                    let door = floor == 0 && doors.contains(&(side, k));
                    let pier = if door { (wide - 1.3) / 2.0 } else { wide * 0.24 };
                    part("wall panel", u, u + pier, y, top);
                    part("wall panel", u + wide - pier, u + wide, y, top);
                    part("wall panel", u + pier, u + wide - pier, y + HEAD, top);
                    if !door {
                        part("wall panel", u + pier, u + wide - pier, y, y + SILL);
                    }
                }
            }
            let n = count(x1 - x0);
            let wide = (x1 - x0) / n as f64;
            let m = (z0 + z1) / 2.0;
            for k in 0..n {
                let x = x0 + k as f64 * wide;
                block(s, "floor slab", v3(x, top, z0), v3(x + wide, top + SLAB, z1));
                if k > 0 {
                    block(s, "column", v3(x - 0.15, y, m - 0.15), v3(x + 0.15, top, m + 0.15));
                }
            }
        }
    }
    Ok(())
}

/// The same car again somewhere else, in another colour, with tanks of its own.
fn copy_car(s: &mut Scene, count: (usize, usize), by: V3, paint: StuffId) {
    let (solids, vessels, items) = (s.solids.len(), s.vessels.len(), s.items.len());
    let body = s.stuff_id("body steel").ok();
    for t in 0..count.1 {
        let v = &s.vessels[t];
        let new = Vessel { name: v.name.clone(), liquid: v.liquid, tank: v.tank.clone(), middle: v.middle + by, splash: v.splash };
        s.vessels.push(new);
    }
    let mut forms: Vec<(FormId, FormId)> = vec![];
    let mut most = 0;
    for i in 0..count.0 {
        let o = &s.solids[i];
        let (name, form, at, links, item) = (o.name.clone(), o.form, o.at, o.links.clone(), o.item);
        let tank = |t: Option<TankId>| t.map(|t| TankId(t.0 + vessels));
        let (wall, liquid, inside) = (tank(o.wall_of), tank(o.liquid_of), o.inside.map(|i| SolidId(i.0 + solids)));
        let form = if Some(s.forms[form.0].stuff) == body && Some(paint) != body {
            forms.iter().find(|f| f.0 == form).map(|f| f.1).unwrap_or_else(|| {
                let pieces = s.forms[form.0].pieces.clone();
                let new = s.add_form(paint, pieces);
                forms.push((form, new));
                new
            })
        } else {
            form
        };
        let id = s.add(&name, form, at + by);
        let n = &mut s.solids[id.0];
        (n.wall_of, n.liquid_of, n.inside) = (wall, liquid, inside);
        n.links = links.into_iter().filter(|l| l.to.0 < count.0).map(|l| Link { to: SolidId(l.to.0 + solids), here: l.here + by, there: l.there + by, ..l }).collect();
        if item > 0 {
            n.item = item + items as u32;
            n.grounded = false;
            most = most.max(item as usize);
        }
    }
    for i in 0..most {
        let name = format!("{} {items}", s.items[i]);
        s.items.push(name);
    }
}

pub fn street(materials: &str, car: &str, house: &str, city: &str) -> Result<Scene, String> {
    let mut s = Scene::default();
    s.stuff = read_stuff(materials)?;
    add_parts(&mut s, &read(car)?)?;
    let one = (s.solids.len(), s.vessels.len());
    let house = read(house)?;
    add_walls(&mut s, &house)?;
    add_parts(&mut s, &house)?;
    let city = read(city)?;
    add_buildings(&mut s, &city)?;
    add_parts(&mut s, &city)?;
    s.sort_into_grid();
    s.tie_together();
    for e in city.iter().filter(|e| e.name.starts_with("car ")) {
        let p = list(e, "place")?;
        let Some([x, z]) = p.first().map(|p| &p[..]) else { return Err(format!("[{}] cannot read 'place'", e.name)) };
        let paint = s.stuff_id(e.text("paint")?)?;
        copy_car(&mut s, one, v3(*x, 0.0, *z), paint);
    }
    let paved = if city.iter().any(|e| e.name.starts_with("ground ")) { &city } else { &house };
    for e in paved.iter().filter(|e| e.name.starts_with("ground ")) {
        let corners = list(e, "area")?;
        let [a, b] = &corners[..] else { return Err(format!("[{}] 'area' needs two corners", e.name)) };
        let colour: Vec<f64> = e.text("colour")?.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        let (Ok(colour), 2, 2) = (colour.try_into(), a.len(), b.len()) else { return Err(format!("[{}] cannot read 'area' or 'colour'", e.name)) };
        s.lands.push(Land {
            low: [a[0], a[1]], high: [b[0], b[1]], stuff: s.stuff_id(e.text("made_of")?)?, colour,
            slabs: if e.text("slabs").is_ok() { e.above_zero("slabs")? } else { 0.0 },
        });
    }
    if !city.is_empty() {
        s.sort_into_grid();
    }
    Ok(s)
}
