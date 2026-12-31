//! The rules, with no page in them.

pub mod apps;
pub mod base64;
pub mod date;
pub mod ics;
pub mod os;
pub mod schedule;
pub mod state;
pub mod tables;
pub mod value;
pub mod vfs;

/// `(n).toString(36)`.
pub fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().map(|&b| b as char).collect()
}

/// `Math.round`: halves go up.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}
