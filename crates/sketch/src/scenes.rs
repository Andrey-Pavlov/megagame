//! What each scene says, and a plain picture of it. Everything here comes from
//! protocol/messages.txt; messages that are not needed for the picture are ignored.

use crate::canvas::{add, by, cross, sub, turned, unit, Camera, Canvas, Colour, V};
use crate::link::{floats, ids};
use std::collections::{BTreeMap, BTreeSet};

pub trait Screen {
    /// What a player would do to start this scene.
    fn begin(&self) -> Vec<&'static str>;
    /// What to send for each picture. None: wait for what comes by itself.
    fn step(&mut self) -> Option<String>;
    fn take(&mut self, words: &[&str]);
    /// The message that ends each report.
    fn last_word(&self) -> &'static str;
    fn done(&self) -> bool;
    fn camera(&self) -> Camera;
    fn draw(&self, c: &mut Canvas);
}

pub fn screen(name: &str) -> Option<Box<dyn Screen>> {
    Some(match name {
        "gel" => Box::new(Gel::default()),
        "crash" => Box::new(Crash::default()),
        "street" => Box::new(Street::default()),
        "battle" => Box::new(Street { battle: true, ..Default::default() }),
        "slice" => Box::new(Slice::default()),
        "ships" => Box::new(Ships::default()),
        _ => return None,
    })
}

fn n(w: &str) -> f32 {
    w.parse().unwrap_or(0.0)
}
fn id(w: &str) -> usize {
    w.parse().unwrap_or(usize::MAX)
}
fn v3(l: &[f32]) -> V {
    [l[0], l[1], l[2]]
}
fn words3(w: &[&str]) -> V {
    [n(w[0]), n(w[1]), n(w[2])]
}
fn places(l: &[f32]) -> Vec<V> {
    l.chunks_exact(3).map(v3).collect()
}
/// Some fixed colour for things the messages only name.
fn colour_of(name: &str) -> Colour {
    match name {
        "glass" => [0.62, 0.8, 0.88],
        "brick" => [0.66, 0.34, 0.26],
        "wood" => [0.7, 0.53, 0.34],
        "tile" => [0.55, 0.25, 0.2],
        "plaster" => [0.88, 0.86, 0.8],
        _ => [0.62, 0.62, 0.6],
    }
}

// ---- bullets into gel ----

#[derive(Default)]
struct Gel {
    /// Thickness, thickness of a slice, height.
    blocks: BTreeMap<usize, V>,
    slices: BTreeMap<(usize, usize), V>,
    bullets: BTreeMap<usize, V>,
    still: bool,
}

impl Gel {
    fn row(b: usize) -> V {
        [0.0, 0.0, b as f32 * -0.45]
    }
}

impl Screen for Gel {
    fn begin(&self) -> Vec<&'static str> {
        vec!["clear", "pace 20", "add_block 100 0.5", "add_block 10 0.5", "fire 0 0.0035 0", "fire 1 0.02 0.1"]
    }
    fn step(&mut self) -> Option<String> {
        None
    }
    fn take(&mut self, w: &[&str]) {
        match w[0] {
            "block" => drop(self.blocks.insert(id(w[1]), [n(w[3]), n(w[4]), n(w[5])])),
            "slice" => drop(self.slices.insert((id(w[1]), id(w[2])), words3(&w[3..]))),
            "bullet" => drop(self.bullets.insert(id(w[1]), words3(&w[2..]))),
            "clock" => self.still = w[2] == "0" && !self.slices.is_empty(),
            _ => {}
        }
    }
    fn last_word(&self) -> &'static str {
        "clock"
    }
    fn done(&self) -> bool {
        self.still
    }
    fn camera(&self) -> Camera {
        Camera { eye: [-0.25, 0.55, 0.95], at: [0.25, -0.02, -0.25], wide: 42.0 }
    }
    fn draw(&self, c: &mut Canvas) {
        for (b, [long, slice, high]) in &self.blocks {
            let (at, h) = (Gel::row(*b), high / 2.0);
            // A table, the torn channel, then the clear gel around it.
            c.block(add(at, [long / 2.0, -h - 0.02, 0.0]), [[long / 2.0 + 0.05, 0.0, 0.0], [0.0, 0.02, 0.0], [0.0, 0.0, h]], [0.4, 0.34, 0.28]);
            for ((_, i), [centre, radius, cut]) in self.slices.iter().filter(|s| s.0 .0 == *b) {
                let r = radius.max(*cut).max(0.002);
                c.block(add(at, [(*i as f32 + 0.5) * slice, *centre, 0.0]), [[slice / 2.0, 0.0, 0.0], [0.0, r, 0.0], [0.0, 0.0, r]], [0.72, 0.22, 0.16]);
            }
            if let Some([x, y, _]) = self.bullets.get(b) {
                c.spot(add(at, [*x, *y, 0.0]), 0.008, [0.9, 0.7, 0.2], 1.0);
            }
            let p = |x: f32, y: f32, z: f32| add(at, [x * long, y * h, z * h]);
            for q in [
                [p(0., -1., -1.), p(1., -1., -1.), p(1., 1., -1.), p(0., 1., -1.)],
                [p(1., -1., -1.), p(1., -1., 1.), p(1., 1., 1.), p(1., 1., -1.)],
                [p(0., 1., -1.), p(1., 1., -1.), p(1., 1., 1.), p(0., 1., 1.)],
                [p(0., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(0., 1., 1.)],
                [p(0., -1., -1.), p(0., -1., 1.), p(0., 1., 1.), p(0., 1., -1.)],
            ] {
                c.quad(q, [0.95, 0.86, 0.6], 0.2);
            }
        }
    }
}

// ---- a car through a house ----

struct Piece {
    body: usize,
    stuff: usize,
    faces: Vec<Vec<V>>,
}

#[derive(Default)]
struct Crash {
    stuffs: BTreeMap<usize, String>,
    pieces: BTreeMap<usize, Piece>,
    bodies: BTreeMap<usize, (V, [f32; 4])>,
    panels: Vec<[u32; 5]>,
    lost: BTreeSet<usize>,
    wheels: Vec<f32>,
    joints: Vec<V>,
    axles: Vec<f32>,
    time: f32,
}

impl Screen for Crash {
    fn begin(&self) -> Vec<&'static str> {
        // The report after "crash" counts as the first picture.
        vec!["pace 1", "crash 33 1.3 -1 0", "tick 0"]
    }
    fn step(&mut self) -> Option<String> {
        (self.time > 0.0 || !self.joints.is_empty()).then(|| "tick 0.04".into())
    }
    fn take(&mut self, w: &[&str]) {
        match w[0] {
            "stuff" => drop(self.stuffs.insert(id(w[1]), w[2].into())),
            "piece" => {
                let (list, mut at, mut faces) = (floats(w[4]), 0, vec![]);
                while at < list.len() {
                    let count = list[at] as usize;
                    faces.push(places(&list[at + 2..at + 2 + count * 3]));
                    at += 2 + count * 3;
                }
                self.pieces.insert(id(w[1]), Piece { body: id(w[2]), stuff: id(w[3]), faces });
            }
            "car_shape" => {
                self.panels = ids(w[2]).chunks_exact(5).map(|p| [p[0], p[1], p[2], p[3], p[4]]).collect();
                self.wheels = floats(w[3]);
            }
            "gone" => ids(w[1]).iter().for_each(|p| drop(self.pieces.remove(&(*p as usize)))),
            "body" => {
                for p in ids(w[2]) {
                    if let Some(p) = self.pieces.get_mut(&(p as usize)) {
                        p.body = id(w[1]);
                    }
                }
            }
            "places" => {
                for p in floats(w[1]).chunks_exact(8) {
                    self.bodies.insert(p[0] as usize, (v3(&p[1..]), [p[4], p[5], p[6], p[7]]));
                }
            }
            "car" => (self.joints, self.axles) = (places(&floats(w[1])), floats(w[2])),
            "panel_lost" => drop(self.lost.insert(id(w[1]))),
            "crash_clock" => self.time = n(w[1]),
            _ => {}
        }
    }
    fn last_word(&self) -> &'static str {
        "crash_clock"
    }
    fn done(&self) -> bool {
        self.time > 1.6
    }
    fn camera(&self) -> Camera {
        let sum = self.joints.iter().fold([0.0; 3], |a, p| add(a, *p));
        let car = by(sum, 1.0 / self.joints.len().max(1) as f32);
        Camera { eye: add(car, [-9.0, 6.0, 12.0]), at: add(car, [1.0, 1.0, 0.0]), wide: 50.0 }
    }
    fn draw(&self, c: &mut Canvas) {
        c.ground(self.joints[0], [0.45, 0.52, 0.38]);
        let glass = |p: &Piece| self.stuffs.get(&p.stuff).is_some_and(|s| s == "glass");
        for clear in [false, true] {
            for p in self.pieces.values().filter(|p| glass(p) == clear) {
                let (at, turn) = self.bodies.get(&p.body).copied().unwrap_or(([0.0; 3], [0.0, 0.0, 0.0, 1.0]));
                let colour = colour_of(self.stuffs.get(&p.stuff).map_or("", String::as_str));
                for f in &p.faces {
                    let f: Vec<V> = f.iter().map(|q| add(at, turned(turn, *q))).collect();
                    for i in 2..f.len() {
                        c.triangle([f[0], f[i - 1], f[i]], colour, if clear { 0.35 } else { 1.0 });
                    }
                }
            }
            if clear {
                break;
            }
            for (_, p) in self.panels.iter().enumerate().filter(|p| !self.lost.contains(&p.0)) {
                let colour = if p[4] == 1 { [0.12, 0.17, 0.2] } else { [0.85, 0.26, 0.12] };
                c.quad([0, 1, 2, 3].map(|k| self.joints[p[k] as usize]), colour, 1.0);
            }
            for (w, a) in self.wheels.chunks_exact(3).zip(self.axles.chunks_exact(4)) {
                wheel(c, self.joints[w[0] as usize], unit(v3(a)), w[1], w[2]);
            }
        }
    }
}

fn wheel(c: &mut Canvas, at: V, axle: V, radius: f32, width: f32) {
    let u = unit(cross(axle, [0.3, 0.9, 0.2]));
    let v = cross(axle, u);
    let rim = |i: usize, side: f32| {
        let a = i as f32 * std::f32::consts::TAU / 14.0;
        add(add(at, by(axle, side * width / 2.0)), add(by(u, a.cos() * radius), by(v, a.sin() * radius)))
    };
    for i in 0..14 {
        c.quad([rim(i, -1.0), rim(i + 1, -1.0), rim(i + 1, 1.0), rim(i, 1.0)], [0.12, 0.12, 0.13], 1.0);
        for side in [-1.0, 1.0] {
            c.triangle([add(at, by(axle, side * width / 2.0)), rim(i, side), rim(i + 1, side)], [0.3, 0.3, 0.32], 1.0);
        }
    }
}

// ---- the street, alone or with people ----

#[derive(Default)]
struct Shape {
    points: Vec<V>,
    old: usize,
}

struct Solid {
    form: usize,
    at: V,
    /// Once damaged: its own shape, already in its place.
    own: Option<Shape>,
    body: Option<usize>,
    person: bool,
}

#[derive(Default)]
struct Street {
    battle: bool,
    /// Corners of a piece of ground and its colour.
    lands: Vec<([f32; 4], [f32; 3])>,
    stuffs: BTreeMap<usize, [f32; 4]>,
    forms: BTreeMap<usize, (usize, Shape)>,
    solids: BTreeMap<usize, Solid>,
    middles: BTreeMap<usize, V>,
    poses: BTreeMap<usize, (V, [f32; 4])>,
    limbs: BTreeMap<usize, (usize, usize)>,
    sizes: BTreeMap<usize, usize>,
    parts: Vec<f32>,
    people: Vec<f32>,
    trails: BTreeMap<usize, Vec<V>>,
    fires: Vec<f32>,
    /// Feet, eye of the player, shoulder, barrel, muzzle.
    me: Option<[V; 5]>,
    time: f32,
    steps: usize,
}

impl Street {
    fn shape(w: &[&str]) -> Shape {
        Shape { old: id(w[0]), points: places(&floats(w[2])) }
    }

    /// Puts a point of a solid where it is now.
    fn now(&self, s: &Solid, p: V) -> V {
        let Some(body) = s.body else { return p };
        if let Some((who, part)) = self.limbs.get(&body) {
            let first: usize = self.sizes.range(..who).map(|s| s.1).sum();
            let Some(l) = self.parts.get((first + part) * 8..(first + part) * 8 + 8) else { return p };
            return add(v3(l), turned([l[4], l[5], l[6], l[7]], p));
        }
        let (Some(middle), Some((at, turn))) = (self.middles.get(&body), self.poses.get(&body)) else { return p };
        add(*at, turned(*turn, sub(p, *middle)))
    }
}

impl Screen for Street {
    fn begin(&self) -> Vec<&'static str> {
        if self.battle { vec!["slow 1", "look -1.5708 -0.05"] } else { vec!["slow 1", "look 0.02 -0.06", "stance 0 0 1", "trigger 1"] }
    }
    fn step(&mut self) -> Option<String> {
        self.steps += 1;
        // In the street: a burst first, then a grenade next to the car.
        Some(if !self.battle && self.steps == 20 { "trigger 0\nwreck 2.6 0.4 -1.2\nfilm 0.03".into() } else { "film 0.03".into() })
    }
    fn take(&mut self, w: &[&str]) {
        match w[0] {
            "stuff" => drop(self.stuffs.insert(id(w[1]), [n(w[3]), n(w[4]), n(w[5]), n(w[6])])),
            "land" => self.lands.push(([n(w[1]), n(w[2]), n(w[3]), n(w[4])], [n(w[5]), n(w[6]), n(w[7])])),
            "form" => drop(self.forms.insert(id(w[1]), (id(w[2]), Street::shape(&w[3..])))),
            "solid" => {
                let s = Solid { form: id(w[2]), at: words3(&w[4..]), own: None, body: None, person: w[7] == "2" };
                self.solids.insert(id(w[1]), s);
            }
            "mesh" => {
                if let Some(s) = self.solids.get_mut(&id(w[1])) {
                    s.own = Some(Street::shape(&w[2..]));
                }
            }
            "gone" => drop(self.solids.remove(&id(w[1]))),
            "loose" => drop(self.middles.insert(id(w[1]), words3(&w[2..]))),
            "join" => {
                for s in &w[2..] {
                    if let Some(s) = self.solids.get_mut(&id(s)) {
                        s.body = Some(id(w[1]));
                    }
                }
            }
            "pose" => drop(self.poses.insert(id(w[1]), (words3(&w[2..]), [n(w[5]), n(w[6]), n(w[7]), n(w[8])]))),
            "fighter" => drop(self.sizes.insert(id(w[1]), id(w[4]))),
            "limb" => {
                let part = (id(w[2]), id(w[3]));
                self.limbs.retain(|_, p| *p != part);
                self.limbs.insert(id(w[1]), part);
            }
            "parts" => self.parts = floats(w[1]),
            "people" => self.people = floats(w[1]),
            "trail" => self.trails.entry(id(w[1])).or_default().push(words3(&w[2..])),
            "fires" => self.fires = w[1..].iter().map(|w| n(w)).collect(),
            "me" => self.me = Some([1, 6, 9, 12, 15].map(|i| words3(&w[i..]))),
            "now" => self.time = n(w[1]),
            _ => {}
        }
    }
    fn last_word(&self) -> &'static str {
        "now"
    }
    fn done(&self) -> bool {
        self.time > if self.battle { 2.0 } else { 1.2 } || self.steps > 400
    }
    fn camera(&self) -> Camera {
        if self.battle {
            let [feet, _, _, barrel, _] = self.me.unwrap_or_default();
            let flat = unit([barrel[0], 0.0, barrel[2]]);
            return Camera { eye: add(add(feet, by(flat, -5.0)), [1.2, 3.4, 0.8]), at: add(add(feet, by(flat, 9.0)), [0.0, 0.8, 0.0]), wide: 60.0 };
        }
        Camera { eye: [5.5, 3.2, 7.5], at: [0.0, 1.1, -2.0], wide: 55.0 }
    }
    fn draw(&self, c: &mut Canvas) {
        let [feet, _, shoulder, barrel, muzzle] = self.me.unwrap_or_default();
        c.grounds(feet, 2.5, |x, z| {
            self.lands.iter().find(|(l, _)| x >= l[0] && z >= l[1] && x < l[2] && z < l[3]).map_or([0.42, 0.48, 0.34], |l| l.1)
        });
        for clear in [false, true] {
            for s in self.solids.values() {
                let Some((stuff, form)) = self.forms.get(&s.form) else { continue };
                let [r, g, b, a] = self.stuffs.get(stuff).copied().unwrap_or([0.6, 0.6, 0.6, 1.0]);
                // A part of a person that no longer exists is not drawn.
                if (a < 1.0) != clear || s.person && s.body.is_none() {
                    continue;
                }
                let (shape, shift) = s.own.as_ref().map_or((form, s.at), |o| (o, [0.0; 3]));
                for (i, t) in shape.points.chunks_exact(3).enumerate() {
                    let fresh = i * 3 >= shape.old;
                    let colour = if fresh && !clear { by([r, g, b], 0.72) } else { [r, g, b] };
                    c.triangle([t[0], t[1], t[2]].map(|p| self.now(s, add(p, shift))), colour, if clear { 0.4 } else { 1.0 });
                }
            }
        }
        if self.battle {
            for p in self.people.chunks_exact(13).filter(|p| p[3] >= 0.0) {
                let (muzzle, way) = (v3(p), v3(&p[4..]));
                c.line(muzzle, sub(muzzle, by(way, 0.75)), 0.05, [0.1, 0.1, 0.1]);
            }
        } else {
            let hip = add(feet, [0.0, 0.9, 0.0]);
            for (a, b, thick) in [(feet, hip, 0.3), (hip, add(shoulder, [0.0, 0.1, 0.0]), 0.42)] {
                c.line(a, b, thick, [0.26, 0.31, 0.22]);
            }
            c.spot(add(shoulder, [0.0, 0.28, 0.0]), 0.13, [0.78, 0.6, 0.47], 1.0);
            c.line(muzzle, sub(muzzle, by(barrel, 0.9)), 0.06, [0.1, 0.1, 0.1]);
        }
        for t in self.trails.values() {
            for p in t.windows(2) {
                c.line(p[0], p[1], 0.012, [1.0, 0.85, 0.4]);
            }
        }
        for f in self.fires.chunks_exact(6) {
            c.spot(add(v3(f), [0.0, 0.15, 0.0]), 0.12 + f[3].sqrt() * 0.025, [1.0, 0.5, 0.1], 0.5);
        }
    }
}

// ---- a sword through a car ----

#[derive(Default)]
struct Slice {
    looks: BTreeMap<usize, [f32; 7]>,
    /// Points, codes (row, 2 x material + cut) and corners of each group.
    groups: BTreeMap<(usize, bool), (Vec<V>, Vec<f32>, Vec<u32>)>,
    boxes: Vec<f32>,
    blade: [V; 2],
    drops: Vec<f32>,
    time: f32,
    started: bool,
}

impl Screen for Slice {
    fn begin(&self) -> Vec<&'static str> {
        vec!["pace 1", "slice_ready 27 1.5708 0.1 0 0 1 0.85", "slice_go", "tick 0"]
    }
    fn step(&mut self) -> Option<String> {
        std::mem::replace(&mut self.started, true).then(|| "tick 0.04".into())
    }
    fn take(&mut self, w: &[&str]) {
        match w[0] {
            "slice_stuff" => drop(self.looks.insert(id(w[1]), [n(w[3]), n(w[4]), n(w[5]), n(w[6]), n(w[10]), n(w[11]), n(w[12])])),
            "slice_clear" => self.groups.clear(),
            "slice_shape" => drop(self.groups.insert((id(w[1]), w[2] == "1"), (places(&floats(w[3])), floats(w[4]), ids(w[5])))),
            "slice_place" => self.boxes = floats(w[2]),
            "slice_blade" => {
                let b = floats(w[1]);
                self.blade = [v3(&b), v3(&b[3..])];
            }
            "slice_drops" => self.drops = floats(w[1]),
            "slice_clock" => self.time = n(w[1]),
            _ => {}
        }
    }
    fn last_word(&self) -> &'static str {
        "slice_clock"
    }
    fn done(&self) -> bool {
        self.time > 1.3
    }
    fn camera(&self) -> Camera {
        let live: Vec<V> = self.boxes.chunks_exact(4).map(v3).filter(|p| *p != [0.0; 3]).collect();
        let car = by(live.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / live.len().max(1) as f32);
        Camera { eye: add(car, [5.0, 3.6, 7.5]), at: car, wide: 50.0 }
    }
    fn draw(&self, c: &mut Canvas) {
        c.ground(self.camera().at, [0.42, 0.43, 0.44]);
        c.line(self.blade[0], self.blade[1], 0.08, [0.9, 0.93, 0.95]);
        for clear in [false, true] {
            for (_, (points, codes, corners)) in self.groups.iter().filter(|g| g.0 .1 == clear) {
                // Each point lies in a box whose eight corners are known: x first, then y, then z.
                let place = |i: u32| {
                    let (p, row) = (points[i as usize], codes[i as usize * 2] as usize);
                    (0..8).fold([0.0; 3], |sum, k| {
                        let share = (0..3).map(|a| if k >> a & 1 == 1 { p[a] } else { 1.0 - p[a] }).product::<f32>();
                        add(sum, by(v3(&self.boxes[(row * 8 + k) * 4..]), share))
                    })
                };
                for t in corners.chunks_exact(3) {
                    let code = codes[t[0] as usize * 2 + 1] as usize;
                    let l = self.looks.get(&(code / 2)).copied().unwrap_or([0.6; 7]);
                    let colour = if code % 2 == 1 && !clear { v3(&l[4..]) } else { v3(&l) };
                    c.triangle([place(t[0]), place(t[1]), place(t[2])], colour, if clear { 0.35 } else { 1.0 });
                }
            }
        }
        for d in self.drops.chunks_exact(8) {
            c.spot(v3(d), d[6].max(0.01), [0.25, 0.4, 0.3], 1.0);
        }
    }
}

// ---- space ships ----

#[derive(Default)]
struct Ship {
    plates: Vec<Option<[u32; 4]>>,
    looks: Vec<[u32; 4]>,
    joints: Vec<V>,
    things: Vec<f32>,
    rooms: Vec<f32>,
    torn: Vec<f32>,
}

#[derive(Default)]
struct Ships {
    items: Vec<(V, Colour)>,
    ships: BTreeMap<usize, Ship>,
    sparks: Vec<f32>,
    time: f32,
}

impl Ships {
    fn ship(&mut self, w: &str) -> &mut Ship {
        self.ships.entry(id(w)).or_default()
    }
}

impl Screen for Ships {
    fn begin(&self) -> Vec<&'static str> {
        vec!["pace 1", "ships 80 15 1.5708 -0.45 1.5 1", "tick 0"]
    }
    fn step(&mut self) -> Option<String> {
        (!self.ships.is_empty()).then(|| "tick 0.04".into())
    }
    fn take(&mut self, w: &[&str]) {
        match w[0] {
            "item" => self.items.push((words3(&w[3..]), words3(&w[6..]))),
            "hull" => {
                let four = |l: Vec<u32>| l.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect::<Vec<_>>();
                let s = self.ship(w[1]);
                s.plates = four(ids(w[2])).into_iter().map(Some).collect();
                s.looks = four(ids(w[3]));
            }
            "corners" => {
                let s = self.ship(w[1]);
                for c in ids(w[2]).chunks_exact(5) {
                    if let Some(p) = &mut s.plates[c[0] as usize] {
                        *p = [c[1], c[2], c[3], c[4]];
                    }
                }
            }
            "torn" => {
                let (s, list) = (self.ship(w[1]), floats(w[2]));
                list.chunks_exact(21).for_each(|t| s.plates[t[0] as usize] = None);
                s.torn.extend(list);
            }
            "joints" => self.ship(w[1]).joints = places(&floats(w[3])),
            "things" => self.ship(w[1]).things = floats(w[2]),
            "rooms" => self.ship(w[1]).rooms = floats(w[2]),
            "sparks" => self.sparks = floats(w[1]),
            "tempo" => self.time = n(w[1]),
            _ => {}
        }
    }
    fn last_word(&self) -> &'static str {
        "tempo"
    }
    fn done(&self) -> bool {
        self.time > 1.6
    }
    fn camera(&self) -> Camera {
        let all: Vec<V> = self.ships.values().flat_map(|s| s.plates.iter().flatten().map(|p| s.joints[p[0] as usize])).collect();
        let middle = by(all.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / all.len().max(1) as f32);
        Camera { eye: add(middle, [-75.0, 75.0, 115.0]), at: middle, wide: 45.0 }
    }
    fn draw(&self, c: &mut Canvas) {
        for (number, s) in &self.ships {
            let paint = [[0.55, 0.6, 0.66], [0.72, 0.45, 0.28]][number % 2];
            for (p, look) in s.plates.iter().zip(&s.looks) {
                let Some(p) = p else { continue };
                let (part, inside) = (look[1], look[2].min(look[3]) as usize);
                // A burning room glows.
                let fire = s.rooms.get(inside * 8 + 3).is_some_and(|f| *f > 0.5);
                let colour = if fire { [1.0, 0.5, 0.15] } else if part == 0 { paint } else { [0.45, 0.47, 0.48] };
                c.quad(p.map(|j| s.joints[j as usize]), colour, 1.0);
            }
            for t in s.things.chunks_exact(8) {
                let Some((size, colour)) = self.items.get(t[3] as usize) else { continue };
                let half = [0, 1, 2].map(|k| {
                    let mut axis = [0.0; 3];
                    axis[k] = size[k] / 2.0;
                    turned([t[4], t[5], t[6], t[7]], axis)
                });
                c.block(v3(t), half, *colour);
            }
            for t in s.torn.chunks_exact(21) {
                let on = by(v3(&t[14..]), (self.time - t[1]).max(0.0));
                c.quad([2, 5, 8, 11].map(|i| add(v3(&t[i..]), on)), by(paint, 0.8), 1.0);
            }
        }
        for s in self.sparks.chunks_exact(7) {
            c.spot(v3(s), 0.5, [1.0, 0.85, 0.4], 0.8);
        }
    }
}
