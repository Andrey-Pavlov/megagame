//! Air that moves, and what hangs in it: smoke, dust, steam and heat. Space is
//! divided into coarse boxes. Air flows from box to box, warm air rises, and
//! nothing passes a wall unless there is an opening. Nothing disappears by
//! itself: dust hangs until it settles, leaves through a window or blows away.
//!
//! Only the part of space where something happens is worked out.

use std::sync::Arc;

/// What the air carries, in kilograms per cubic metre.
pub const SOOT: usize = 0;
pub const DUST: usize = 1;
pub const STEAM: usize = 2;
/// Degrees above normal.
pub const HEAT: usize = 3;
/// Oxygen that fire has used up.
pub const SPENT: usize = 4;
pub const KINDS: usize = 5;

const GRAVITY: f32 = 9.81;
const NORMAL: f32 = 293.0;
const AIR: f32 = 1.2;
const ROUNDS: usize = 10;
/// Enough while no blast throws the air about: it starts from the last answer.
const FEW_ROUNDS: usize = 5;
/// Metres per second that fine dust and soot sink in still air.
const SINKS: [f32; KINDS] = [0.0004, 0.003, 0.0, 0.0, 0.0];
/// Small whirls mix neighbouring boxes, square metres per second.
const MIXES: f32 = 0.012;
/// Per second: steam that dries up, heat that walls and mixing take away.
const FADES: [f32; KINDS] = [0.0, 0.0, 0.16, 0.10, 0.0];
/// Less than this cannot be seen or felt.
const NOTHING: [f32; KINDS] = [2e-6, 6e-6, 2e-5, 0.4, 3e-3];
const FASTEST: f32 = 9.0;

/// Air that a blast is pushing away.
#[derive(Clone, Copy)]
struct Gust {
    at: [f64; 3],
    reach: f64,
    /// Steps it still lasts.
    left: usize,
}

const GUST_STEPS: usize = 5;

impl Gust {
    fn speed(&self, far: f64) -> f64 {
        let near = (1.0 - far / self.reach).max(0.0);
        45.0 * near * near * (self.left as f64 / GUST_STEPS as f64)
    }
}

pub struct Haze {
    pub low: [f64; 3],
    pub cell: f64,
    pub size: [usize; 3],
    /// Share of the side towards the next box (along x, y, z) that is open.
    /// It hardly ever changes, so a copy that is lent out shares it.
    open: [Arc<Vec<f32>>; 3],
    /// Speed of the air through those sides.
    flow: [Vec<f32>; 3],
    pub carried: [Vec<f32>; KINDS],
    press: Vec<f32>,
    wind: [f32; 2],
    /// Boxes from and up to which something happens. Empty when all is calm.
    pub busy: Option<([usize; 3], [usize; 3])>,
    spare: Vec<f32>,
    /// Which kinds are in the air at all.
    any: [bool; KINDS],
    /// Kinds that are left out. Heat and used-up oxygen always count.
    pub without: [bool; KINDS],
    gusts: Vec<Gust>,
    /// While a copy is being worked on elsewhere: what is added here meanwhile.
    log: Option<Vec<Change>>,
    /// The step that is being done in slices.
    under_way: Option<Step>,
}

/// Something that happened to the air from outside.
#[derive(Clone, Copy)]
enum Change {
    Open([usize; 3], usize, f64),
    Add([f64; 3], usize, f64),
    Burst([f64; 3], f64, f64),
    Blast([f64; 3], f64),
    Clear(usize),
}

/// How far a step has come. All its slices work on the same boxes.
#[derive(Clone, Copy)]
struct Step {
    a: [usize; 3],
    b: [usize; 3],
    dt: f32,
    quick: f32,
    at: usize,
    rounds: usize,
}

impl Haze {
    pub fn new(low: [f64; 3], cell: f64, size: [usize; 3], wind: [f64; 2]) -> Haze {
        let n = size[0] * size[1] * size[2];
        let many = |v: f32| vec![v; n];
        Haze {
            low, cell, size,
            open: std::array::from_fn(|_| Arc::new(many(1.0))),
            flow: [many(wind[0] as f32), many(0.0), many(wind[1] as f32)],
            carried: std::array::from_fn(|_| many(0.0)),
            press: many(0.0), wind: [wind[0] as f32, wind[1] as f32], busy: None, spare: many(0.0), any: [false; KINDS], without: [false; KINDS], gusts: vec![], log: None, under_way: None,
        }
    }

    /// Boxes lie x by x, then z by z, then layer by layer.
    pub fn index(&self, c: [usize; 3]) -> usize {
        (c[1] * self.size[2] + c[2]) * self.size[0] + c[0]
    }

    fn stride(&self) -> [usize; 3] {
        [1, self.size[0] * self.size[2], self.size[0]]
    }

    pub fn middle(&self, c: [usize; 3]) -> [f64; 3] {
        std::array::from_fn(|k| self.low[k] + (c[k] as f64 + 0.5) * self.cell)
    }

    pub fn place(&self, at: [f64; 3]) -> Option<[usize; 3]> {
        let mut c = [0; 3];
        for k in 0..3 {
            let v = (at[k] - self.low[k]) / self.cell;
            if v < 0.0 || v >= self.size[k] as f64 {
                return None;
            }
            c[k] = v as usize;
        }
        Some(c)
    }

    /// How much of the side of box `c` towards the next one along `axis` is open.
    pub fn set_open(&mut self, c: [usize; 3], axis: usize, share: f64) {
        self.note(Change::Open(c, axis, share));
        let i = self.index(c);
        let share = if share < 0.02 { 0.0 } else { share as f32 };
        if self.open[axis][i] != share {
            Arc::make_mut(&mut self.open[axis])[i] = share;
        }
    }

    pub fn is_open(&self, c: [usize; 3], axis: usize) -> f64 {
        self.open[axis][self.index(c)] as f64
    }

    /// How fast the air moves here, in metres per second.
    pub fn moves(&self, at: [f64; 3]) -> [f64; 3] {
        match self.place(at) {
            Some(c) => {
                let (i, s) = (self.index(c), self.stride());
                std::array::from_fn(|k| if c[k] > 0 { 0.5 * (self.flow[k][i] + self.flow[k][i - s[k]]) } else { self.flow[k][i] } as f64)
            }
            None => [self.wind[0] as f64, 0.0, self.wind[1] as f64],
        }
    }

    /// Lets the wind find its way around everything once. Closed rooms are calm.
    pub fn settle(&mut self) {
        let all = ([1, 0, 1], [self.size[0] - 1, self.size[1] - 1, self.size[2] - 1]);
        for _ in 0..8 {
            self.even_out(all, 1.7);
        }
    }

    /// Adds kilograms of something (or, for heat, joules) in the box at a point.
    pub fn add(&mut self, at: [f64; 3], kind: usize, amount: f64) {
        let Some(c) = self.place(at).filter(|_| !self.without[kind]) else { return };
        self.note(Change::Add(at, kind, amount));
        let volume = self.cell * self.cell * self.cell;
        let i = self.index(c);
        let more = if kind == HEAT { amount / (volume * 1.2 * 1005.0) } else { amount / volume };
        self.carried[kind][i] = (self.carried[kind][i] + more as f32).min(if kind == HEAT { 1500.0 } else { 10.0 });
        self.any[kind] = true;
        self.wake(c, c);
    }

    fn wake(&mut self, a: [usize; 3], b: [usize; 3]) {
        let (l, h) = self.busy.unwrap_or((a, b));
        let end: [usize; 3] = std::array::from_fn(|k| (b[k] + 3).min(self.size[k] - 1));
        let begin: [usize; 3] = std::array::from_fn(|k| a[k].saturating_sub(2).max(if k == 1 { 0 } else { 1 }));
        self.busy = Some((std::array::from_fn(|k| l[k].min(begin[k])), std::array::from_fn(|k| h[k].max(end[k]))));
    }

    /// A blast throws the air outwards, in metres per second at one metre.
    pub fn burst(&mut self, at: [f64; 3], speed: f64, reach: f64) {
        let Some(c) = self.place(at) else { return };
        self.note(Change::Burst(at, speed, reach));
        let r = (reach / self.cell) as usize + 1;
        let a: [usize; 3] = std::array::from_fn(|k| c[k].saturating_sub(r).max(1 - (k == 1) as usize));
        let b: [usize; 3] = std::array::from_fn(|k| (c[k] + r).min(self.size[k] - 2));
        for y in a[1]..=b[1] {
            for z in a[2]..=b[2] {
                for x in a[0]..=b[0] {
                    let (m, i) = (self.middle([x, y, z]), self.index([x, y, z]));
                    for axis in 0..3 {
                        let mut d: [f64; 3] = std::array::from_fn(|k| m[k] - at[k]);
                        d[axis] += self.cell * 0.5;
                        let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(self.cell);
                        if far < reach && self.open[axis][i] > 0.0 {
                            self.flow[axis][i] += (speed * d[axis] / far / far.max(0.5) * (1.0 - far / reach)) as f32;
                        }
                    }
                }
            }
        }
        self.wake(a, b);
    }

    /// Makes as much air flow into every box as out of it.
    fn even_out(&mut self, (a, b): ([usize; 3], [usize; 3]), eager: f32) {
        for round in 0..ROUNDS * 2 {
            self.even_round((a, b), eager, round);
        }
        self.close_walls(a, b);
    }

    /// Every other box, so the order does not matter. A whole row at a time, all
    /// boxes alike and then only half of them counted: a processor does several of
    /// those at once.
    fn even_round(&mut self, (a, b): ([usize; 3], [usize; 3]), eager: f32, round: usize) {
        let (s, nx) = (self.stride(), self.size[0]);
        let n = b[0] - a[0];
        let (none, mut push) = (vec![0.0f32; n], vec![0.0f32; n]);
        for y in a[1]..b[1] {
            for z in a[2]..b[2] {
                let i = (y * self.size[2] + z) * nx + a[0];
                let first = (a[0] + y + z + round) & 1;
                {
                    let [ox, oy, oz] = &self.open;
                    let [fx, fy, fz] = &self.flow;
                    let (o0, o1, o2, o4, o5) = (&ox[i..i + n], &ox[i - 1..i - 1 + n], &oy[i..i + n], &oz[i..i + n], &oz[i - nx..i - nx + n]);
                    let (f0, f1, f2, f4, f5) = (&fx[i..i + n], &fx[i - 1..i - 1 + n], &fy[i..i + n], &fz[i..i + n], &fz[i - nx..i - nx + n]);
                    let (o3, f3) = if y > 0 { (&oy[i - s[1]..i - s[1] + n], &fy[i - s[1]..i - s[1] + n]) } else { (&none[..], &none[..]) };
                    let push = &mut push[..n];
                    for k in 0..n {
                        let all = o0[k] + o1[k] + o2[k] + o3[k] + o4[k] + o5[k];
                        let too_much = o0[k] * f0[k] - o1[k] * f1[k] + o2[k] * f2[k] - o3[k] * f3[k] + o4[k] * f4[k] - o5[k] * f5[k];
                        push[k] = if all < 0.02 { 0.0 } else { -too_much / all * eager };
                    }
                }
                for p in push[1 - first..].iter_mut().step_by(2) {
                    *p = 0.0;
                }
                let [fx, fy, fz] = &mut self.flow;
                let add = |to: &mut [f32]| to.iter_mut().zip(&push).for_each(|(f, p)| *f += p);
                let take = |to: &mut [f32]| to.iter_mut().zip(&push).for_each(|(f, p)| *f -= p);
                add(&mut fx[i..i + n]);
                take(&mut fx[i - 1..i - 1 + n]);
                add(&mut fy[i..i + n]);
                if y > 0 {
                    take(&mut fy[i - s[1]..i - s[1] + n]);
                }
                add(&mut fz[i..i + n]);
                take(&mut fz[i - nx..i - nx + n]);
            }
        }
    }

    /// Nothing flows through what is closed.
    fn close_walls(&mut self, a: [usize; 3], b: [usize; 3]) {
        let nx = self.size[0];
        for axis in 0..3 {
            for y in a[1]..b[1] {
                for z in a[2]..b[2] {
                    let row = (y * self.size[2] + z) * nx;
                    for i in row + a[0]..row + b[0] {
                        if self.open[axis][i] <= 0.0 {
                            self.flow[axis][i] = 0.0;
                        }
                    }
                }
            }
        }
    }

    /// One step in one go.
    pub fn step(&mut self, dt: f64) {
        self.begin(dt);
        while self.slice() {}
    }

    fn note(&mut self, c: Change) {
        if let Some(log) = &mut self.log {
            log.push(c);
        }
    }

    /// Makes `copy` the same as this one, so that a step can be done with the copy
    /// next to everything else. Give it back with `take_back`. Whatever happens
    /// to this one until then counts right away, and is done again with the result.
    pub fn lend(&mut self, copy: &mut Haze) {
        copy.open.clone_from(&self.open);
        for (to, from) in copy.flow.iter_mut().zip(&self.flow) {
            to.copy_from_slice(from);
        }
        // What is in neither of them needs no copying.
        for k in (0..KINDS).filter(|&k| self.any[k] || copy.any[k]) {
            copy.carried[k].copy_from_slice(&self.carried[k]);
        }
        (copy.busy, copy.any, copy.without, copy.under_way) = (self.busy, self.any, self.without, None);
        copy.gusts.clone_from(&self.gusts);
        copy.log = None;
        self.log = Some(vec![]);
    }

    /// Takes over what became of the copy. `done` holds the old state afterwards.
    pub fn take_back(&mut self, done: &mut Haze) {
        let log = self.log.take().unwrap_or_default();
        std::mem::swap(self, done);
        self.without = done.without;
        for c in log {
            match c {
                Change::Open(c, axis, share) => self.set_open(c, axis, share),
                Change::Add(at, kind, amount) => self.add(at, kind, amount),
                Change::Burst(at, speed, reach) => self.burst(at, speed, reach),
                Change::Blast(at, reach) => self.blast(at, reach),
                Change::Clear(kind) => self.clear(kind),
            }
        }
    }

    /// Starts a step that is then done in slices, so that no moment has to do
    /// all the work. What is added in between counts right away.
    pub fn begin(&mut self, dt: f64) {
        while self.slice() {}
        self.under_way = self.busy.map(|(a, b)| Step { a, b, dt: dt as f32, quick: 0.0, at: 0, rounds: if self.gusty() { ROUNDS } else { FEW_ROUNDS } });
    }

    /// Slices of the step that are left, about.
    pub fn slices(&self) -> usize {
        self.under_way.map_or(0, |s| (s.rounds + 5 + self.parts(&s) * KINDS + 1).saturating_sub(s.at))
    }

    /// So many rounds are needed for the quickest air.
    fn parts(&self, s: &Step) -> usize {
        (s.quick * s.dt / self.cell as f32 / 0.3).ceil().clamp(1.0, 5.0) as usize
    }

    /// Does the next slice. False: the step is finished.
    pub fn slice(&mut self) -> bool {
        const EVEN: usize = 1;
        let Some(mut now) = self.under_way else { return false };
        let speed = EVEN + now.rounds + 1;
        let carry = speed + 3;
        let (a, b, dt, h) = (now.a, now.b, now.dt, self.cell as f32);
        let parts = self.parts(&now);
        match now.at {
            0 => {
                self.lift(a, b, dt);
                self.blow_out(dt);
            }
            n if n < EVEN + now.rounds => {
                for half in 0..2 {
                    self.even_round((a, b), 1.5, (n - EVEN) * 2 + half);
                }
            }
            n if n < speed => self.close_walls(a, b),
            // The moving air takes its own speed along, and rubs a little.
            n if n < carry => now.quick = now.quick.max(self.carry_speed(n - speed, a, b, dt, h)),
            // Then all it carries, exactly as much out of one box as into the next.
            n if n < carry + parts * KINDS => {
                // Kinds that are not there cost nothing, so they are skipped at once.
                let mut n = n - carry;
                while n < parts * KINDS && !self.any[n % KINDS] {
                    n += 1;
                }
                if n < parts * KINDS {
                    self.carry(n % KINDS, a, b, dt / parts as f32, h);
                }
                now.at = carry + n;
            }
            _ => {
                self.under_way = None;
                self.look_around();
                return false;
            }
        }
        now.at += 1;
        self.under_way = Some(now);
        true
    }

    /// Warm air rises, air full of dust sinks.
    fn lift(&mut self, a: [usize; 3], b: [usize; 3], dt: f32) {
        let (s, nx) = (self.stride(), self.size[0]);
        for y in a[1]..b[1].min(self.size[1] - 2) {
            for z in a[2]..b[2] {
                let row = (y * self.size[2] + z) * nx;
                for i in row + a[0]..row + b[0] {
                    let j = i + s[1];
                    let both = |k: usize| 0.5 * (self.carried[k][i] + self.carried[k][j]);
                    let lift = (both(HEAT) / NORMAL).min(1.5) - (both(SOOT) + both(DUST)) / AIR;
                    if self.open[1][i] > 0.0 {
                        self.flow[1][i] += GRAVITY * lift * dt;
                    }
                }
            }
        }
    }

    fn carry_speed(&mut self, axis: usize, a: [usize; 3], b: [usize; 3], dt: f32, h: f32) -> f32 {
        let (s, nx) = (self.stride(), self.size[0]);
        let mut quick = 0.0f32;
        let rub = 1.0 - 0.15 * dt;
        {
            let mut old = std::mem::take(&mut self.spare);
            old.copy_from_slice(&self.flow[axis]);
            for y in a[1].max(1)..b[1] {
                for z in a[2]..b[2] {
                    let row = (y * self.size[2] + z) * nx;
                    for i in row + a[0]..row + b[0] {
                        if self.open[axis][i] <= 0.0 {
                            continue;
                        }
                        let v = [self.flow[0][i], self.flow[1][i], self.flow[2][i]];
                        let mut new = old[i];
                        for k in 0..3 {
                            let c = (v[k] * dt / h).clamp(-0.33, 0.33);
                            let from = if c > 0.0 { old[i - s[k]] } else { old[i + s[k]] };
                            new += c.abs() * (from - old[i]);
                        }
                        let new = (new * if axis == 1 { rub } else { 1.0 }).clamp(-FASTEST, FASTEST);
                        self.flow[axis][i] = new;
                        quick = quick.max(new.abs());
                    }
                }
            }
            self.spare = old;
        }
        quick
    }

    fn carry(&mut self, kind: usize, a: [usize; 3], b: [usize; 3], dt: f32, h: f32) {
        let mut spare = std::mem::take(&mut self.spare);
        self.carry_one(kind, &mut spare, a, b, dt, h);
        std::mem::swap(&mut self.carried[kind], &mut spare);
        self.spare = spare;
    }

    fn carry_one(&self, kind: usize, new: &mut Vec<f32>, a: [usize; 3], b: [usize; 3], dt: f32, h: f32) {
        let (s, nx) = (self.stride(), self.size[0]);
        let mix = MIXES * dt / (h * h);
        let old = &self.carried[kind];
        new.clear();
        new.extend_from_slice(old);
        let mut goes = vec![0.0f32; nx];
        for axis in 0..3 {
            let sinks = if axis == 1 { SINKS[kind] } else { 0.0 };
            let begin: [usize; 3] = std::array::from_fn(|k| if k == axis && a[k] > 0 { a[k] - 1 } else { a[k] });
            for y in begin[1]..b[1] {
                for z in begin[2]..b[2] {
                    // A whole row at once. Where nothing is, or no opening, nothing goes.
                    let i = (y * self.size[2] + z) * nx + begin[0];
                    let n = b[0] - begin[0];
                    let (here, there) = (&old[i..i + n], &old[i + s[axis]..i + s[axis] + n]);
                    let (open, flow) = (&self.open[axis][i..i + n], &self.flow[axis][i..i + n]);
                    let goes = &mut goes[..n];
                    let mut some = 0.0f32;
                    for k in 0..n {
                        some += here[k] + there[k];
                    }
                    if some <= 0.0 {
                        continue;
                    }
                    for k in 0..n {
                        let c = ((flow[k] - sinks) * dt / h).clamp(-0.3, 0.3);
                        let from = if c > 0.0 { here[k] } else { there[k] };
                        goes[k] = open[k] * (c * from + mix * (here[k] - there[k]));
                    }
                    new[i..i + n].iter_mut().zip(goes.iter()).for_each(|(v, g)| *v -= g);
                    new[i + s[axis]..i + s[axis] + n].iter_mut().zip(goes.iter()).for_each(|(v, g)| *v += g);
                }
            }
        }
        // On the ground it settles for good.
        let settled = 1.0 - SINKS[kind] * dt / h;
        for i in 0..if a[1] == 0 { s[1] } else { 0 } {
            new[i] *= settled;
        }
        if FADES[kind] > 0.0 {
            let left = 1.0 - FADES[kind] * dt;
            new.iter_mut().for_each(|v| *v *= left);
        }
    }

    /// A blast pushes the air itself out, and all that hangs in it. This goes on
    /// for a few steps: `reach` metres far, quickest close by.
    pub fn blast(&mut self, at: [f64; 3], reach: f64) {
        self.note(Change::Blast(at, reach));
        self.gusts.push(Gust { at, reach, left: GUST_STEPS });
        let r = (reach / self.cell) as usize + 1;
        if let Some(c) = self.place(at) {
            self.wake(std::array::from_fn(|k| c[k].saturating_sub(r).max((k != 1) as usize)), std::array::from_fn(|k| (c[k] + r).min(self.size[k] - 2)));
        }
    }

    pub fn gusty(&self) -> bool {
        !self.gusts.is_empty()
    }

    /// Speed that blasts give the air here now, in metres per second.
    pub fn gust(&self, p: [f64; 3]) -> [f64; 3] {
        let mut sum = [0.0; 3];
        for g in &self.gusts {
            let d: [f64; 3] = std::array::from_fn(|k| p[k] - g.at[k]);
            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(0.1);
            let v = g.speed(far);
            (0..3).for_each(|k| sum[k] += v * d[k] / far);
        }
        sum
    }

    /// Moves everything outwards, from box to box, only where there is a way.
    fn blow_out(&mut self, dt: f32) {
        const TIMES: usize = 6;
        for g in std::mem::take(&mut self.gusts) {
            let Some(c) = self.place(g.at) else { continue };
            let r = (g.reach / self.cell) as usize + 1;
            let a: [usize; 3] = std::array::from_fn(|k| c[k].saturating_sub(r).max((k != 1) as usize));
            let b: [usize; 3] = std::array::from_fn(|k| (c[k] + r).min(self.size[k] - 2));
            let s = self.stride();
            let mut ways: Vec<(usize, usize, f32)> = vec![];
            for y in a[1]..=b[1] {
                for z in a[2]..=b[2] {
                    for x in a[0]..=b[0] {
                        let (m, i) = (self.middle([x, y, z]), self.index([x, y, z]));
                        for axis in 0..3 {
                            let mut d: [f64; 3] = std::array::from_fn(|k| m[k] - g.at[k]);
                            d[axis] += self.cell * 0.5;
                            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(self.cell * 0.5);
                            let v = g.speed(far) * d[axis] / far;
                            let part = (v as f32 * dt / self.cell as f32 / TIMES as f32).clamp(-0.16, 0.16) * self.open[axis][i];
                            if part != 0.0 {
                                ways.push(if part > 0.0 { (i, i + s[axis], part) } else { (i + s[axis], i, -part) });
                            }
                        }
                    }
                }
            }
            for kind in (0..KINDS).filter(|&k| self.any[k]).collect::<Vec<_>>() {
                let v = &mut self.carried[kind];
                let mut goes = vec![0.0f32; ways.len()];
                for _ in 0..TIMES {
                    ways.iter().zip(&mut goes).for_each(|(w, g)| *g = v[w.0] * w.2);
                    ways.iter().zip(&goes).for_each(|(w, g)| {
                        v[w.0] -= g;
                        v[w.1] += g;
                    });
                }
            }
            if g.left > 1 {
                self.gusts.push(Gust { left: g.left - 1, ..g });
            }
        }
    }

    /// Where is something going on? At the edge of space it has blown away.
    fn look_around(&mut self) {
        // Things may have been added elsewhere since this step began.
        let Some((a, b)) = self.busy else { return };
        let nx = self.size[0];
        let (mut low, mut high) = ([usize::MAX; 3], [0; 3]);
        let mut any = [false; KINDS];
        for y in a[1]..(b[1] + 1).min(self.size[1]) {
            for z in a[2] - 1..(b[2] + 1).min(self.size[2]) {
                let row = (y * self.size[2] + z) * nx;
                for x in a[0] - 1..(b[0] + 1).min(nx) {
                    let i = row + x;
                    let edge = x == 0 || z == 0 || x + 1 == nx || z + 1 == self.size[2] || y + 1 == self.size[1];
                    let mut some = false;
                    for k in 0..KINDS {
                        let v = &mut self.carried[k][i];
                        if edge || *v < NOTHING[k] * 0.1 {
                            *v = 0.0;
                        }
                        any[k] |= *v > 0.0;
                        some |= *v > NOTHING[k];
                    }
                    if some {
                        for (k, v) in [x, y, z].into_iter().enumerate() {
                            low[k] = low[k].min(v);
                            high[k] = high[k].max(v);
                        }
                    }
                }
            }
        }
        // Outside, the wind comes back by itself.
        for i in [0, self.size[0] * (self.size[2] - 1)] {
            self.flow[0][i] = self.wind[0];
            self.flow[2][i] = self.wind[1];
        }
        self.any = any;
        self.busy = None;
        if low[0] != usize::MAX {
            self.wake(low, high);
        } else {
            self.press.fill(0.0);
        }
    }

    /// Takes everything of one kind out of the air.
    pub fn clear(&mut self, kind: usize) {
        self.note(Change::Clear(kind));
        self.carried[kind].fill(0.0);
        self.any[kind] = false;
    }

    /// Kilograms of something in all the air.
    pub fn total(&self, kind: usize) -> f64 {
        self.carried[kind].iter().map(|v| *v as f64).sum::<f64>() * self.cell.powi(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed room of six by four by six boxes, with an opening if wanted.
    fn room(open: bool) -> Haze {
        let mut h = Haze::new([0.0; 3], 0.35, [16, 10, 16], [0.5, 0.0]);
        let inside = |c: [usize; 3]| (4..10).contains(&c[0]) && c[1] < 4 && (4..10).contains(&c[2]);
        for y in 0..9 {
            for z in 0..15 {
                for x in 0..15 {
                    for axis in 0..3 {
                        let mut n = [x, y, z];
                        n[axis] += 1;
                        if inside([x, y, z]) != inside(n) {
                            let window = open && axis == 0 && y == 2 && (6..8).contains(&z);
                            h.set_open([x, y, z], axis, if window { 1.0 } else { 0.0 });
                        }
                    }
                }
            }
        }
        h.settle();
        h
    }

    /// Air that is worked out in small slices, spread over many moments, moves
    /// exactly like air that is worked out all at once.
    #[test]
    fn slices_give_the_same_air() {
        let (mut a, mut b) = (room(true), room(true));
        for _ in 0..40 {
            for h in [&mut a, &mut b] {
                h.add([2.5, 0.5, 2.5], 0, 1e-4);
                h.add([2.5, 0.5, 2.5], 3, 5e3);
            }
            a.step(0.05);
            b.begin(0.05);
            assert!(b.slices() > 5);
            let mut count = 0;
            while b.slice() {
                count += 1;
            }
            // No slice may hide a whole step.
            assert!(count > 10);
        }
        assert!(a.carried == b.carried);
    }

    /// Smoke in a closed room stays there: after two minutes it has spread through
    /// the whole room, none has gone through a wall, and most still hangs.
    /// Air that flows next to everything else ends up the same as air that waits
    /// for it, and what is added meanwhile is not forgotten.
    #[test]
    fn a_lent_step_gives_the_same_air() {
        let (mut a, mut b, mut copy) = (room(true), room(true), room(true));
        for n in 0..40 {
            for h in [&mut a, &mut b] {
                h.add([2.5, 0.5, 2.5], HEAT, 5e3);
            }
            b.lend(&mut copy);
            copy.step(0.05);
            b.add([2.0, 0.2, 2.0], SOOT, 1e-4);
            b.set_open([9, 1, 6], 0, (n % 3) as f64 * 0.5);
            b.take_back(&mut copy);
            a.step(0.05);
            a.add([2.0, 0.2, 2.0], SOOT, 1e-4);
            a.set_open([9, 1, 6], 0, (n % 3) as f64 * 0.5);
        }
        assert_eq!(a.carried, b.carried);
        assert!(a.total(SOOT) > 0.0035);
    }

    #[test]
    fn smoke_fills_a_closed_room_and_stays() {
        let mut h = room(false);
        for _ in 0..20 {
            h.add([2.0, 0.2, 2.0], SOOT, 0.001);
            h.add([2.0, 0.2, 2.0], HEAT, 4000.0);
            h.step(0.05);
        }
        for _ in 0..2400 {
            h.step(0.05);
        }
        assert!((h.total(SOOT) - 0.02).abs() < 0.002, "{}", h.total(SOOT));
        let at = |c| h.carried[SOOT][h.index(c)];
        assert_eq!(at([3, 2, 6]) + at([10, 2, 6]) + at([6, 4, 6]), 0.0);
        assert!(at([4, 3, 4]) > 1e-4 && at([9, 3, 9]) > 1e-4, "{} {}", at([4, 3, 4]), at([9, 3, 9]));
    }

    /// With broken windows on both sides the wind clears the same room, slowly.
    #[test]
    fn a_draught_clears_the_room() {
        let mut h = room(true);
        for z in 4..10 {
            for x in 4..10 {
                h.add([0.35 * x as f64 + 0.1, 0.5, 0.35 * z as f64 + 0.1], DUST, 0.0005);
            }
        }
        let before = h.total(DUST);
        for _ in 0..200 {
            h.step(0.05);
        }
        let soon = h.total(DUST);
        for _ in 0..3400 {
            h.step(0.05);
        }
        assert!(soon > 0.5 * before && h.total(DUST) < 0.5 * before, "{before} {soon} {}", h.total(DUST));
    }

    /// Hot smoke outside goes up and away with the wind.
    #[test]
    fn hot_smoke_rises() {
        let mut h = Haze::new([0.0; 3], 0.35, [30, 14, 12], [0.6, 0.0]);
        h.settle();
        h.add([2.0, 0.2, 2.0], SOOT, 0.01);
        h.add([2.0, 0.2, 2.0], HEAT, 20_000.0);
        for _ in 0..60 {
            h.step(0.05);
        }
        let (mut m, mut all) = ([0.0; 2], 0.0);
        for y in 0..14 {
            for x in 0..30 {
                for z in 0..12 {
                    let v = h.carried[SOOT][h.index([x, y, z])] as f64;
                    let c = h.middle([x, y, z]);
                    (m[0], m[1], all) = (m[0] + v * c[0], m[1] + v * c[1], all + v);
                }
            }
        }
        assert!(m[1] / all > 0.8 && m[0] / all > 2.8, "{} {}", m[0] / all, m[1] / all);
    }

    /// A blast clears the smoke around it and heaps it up further away; it does
    /// not make or lose any, and none goes through a wall.
    #[test]
    fn a_blast_pushes_smoke_away() {
        let mut h = Haze::new([0.0; 3], 0.35, [30, 12, 30], [0.0, 0.0]);
        for y in 0..11 {
            for z in 0..29 {
                h.set_open([20, y, z], 0, 0.0);
            }
        }
        for y in 0..5 {
            for z in 8..22 {
                for x in 8..21 {
                    h.add(h.middle([x, y, z]), SOOT, 0.001);
                }
            }
        }
        let (all, i) = (h.total(SOOT), h.index([15, 1, 15]));
        let before = h.carried[SOOT][i];
        h.blast(h.middle([15, 1, 15]), 4.0);
        for _ in 0..5 {
            h.step(0.05);
        }
        assert!(h.carried[SOOT][i] < before * 0.4, "{} {before}", h.carried[SOOT][i]);
        assert!(h.carried[SOOT].iter().fold(0.0f32, |a, b| a.max(*b)) > before * 1.3);
        assert!((h.total(SOOT) - all).abs() < all * 0.02, "{} {all}", h.total(SOOT));
        assert_eq!(h.carried[SOOT][h.index([22, 1, 15])], 0.0);
    }

    /// A copy that is lent out shares the walls. A wall that opens meanwhile opens only
    /// for the owner.
    #[test]
    fn a_lent_copy_keeps_its_walls() {
        let (mut a, mut copy) = (room(false), room(false));
        a.lend(&mut copy);
        a.set_open([5, 1, 5], 0, 0.5);
        assert_eq!((a.is_open([5, 1, 5], 0), copy.is_open([5, 1, 5], 0)), (0.5, 1.0));
    }
}
