//! Explosions: how hard the pressure wave shoves at a distance, and how fast it
//! throws the shell around it. Standard formulas, no scripted damage.

/// Newton seconds per square metre on a surface that faces the blast, from
/// `charge` kilograms (as TNT) at `far` metres. Grows with the charge to the
/// power 2/3 and fades with distance, as in the usual blast tables.
pub fn shove(charge: f64, far: f64) -> f64 {
    let size = charge.powf(1.0 / 3.0);
    // Closer than this the hot gas itself pushes, and it cannot get stronger.
    let far = far.max(0.25 * size);
    340.0 * size * size / far
}

/// Highest pressure of the wave in the open, in kilopascal (Mills' fit).
pub fn pressure(charge: f64, far: f64) -> f64 {
    let z = (far / charge.powf(1.0 / 3.0)).max(0.4);
    1772.0 / (z * z * z) - 114.0 / (z * z) + 108.0 / z
}

/// Speed of the fragments of a round shell around the charge (Gurney's rule).
/// `energy` is about 2700 m/s for the usual filling.
pub fn fragment_speed(charge: f64, shell: f64, energy: f64) -> f64 {
    let r = charge / shell;
    energy * (r / (1.0 + 0.6 * r)).sqrt()
}

/// Up to this distance the shock tears a piece out of brick or concrete.
pub fn breach(charge: f64) -> f64 {
    0.22 * charge.powf(1.0 / 3.0)
}

/// How deep a blast pushes in a thin sheet, as a share of the size of the dent.
/// `push` as from `shove`; the sheet stops when bending has used up its speed.
pub fn buckle(push: f64, thick: f64, density: f64, strength: f64) -> f64 {
    let speed = push / (thick * density);
    0.8 * speed * (density / strength).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twice as far is half the shove, eight times the charge is four times as
    /// much, and a hand grenade throws fragments at about two kilometres a second.
    #[test]
    fn blasts_follow_the_known_rules() {
        assert!((shove(0.2, 2.0) * 2.0 / shove(0.2, 1.0) - 1.0).abs() < 1e-9);
        assert!((shove(1.6, 3.0) / shove(0.2, 3.0) - 4.0).abs() < 1e-9);
        let v = fragment_speed(0.18, 0.21, 2700.0);
        assert!((1700.0..2300.0).contains(&v), "{v}");
    }
}
