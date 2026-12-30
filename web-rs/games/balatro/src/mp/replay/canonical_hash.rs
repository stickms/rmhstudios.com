//! REP-05: the `chk` hash of a replay log, SHA-256 over the canonical JSON of the events before it (`canonical-hash.ts`).
//! The text is byte for byte what the TypeScript hashes: keys in code-unit order, numbers and strings as `JSON.stringify`
//! writes them.

use super::super::types::{ReplayEvent, ReplayOp, name_of};
use super::super::value::{Record, Value};

/// A number as `JSON.stringify` writes it.
#[cfg(target_arch = "wasm32")]
fn number(x: f64, out: &mut String) {
    out.push_str(&kit::json::write(&x).unwrap_or_else(|| "null".to_owned()));
}

/// A number as `JSON.stringify` writes it (ECMAScript `Number::toString`).
#[cfg(not(target_arch = "wasm32"))]
fn number(x: f64, out: &mut String) {
    if !x.is_finite() {
        return out.push_str("null");
    }
    if x == 0.0 {
        return out.push('0');
    }
    if x < 0.0 {
        out.push('-');
    }
    // The shortest digits that read back, as `d.ddde±x`.
    let text = format!("{:e}", x.abs());
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = digits.len() as i32;
    let n = exponent.parse::<i32>().unwrap_or(0) + 1;
    let zeros = |count: i32| "0".repeat(count.max(0) as usize);
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.push_str(&zeros(n - k));
    } else if 0 < n && n <= 21 {
        let (whole, part) = digits.split_at(n as usize);
        out.push_str(whole);
        out.push('.');
        out.push_str(part);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.push_str(&zeros(-n));
        out.push_str(&digits);
    } else {
        let (first, rest) = digits.split_at(1);
        out.push_str(first);
        if !rest.is_empty() {
            out.push('.');
            out.push_str(rest);
        }
        out.push('e');
        out.push(if n > 0 { '+' } else { '-' });
        out.push_str(&(n - 1).abs().to_string());
    }
}

/// A string as `JSON.stringify` writes it (`kit::json` spells some control characters another way).
fn string(text: &str, out: &mut String) {
    let hex = b"0123456789abcdef";
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                out.push_str("\\u00");
                out.push(char::from(hex[c as usize >> 4]));
                out.push(char::from(hex[c as usize & 15]));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => number(*n, out),
        Value::Str(s) => string(s, out),
        Value::Arr(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Obj(o) => object(o, out),
    }
}

fn object(o: &Record<Value>, out: &mut String) {
    let mut entries: Vec<(&String, &Value)> = o.iter().collect();
    // Script sorts by UTF-16 code units, which is not the order of the characters past the basic plane.
    entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    out.push('{');
    for (at, (key, value)) in entries.into_iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        string(key, out);
        out.push(':');
        write(value, out);
    }
    out.push('}');
}

pub fn canonical_json(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out);
    out
}

/// One event as `{d,i,op,t}`, its canonical form.
pub(super) fn event_json(e: &ReplayEvent, out: &mut String) {
    out.push_str("{\"d\":");
    object(&e.d, out);
    out.push_str(",\"i\":");
    number(e.i as f64, out);
    out.push_str(",\"op\":");
    string(&name_of::<ReplayOp>(&e.op), out);
    out.push_str(",\"t\":");
    number(e.t, out);
    out.push('}');
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

/// SHA-256 (hex) of a string's UTF-8 bytes. Not WebCrypto, which is async and only in secure contexts.
pub fn sha256_hex(text: &str) -> String {
    let mut padded = text.as_bytes().to_vec();
    let bits = (padded.len() as u64) * 8;
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bits.to_be_bytes());
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut w = [0u32; 64];
    for block in padded.chunks_exact(64) {
        for (slot, word) in w.iter_mut().zip(block.chunks_exact(4)) {
            *slot = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let a = w[i - 15];
            let b = w[i - 2];
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    let hex = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in h.iter().flat_map(|x| x.to_be_bytes()) {
        out.push(char::from(hex[usize::from(byte >> 4)]));
        out.push(char::from(hex[usize::from(byte & 15)]));
    }
    out
}

/// The canonical events a `chk` covers: `[{i,t,op,d}]` in index order.
pub fn chk_payload(events: &[ReplayEvent]) -> String {
    let mut out = String::from("[");
    for (at, e) in events.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        event_json(e, &mut out);
    }
    out.push(']');
    out
}

/// The `chk` event that closes `events` (its index follows the last one).
pub fn make_chk(events: &[ReplayEvent]) -> ReplayEvent {
    let last = events.last();
    let mut d = Record::new();
    d.insert("sha256", Value::Str(sha256_hex(&chk_payload(events))));
    d.insert("n", Value::Num(events.len() as f64));
    ReplayEvent { i: last.map_or(0, |e| e.i + 1), t: last.map_or(0.0, |e| e.t), op: ReplayOp::Chk, d }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChkVerdict {
    Ok,
    Mismatch,
    Missing,
}

/// Verify a log that ends with `chk`.
pub fn verify_chk(events: &[ReplayEvent]) -> ChkVerdict {
    let Some(at) = events.iter().position(|e| e.op == ReplayOp::Chk) else { return ChkVerdict::Missing };
    let chk = &events[at];
    let covered = &events[..at];
    let sha = chk.d.get("sha256").and_then(Value::as_str);
    if chk.d.get("n").and_then(Value::as_f64) != Some(covered.len() as f64) {
        return ChkVerdict::Mismatch;
    }
    if sha == Some(sha256_hex(&chk_payload(covered)).as_str()) { ChkVerdict::Ok } else { ChkVerdict::Mismatch }
}
