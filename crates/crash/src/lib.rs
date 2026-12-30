//! The crash scene: a car skids into a curb with a house behind it. Everything
//! after the start speed follows from the general rules in `mechanics`.

use mechanics::{
    breakable::Stuff, build::read_stuffs, carve::{ball, Shape}, datafile, fingerprint::Fingerprint, hull::Hull,
    math::PI, plan, rubble::Rubble, space::{v3, Turn, V3, ZERO},
};

pub const GRAVITY: f64 = 9.81;
/// Fixed length of a step, and the smaller steps in which the car bends.
pub const STEP: f64 = 1.0 / 120.0;
const PARTS: usize = 32;
/// Where things stand: the curb is at x = 0.
pub const HOUSE_X: f64 = 9.0;
const START_X: f64 = -9.0;
/// Friction of rubber on the road, and of metal on it.
const TYRE_GRIP: f64 = 0.9;
const METAL_GRIP: f64 = 0.45;
/// A steel rim that hits stone bounces very little. Newton per m/s.
const RIM_LOSS: f64 = 1.5e4;
const ROLLING: f64 = 0.02;
const LONGEST: f64 = 40.0;

#[derive(Clone)]
pub struct Content {
    pub stuffs: Vec<Stuff>,
    /// House and curb: parts, and the smallest piece that is kept.
    standing: [(Vec<(Shape, u8)>, f64); 2],
    car: Hull,
}

impl Content {
    pub fn load(solids: &str, structures: &str, vehicles: &str) -> Result<Content, String> {
        let stuffs = read_stuffs(solids)?;
        let structures = datafile::read(structures)?;
        let vehicles = datafile::read(vehicles)?;
        let find = |list: &[datafile::Entry], name: &str| {
            list.iter().position(|e| e.name == name).ok_or(format!("there is no [{name}]"))
        };
        let plan = |name: &str| {
            let e = &structures[find(&structures, name)?];
            Ok::<_, String>((plan::read(e, &stuffs)?, e.above_zero("dust")?))
        };
        Ok(Content {
            standing: [plan("house")?, plan("curb")?],
            car: Hull::read(&vehicles[find(&vehicles, "car")?])?,
            stuffs,
        })
    }
}

/// How the car arrives. This is all that is chosen beforehand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    /// Metres per second towards the house.
    pub speed: f64,
    /// 0 = nose first, 90 degrees = fully sideways. Radians.
    pub skid: f64,
    /// How fast it is already turning around, radians per second.
    pub spin: f64,
    /// 0 = the house is erased without slowing the car, 1 = the car has to
    /// push the weight of everything it erases.
    pub resistance: f64,
}

impl Default for Start {
    fn default() -> Start {
        Start { speed: 130.0 / 3.6, skid: PI / 2.0, spin: 0.0, resistance: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    CurbHit,
    TookOff,
    HouseTouched,
    WheelLost,
    FloorFell,
    CarStopped,
    AllStill,
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub time: f64,
    pub speed: f64,
}

pub struct World {
    /// The finished house and curb, copied at each start.
    ready: Rubble,
    pub solid: Rubble,
    pub car: Hull,
    fresh_car: Hull,
    pub start: Start,
    pub steps: u64,
    pub events: Vec<Event>,
    pub car_asleep: bool,
    quiet: u32,
    /// Weight of house erased by the car, and fallen, in kg.
    pub erased: f64,
    pub whole_house: f64,
    /// Whole turns made since the curb.
    pub turns: f64,
    pub wheel_roll: Vec<f64>,
    pub axles: Vec<V3>,
    lost: Vec<bool>,
    /// Steps since the car last touched the curb or the house.
    pub since_touch: u32,
}

const HOUSE: u32 = 0;
const CURB: u32 = 1;

impl World {
    pub fn new(content: &Content) -> World {
        let mut ready = Rubble::new(content.stuffs.clone());
        for ((parts, dust), x) in content.standing.iter().zip([HOUSE_X, 0.0]) {
            let wide = parts.iter().map(|p| p.0.bounds().1.z).fold(0.0, f64::max);
            ready.build(parts, v3(x, 0.0, -wide / 2.0), *dust);
        }
        ready.settle(GRAVITY);
        ready.new_bodies.clear();
        ready.made.clear();
        let whole_house = ready.bodies[0].mass;
        let mut w = World {
            solid: ready.clone(), ready, car: content.car.clone(), fresh_car: content.car.clone(),
            start: Start::default(), steps: 0, events: vec![], car_asleep: false, quiet: 0, erased: 0.0,
            whole_house, turns: 0.0, wheel_roll: vec![], axles: vec![], lost: vec![], 
            since_touch: 1000,
        };
        w.begin(Start::default());
        w
    }

    /// Everything back to new, with the car on its way.
    pub fn begin(&mut self, start: Start) {
        let start = Start {
            speed: start.speed.clamp(0.0, 70.0),
            skid: start.skid.clamp(-PI, PI),
            spin: start.spin.clamp(-6.0, 6.0),
            resistance: start.resistance.clamp(0.0, 1.0),
        };
        self.solid = self.ready.clone();
        self.car = self.fresh_car.clone();
        self.start = start;
        self.steps = 0;
        self.events.clear();
        self.car_asleep = false;
        self.quiet = 0;
        self.erased = 0.0;
        self.turns = 0.0;
        self.since_touch = 1000;
        let (middle, _, _) = self.car.frame.motion();
        let turn = Turn::about(v3(0.0, 1.0, 0.0), start.skid).table();
        for j in &mut self.car.frame.joints {
            let r = turn.of(j.at - v3(middle.x, 0.0, middle.z));
            j.at = v3(START_X, 0.0, 0.0) + r;
            j.speed = v3(start.speed, 0.0, 0.0) + v3(0.0, start.spin, 0.0).cross(r);
        }
        let right = self.car.directions()[2];
        self.axles = vec![right; self.car.wheels.len()];
        self.wheel_roll = vec![0.0; self.car.wheels.len()];
        self.lost = vec![false; self.car.wheels.len()];
    }

    pub fn time(&self) -> f64 {
        self.steps as f64 * STEP
    }

    pub fn awake(&self) -> bool {
        self.time() < LONGEST && !(self.car_asleep && self.solid.calm())
    }

    /// The car is hitting something right now.
    pub fn impact(&self) -> bool {
        self.since_touch < 24
    }

    pub fn event(&self, kind: EventKind) -> Option<&Event> {
        self.events.iter().find(|e| e.kind == kind)
    }

    fn note(&mut self, kind: EventKind, once: bool) {
        if !once || self.event(kind).is_none() {
            let speed = self.car.frame.motion().1.length();
            self.events.push(Event { kind, time: self.time(), speed });
        }
    }

    pub fn step(&mut self) {
        if !self.awake() {
            return;
        }
        self.since_touch = self.since_touch.saturating_add(1);
        if !self.car_asleep {
            self.move_car();
        }
        self.erase();
        let before = self.solid.new_bodies.len();
        self.solid.step(GRAVITY, STEP);
        let big = |b: &u32| {
            let b = &self.solid.bodies[*b as usize];
            b.from == HOUSE && b.mass > 1000.0
        };
        if self.solid.new_bodies[before.min(self.solid.new_bodies.len())..].iter().any(big) {
            self.note(EventKind::FloorFell, true);
        }
        self.steps += 1;
        if !self.awake() {
            self.note(EventKind::AllStill, true);
        }
    }

    fn move_car(&mut self) {
        let dt = STEP / PARTS as f64;
        let [_, _, right] = self.car.directions();
        let (middle, _, spin) = self.car.frame.motion();
        let reach = self.car.frame.joints.iter().map(|j| (j.at - middle).length()).fold(0.0, f64::max) + 0.6;
        let curbs = self.solid.near(middle, reach, CURB);
        let wheels = self.car.wheels.clone();
        let mut wheel_of = vec![usize::MAX; self.car.frame.joints.len()];
        for (n, w) in wheels.iter().enumerate() {
            let attached = self.car.wheel_attached(w);
            if attached {
                self.axles[n] = right;
            } else if !self.lost[n] {
                self.lost[n] = true;
                self.note(EventKind::WheelLost, false);
            }
            wheel_of[w.joint as usize] = n;
        }
        let (mut ground, mut curb) = (false, false);
        // Rubber is soft until the rim touches.
        let tyre = |d: f64| 2.0e5 * d + 2.5e6 * (d - 0.06).max(0.0);
        let metal = |d: f64| 1.2e6 * d;
        for _ in 0..PARTS {
            self.car.frame.pull();
            for (n, on_wheel) in wheel_of.iter().enumerate() {
                let j = self.car.frame.joints[n];
                let (radius, damp) = if *on_wheel != usize::MAX { (wheels[*on_wheel].radius, 1500.0) } else { (0.04, 900.0) };
                let spring = |d: f64| if radius > 0.1 { tyre(d) } else { metal(d) };
                let mut push = ZERO;
                let depth = radius - j.at.y;
                if depth > 0.0 {
                    let up = (spring(depth) - damp * j.speed.y).max(0.0);
                    let flat = v3(j.speed.x, 0.0, j.speed.z);
                    push.y += up;
                    if *on_wheel != usize::MAX {
                        let axle = self.axles[*on_wheel];
                        // A wheel standing up rolls along, and grips sideways.
                        let upright = (1.0 - axle.y * axle.y).max(0.0).sqrt();
                        let along = v3(axle.z, 0.0, -axle.x).unit();
                        let (roll, slip) = (along * flat.dot(along), flat - along * flat.dot(along));
                        push -= slip * (TYRE_GRIP * up / flat.length().max(0.15));
                        let hold = ROLLING + (TYRE_GRIP - ROLLING) * (1.0 - upright);
                        push -= roll * (hold * up / flat.length().max(0.15));
                    } else {
                        push -= flat * (METAL_GRIP * up / flat.length().max(0.15));
                    }
                    ground |= up > 0.0;
                }
                if j.at.y - radius < 0.3 || curbs.len() > 1 {
                    for body in &curbs {
                        if let Some(force) = self.solid.press(*body, j.at, radius, radius > 0.1, j.speed, spring, if radius > 0.1 { RIM_LOSS } else { damp }, dt) {
                            push += force;
                            curb = true;
                        }
                    }
                }
                self.car.frame.joints[n].push += push;
            }
            self.car.frame.go(GRAVITY, dt);
        }
        for (n, w) in wheels.iter().enumerate() {
            let along = v3(self.axles[n].z, 0.0, -self.axles[n].x).unit();
            let j = &self.car.frame.joints[w.joint as usize];
            if j.at.y < w.radius + 0.02 {
                self.wheel_roll[n] += j.speed.dot(along) * STEP / w.radius;
            }
        }
        if curb {
            self.since_touch = 0;
            self.note(EventKind::CurbHit, true);
        }
        if self.event(EventKind::CurbHit).is_some() {
            self.turns += spin.length() * STEP / (2.0 * PI);
            if !ground && !curb {
                self.note(EventKind::TookOff, true);
            }
        }
        let calm = self.car.frame.energy() < 0.5 * self.car.frame.mass() * 0.01;
        self.quiet = if calm && ground { self.quiet + 1 } else { 0 };
        if self.quiet > 60 {
            self.car_asleep = true;
            self.car.frame.joints.iter_mut().for_each(|j| j.speed = ZERO);
            self.note(EventKind::CarStopped, true);
        }
    }

    /// The car is an eraser for the house: whatever is inside it disappears.
    fn erase(&mut self) {
        let (middle, speed, spin) = self.car.frame.motion();
        let reach = self.car.frame.joints.iter().map(|j| (j.at - middle).length()).fold(0.0, f64::max) + 0.4;
        let ahead = |p: V3| p + (speed + spin.cross(p - middle)) * STEP;
        let mut tools = vec![];
        let mut erased = 0.0;
        for body in self.solid.near(middle, reach, HOUSE) {
            if tools.is_empty() {
                tools = self.car.outline(ahead);
                for (_, w) in self.car.wheels.iter().enumerate().filter(|(n, _)| self.lost[*n]) {
                    tools.push(ball(self.car.frame.joints[w.joint as usize].at, w.radius));
                }
            }
            for tool in &tools {
                erased += self.solid.cut(body, tool);
            }
        }
        if erased > 0.0 {
            self.erased += erased;
            // Rubble that lands on a parked car is no reason for slow motion.
            if speed.length() > 2.0 {
                self.since_touch = 0;
            }
            self.note(EventKind::HouseTouched, true);
            if self.start.resistance > 0.0 {
                let m = self.car.frame.mass();
                let keep = m / (m + self.start.resistance * erased);
                self.car.frame.joints.iter_mut().for_each(|j| j.speed = j.speed * keep);
            }
        }
    }

    pub fn run(&mut self) {
        while self.awake() {
            self.step();
        }
    }

    /// Share of the house, by weight, that is still standing.
    pub fn standing(&self) -> f64 {
        self.solid.bodies[HOUSE as usize].mass / self.whole_house
    }

    pub fn curb_lost(&self) -> f64 {
        1.0 - self.solid.bodies[CURB as usize].mass / self.ready.bodies[CURB as usize].mass
    }

    pub fn wheels_lost(&self) -> usize {
        self.lost.iter().filter(|l| **l).count()
    }

    pub fn wheel_is_lost(&self, n: usize) -> bool {
        self.lost[n]
    }

    /// Changes when anything in the world changes.
    pub fn fingerprint(&self) -> u64 {
        let mut f = Fingerprint::default();
        for j in &self.car.frame.joints {
            f.add(&j.at.array());
        }
        for b in self.solid.bodies.iter().filter(|b| b.alive) {
            f.add(&b.at.array());
            f.add(&[b.turn.w, b.turn.v.x, b.turn.v.y, b.turn.v.z, b.mass]);
        }
        for p in self.solid.pieces.iter().filter(|p| p.alive) {
            f.add(&[p.mass, p.middle.x, p.middle.y, p.middle.z]);
        }
        f.number()
    }
}
