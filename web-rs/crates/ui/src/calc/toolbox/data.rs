//! `base32Encode` and `base32Decode` of `lib/toolbox/totp.ts`.

use super::super::js_space;

const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_decode(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<char> = input.to_uppercase().chars().filter(|&c| !(js_space(c) || c == '=' || c == '-')).collect();
    if clean.is_empty() {
        return None;
    }
    let (mut bits, mut value, mut out) = (0, 0u32, Vec::new());
    for c in clean {
        let at = B32.iter().position(|&b| char::from(b) == c)? as u32;
        value = (value << 5) | at;
        bits += 5;
        if bits >= 8 {
            out.push((value >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    Some(out)
}

pub fn base32_encode(bytes: &[u8]) -> String {
    let (mut bits, mut value, mut out) = (0, 0u32, String::new());
    for &byte in bytes {
        value = (value << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            out.push(char::from(B32[(value >> (bits - 5)) as usize & 31]));
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(char::from(B32[(value << (5 - bits)) as usize & 31]));
    }
    out
}
