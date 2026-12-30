//! Ducts that join many rooms: ventilation of ships, buildings and mines. Gas
//! goes from rooms with high pressure into the duct and out again where it is
//! low, with all its smoke and heat. So a duct feeds everybody, and through the
//! same pipe one room with a hole empties all the others.

use crate::compartments::Rooms;

/// Kilograms per second through a square metre of pipe between two pressures.
/// Roughly the textbook curve: no difference, no flow; never faster than sound.
fn flow(high: f64, low: f64, heat: f64) -> f64 {
    let r = low / high.max(1e-9);
    if r >= 1.0 { 0.0 } else { 0.0404 * high / heat.max(1.0).sqrt() * (1.0 - r * r).sqrt() }
}

/// Lets gas flow between all members through pipes of this width for a moment.
/// Gives the kilograms that moved.
pub fn share(rooms: &mut Rooms, members: &[u32], area: f64, dt: f64) -> f64 {
    let list: Vec<(usize, f64, f64)> = members.iter().map(|r| (*r as usize, rooms.pressure(*r), rooms.rooms[*r as usize].heat)).collect();
    let (mut low, mut high) = list.iter().fold((f64::MAX, 0.0f64), |(l, h), m| (l.min(m.1), h.max(m.1)));
    if list.len() < 2 || high - low < 1.0 {
        return 0.0;
    }
    // The pressure in the duct at which as much goes in as comes out.
    for _ in 0..24 {
        let p = 0.5 * (low + high);
        let sum: f64 = list.iter().map(|m| flow(m.1, p, m.2) - flow(p, m.1, 293.0)).sum();
        if sum > 0.0 { low = p } else { high = p }
    }
    let p = 0.5 * (low + high);
    let mut pool = [0.0; 5];
    for m in list.iter().filter(|m| m.1 > p) {
        let r = &mut rooms.rooms[m.0];
        let part = (flow(m.1, p, m.2) * area * dt / r.gas.max(1e-9)).min(0.1);
        for (sum, v) in pool.iter_mut().zip([r.gas * part, r.oxygen * part, r.smoke * part, r.mist * part, r.gas * part * r.heat]) {
            *sum += v;
        }
        for v in [&mut r.gas, &mut r.oxygen, &mut r.smoke, &mut r.mist] {
            *v *= 1.0 - part;
        }
    }
    let wants: Vec<(usize, f64)> = list.iter().filter(|m| m.1 <= p).map(|m| (m.0, flow(p, m.1, 293.0))).collect();
    let all: f64 = wants.iter().map(|w| w.1).sum();
    let last = wants.len() as f64;
    for (n, w) in wants {
        let part = if all > 0.0 { w / all } else { 1.0 / last };
        let r = &mut rooms.rooms[n];
        r.heat = (r.gas * r.heat + pool[4] * part) / (r.gas + pool[0] * part).max(1e-12);
        r.gas += pool[0] * part;
        r.oxygen += pool[1] * part;
        r.smoke += pool[2] * part;
        r.mist += pool[3] * part;
    }
    pool[0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compartments::{Room, NORMAL};

    /// Air from two full rooms fills an empty one until all are equal, smoke
    /// spreads along, and nothing gets lost.
    #[test]
    fn a_duct_makes_rooms_equal() {
        let mut r = Rooms::default();
        for p in [1.0, 0.1, 1.0] {
            r.rooms.push(Room::with_gas(100.0, p * NORMAL, 0.23));
        }
        r.rooms[0].smoke = 1.0;
        let before = r.total()[0];
        for _ in 0..100_000 {
            share(&mut r, &[0, 1, 2], 0.02, 0.004);
        }
        let p: Vec<f64> = (0..3).map(|n| r.pressure(n) / NORMAL).collect();
        assert!(p.iter().all(|v| (v - 0.7).abs() < 0.05), "{p:?}");
        assert!((r.total()[0] - before).abs() < 1e-6 * before);
        assert!(r.rooms[1].smoke > 0.05 && (r.rooms.iter().map(|q| q.smoke).sum::<f64>() - 1.0).abs() < 1e-6);
    }
}
