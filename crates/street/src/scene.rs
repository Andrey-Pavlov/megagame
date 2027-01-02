//! Everything solid in the street, in lists, and a grid to find it quickly.

use std::{collections::HashMap, sync::{Mutex, OnceLock}};
use mechanics::{craters::Soil, datafile::read, flame::Fuel, leak::Tank, loose::{Place, Weight}, pierce::{Piece, Rows}, space::{v3, V3, ZERO}};

macro_rules! ids {
    ($($n:ident)*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $n(pub usize);
    )*};
}
ids!(StuffId FormId SolidId TankId BulletId RoundId);

/// What the scene needs to know about a material.
#[derive(Clone, Debug)]
pub struct Stuff {
    pub name: String,
    pub density: f64,
    pub toughness: f64,
    /// Above zero for brittle materials.
    pub tension: f64,
    pub front: f64,
    pub shatters: bool,
    /// Strength of a glued or mortared joint, in pascal. Zero: it is bolted.
    pub bond: f64,
    /// What one bolt or clip in it carries, in newton.
    pub bolt: f64,
    /// Cracks that run out from a hole in a thin pane, or through a block.
    pub cracks: usize,
    /// It breaks when it lands faster than this, in m/s. Zero: never.
    pub lands: f64,
    /// Long sharp bits that fly off it (metres, outline) and how many per hit.
    pub splinter: Vec<(f64, f64)>,
    pub splinters: usize,
    /// It tears along its longest side, like wood.
    pub grain: bool,
    /// Things with a grain bend: how stiff they are, in pascal, and the stretch
    /// at which the fibres tear.
    pub stiff: f64,
    pub tears: f64,
    /// How much of a hole stays open: rubber and foam spring back.
    pub closes: f64,
    /// How hard the outermost layer is against the rest: brittle things chip away.
    pub rind: f64,
    /// How far the surface leans this way and that where a bullet meets it (radians).
    pub rough: f64,
    /// Pressure that tears it open around a path, in pascal. Zero: it does not.
    pub bursts: f64,
    /// How an explosion digs it: width for 1 kg, depth against width, thickness.
    pub crater: Option<Soil>,
    /// How it burns, if it does.
    pub fuel: Option<Fuel>,
    pub look: [f64; 4],
}

pub fn read_stuff(text: &str) -> Result<Vec<Stuff>, String> {
    read(text)?
        .into_iter()
        .map(|e| {
            let mut look = [0.8, 0.8, 0.8, 1.0];
            if let Ok(t) = e.text("look") {
                let v: Vec<f64> = t.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                look = v.try_into().map_err(|_| format!("[{}] 'look' needs four numbers", e.name))?;
            }
            let or_zero = |k| if e.text(k).is_ok() { e.number(k) } else { Ok(0.0) };
            Ok(Stuff {
                density: e.above_zero("density")?,
                toughness: e.number("toughness")?,
                tension: or_zero("tension")?,
                front: or_zero("front")?,
                shatters: e.text("shatters") == Ok("yes"),
                bond: or_zero("bond")?,
                bolt: if e.text("bolt").is_ok() { e.number("bolt")? } else { 4000.0 },
                cracks: or_zero("cracks")? as usize,
                splinter: if e.text("splinter").is_ok() { e.curve("splinter")? } else { vec![] },
                splinters: or_zero("splinters")? as usize,
                grain: e.text("grain") == Ok("yes"),
                stiff: or_zero("stiff")?,
                tears: or_zero("tears")?,
                lands: or_zero("lands")?,
                closes: if e.text("closes").is_ok() { e.above_zero("closes")? } else { 1.0 },
                rind: if e.text("rind").is_ok() { e.above_zero("rind")? } else { 1.0 },
                rough: or_zero("rough")?.to_radians(),
                bursts: or_zero("bursts")?,
                crater: match e.text("crater") {
                    Err(_) => None,
                    Ok(t) => match t.split_whitespace().map(|w| w.parse().unwrap_or(-1.0)).collect::<Vec<f64>>()[..] {
                        [wide, deep, thick] if wide > 0.0 && deep > 0.0 && thick >= 0.0 => Some(Soil { wide, deep, thick }),
                        _ => return Err(format!("[{}] 'crater' needs three numbers: wide deep thick", e.name)),
                    },
                },
                fuel: if e.text("lights").is_ok() {
                    let density = e.above_zero("density")?;
                    Some(Fuel {
                        burns: e.above_zero("burns")?, gives: e.above_zero("gives")?, soot: e.number("soot")?, lights: e.above_zero("lights")?,
                        // The outer three millimetres have to get hot.
                        warms: (density * 0.003 * 1500.0).max(400.0),
                    })
                } else {
                    None
                },
                look,
                name: e.name,
            })
        })
        .collect()
}

/// A shape that many solids can share, such as one kind of brick.
pub struct Form {
    pub stuff: StuffId,
    pub pieces: Vec<Piece>,
    pub rows: Rows,
    pub volume: f64,
    pub low: V3,
    pub high: V3,
    /// Worked out when somebody asks.
    weight: OnceLock<Weight>,
}

pub struct Solid {
    pub name: String,
    pub form: FormId,
    pub at: V3,
    /// Its own pieces once it is damaged.
    pub own: Option<Vec<Piece>>,
    /// How often its shape changed.
    pub changes: u32,
    /// To find those near a place.
    pub rows: Rows,
    pub gone: bool,
    /// The tank whose wall this is.
    pub wall_of: Option<TankId>,
    /// The tank whose liquid this is.
    pub liquid_of: Option<TankId>,
    /// The solid this liquid is in: it goes where that goes.
    pub inside: Option<SolidId>,
    /// The loose body it belongs to. None: it stands where it was built.
    pub body: Option<usize>,
    /// The box around it, where it was built.
    pub low: V3,
    pub high: V3,
    pub weight: Option<Weight>,
    /// The same without what is in a tank, worked out when somebody asks.
    dry: OnceLock<Weight>,
    pub links: Vec<Link>,
    /// Stands on the ground.
    pub grounded: bool,
    /// Joules taken in since its last crack.
    pub worn: f64,
    pub cracked: u8,
    /// Furniture and other things that only stand there. Zero: part of the car or house.
    pub item: u32,
    /// Part of somebody's body.
    pub owner: Option<crate::folk::Owner>,
}

/// Holds one solid to another. Both solids keep one.
#[derive(Clone, Debug)]
pub struct Link {
    pub to: SolidId,
    /// Where it is fixed in this solid, and in the other one.
    pub here: V3,
    pub there: V3,
    /// Newton.
    pub strength: f64,
    /// Glued or mortared along a surface. Otherwise it is a bolt or a clip.
    pub glued: bool,
}

pub struct Vessel {
    pub name: String,
    pub liquid: StuffId,
    pub tank: Tank,
    pub middle: V3,
    pub splash: f64,
}

const CELL: f64 = 0.25;
const EDGE: V3 = v3(0.3, 0.3, 0.3);

#[derive(Default)]
struct Grid {
    low: V3,
    high: V3,
    size: [usize; 3],
    cells: Vec<Vec<u32>>,
}

impl Grid {
    fn place(&self, p: V3) -> [usize; 3] {
        let d = p - self.low;
        let n = |v: f64, most: usize| ((v / CELL).max(0.0) as usize).min(most - 1);
        [n(d.x, self.size[0]), n(d.y, self.size[1]), n(d.z, self.size[2])]
    }

    fn covers(&self, p: V3) -> bool {
        !self.cells.is_empty()
            && p.x > self.low.x && p.y > self.low.y && p.z > self.low.z
            && p.x < self.high.x && p.y < self.high.y && p.z < self.high.z
    }
}

/// A piece of ground from one corner (x, z) to the other.
#[derive(Clone, Debug)]
pub struct Land {
    pub low: [f64; 2],
    pub high: [f64; 2],
    pub stuff: StuffId,
    pub colour: [f64; 3],
    /// Side of one paving stone; 0 without.
    pub slabs: f64,
}

#[derive(Default)]
pub struct Scene {
    /// What the ground is made of in which place.
    pub lands: Vec<Land>,
    pub stuff: Vec<Stuff>,
    pub forms: Vec<Form>,
    pub solids: Vec<Solid>,
    pub vessels: Vec<Vessel>,
    pub items: Vec<String>,
    /// Holes that explosions dug.
    pub craters: mechanics::craters::Craters,
    grid: Grid,
    /// How two whole forms touch at a certain distance: surface and middle.
    /// Which solids a search has seen, by the number of that search.
    pub(crate) marks: Mutex<(u32, Vec<u32>)>,
    pub(crate) met: Mutex<HashMap<(usize, usize, [i64; 3]), (f64, V3)>>,
}

impl Scene {
    /// What the ground is made of here.
    pub fn land(&self, x: f64, z: f64) -> Option<StuffId> {
        self.lands.iter().find(|l| x >= l.low[0] && x < l.high[0] && z >= l.low[1] && z < l.high[1]).map(|l| l.stuff)
    }

    pub fn stuff_id(&self, name: &str) -> Result<StuffId, String> {
        let found = self.stuff.iter().position(|s| s.name == name);
        found.map(StuffId).ok_or(format!("unknown material '{name}'"))
    }

    pub fn add_form(&mut self, stuff: StuffId, pieces: Vec<Piece>) -> FormId {
        let far = v3(1e9, 1e9, 1e9);
        let (low, high) = pieces.iter().fold((far, -far), |(l, h), p| (l.min(p.low), h.max(p.high)));
        let volume = pieces.iter().map(|p| p.volume).sum();
        self.forms.push(Form { stuff, rows: Rows::of(&pieces), pieces, volume, low, high, weight: OnceLock::new() });
        FormId(self.forms.len() - 1)
    }

    pub fn add(&mut self, name: &str, form: FormId, at: V3) -> SolidId {
        let (low, high) = (self.forms[form.0].low + at, self.forms[form.0].high + at);
        self.solids.push(Solid {
            name: name.to_string(), form, at, own: None, changes: 0, rows: Rows::default(), gone: false, wall_of: None, liquid_of: None, inside: None,
            body: None, low, high, weight: None, dry: OnceLock::new(), links: vec![], grounded: low.y < 0.008, worn: 0.0, cracked: 0, item: 0, owner: None,
        });
        SolidId(self.solids.len() - 1)
    }

    pub fn pieces(&self, id: SolidId) -> &[Piece] {
        let s = &self.solids[id.0];
        if s.gone {
            return &[];
        }
        s.own.as_deref().unwrap_or(&self.forms[s.form.0].pieces)
    }

    /// To find the pieces of a solid that are near a place.
    pub fn rows(&self, id: SolidId) -> &Rows {
        let s = &self.solids[id.0];
        if s.gone || s.own.is_some() { &s.rows } else { &self.forms[s.form.0].rows }
    }

    /// Kilograms, with what is in it.
    pub fn mass(&self, id: SolidId) -> f64 {
        let s = &self.solids[id.0];
        let mass = self.pieces(id).iter().map(|p| p.volume).sum::<f64>() * self.stuff_of(id).density;
        match s.wall_of {
            Some(t) => mass * (1.0 + self.vessels[t.0].tank.volume() * self.vessels[t.0].tank.density / mass.max(0.1)),
            None => mass,
        }
    }

    pub fn stuff_of(&self, id: SolidId) -> &Stuff {
        &self.stuff[self.forms[self.solids[id.0].form.0].stuff.0]
    }

    pub fn bounds(&self, id: SolidId) -> (V3, V3) {
        (self.solids[id.0].low, self.solids[id.0].high)
    }

    /// New pieces for a solid: everything worked out from them starts afresh.
    pub fn reshape(&mut self, id: SolidId, mut pieces: Vec<Piece>) {
        let far = v3(1e9, 1e9, 1e9);
        let (low, high) = pieces.iter().fold((far, -far), |(l, h), p| (l.min(p.low), h.max(p.high)));
        let s = &mut self.solids[id.0];
        (s.low, s.high, s.weight) = (low + s.at, high + s.at, None);
        s.dry = OnceLock::new();
        s.grounded = s.low.y < 0.008;
        mechanics::pierce::in_rows(&mut pieces, low, high);
        s.rows = Rows::of(&pieces);
        s.own = Some(pieces);
        s.changes += 1;
    }

    /// Without what is in a tank.
    pub fn dry_weight(&self, id: SolidId) -> Weight {
        let s = &self.solids[id.0];
        *s.dry.get_or_init(|| match &s.own {
            Some(p) => Weight::of(p, s.at, self.stuff_of(id).density),
            None => {
                let f = &self.forms[s.form.0];
                let mut w = *f.weight.get_or_init(|| Weight::of(&f.pieces, ZERO, self.stuff_of(id).density));
                w.middle += s.at;
                w
            }
        })
    }

    pub fn weigh(&mut self, id: SolidId) -> Weight {
        if let Some(w) = self.solids[id.0].weight {
            return w;
        }
        let mut w = self.dry_weight(id);
        let s = &self.solids[id.0];
        // What is in a tank weighs along with it.
        if let Some(t) = s.wall_of {
            let v = &self.vessels[t.0];
            let k = 1.0 + v.tank.volume() * v.tank.density / w.mass.max(0.1);
            w.mass *= k;
            w.turning = w.turning.map(|m| mechanics::space::M3(m.0.map(|r| r * k)));
        }
        self.solids[id.0].weight = Some(w);
        w
    }

    /// Call once after everything has been added.
    pub fn sort_into_grid(&mut self) {
        let far = v3(1e9, 1e9, 1e9);
        let all = (0..self.solids.len()).map(|i| self.bounds(SolidId(i)));
        let (low, high) = all.fold((far, -far), |(l, h), b| (l.min(b.0), h.max(b.1)));
        let (low, high) = (low - EDGE, high + EDGE);
        let n = |v: f64| (v / CELL) as usize + 1;
        let d = high - low;
        let size = [n(d.x), n(d.y), n(d.z)];
        let mut g = Grid { low, high, size, cells: vec![vec![]; size[0] * size[1] * size[2]] };
        g.cells.shrink_to_fit();
        self.grid = g;
        for i in 0..self.solids.len() {
            self.into_grid(SolidId(i));
        }
    }

    /// Solids that come later, such as the halves of a broken one.
    pub fn into_grid(&mut self, id: SolidId) {
        let (l, h) = self.bounds(id);
        let g = &mut self.grid;
        // A little wider, because bullets have a size.
        let (a, b) = (g.place(l - EDGE * 0.1), g.place(h + EDGE * 0.1));
        for x in a[0]..=b[0] {
            for y in a[1]..=b[1] {
                for z in a[2]..=b[2] {
                    g.cells[(x * g.size[1] + y) * g.size[2] + z].push(id.0 as u32);
                }
            }
        }
    }

    /// Solids still standing in their place whose box touches this one.
    pub fn in_box(&self, low: V3, high: V3, out: &mut Vec<u32>) {
        self.in_box_of(low, high, None, out);
    }

    /// The same for the parts of a loose body. They are found where they were
    /// built, so the box must be given there too.
    pub fn in_box_of(&self, low: V3, high: V3, body: Option<usize>, out: &mut Vec<u32>) {
        let g = &self.grid;
        if g.cells.is_empty() || low.x > g.high.x || low.y > g.high.y || low.z > g.high.z
            || high.x < g.low.x || high.y < g.low.y || high.z < g.low.z
        {
            return;
        }
        let (a, b) = (g.place(low), g.place(high));
        let begun = out.len();
        for x in a[0]..=b[0] {
            for y in a[1]..=b[1] {
                for z in a[2]..=b[2] {
                    for &i in &g.cells[(x * g.size[1] + y) * g.size[2] + z] {
                        let s = &self.solids[i as usize];
                        let apart = s.low.x > high.x || s.low.y > high.y || s.low.z > high.z
                            || s.high.x < low.x || s.high.y < low.y || s.high.z < low.z;
                        if !apart && !s.gone && s.body == body && s.liquid_of.is_none() {
                            out.push(i);
                        }
                    }
                }
            }
        }
        if a != b && out.len() > begun {
            out[begun..].sort_unstable();
            let mut keep = begun + 1;
            for n in begun + 1..out.len() {
                if out[n] != out[n - 1] {
                    out[keep] = out[n];
                    keep += 1;
                }
            }
            out.truncate(keep);
        }
    }

    /// Between which distances a line runs through the scene.
    pub fn within_reach(&self, from: V3, way: V3, most: f64) -> Option<(f64, f64)> {
        let (mut start, mut end) = (0.0f64, most);
        for ((o, d), (l, h)) in from.array().into_iter().zip(way.array())
            .zip(self.grid.low.array().into_iter().zip(self.grid.high.array()))
        {
            if d.abs() < 1e-12 {
                if o < l || o > h {
                    return None;
                }
                continue;
            }
            let (a, b) = ((l - o) / d, (h - o) / d);
            start = start.max(a.min(b));
            end = end.min(a.max(b));
        }
        (start < end).then_some((start, end))
    }

    /// A brick or its mortar with others all around: only its two big sides
    /// can be seen.
    pub fn walled_in(&self, id: SolidId) -> bool {
        let s = &self.solids[id.0];
        if s.name != "brick" && s.name != "mortar" {
            return false;
        }
        let (d, m) = (s.high - s.low, (s.low + s.high) * 0.5);
        let along = if d.x > d.z { v3(1.0, 0.0, 0.0) } else { v3(0.0, 0.0, 1.0) };
        let up = v3(0.0, 1.0, 0.0);
        let mut near = vec![];
        [along, -along, up, -up].into_iter().all(|w| {
            let reach = 0.5 * d.dot(w).abs() + 0.012;
            // At both halves, because the rows lie half a brick apart.
            [-0.35, 0.35].into_iter().all(|k| {
                let p = m + w * reach + if w.y != 0.0 { along * (k * d.dot(along)) } else { ZERO };
                near.clear();
                self.in_box(p, p, &mut near);
                p.y < 0.0 || near.iter().any(|&n| n as usize != id.0 && matches!(&self.solids[n as usize].name[..], "brick" | "mortar" | "lintel"))
            })
        })
    }

    pub fn covers(&self, p: V3) -> bool {
        self.grid.covers(p)
    }

    /// Solids whose box comes near the way from a to b. Keep it short: only the
    /// cells of both ends are looked at.
    pub fn near(&self, a: V3, b: V3, edge: f64, out: &mut Vec<SolidId>) {
        out.clear();
        if !self.covers(a) && !self.covers(b) {
            return;
        }
        let e = v3(edge, edge, edge);
        let (low, high) = (a.min(b) - e, a.max(b) + e);
        let (from, to) = (self.grid.place(a), self.grid.place(b));
        for (n, c) in [from, to].into_iter().enumerate() {
            if n == 1 && from == to {
                break;
            }
            for &i in &self.grid.cells[(c[0] * self.grid.size[1] + c[1]) * self.grid.size[2] + c[2]] {
                let id = SolidId(i as usize);
                let (l, h) = self.bounds(id);
                let apart = l.x > high.x || l.y > high.y || l.z > high.z
                    || h.x < low.x || h.y < low.y || h.z < low.z;
                let s = &self.solids[i as usize];
                if !apart && !s.gone && s.body.is_none() && !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }

    /// Every fixed solid that touches a box, however many cells it covers.
    pub fn around(&self, low: V3, high: V3, out: &mut Vec<SolidId>) {
        out.clear();
        if !self.covers(low) && !self.covers(high) {
            return;
        }
        let (a, b) = (self.grid.place(low), self.grid.place(high));
        for x in a[0]..=b[0] {
            for y in a[1]..=b[1] {
                for z in a[2]..=b[2] {
                    for &i in &self.grid.cells[(x * self.grid.size[1] + y) * self.grid.size[2] + z] {
                        let (id, s) = (SolidId(i as usize), &self.solids[i as usize]);
                        let (l, h) = self.bounds(id);
                        let apart = l.x > high.x || l.y > high.y || l.z > high.z || h.x < low.x || h.y < low.y || h.z < low.z;
                        if !apart && !s.gone && s.body.is_none() && !out.contains(&id) {
                            out.push(id);
                        }
                    }
                }
            }
        }
    }

    /// The first solid on a line, and how far away it is.
    pub fn look(&self, from: V3, way: V3, most: f64) -> Option<(f64, SolidId)> {
        if self.grid.cells.is_empty() {
            return None;
        }
        // Skip the empty stretch before the scene.
        let (start, end) = self.within_reach(from, way, most)?;
        let (mut near, step) = (vec![], CELL * 0.5);
        let mut t = start;
        while t < end {
            let (a, b) = (from + way * t, from + way * (t + step).min(end));
            self.near(a, b, 0.0, &mut near);
            let mut best: Option<(f64, SolidId)> = None;
            for &id in &near {
                if self.solids[id.0].liquid_of.is_some() {
                    continue;
                }
                let o = self.solids[id.0].at;
                let (a, b) = (a - o, b - o);
                for p in self.rows(id).near(self.pieces(id), a.min(b), a.max(b)) {
                    if let Some((f, _)) = p.within(a, b) {
                        let d = t + f * step;
                        if best.map_or(true, |b| d < b.0) {
                            best = Some((d, id));
                        }
                    }
                }
            }
            if best.is_some() {
                return best;
            }
            t += step;
        }
        None
    }

    pub fn left(&self, id: SolidId) -> f64 {
        self.pieces(id).iter().map(|p| p.volume).sum::<f64>()
            / self.forms[self.solids[id.0].form.0].volume
    }
}

impl Place for Scene {
    fn standing(&self, low: V3, high: V3, out: &mut Vec<u32>) {
        self.in_box(low, high, out);
    }
    fn shape(&self, part: u32) -> (&[Piece], V3) {
        let id = SolidId(part as usize);
        (if self.solids[id.0].liquid_of.is_some() { &[] } else { self.pieces(id) }, self.solids[id.0].at)
    }
    fn rows(&self, part: u32) -> Option<&Rows> {
        Some(self.rows(SolidId(part as usize)))
    }
    fn floor(&self, x: f64, z: f64) -> f64 {
        if self.craters.all.is_empty() { 0.0 } else { self.craters.floor(x, z) }
    }
    fn parts_near(&self, body: usize, low: V3, high: V3, out: &mut Vec<u32>) -> bool {
        self.in_box_of(low, high, Some(body), out);
        true
    }
    fn around(&self, part: u32) -> (V3, V3) {
        self.bounds(SolidId(part as usize))
    }
    fn stamp(&self, part: u32) -> u32 {
        self.solids[part as usize].changes
    }
}
