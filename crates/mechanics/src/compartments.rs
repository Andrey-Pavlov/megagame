//! Closed rooms with gas and liquid in them: ship compartments, tanks, tunnels,
//! cellars, submarines. Each room is one mixture. Gas and liquid go through
//! openings, driven by pressure alone. Fuel burns while there is oxygen, which
//! heats the gas and raises the pressure; so blasts, blown-out walls and fires
//! that die in a vacuum all follow from the same few rules.
//!
//! Outside is room number OUTSIDE: a vacuum, unless told otherwise.

pub const OUTSIDE: u32 = u32::MAX;
/// Gas constant of air, and of other gas closely enough, J/(kg K).
const R: f64 = 287.0;
/// Heat to warm gas in a closed room, J/(kg K).
const WARMS: f64 = 718.0;
const GAMMA: f64 = 1.4;
/// A stream narrows behind a sharp edge.
const NARROWS: f64 = 0.62;
/// Burning a kilogram of fuel gives this much heat and takes this much oxygen.
const HEAT: f64 = 43e6;
const OXYGEN_PER_FUEL: f64 = 3.4;
/// Share of oxygen below which fire goes out.
const SMOTHERS: f64 = 0.10;
/// Fuel in gas hotter than this catches fire by itself, in kelvin.
const SELF_LIGHTS: f64 = 520.0;
/// Share of a pool that a spark lights, and seconds in which the flames grow by 1/e
/// and in which somebody strong enough beats them back as much. Estimates.
const SMALL: f64 = 0.02;
const SPREADS: f64 = 1.0;
const BEATS: f64 = 0.7;
/// Kilograms of fuel that wet a square metre of floor: a layer of a millimetre.
const LAYER: f64 = 0.8;
/// Kilograms of mist per cubic metre from which a cloud explodes. Thinner mist only feeds the flames.
const EXPLODES: f64 = 0.04;
/// Heat that gas gives to a square metre of steel wall, W/(m2 K), and how well sooty gas glows.
const TOUCH: f64 = 15.0;
const GLOW: f64 = 0.5 * 5.67e-8;
/// Share of leaking fuel that becomes mist: what drips and splashes, and most from a pressure like this.
const SPLASH: f64 = 0.04;
const SPRAY: f64 = 0.5;
const SPRAYS_AT: f64 = 6e5;
/// Thinner than this and nothing burns, kg per cubic metre of oxygen.
const TOO_THIN: f64 = 0.04;

#[derive(Clone, Debug)]
pub struct Room {
    /// Room for gas and liquid together, now and when it was built.
    pub volume: f64,
    pub built: f64,
    /// Kilograms of all gas, of the oxygen and the smoke in it, and kelvin.
    pub gas: f64,
    pub oxygen: f64,
    pub smoke: f64,
    pub heat: f64,
    /// Kilograms. Mist floats in the room and burns fast, a pool burns slowly.
    pub fuel: f64,
    pub mist: f64,
    pub water: f64,
    pub burning: bool,
    /// Share of the spilled fuel that is in flames. It starts small and spreads.
    pub flames: f64,
    /// Heat from the fire now, in watt.
    pub fire: f64,
}

pub const FUEL_DENSITY: f64 = 800.0;
pub const WATER_DENSITY: f64 = 1000.0;
pub const NORMAL: f64 = 101_325.0;

impl Room {
    /// `share` is the share of oxygen by weight. Normal air has 0.23.
    pub fn with_gas(volume: f64, pressure: f64, share: f64) -> Room {
        let gas = pressure * volume / (R * 293.0);
        Room {
            volume, built: volume, gas, oxygen: gas * share, smoke: 0.0, heat: 293.0,
            fuel: 0.0, mist: 0.0, water: 0.0, burning: false, flames: 0.0, fire: 0.0,
        }
    }

    pub fn liquid_volume(&self) -> f64 {
        (self.fuel + self.mist) / FUEL_DENSITY + self.water / WATER_DENSITY
    }

    /// Space left for gas. A room squeezed until it is all liquid gets a huge pressure.
    pub fn free(&self) -> f64 {
        (self.volume - self.liquid_volume()).max(0.01 * self.built)
    }

    pub fn pressure(&self) -> f64 {
        self.gas * R * self.heat / self.free()
    }

    /// Share of oxygen in the gas, by weight.
    pub fn oxygen_share(&self) -> f64 {
        if self.gas > 1e-9 { self.oxygen / self.gas } else { 0.0 }
    }

    /// Whether a person can live in it.
    pub fn breathable(&self) -> bool {
        self.oxygen / self.free() > 0.15 && self.pressure() > 0.5 * NORMAL && self.heat < 340.0
    }

    /// Gives the room another size. Gas that is squeezed gets hot.
    pub fn squeeze(&mut self, volume: f64) {
        let before = self.free();
        self.volume = volume.max(0.02 * self.built);
        let ratio = (before / self.free()).clamp(0.5, 2.0);
        self.heat = (self.heat * (1.0 + (GAMMA - 1.0) * (ratio - 1.0))).clamp(100.0, 3000.0);
    }

    /// Share of the room that is filled with liquid.
    pub fn filled(&self) -> f64 {
        (self.liquid_volume() / self.volume.max(1e-6)).min(1.0)
    }
}

/// A way from room a to room b (b may be OUTSIDE).
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub a: u32,
    pub b: u32,
    pub area: f64,
    /// Flow now in kg/s; positive is from a to b.
    pub gas: f64,
    pub liquid: f64,
    /// Push of the stream on the structure, in newton, against the flow.
    pub kick: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Rooms {
    pub rooms: Vec<Room>,
    pub openings: Vec<Opening>,
}

impl Rooms {
    /// Makes the way between two rooms this much wider. Gives its number.
    pub fn open(&mut self, a: u32, b: u32, area: f64) -> usize {
        let (a, b) = if a == OUTSIDE || (b != OUTSIDE && b < a) { (b, a) } else { (a, b) };
        if let Some(i) = self.openings.iter().position(|o| o.a == a && o.b == b) {
            self.openings[i].area += area;
            return i;
        }
        self.openings.push(Opening { a, b, area, gas: 0.0, liquid: 0.0, kick: 0.0 });
        self.openings.len() - 1
    }

    pub fn pressure(&self, room: u32) -> f64 {
        if room == OUTSIDE { 0.0 } else { self.rooms[room as usize].pressure() }
    }

    /// A spark. Something burns only if there is fuel and oxygen.
    pub fn spark(&mut self, room: u32) {
        if let Some(r) = self.rooms.get_mut(room as usize) {
            r.burning |= can_burn(r);
        }
    }

    pub fn step(&mut self, dt: f64) {
        for r in &mut self.rooms {
            burn(r, dt);
        }
        for i in 0..self.openings.len() {
            self.flow(i, dt);
        }
    }

    fn flow(&mut self, i: usize, dt: f64) {
        let mut o = self.openings[i];
        (o.gas, o.liquid, o.kick) = (0.0, 0.0, 0.0);
        let (pa, pb) = (self.pressure(o.a), self.pressure(o.b));
        let (from, to, high, low, sign) = if pa >= pb { (o.a, o.b, pa, pb, 1.0) } else { (o.b, o.a, pb, pa, -1.0) };
        if o.area > 0.0 && from != OUTSIDE && high - low > 1.0 {
            let source = &self.rooms[from as usize];
            // Liquid covers its share of the hole, gas the rest.
            let wet = source.filled();
            // Gas: at most the speed of sound, as in any narrow opening.
            let ratio = (low / high).max(0.5283);
            let (root, density) = ((R * source.heat).sqrt(), high / (R * source.heat));
            // 2/1.4 = 1.42857 and 2.4/1.4 = 1.71429 as powers of the ratio.
            let (q, w) = (power(ratio, 1.0 / GAMMA), 1.0 - power(ratio, (GAMMA - 1.0) / GAMMA));
            let speed = root * (2.0 * GAMMA / (GAMMA - 1.0) * w).max(0.0).sqrt();
            let mut gas = NARROWS * o.area * (1.0 - wet) * density * q * speed * dt;
            // Never more than makes both sides equal, or half of what there is.
            let level = if to == OUTSIDE {
                0.5 * source.gas
            } else {
                let other = &self.rooms[to as usize];
                let (ka, kb) = (R * source.heat / source.free(), R * source.heat / other.free());
                0.5 * (high - low) / (ka + kb)
            };
            gas = gas.min(level).min(0.5 * source.gas);
            // Liquid: the school formula for a hole in a tank under pressure.
            let weight = source.fuel + source.water;
            let thick = if weight > 0.0 { weight / (source.fuel / FUEL_DENSITY + source.water / WATER_DENSITY) } else { 1.0 };
            let rush = (2.0 * (high - low) / thick).sqrt();
            let mut wetness = (NARROWS * o.area * wet * thick * rush * dt).min(0.3 * weight);
            if to != OUTSIDE {
                let other = &self.rooms[to as usize];
                wetness = wetness.min(0.3 * other.free() * thick);
            }
            self.carry_as(from, to, gas, wetness, SPLASH + (SPRAY - SPLASH) * ((high - low) / SPRAYS_AT).min(1.0));
            o.gas = sign * gas / dt;
            o.liquid = sign * wetness / dt;
            o.kick = gas / dt * speed.max(root) + wetness / dt * rush;
        }
        self.openings[i] = o;
    }

    /// Moves gas with all that floats in it, and liquid.
    pub fn carry(&mut self, from: u32, to: u32, gas: f64, liquid: f64) {
        self.carry_as(from, to, gas, liquid, 2.0 * SPLASH);
    }

    /// The same, where this share of the fuel becomes mist.
    fn carry_as(&mut self, from: u32, to: u32, gas: f64, liquid: f64, mists: f64) {
        let r = &mut self.rooms[from as usize];
        let part = if r.gas > 1e-12 { (gas / r.gas).min(1.0) } else { 0.0 };
        let (oxygen, smoke, mist) = (r.oxygen * part, r.smoke * part, r.mist * part);
        // Gas that pushes other gas out cools down itself.
        let heat = r.heat;
        r.heat = (r.heat * (1.0 - (GAMMA - 1.0) * part)).max(100.0);
        r.gas -= gas.min(r.gas);
        r.oxygen -= oxygen;
        r.smoke -= smoke;
        r.mist -= mist;
        let all = r.fuel + r.water;
        let share = if all > 0.0 { (liquid / all).min(1.0) } else { 0.0 };
        let (fuel, water) = (r.fuel * share, r.water * share);
        r.fuel -= fuel;
        r.water -= water;
        if to == OUTSIDE {
            return;
        }
        let r = &mut self.rooms[to as usize];
        if r.gas + gas > 1e-12 {
            r.heat = ((r.gas * r.heat + gas * heat * GAMMA) / (r.gas + gas)).min(4000.0);
        }
        r.gas += gas;
        r.oxygen += oxygen;
        r.smoke += smoke;
        r.mist += mist + mists * fuel;
        r.fuel += (1.0 - mists) * fuel;
        r.water += water;
    }

    /// Lets gas out of a store into a room through a pipe this wide (square
    /// metres), until the room has the pressure `full`. Gives kilograms.
    pub fn pipe(&mut self, store: u32, to: u32, area: f64, full: f64, dt: f64) -> f64 {
        let (high, low) = (self.pressure(store), self.pressure(to));
        if low >= full || high <= low {
            return 0.0;
        }
        let from = &self.rooms[store as usize];
        // Fast gas in a pipe: 0.0404 is the textbook number for air.
        let gas = (0.0404 * high * area / from.heat.sqrt() * dt).min(0.1 * from.gas);
        let (warm, before) = (from.heat, (self.rooms[to as usize].gas, self.rooms[to as usize].heat));
        self.carry(store, to, gas, 0.0);
        // In a long pipe the gas takes on the heat of the metal again.
        let r = &mut self.rooms[to as usize];
        r.heat = (before.0 * before.1 + gas * warm) / (before.0 + gas).max(1e-12);
        gas
    }

    /// Takes heat out of a room, in joule. Who takes more than the fire makes puts it out.
    pub fn douse(&mut self, room: u32, heat: f64, dt: f64) {
        let r = &mut self.rooms[room as usize];
        r.heat = (r.heat - heat / (WARMS * r.gas.max(1.0))).max(293.0f64.min(r.heat));
        r.flames *= 1.0 - (heat / (r.fire * dt).max(1e-9)).min(1.0) * (dt / BEATS).min(1.0);
        if r.fire * dt < heat && r.heat < SELF_LIGHTS {
            r.burning = false;
        }
    }

    /// Kilograms of gas, fuel and water in all rooms.
    pub fn total(&self) -> [f64; 3] {
        self.rooms.iter().fold([0.0; 3], |[g, f, w], r| [g + r.gas, f + r.fuel + r.mist, w + r.water])
    }
}

/// Powers that are equal on every PC.
fn power(base: f64, by: f64) -> f64 {
    // exp(by * ln(base)), with the exponential as a row of sums.
    let x = by * crate::math::ln(base);
    let (mut sum, mut part) = (1.0, 1.0);
    for n in 1..14 {
        part *= x / n as f64;
        sum += part;
    }
    sum
}

fn can_burn(r: &Room) -> bool {
    r.fuel + r.mist > 0.0005 * r.built && r.oxygen_share() > SMOTHERS && r.oxygen / r.free() > TOO_THIN
}

fn burn(r: &mut Room, dt: f64) {
    // Mist settles, and gas loses heat to the walls.
    let settles = r.mist * dt / 6.0;
    r.mist -= settles;
    r.fuel += settles;
    // By touch, and by glowing, which counts most when it is very hot.
    let cold = 293.0;
    let walls = 6.0 * power(r.built, 2.0 / 3.0);
    let loses = walls * (TOUCH + GLOW * (r.heat * r.heat + cold * cold) * (r.heat + cold)) / (WARMS * r.gas.max(0.01));
    r.heat += (cold - r.heat) * (loses * dt).min(0.5);
    r.fire = 0.0;
    r.burning = (r.burning || r.heat > SELF_LIGHTS) && can_burn(r);
    if !r.burning {
        r.flames = 0.0;
        return;
    }
    // Flames run over the pool; where everything is hot it burns all over.
    r.flames = if r.heat > SELF_LIGHTS { 1.0 } else { (r.flames.max(SMALL) * (1.0 + dt / SPREADS)).min(1.0) };
    // The floor of the room, or as much of it as this fuel can wet.
    let wet = (r.built.min(400.0) / 6.0).min(r.fuel / LAYER);
    let pool = (0.05 * r.flames * dt * wet).min(r.fuel);
    let cloud = r.mist * if r.mist > EXPLODES * r.free() { dt / 0.15 } else { r.flames * dt / 2.0 };
    let most = 0.3 * r.oxygen / OXYGEN_PER_FUEL;
    let shrink = (most / (pool + cloud).max(1e-12)).min(1.0);
    let (pool, cloud) = (pool * shrink, cloud * shrink);
    let burnt = pool + cloud;
    r.fuel -= pool;
    r.mist -= cloud;
    r.oxygen -= burnt * OXYGEN_PER_FUEL;
    r.gas += burnt;
    r.smoke += burnt * 0.2;
    r.heat = (r.heat + burnt * HEAT * 0.8 / (WARMS * r.gas.max(1.0))).min(3000.0);
    r.fire = burnt * HEAT / dt;
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f64 = 0.004;

    fn rooms(list: Vec<Room>) -> Rooms {
        Rooms { rooms: list, openings: vec![] }
    }

    /// Through a hole of one square metre, a room of 300 cubic metres loses
    /// about 83% of its air in 5 seconds, as the textbook formula says; a hole
    /// of one square centimetre makes no difference in that time.
    #[test]
    fn air_rushes_out() {
        for (area, seconds, left) in [(1.0, 5.0, 0.15..0.20), (1e-4, 5.0, 0.99..1.0)] {
            let mut r = rooms(vec![Room::with_gas(300.0, NORMAL, 0.23)]);
            r.open(0, OUTSIDE, area);
            let before = r.rooms[0].gas;
            for _ in 0..(seconds / DT) as usize {
                r.step(DT);
            }
            let now = r.rooms[0].gas / before;
            assert!(left.contains(&now), "{area}: {now}");
        }
    }

    /// Two rooms joined by a door end at the same pressure, and no gas is lost.
    #[test]
    fn pressure_evens_out() {
        let mut r = rooms(vec![Room::with_gas(100.0, 3.0 * NORMAL, 0.23), Room::with_gas(200.0, 0.2 * NORMAL, 0.23)]);
        r.open(1, 0, 2.0);
        let before = r.total()[0];
        for _ in 0..5000 {
            r.step(DT);
        }
        let (a, b) = (r.pressure(0), r.pressure(1));
        assert!((a - b).abs() < 0.02 * a && (r.total()[0] - before).abs() < 1e-6 * before, "{a} {b}");
    }

    /// Oxygen from a store fills an empty room up to normal pressure and no
    /// further, and none gets lost. People can put out a small fire, and any fire in
    /// its first moments, but not a big one that has burned for a few seconds.
    #[test]
    fn stores_and_extinguishers_work() {
        let mut r = rooms(vec![Room::with_gas(200.0, 6.0 * NORMAL, 1.0), Room::with_gas(100.0, 0.1 * NORMAL, 0.23)]);
        let before = r.total()[0];
        (0..5000).for_each(|_| { r.pipe(0, 1, 0.015, NORMAL, DT); });
        assert!((r.pressure(1) / NORMAL - 1.0).abs() < 0.05 && r.rooms[1].oxygen_share() > 0.8, "{} {}", r.pressure(1), r.rooms[1].heat);
        assert!((r.total()[0] - before).abs() < 1e-6 * before);
        for (fuel, late, out) in [(0.3, 0, true), (300.0, 0, true), (300.0, 750, false)] {
            let mut r = rooms(vec![Room::with_gas(300.0, NORMAL, 0.23)]);
            r.rooms[0].fuel = fuel;
            r.spark(0);
            (0..late).for_each(|_| r.step(DT));
            for _ in 0..200 {
                r.step(DT);
                r.douse(0, 4e6 * DT, DT);
            }
            assert_eq!(!r.rooms[0].burning, out, "{fuel} {late}");
        }
    }

    /// Fuel mist in air explodes to several times normal pressure. The same
    /// spark in a room without oxygen does nothing.
    #[test]
    fn fuel_needs_oxygen_to_explode() {
        let mut top = [0.0f64; 2];
        for (i, share) in [0.23, 0.0].into_iter().enumerate() {
            let mut r = rooms(vec![Room::with_gas(300.0, NORMAL, share)]);
            r.rooms[0].mist = 20.0;
            r.spark(0);
            for _ in 0..500 {
                r.step(DT);
                top[i] = top[i].max(r.pressure(0) / NORMAL);
            }
        }
        assert!(top[0] > 4.0 && top[0] < 15.0 && top[1] < 1.1, "{top:?}");
    }

    /// Squeezing a room full of fuel mist to a sixth of its size sets it off
    /// without any spark, as in a diesel engine.
    #[test]
    fn squeezing_lights_fuel() {
        let mut r = rooms(vec![Room::with_gas(300.0, NORMAL, 0.23)]);
        r.rooms[0].mist = 10.0;
        r.step(DT);
        assert!(!r.rooms[0].burning);
        for i in 1..=50 {
            r.rooms[0].squeeze(300.0 - 5.0 * i as f64);
            r.step(DT);
        }
        assert!(r.rooms[0].burning || r.rooms[0].smoke > 0.0);
        assert!(r.pressure(0) > 15.0 * NORMAL);
    }

    /// Opening a burning room to space puts the fire out.
    #[test]
    fn vacuum_puts_out_fire() {
        let mut r = rooms(vec![Room::with_gas(300.0, NORMAL, 0.23)]);
        r.rooms[0].fuel = 500.0;
        r.spark(0);
        for _ in 0..250 {
            r.step(DT);
        }
        assert!(r.rooms[0].burning);
        r.open(0, OUTSIDE, 4.0);
        for _ in 0..2500 {
            r.step(DT);
        }
        assert!(!r.rooms[0].burning && r.rooms[0].fuel > 100.0);
    }

    /// Squeezing a full tank raises its pressure and sprays the liquid out.
    #[test]
    fn a_crushed_tank_sprays() {
        let mut r = rooms(vec![Room::with_gas(100.0, 1.5 * NORMAL, 0.0), Room::with_gas(100.0, NORMAL, 0.23)]);
        r.rooms[0].fuel = 60_000.0;
        r.rooms[0].gas *= 0.25;
        r.open(0, 1, 0.05);
        r.rooms[0].volume = 80.0;
        assert!(r.pressure(0) > 5.0 * NORMAL);
        for _ in 0..250 {
            r.step(DT);
        }
        assert!(r.rooms[1].fuel + r.rooms[1].mist > 500.0);
    }
}
