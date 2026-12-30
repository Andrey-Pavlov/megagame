//! Chance that repeats: the same seed always gives the same row of numbers.

#[derive(Clone, Debug)]
pub struct Chance(u64);

impl Chance {
    pub fn new(seed: u64) -> Chance {
        Chance(seed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x2545f4914f6cdd1d)
    }

    /// From 0 up to 1.
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Around zero, mostly within 1 and never beyond 3 (sum of six).
    pub fn bell(&mut self) -> f64 {
        (0..6).map(|_| self.next() - 0.5).sum::<f64>() * std::f64::consts::SQRT_2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same seed, same numbers; and the average is where it should be.
    #[test]
    fn repeats_and_is_fair() {
        let (mut a, mut b) = (Chance::new(5), Chance::new(5));
        let mut sum = 0.0;
        for _ in 0..10_000 {
            let v = a.next();
            assert_eq!(v, b.next());
            sum += v;
        }
        assert!((sum / 10_000.0 - 0.5).abs() < 0.02);
    }
}
