//! Packs lists of numbers into one word of text (base64), so that long lists
//! travel quickly inside the line messages.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn pack(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 3 * 4 + 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    if out.is_empty() { "-".into() } else { out }
}

pub fn floats(list: impl IntoIterator<Item = f64>) -> String {
    pack(&list.into_iter().flat_map(|v| (v as f32).to_le_bytes()).collect::<Vec<u8>>())
}

pub fn ids(list: impl IntoIterator<Item = u32>) -> String {
    pack(&list.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<u8>>())
}

#[cfg(test)]
mod tests {
    /// Packed words match the published examples of the base64 standard.
    #[test]
    fn packs_like_the_standard() {
        for (a, b) in [("", "-"), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(super::pack(a.as_bytes()), b);
        }
    }
}
