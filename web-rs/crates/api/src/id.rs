//! Ids for new rows, in the forms of `lib/db/schema/columns.ts`: validators check them, and both servers make them.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::js::At;

const BLOCK: u32 = 36u32.pow(4);

pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    // Without the system's randomness ids could be guessed or meet. There is no going on.
    getrandom::fill(&mut bytes).unwrap_or_else(|error| panic!("no randomness: {error}"));
    bytes
}

fn base36(mut value: u64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit((value % 36) as u32, 36).unwrap_or('0'));
        value /= 36;
        if value == 0 {
            return digits.into_iter().rev().collect();
        }
    }
}

fn block() -> String {
    format!("{:0>4}", base36((u32::from_be_bytes(random()) % BLOCK).into()))
}

/// `c`, the time, a counter, this process and eight random characters.
pub fn cuid() -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    static PROCESS: LazyLock<String> = LazyLock::new(block);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed) % BLOCK;
    format!("c{}{:0>4}{}{}{}", base36(At::now().0 as u64), base36(count.into()), *PROCESS, block(), block())
}

fn uuid(mut bytes: [u8; 16], version: u8) -> String {
    bytes[6] = bytes[6] & 0x0f | version << 4;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

pub fn uuid_v4() -> String {
    uuid(random(), 4)
}

/// Begins with the time, so ids sort by when they were made.
pub fn uuid_v7() -> String {
    let mut bytes = random();
    bytes[..6].copy_from_slice(&At::now().0.to_be_bytes()[2..]);
    uuid(bytes, 7)
}

/// `bytes` random bytes in hex, for a trace.
pub fn hex<const N: usize>() -> String {
    random::<N>().iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_have_the_sites_forms() {
        let (a, b) = (cuid(), cuid());
        assert!(
            a.len() == 25 && a.starts_with('c') && a.bytes().all(|b| b.is_ascii_alphanumeric()) && a < b,
            "{a} {b}"
        );
        let (a, b) = (uuid_v4(), uuid_v7());
        assert_eq!((a.len(), &a[14..15], b.len(), &b[14..15]), (36, "4", 36, "7"));
        assert!("89ab".contains(&b[19..20]));
    }
}
