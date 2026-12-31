//! The share link's base64url of UTF-8.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let mut bits = 0_u32;
        for i in 0..3 {
            bits = bits << 8 | u32::from(chunk.get(i).copied().unwrap_or(0));
        }
        for i in 0..=chunk.len() {
            out.push(LETTERS[(bits >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

pub fn decode(code: &str) -> Option<String> {
    let mut out = Vec::new();
    let (mut bits, mut held) = (0_u32, 0);
    for b in code.trim_end_matches('=').bytes() {
        let b = match b {
            b'+' => b'-',
            b'/' => b'_',
            other => other,
        };
        bits = bits << 6 | LETTERS.iter().position(|&l| l == b)? as u32;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
        }
    }
    String::from_utf8(out).ok()
}
