//! Fire that spreads by heat. Everything that can burn is a list of patches.
//! A burning patch gives off heat in proportion to what it burns; that heat
//! shines on its surroundings, licks upwards, and warms the air. A patch that
//! gets hotter than it can stand catches fire too. Nothing else is scripted.

use crate::haze::{Haze, HEAT, SOOT};

const COLD: f64 = 293.0;
const SHINES: f64 = 5.67e-8;
/// Share of the heat that shines out; the rest goes up with the air.
const SHARE: f64 = 0.3;
/// How far heat is followed, in boxes.
const SIDE: i32 = 3;
const UP: i32 = 6;

/// What burns, and how.
#[derive(Clone, Copy, Debug)]
pub struct Fuel {
    /// Kilograms per square metre and second.
    pub burns: f64,
    /// Joules per kilogram.
    pub gives: f64,
    /// Share that becomes soot.
    pub soot: f64,
    /// Catches fire at this many kelvin.
    pub lights: f64,
    /// Joules to warm a square metre of its surface by one kelvin.
    pub warms: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub at: [f64; 3],
    pub fuel: Fuel,
    /// Square metres that burn, and kilograms that are left.
    pub area: f64,
    pub left: f64,
    pub heat: f64,
    pub lit: bool,
    /// Whose patch this is; means something only to the game.
    pub owner: u32,
}

#[derive(Default)]
pub struct Flames {
    pub patches: Vec<Patch>,
    /// How many times quicker than in reality things warm up and burn away.
    pub haste: f64,
    /// Watts per box of air, only for the boxes in `hot`.
    power: Vec<f32>,
    pub hot: Vec<u32>,
    /// Watts per square metre that arrive in a box.
    flux: Vec<f32>,
    touched: Vec<u32>,
}

impl Flames {
    pub fn new(haste: f64) -> Flames {
        Flames { haste, ..Default::default() }
    }

    pub fn burning(&self) -> bool {
        !self.hot.is_empty() || self.patches.iter().any(|p| p.lit)
    }

    fn fit(&mut self, air: &Haze) {
        let n = air.size[0] * air.size[1] * air.size[2];
        self.power.resize(n, 0.0);
        self.flux.resize(n, 0.0);
    }

    /// Something burns here with this many watts during this step.
    pub fn feed(&mut self, air: &mut Haze, at: [f64; 3], watts: f64, soot: f64, dt: f64) {
        self.fit(air);
        let Some(c) = air.place(at) else { return };
        let i = air.index(c);
        if self.power[i] == 0.0 {
            self.hot.push(i as u32);
        }
        self.power[i] += watts as f32;
        // The flame is taller than one box, so the heat goes in a little higher.
        let high = [at[0], at[1] + 0.2, at[2]];
        air.add(high, HEAT, watts * (1.0 - SHARE) * dt);
        air.add(high, SOOT, soot * dt);
    }

    /// Heat that arrives at a place, in watts per square metre.
    pub fn arrives(&self, air: &Haze, at: [f64; 3]) -> f64 {
        let Some(c) = air.place(at).filter(|_| !self.flux.is_empty()) else { return 0.0 };
        let i = air.index(c);
        // Things often lie right on the border of two boxes.
        let near = [(1, 0), (air.size[0], 2), (air.size[0] * air.size[2], 1)].into_iter().fold(0.0f32, |m, (s, k)| {
            let a = if c[k] > 0 { self.flux[i - s] } else { 0.0 };
            let b = if c[k] + 1 < air.size[k] { self.flux[i + s] } else { 0.0 };
            m.max(a).max(b)
        });
        let hot = (air.carried[HEAT][i] as f64).max(0.0);
        self.flux[i].max(near * 0.6) as f64 + 25.0 * hot + SHINES * 0.5 * ((COLD + hot).powi(4) - COLD.powi(4))
    }

    /// Follows the heat of every burning box through open air only.
    fn spread(&mut self, air: &Haze) {
        for i in self.touched.drain(..) {
            self.flux[i as usize] = 0.0;
        }
        const W: usize = (2 * SIDE + 1) as usize;
        const H: usize = (UP + 2) as usize;
        let mut hot = std::mem::take(&mut self.hot);
        hot.sort();
        let mut seen = [0.0f32; W * W * H];
        let mut queue: Vec<[i32; 3]> = vec![];
        for &i in &hot {
            let i = i as usize;
            let watts = std::mem::take(&mut self.power[i]) as f64;
            let c = [(i % air.size[0]) as i32, (i / (air.size[0] * air.size[2])) as i32, (i / air.size[0] % air.size[2]) as i32];
            // Height of the flame from its power, the usual rule for fires.
            let tall = 0.235 * (watts / 1000.0).powf(0.4);
            seen.fill(0.0);
            queue.clear();
            queue.push([0, 0, 0]);
            seen[((SIDE as usize) * W + SIDE as usize) + W * W] = 1.0;
            let mut n = 0;
            while n < queue.len() {
                let d = queue[n];
                n += 1;
                let k = |d: [i32; 3]| (d[1] + 1) as usize * W * W + (d[2] + SIDE) as usize * W + (d[0] + SIDE) as usize;
                let clear = seen[k(d)];
                let at = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
                let j = air.index([at[0] as usize, at[1] as usize, at[2] as usize]);
                let h = air.cell;
                let flat = (d[0] * d[0] + d[2] * d[2]) as f64;
                let far = (((flat + (d[1] * d[1]) as f64).sqrt()) * h).max(0.5 * h);
                let mut heat = SHARE * watts / (4.0 * std::f64::consts::PI * far * far);
                let up = d[1] as f64 * h;
                if d[1] >= 0 && up < tall && flat <= 2.0 {
                    heat += 30e3 * (1.0 - up / tall) * if flat == 0.0 { 1.0 } else { 0.25 };
                }
                if self.flux[j] == 0.0 {
                    self.touched.push(j as u32);
                }
                self.flux[j] = (self.flux[j] + heat as f32 * clear).min(120e3);
                for (axis, step) in [(1, 1), (0, 1), (0, -1), (2, 1), (2, -1), (1, -1)] {
                    let mut e = d;
                    e[axis] += step;
                    let limit = if axis == 1 { e[1] >= -1 && e[1] <= UP } else { e[axis].abs() <= SIDE };
                    let to = c[axis] + e[axis];
                    if !limit || to < 0 || to >= air.size[axis] as i32 || seen[k(e)] > 0.0 {
                        continue;
                    }
                    let mut side = [at[0] as usize, at[1] as usize, at[2] as usize];
                    if step < 0 {
                        side[axis] -= 1;
                    }
                    let open = clear * air.is_open(side, axis) as f32;
                    if open > 0.05 {
                        seen[k(e)] = open;
                        queue.push(e);
                    }
                }
            }
        }
        hot.clear();
        self.hot = hot;
    }

    /// Returns the patches that have burned away. Call `feed` for whatever else
    /// burns before this.
    pub fn step(&mut self, air: &mut Haze, dt: f64) -> Vec<usize> {
        self.fit(air);
        let mut patches = std::mem::take(&mut self.patches);
        for p in patches.iter().filter(|p| p.lit && p.left > 0.0) {
            let rate = p.fuel.burns * p.area;
            self.feed(air, p.at, rate * p.fuel.gives, rate * p.fuel.soot, dt);
        }
        self.spread(air);
        let mut out = vec![];
        for (i, p) in patches.iter_mut().enumerate().filter(|(_, p)| p.left > 0.0) {
            if p.lit {
                p.left -= p.fuel.burns * p.area * dt * self.haste;
                if p.left <= 0.0 {
                    p.lit = false;
                    out.push(i);
                }
                continue;
            }
            let gets = self.arrives(air, p.at);
            if gets <= 1.0 && p.heat < COLD + 1.0 {
                continue;
            }
            // What it gives back itself; solved so that big steps stay calm.
            let loses = |t: f64| SHINES * 0.9 * (t.powi(4) - COLD.powi(4)) + 10.0 * (t - COLD);
            let slope = 4.0 * SHINES * 0.9 * p.heat.powi(3) + 10.0;
            let c = p.fuel.warms / self.haste;
            p.heat += (gets - loses(p.heat)) * dt / (c + slope * dt);
            p.lit = p.heat > p.fuel.lights;
        }
        self.patches = patches;
        out
    }

    /// A short burst of heat, in joules per square metre at this patch.
    pub fn scorch(&mut self, i: usize, joules: f64) {
        let p = &mut self.patches[i];
        if p.left > 0.0 {
            p.heat += joules / p.fuel.warms;
            p.lit |= p.heat > p.fuel.lights;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wood(at: [f64; 3]) -> Patch {
        let fuel = Fuel { burns: 0.012, gives: 15e6, soot: 0.01, lights: 573.0, warms: 2600.0 };
        Patch { at, fuel, area: 0.2, left: 1.5, heat: COLD, lit: false, owner: 0 }
    }

    /// Fire climbs a wooden post faster than it creeps along a beam, burns it
    /// away in the end, and does not reach wood on the far side of a wall.
    #[test]
    fn fire_climbs_and_stops_at_a_wall() {
        let mut air = Haze::new([0.0; 3], 0.35, [20, 12, 20], [0.0, 0.0]);
        for y in 0..11 {
            for z in 0..19 {
                air.set_open([10, y, z], 0, 0.0);
            }
        }
        let mut f = Flames::new(6.0);
        let at = |x: usize, y: usize| [(x as f64 + 0.5) * 0.35, (y as f64 + 0.5) * 0.35, 3.6];
        // A post, a beam on the ground away from it, and wood behind the wall.
        let post: Vec<_> = (0..6).map(|y| { f.patches.push(wood(at(7, y))); f.patches.len() - 1 }).collect();
        let beam: Vec<_> = (1..7).map(|k| { f.patches.push(wood(at(7 - k, 0))); f.patches.len() - 1 }).collect();
        f.patches.push(wood(at(12, 1)));
        f.patches[post[0]].lit = true;
        let (mut up, mut along) = (0.0, 0.0);
        for n in 0..3000 {
            f.step(&mut air, 0.1);
            let t = n as f64 * 0.1;
            if up == 0.0 && f.patches[post[4]].lit { up = t }
            if along == 0.0 && f.patches[beam[4]].lit { along = t }
        }
        assert!(up > 0.5 && (along == 0.0 || up < along * 0.7), "{up} {along}");
        assert!(f.patches[post[0]].left <= 0.0 && !f.patches[12].lit && f.patches[12].left > 1.4);
    }
}
