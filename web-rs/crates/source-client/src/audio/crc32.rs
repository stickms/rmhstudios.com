//! CRC-32 (IEEE 802.3, audio/crc32.ts): the key of caption and scene lookups.

const fn table() -> [u32; 256] {
    let mut out = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        out[n] = c;
        n += 1;
    }
    out
}

static TABLE: [u32; 256] = table();

/// CRC-32 of the low bytes of the string's UTF-16 units, as the TypeScript hashes Latin-1 strings.
pub fn crc32(text: &str) -> u32 {
    let mut c = 0xffff_ffffu32;
    for unit in text.encode_utf16() {
        c = TABLE[((c ^ u32::from(unit)) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}
