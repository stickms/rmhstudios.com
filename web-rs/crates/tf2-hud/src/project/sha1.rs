//! SHA-1, which names a file by its content, in the list of the base's files and in an account. It guards nothing.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha1(pub [u8; 20]);

impl Sha1 {
    pub fn of(data: &[u8]) -> Self {
        let mut h = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
        let (blocks, rest) = data.as_chunks::<64>();
        for block in blocks {
            add(&mut h, block);
        }
        // What is left, a bit after it, and the length in the last eight bytes.
        let mut end = [0; 128];
        end[..rest.len()].copy_from_slice(rest);
        end[rest.len()] = 0x80;
        let len = if rest.len() < 56 { 64 } else { 128 };
        end[len - 8..len].copy_from_slice(&(data.len() as u64 * 8).to_be_bytes());
        for block in end[..len].as_chunks::<64>().0 {
            add(&mut h, block);
        }
        let mut out = [0; 20];
        for (to, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
            *to = word.to_be_bytes();
        }
        Self(out)
    }

    pub fn hex(self) -> String {
        let digit = |n: u8| char::from_digit(n.into(), 16).unwrap_or('0');
        self.0.iter().flat_map(|byte| [digit(byte >> 4), digit(byte & 15)]).collect()
    }

    /// None for what is not forty small hexadecimal digits.
    pub fn read(hex: &str) -> Option<Self> {
        let mut out = [0; 20];
        if hex.len() != 40 {
            return None;
        }
        for (to, pair) in out.iter_mut().zip(hex.as_bytes().as_chunks::<2>().0) {
            for digit in pair {
                let value = match digit {
                    b'0'..=b'9' => digit - b'0',
                    b'a'..=b'f' => digit - b'a' + 10,
                    _ => return None,
                };
                *to = *to << 4 | value;
            }
        }
        Some(Self(out))
    }
}

fn add(h: &mut [u32; 5], block: &[u8; 64]) {
    let mut w = [0_u32; 80];
    for (to, word) in w.iter_mut().zip(block.as_chunks::<4>().0) {
        *to = u32::from_be_bytes(*word);
    }
    for i in 16..80 {
        w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
    }
    let [mut a, mut b, mut c, mut d, mut e] = *h;
    for (i, word) in w.into_iter().enumerate() {
        let (f, k) = match i {
            0..20 => (b & c | !b & d, 0x5a82_7999),
            20..40 => (b ^ c ^ d, 0x6ed9_eba1),
            40..60 => (b & c | b & d | c & d, 0x8f1b_bcdc),
            _ => (b ^ c ^ d, 0xca62_c1d6_u32),
        };
        let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(word);
        (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
    }
    for (to, by) in h.iter_mut().zip([a, b, c, d, e]) {
        *to = to.wrapping_add(by);
    }
}

impl Serialize for Sha1 {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.hex())
    }
}
impl<'de> Deserialize<'de> for Sha1 {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let hex = String::deserialize(from)?;
        Self::read(&hex).ok_or_else(|| serde::de::Error::custom("no SHA-1"))
    }
}
