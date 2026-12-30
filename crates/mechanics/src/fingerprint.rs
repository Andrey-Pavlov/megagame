//! One number for a whole list of values. Equal runs give equal numbers, so two
//! PCs can check that they agree.

pub struct Fingerprint(u64);

impl Default for Fingerprint {
    fn default() -> Self {
        Fingerprint(0xcbf29ce484222325)
    }
}

impl Fingerprint {
    pub fn add(&mut self, values: &[f64]) {
        for v in values {
            for b in v.to_bits().to_le_bytes() {
                self.0 = (self.0 ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
    }

    pub fn number(&self) -> u64 {
        self.0
    }
}
