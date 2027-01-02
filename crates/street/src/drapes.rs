//! Cloth in the scene: what holds it, which air moves it, and what hits it.

use crate::{build::{list, point}, hold::distance, scene::{BulletId, Scene, SolidId, StuffId}, world::World};
use mechanics::{blast, cloth::Cloth, datafile::read, space::{v3, V3, ZERO}};

/// How far from its holder cloth may hang.
const REACH: f64 = 0.34;
/// Holes in one square before it falls apart.
const HOLES: usize = 7;
/// How long cloth moves in full after a hit (s).
const LIVELY: f64 = 2.5;

struct Pin {
    point: usize,
    solid: SolidId,
    /// Where the point was when the holder was built, and how far from it.
    at: V3,
    far: f64,
}

pub struct Drape {
    pub cloth: Cloth,
    pub stuff: StuffId,
    pins: Vec<Pin>,
    /// Square, place in it, radius in metres.
    pub holes: Vec<(usize, f64, f64, f64)>,
    pub pictured: bool,
    near: Vec<u32>,
    /// Kelvin, and the share that is left, for every point. Empty: never hot.
    pub(crate) fire: Vec<(f64, f64)>,
    around: (V3, V3),
    /// There is a wind here that never lets it rest.
    sways: bool,
    /// Seconds in which it moves in full: something just hit it, or its holder moved.
    lively: f64,
}

pub(crate) fn read_drapes(house: &str, scene: &Scene) -> Result<Vec<Drape>, String> {
    let mut all = vec![];
    for e in read(house)?.iter().filter(|e| e.text("cloth").is_ok()) {
        let bad = |k: &str| format!("[{}] cannot read '{k}'", e.name);
        let s: Vec<V3> = list(e, "sheet")?.iter().filter_map(|p| point(p)).collect();
        let [corner, across, drop] = s[..] else { return Err(bad("sheet")) };
        let p = list(e, "points")?;
        let [n, m] = p[0][..] else { return Err(bad("points")) };
        let (n, m) = (n as usize, m as usize);
        if n < 2 || m < 2 || n * m > 1000 {
            return Err(bad("points"));
        }
        let mut cloth = Cloth::new(corner, across, drop, [n, m], e.number("folds")?, e.above_zero("weight")?);
        if e.text("without").is_ok() {
            for w in list(e, "without")? {
                let [a, b, c, d] = w[..] else { return Err(bad("without")) };
                for i in 0..n * m {
                    let (x, y) = ((i % n) as f64 / (n - 1) as f64, (i / n) as f64 / (m - 1) as f64);
                    if x >= a && x <= b && y >= c && y <= d {
                        cloth.burn(i);
                    }
                }
            }
            cloth.lost.clear();
        }
        let ends = e.text("held")? == "ends";
        let mut pins = vec![];
        for i in (0..n).filter(|i| !ends || *i == 0 || i + 1 == n) {
            let (at, mut near) = (cloth.at[i], vec![]);
            scene.in_box(at - v3(REACH, REACH, REACH), at + v3(REACH, REACH, REACH), &mut near);
            // Things that stand loose from the start are not in the grid.
            near.extend((0..scene.solids.len()).filter(|s| scene.solids[*s].item > 0).map(|s| s as u32));
            let best = near.into_iter().map(|s| SolidId(s as usize))
                .map(|s| (distance(scene.pieces(s), at - scene.solids[s.0].at).0, s))
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            if let Some((far, solid)) = best.filter(|b| b.0 < REACH) {
                cloth.held[i] = true;
                pins.push(Pin { point: i, solid, at, far });
            }
        }
        if pins.is_empty() {
            return Err(format!("[{}] nothing to hang on", e.name));
        }
        let around = cloth.bounds();
        all.push(Drape { cloth, stuff: scene.stuff_id(e.text("cloth")?)?, pins, holes: vec![], pictured: false, near: vec![], fire: vec![], around, sways: false, lively: 0.0 });
    }
    Ok(all)
}

impl World {
    pub(crate) fn move_cloth(&mut self, dt: f64) {
        let mut all = std::mem::take(&mut self.drapes);
        let look = (self.time + crate::world::CLOTH_LATER) % 200_000 == 0;
        for d in &mut all {
            let mut free = vec![];
            for (k, p) in d.pins.iter().enumerate() {
                let s = &self.scene.solids[p.solid.0];
                if s.gone || look && distance(self.scene.pieces(p.solid), p.at - s.at).0 > p.far + 0.03 {
                    free.push(k);
                    continue;
                }
                let at = self.now_at(p.solid, p.at, ZERO).0;
                if d.cloth.held[p.point] && (at - d.cloth.at[p.point]).length() > 1e-5 {
                    d.cloth.at[p.point] = at;
                    d.cloth.wake();
                    d.lively = LIVELY;
                }
            }
            for k in free.into_iter().rev() {
                d.cloth.held[d.pins.remove(k).point] = false;
                d.cloth.wake();
                d.lively = LIVELY;
            }
            let feet = self.player.body.feet;
            if look || d.near.is_empty() {
                let (l, h) = d.cloth.bounds();
                let e = v3(0.12, 0.12, 0.12);
                d.near.clear();
                self.scene.in_box(l - e, h + e, &mut d.near);
                let pins = &d.pins;
                d.near.retain(|n| !pins.iter().any(|p| p.solid.0 == *n as usize) && self.scene.solids[*n as usize].liquid_of.is_none());
                let m = (l + h) * 0.5;
                let wind = self.air.haze.moves(m.array());
                let apart = v3(feet.x.max(l.x).min(h.x) - feet.x, 0.0, feet.z.max(l.z).min(h.z) - feet.z);
                d.sways = v3(wind[0], wind[1], wind[2]).length() > 0.2;
                if d.sways || apart.length() < 0.5 && self.player.body.speed.length() > 0.1 {
                    d.cloth.wake();
                }
            }
        }
        // What only sways in the wind and is far from the player takes fewer steps. It sways
        // more slowly then, which nobody sees from there.
        let (feet, turn) = (self.player.body.feet, (self.time / (dt * 1e6) as u64) as usize);
        let mut due: Vec<&mut Drape> = vec![];
        for (k, d) in all.iter_mut().enumerate().filter(|(_, d)| !d.cloth.asleep) {
            d.lively = (d.lively - dt).max(0.0);
            let m = (d.around.0 + d.around.1) * 0.5 - feet;
            let far = (m.x * m.x + m.z * m.z).sqrt();
            let every = if d.lively > 0.0 || !d.sways || far < 5.0 { 1 } else if far < 14.0 { 2 } else { 4 };
            if (turn + k) % every == 0 {
                due.push(d);
            }
        }
        // Each cloth only looks at what stands still, so several can move at once.
        let (t, feet, haze, scene) = (self.time as f64 * 1e-6, self.player.body.feet, &self.air.haze, &self.scene);
        mechanics::gang::each(&mut due, 2, |d| {
            let air = |p: V3| {
                let v = haze.moves(p.array());
                // A breeze comes in gusts, and curls around everything.
                let gust = 1.0 + 1.3 * mechanics::math::sin_cos(0.9 * t + 0.4 * p.x).0.max(-0.6) + 0.5 * mechanics::math::sin_cos(3.7 * t + 2.1 * p.x + 1.3 * p.y).0;
                let v = v3(v[0], v[1], v[2]);
                v * gust + v3(-v.z, 0.0, v.x) * (0.5 * mechanics::math::sin_cos(1.7 * t + 1.1 * p.y).0)
            };
            let near = &d.near;
            let solid = |p: V3| {
                let mut p = v3(p.x, p.y.max(0.006), p.z);
                let (x, z) = (p.x - feet.x, p.z - feet.z);
                let r = (x * x + z * z).sqrt();
                if r < 0.26 && p.y < feet.y + 1.75 {
                    p = v3(feet.x + x / r.max(1e-6) * 0.26, p.y, feet.z + z / r.max(1e-6) * 0.26);
                }
                const THICK: f64 = 0.008;
                for &n in near {
                    let s = &scene.solids[n as usize];
                    if p.x < s.low.x - THICK || p.y < s.low.y - THICK || p.z < s.low.z - THICK || p.x > s.high.x + THICK || p.y > s.high.y + THICK || p.z > s.high.z + THICK {
                        continue;
                    }
                    let q = p - s.at;
                    for piece in scene.pieces(SolidId(n as usize)) {
                        let out = piece.shape.faces.iter().map(|f| (f.normal.dot(q - f.corners[0]), f.normal))
                            .fold((-1e9, ZERO), |a, b| if b.0 > a.0 { b } else { a });
                        if out.0 < THICK {
                            p += out.1 * (THICK - out.0);
                            break;
                        }
                    }
                }
                p
            };
            d.cloth.step(dt, air, solid);
            d.around = d.cloth.bounds();
            d.pictured = false;
        });
        self.drapes = all;
    }

    /// Whatever flew since the last millisecond leaves holes in cloth.
    pub(crate) fn pierce_cloth(&mut self) {
        if self.live.is_empty() {
            return;
        }
        let boxes: Vec<_> = self.drapes.iter().map(|d| d.around).collect();
        for n in 0..self.live.len() {
            let id = BulletId(self.live[n]);
            let (from, to) = (self.bullets[id.0].cloth_from, self.bullets[id.0].t.at);
            self.bullets[id.0].cloth_from = to;
            let (a, b) = (from.min(to), from.max(to));
            for (k, (l, h)) in boxes.iter().enumerate() {
                if a.x > h.x || a.y > h.y || a.z > h.z || b.x < l.x || b.y < l.y || b.z < l.z {
                    continue;
                }
                let d = &mut self.drapes[k];
                let Some((i, u, v)) = d.cloth.pierced(from, to) else { continue };
                let b = &self.bullets[id.0];
                let (wide, narrow, _) = b.t.opening(&self.rounds[b.round.0].bodies[b.stage]);
                d.holes.push((i, u, v, (wide * narrow).sqrt() * 0.9));
                d.cloth.kick(i, b.t.speed.unit() * 2.5, 0.02);
                d.lively = LIVELY;
                if d.holes.iter().filter(|h| h.0 == i).count() > HOLES {
                    d.cloth.drop_square(i);
                }
            }
        }
    }

    pub(crate) fn beam_through_cloth(&mut self, from: V3, way: V3) {
        for d in &mut self.drapes {
            if let Some((i, ..)) = d.cloth.pierced(from, from + way * 60.0) {
                d.cloth.drop_square(i);
                d.cloth.wake();
            }
        }
    }

    pub(crate) fn blow_cloth(&mut self, at: V3, charge: f64, echo: f64) {
        for k in 0..self.drapes.len() {
            let (l, h) = self.drapes[k].cloth.bounds();
            let m = (l + h) * 0.5;
            let far = (m - at).length();
            if far > 9.0 {
                continue;
            }
            let open = self.scene.look(at + v3(0.0, 0.1, 0.0), (m - at).unit(), (far - 0.3).max(0.0)).is_none();
            self.drapes[k].lively = LIVELY;
            let d = &mut self.drapes[k].cloth;
            for i in (0..d.at.len()).filter(|&i| d.whole[i]).collect::<Vec<_>>() {
                let way = d.at[i] - at;
                let quick = echo * blast::shove(charge, way.length().max(0.1)) / d.weight * if open { 0.12 } else { 0.02 };
                if quick > 90.0 {
                    d.drop_square(i);
                }
                d.kick(i, way.unit() * (quick.min(14.0) * 0.25), 0.02);
            }
        }
    }
}
