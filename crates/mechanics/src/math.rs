//! Own sine, cosine and angle. The built-in ones may differ in the last digit
//! between Windows, Linux and browsers, which would break "same start, same
//! result". These use only operations that are identical everywhere.

pub const PI: f64 = std::f64::consts::PI;

pub fn sin_cos(a: f64) -> (f64, f64) {
    let quarter = (a / (PI / 2.0) + 0.5).floor();
    let x = a - quarter * (PI / 2.0);
    let q = x * x;
    let s = x * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0 * (1.0 - q / 72.0
        * (1.0 - q / 110.0 * (1.0 - q / 156.0))))));
    let c = 1.0 - q / 2.0 * (1.0 - q / 12.0 * (1.0 - q / 30.0 * (1.0 - q / 56.0
        * (1.0 - q / 90.0 * (1.0 - q / 132.0 * (1.0 - q / 182.0))))));
    match (quarter as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Natural logarithm, for numbers above zero.
pub fn ln(mut v: f64) -> f64 {
    let mut twos = 0.0;
    while v > 1.5 {
        v /= 2.0;
        twos += 1.0;
    }
    while v < 0.75 {
        v *= 2.0;
        twos -= 1.0;
    }
    let t = (v - 1.0) / (v + 1.0);
    let (q, mut sum) = (t * t, 0.0);
    let mut k = 19;
    while k > 0 {
        sum = 1.0 / k as f64 + q * sum;
        k -= 2;
    }
    2.0 * t * sum + twos * std::f64::consts::LN_2
}

/// Angle from -PI to PI for a unit vector.
pub fn exp(v: f64) -> f64 {
    // Halve until it is small, add up the series, square back up.
    let v = v / 1024.0;
    let mut e = 1.0 + v * (1.0 + v / 2.0 * (1.0 + v / 3.0 * (1.0 + v / 4.0)));
    for _ in 0..10 {
        e *= e;
    }
    e
}

pub fn angle_of(sin: f64, cos: f64) -> f64 {
    // Halve twice, so the series below converges quickly.
    let half = |s: f64, c: f64| {
        let c2 = ((1.0 + c).max(0.0) / 2.0).sqrt();
        let s2 = ((1.0 - c).max(0.0) / 2.0).sqrt();
        (if s < 0.0 { -s2 } else { s2 }, c2)
    };
    let (s, c) = half(sin, cos);
    let (s, c) = half(s, c);
    let (s, c) = half(s, c);
    let t = s / c;
    let q = t * t;
    let mut sum = 0.0;
    let mut k = 21;
    while k > 0 {
        sum = 1.0 / k as f64 - q * sum;
        k -= 2;
    }
    8.0 * t * sum
}

/// Third root of a number above zero, equal on every PC.
pub fn cube_root(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let (mut x, mut scale) = (x, 1.0);
    while x > 8.0 {
        (x, scale) = (x / 8.0, scale * 2.0);
    }
    while x < 1.0 {
        (x, scale) = (x * 8.0, scale / 2.0);
    }
    let mut y = 0.5 + 0.5 * x.sqrt();
    for _ in 0..6 {
        y = (2.0 * y + x / (y * y)) / 3.0;
    }
    y * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Our own logarithm agrees with the standard library.
    #[test]
    fn logarithm_is_accurate() {
        for i in 1..2000 {
            let v = i as f64 * 0.37;
            assert!((ln(v) - v.ln()).abs() < 1e-12 && (ln(1.0 / v) + v.ln()).abs() < 1e-12);
        }
    }

    /// Our own angle maths agrees with the standard library.
    #[test]
    fn angle_maths_is_accurate() {
        for i in -1000..1000 {
            let a = i as f64 * 0.00314;
            let (s, c) = sin_cos(a);
            assert!((s - a.sin()).abs() < 1e-11 && (c - a.cos()).abs() < 1e-11, "{a}");
            assert!((angle_of(s, c) - a).abs() < 1e-7, "{a}");
        }
    }
}
