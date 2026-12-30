//! Everything solid in the street, in lists, and a grid to find it quickly.

use mechanics::{datafile::read, leak::Tank, pierce::Piece, space::{v3, V3}};

macro_rules! ids {
    ($($n:ident)*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $n(pub usize);
    )*};
}
ids!(StuffId FormId SolidId TankId BulletId);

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
    pub volume: f64,
    pub low: V3,
    pub high: V3,
}

pub struct Solid {
    pub name: String,
    pub form: FormId,
    pub at: V3,
    /// Its own pieces once it is damaged.
    pub own: Option<Vec<Piece>>,
    pub gone: bool,
    /// The tank whose wall this is.
    pub wall_of: Option<TankId>,
    /// The tank whose liquid this is.
    pub liquid_of: Option<TankId>,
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

#[derive(Default)]
pub struct Scene {
    pub stuff: Vec<Stuff>,
    pub forms: Vec<Form>,
    pub solids: Vec<Solid>,
    pub vessels: Vec<Vessel>,
    grid: Grid,
}

impl Scene {
    pub fn stuff_id(&self, name: &str) -> Result<StuffId, String> {
        let found = self.stuff.iter().position(|s| s.name == name);
        found.map(StuffId).ok_or(format!("unknown material '{name}'"))
    }

    pub fn add_form(&mut self, stuff: StuffId, pieces: Vec<Piece>) -> FormId {
        let far = v3(1e9, 1e9, 1e9);
        let (low, high) = pieces.iter().fold((far, -far), |(l, h), p| (l.min(p.low), h.max(p.high)));
        let volume = pieces.iter().map(|p| p.shape.volume()).sum();
        self.forms.push(Form { stuff, pieces, volume, low, high });
        FormId(self.forms.len() - 1)
    }

    pub fn add(&mut self, name: &str, form: FormId, at: V3) -> SolidId {
        self.solids.push(Solid {
            name: name.to_string(), form, at, own: None, gone: false, wall_of: None, liquid_of: None,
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

    pub fn stuff_of(&self, id: SolidId) -> &Stuff {
        &self.stuff[self.forms[self.solids[id.0].form.0].stuff.0]
    }

    pub fn bounds(&self, id: SolidId) -> (V3, V3) {
        let s = &self.solids[id.0];
        let f = &self.forms[s.form.0];
        (f.low + s.at, f.high + s.at)
    }

    /// Call once after everything has been added. Solids never move.
    pub fn sort_into_grid(&mut self) {
        let far = v3(1e9, 1e9, 1e9);
        let all = (0..self.solids.len()).map(|i| self.bounds(SolidId(i)));
        let (low, high) = all.fold((far, -far), |(l, h), b| (l.min(b.0), h.max(b.1)));
        let (low, high) = (low - EDGE, high + EDGE);
        let n = |v: f64| (v / CELL) as usize + 1;
        let d = high - low;
        let size = [n(d.x), n(d.y), n(d.z)];
        let mut g = Grid { low, high, size, cells: vec![vec![]; size[0] * size[1] * size[2]] };
        for i in 0..self.solids.len() {
            let (l, h) = self.bounds(SolidId(i));
            // A little wider, because bullets have a size.
            let (a, b) = (g.place(l - EDGE * 0.1), g.place(h + EDGE * 0.1));
            for x in a[0]..=b[0] {
                for y in a[1]..=b[1] {
                    for z in a[2]..=b[2] {
                        g.cells[(x * size[1] + y) * size[2] + z].push(i as u32);
                    }
                }
            }
        }
        self.grid = g;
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
                if !apart && !self.solids[i as usize].gone && !out.contains(&id) {
                    out.push(id);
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
                for p in self.pieces(id) {
                    if let Some((f, _)) = p.within(a - o, b - o) {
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
        self.pieces(id).iter().map(|p| p.shape.volume()).sum::<f64>()
            / self.forms[self.solids[id.0].form.0].volume
    }
}
