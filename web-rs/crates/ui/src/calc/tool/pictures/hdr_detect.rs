//! Whether a video is HDR, from the first bytes of its container (`hdr-detect.ts`). The reading of the file is the
//! browser's part; what the bytes say is here.

use super::hdr::{Info, Transfer};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Check {
    Hdr(Info),
    Sdr,
    Unknown,
}

/// The most read to find the answer, and how far into an MKV its tracks are.
pub const MAX_HEADER: f64 = 32.0 * 1024.0 * 1024.0;
pub const MKV_HEADER: f64 = 1024.0 * 1024.0;

pub fn find(data: &[u8], pattern: &[u8]) -> Option<usize> {
    let first = *pattern.first()?;
    let mut from = 0;
    while let Some(i) = data.get(from..)?.iter().position(|&b| b == first).map(|i| i + from) {
        if data.get(i..i + pattern.len())? == pattern {
            return Some(i);
        }
        from = i + 1;
    }
    None
}

/// ISO/IEC 23091-2 transfer characteristics: 16 is PQ, 18 is HLG and 2 means "not said".
fn from_transfer(code: u32, peak: Option<f64>) -> Check {
    match code {
        16 => Check::Hdr(Info { transfer: Transfer::Pq, peak }),
        18 => Check::Hdr(Info { transfer: Transfer::Hlg, peak: None }),
        0 | 2 => Check::Unknown,
        _ => Check::Sdr,
    }
}

/// H.264 in a profile that holds 10 bits a channel.
fn deep_avc(profile: u8) -> bool {
    matches!(profile, 110 | 122 | 244)
}

fn be16(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 2).map_or(0, |b| u32::from(u16::from_be_bytes([b[0], b[1]])))
}

fn be32(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// From an MP4 or MOV index (`moov`).
pub fn from_moov(moov: &[u8]) -> Check {
    let boxed = |name: &[u8], length: usize| {
        find(moov, name).filter(|at| at + name.len() + length <= moov.len()).map(|at| at + name.len())
    };
    let colr = boxed(b"colrnclx", 6).or_else(|| boxed(b"colrnclc", 6));
    let vpc = boxed(b"vpcC", 12);
    let code = match (colr, vpc) {
        (Some(at), _) => be16(moov, at + 2),
        (None, Some(at)) => u32::from(moov[at + 8]),
        _ => 2,
    };
    let clli = boxed(b"clli", 4).map(|at| be16(moov, at)).filter(|n| *n > 0);
    let mdcv = boxed(b"mdcv", 24).map(|at| (f64::from(be32(moov, at + 16)) / 10_000.0).round()).filter(|n| *n > 0.0);
    let said = from_transfer(code, clli.map(f64::from).or(mdcv));
    if said != Check::Unknown {
        return said;
    }
    let eight = |yes: bool| if yes { Check::Sdr } else { Check::Unknown };
    if let Some(at) = boxed(b"hvcC", 18) {
        return eight(moov[at + 17] & 7 == 0);
    }
    if let Some(at) = boxed(b"av1C", 3) {
        return eight(moov[at + 2] & 0x40 == 0);
    }
    if let Some(at) = vpc {
        return eight(moov[at + 6] >> 4 == 8);
    }
    if let Some(at) = boxed(b"avcC", 2) {
        return eight(!deep_avc(moov[at + 1]));
    }
    Check::Unknown
}

/// From the start of an MKV or WebM file, up to its first frames.
pub fn from_matroska(head: &[u8]) -> Check {
    let data = find(head, &[0x1f, 0x43, 0xb6, 0x75]).map_or(head, |cluster| &head[..cluster]);
    let element = |id: [u8; 2], lengths: &[usize]| {
        lengths.iter().find_map(|&length| {
            let at = find(data, &[id[0], id[1], 0x80 | length as u8])?;
            data.get(at + 3..at + 3 + length)
        })
    };
    let number = |b: &[u8]| b.iter().fold(0u64, |n, &b| (n << 8) | u64::from(b));
    let transfer = element([0x55, 0xba], &[1]);
    let max_cll = element([0x55, 0xbc], &[2, 1]).map(|b| number(b) as f64).filter(|n| *n > 0.0);
    let luminance = element([0x55, 0xd9], &[4, 8])
        .map(|b| {
            let raw = number(b);
            let light = if b.len() == 8 { f64::from_bits(raw) } else { f64::from(f32::from_bits(raw as u32)) };
            light.round()
        })
        .filter(|n| n.is_finite() && *n != 0.0);
    let said = from_transfer(transfer.map_or(2, |b| u32::from(b[0])), max_cll.or(luminance));
    if said != Check::Unknown {
        return said;
    }
    if find(data, b"V_VP8").is_some() {
        return Check::Sdr;
    }
    // CodecPrivate holds the same bytes as MP4's `avcC` and `hvcC`, after a length whose first byte says how long it is.
    let Some(private) = find(data, &[0x63, 0xa2]).map(|at| at + 2) else { return Check::Unknown };
    let first = data.get(private).copied().unwrap_or(0);
    let from = private + u32::from(first).leading_zeros() as usize - 23;
    if from + 18 > data.len() {
        return Check::Unknown;
    }
    let eight = |yes: bool| if yes { Check::Sdr } else { Check::Unknown };
    if find(data, b"V_MPEG4/ISO/AVC").is_some() {
        return eight(!deep_avc(data[from + 1]));
    }
    if find(data, b"V_MPEGH/ISO/HEVC").is_some() {
        return eight(data[from + 17] & 7 == 0);
    }
    Check::Unknown
}

/// A box's own size and whether it is the index, from its first 16 bytes; None for a size that cannot be.
pub fn mp4_box(head: &[u8], rest: f64) -> Option<(f64, bool)> {
    let mut size = f64::from(be32(head, 0));
    if size == 1.0 && head.len() >= 16 {
        size = (u64::from(be32(head, 8)) << 32 | u64::from(be32(head, 12))) as f64;
    } else if size == 0.0 {
        size = rest;
    }
    (size >= 8.0).then(|| (size, head.get(4..8) == Some(b"moov".as_slice())))
}
