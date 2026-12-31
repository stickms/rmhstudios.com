//! LZMA ("LZMA1") decoding, after the public LZMA specification (formats/lzma.ts). Valve compresses BSP lumps
//! with it (the 17-byte "LZMA" header of lzma_header_t) and pakfile entries may use it as zip method 14. The
//! output is the dictionary, which is enough because every caller knows the decompressed size.

use crate::binary::{Result, err, u32_at};

const NUM_STATES: usize = 12;
const PROB_INIT: u16 = 1024;
const NUM_POS_BITS_MAX: usize = 4;
const END_POS_MODEL_INDEX: u32 = 14;
const NUM_FULL_DISTANCES: usize = 1 << (END_POS_MODEL_INDEX >> 1);
const NUM_ALIGN_BITS: u32 = 4;
const MATCH_MIN_LEN: usize = 2;
/// The most a header may ask for: no lump or game file is near it.
pub const MAX_OUTPUT: usize = 1 << 28;

struct RangeDecoder<'a> {
    range: u32,
    code: u32,
    pos: usize,
    src: &'a [u8],
}

impl<'a> RangeDecoder<'a> {
    fn new(src: &'a [u8], start: usize) -> Result<Self> {
        if src.get(start) != Some(&0) {
            return err("lzma: bad range coder header");
        }
        let mut rc = RangeDecoder { range: u32::MAX, code: 0, pos: start + 1, src };
        for _ in 0..4 {
            rc.code = (rc.code << 8) | rc.next();
        }
        if rc.code == rc.range {
            return err("lzma: corrupt stream");
        }
        Ok(rc)
    }

    /// Reading past the end feeds zeros; a well-formed stream never needs them.
    #[inline]
    fn next(&mut self) -> u32 {
        let b = self.src.get(self.pos).copied().unwrap_or(0);
        self.pos = self.pos.saturating_add(1);
        b as u32
    }

    #[inline]
    fn normalize(&mut self) {
        if self.range < 0x0100_0000 {
            self.range <<= 8;
            self.code = (self.code << 8) | self.next();
        }
    }

    #[inline]
    fn bit(&mut self, prob: &mut u16) -> u32 {
        let p = *prob as u32;
        let bound = (self.range >> 11) * p;
        let b = if self.code < bound {
            *prob = (p + ((2048 - p) >> 5)) as u16;
            self.range = bound;
            0
        } else {
            *prob = (p - (p >> 5)) as u16;
            self.code -= bound;
            self.range -= bound;
            1
        };
        self.normalize();
        b
    }

    fn direct(&mut self, num_bits: u32) -> u32 {
        let mut res = 0u32;
        for _ in 0..num_bits {
            self.range >>= 1;
            let mut b = 0;
            if self.code >= self.range {
                self.code -= self.range;
                b = 1;
            }
            res = (res << 1) | b;
            self.normalize();
        }
        res
    }

    /// `probs` holds at least `1 << num_bits` entries.
    fn bit_tree(&mut self, probs: &mut [u16], num_bits: u32) -> u32 {
        let mut m = 1usize;
        for _ in 0..num_bits {
            m = (m << 1) + self.bit(&mut probs[m]) as usize;
        }
        (m - (1 << num_bits)) as u32
    }

    fn bit_tree_reverse(&mut self, probs: &mut [u16], base: usize, num_bits: u32) -> u32 {
        let (mut m, mut sym) = (1usize, 0u32);
        for i in 0..num_bits {
            let b = self.bit(&mut probs[base + m]);
            m = (m << 1) + b as usize;
            sym |= b << i;
        }
        sym
    }
}

// Length decoder layout in one array: choice, choice2, low[16][8], mid[16][8], high[256].
const LEN_LOW: usize = 2;
const LEN_MID: usize = LEN_LOW + (16 << 3);
const LEN_HIGH: usize = LEN_MID + (16 << 3);
const LEN_PROBS: usize = LEN_HIGH + 256;

fn decode_len(rc: &mut RangeDecoder, probs: &mut [u16; LEN_PROBS], pos_state: usize) -> u32 {
    if rc.bit(&mut probs[0]) == 0 {
        return rc.bit_tree(&mut probs[LEN_LOW + (pos_state << 3)..], 3);
    }
    if rc.bit(&mut probs[1]) == 0 {
        return 8 + rc.bit_tree(&mut probs[LEN_MID + (pos_state << 3)..], 3);
    }
    16 + rc.bit_tree(&mut probs[LEN_HIGH..], 8)
}

/// Decodes a raw stream (no header) with the 5 property bytes (lc/lp/pb, then the u32 dictionary size) into
/// exactly `out_size` bytes.
pub fn lzma_decode_raw(src: &[u8], src_offset: usize, props: &[u8], out_size: usize) -> Result<Vec<u8>> {
    let d = props.first().copied().unwrap_or(0) as u32;
    if d >= 9 * 5 * 5 {
        return err("lzma: bad properties");
    }
    let lc = d % 9;
    let lp = (d / 9) % 5;
    let pb = d / 9 / 5;

    if out_size > MAX_OUTPUT {
        return err("lzma: output too large");
    }
    let mut out = Vec::new();
    if out.try_reserve_exact(out_size).is_err() {
        return err("lzma: out of memory");
    }
    out.resize(out_size, 0u8);
    if out_size == 0 {
        return Ok(out);
    }
    let rc = &mut RangeDecoder::new(src, src_offset)?;

    let mut literal = vec![PROB_INIT; 0x300 << (lc + lp)];
    let mut is_match = [PROB_INIT; NUM_STATES << NUM_POS_BITS_MAX];
    let mut is_rep = [PROB_INIT; NUM_STATES];
    let mut is_rep_g0 = [PROB_INIT; NUM_STATES];
    let mut is_rep_g1 = [PROB_INIT; NUM_STATES];
    let mut is_rep_g2 = [PROB_INIT; NUM_STATES];
    let mut is_rep0_long = [PROB_INIT; NUM_STATES << NUM_POS_BITS_MAX];
    let mut pos_slot = [PROB_INIT; 4 << 6];
    let mut pos_decoders = [PROB_INIT; 1 + NUM_FULL_DISTANCES - END_POS_MODEL_INDEX as usize];
    let mut align = [PROB_INIT; 1 << NUM_ALIGN_BITS];
    let mut len_probs = [PROB_INIT; LEN_PROBS];
    let mut rep_len_probs = [PROB_INIT; LEN_PROBS];

    let pb_mask = (1usize << pb) - 1;
    let lp_mask = (1usize << lp) - 1;
    let mut state = 0usize;
    let (mut rep0, mut rep1, mut rep2, mut rep3) = (0usize, 0usize, 0usize, 0usize);
    let mut pos = 0usize;

    while pos < out_size {
        let pos_state = pos & pb_mask;
        let state2 = (state << NUM_POS_BITS_MAX) + pos_state;
        if rc.bit(&mut is_match[state2]) == 0 {
            // Literal.
            let prev = if pos > 0 { out[pos - 1] as usize } else { 0 };
            let base = 0x300 * (((pos & lp_mask) << lc) + (prev >> (8 - lc)));
            let probs = &mut literal[base..base + 0x300];
            let mut sym = 1usize;
            if state >= 7 {
                if rep0 >= pos {
                    return err("lzma: match distance out of range");
                }
                let mut match_byte = out[pos - rep0 - 1] as usize;
                while sym < 0x100 {
                    let match_bit = (match_byte >> 7) & 1;
                    match_byte <<= 1;
                    let b = rc.bit(&mut probs[((1 + match_bit) << 8) + sym]) as usize;
                    sym = (sym << 1) | b;
                    if match_bit != b {
                        break;
                    }
                }
            }
            while sym < 0x100 {
                sym = (sym << 1) | rc.bit(&mut probs[sym]) as usize;
            }
            out[pos] = sym as u8;
            pos += 1;
            state = if state < 4 {
                0
            } else if state < 10 {
                state - 3
            } else {
                state - 6
            };
            continue;
        }

        let len;
        if rc.bit(&mut is_rep[state]) != 0 {
            if pos == 0 {
                return err("lzma: rep match at stream start");
            }
            if rc.bit(&mut is_rep_g0[state]) == 0 {
                if rc.bit(&mut is_rep0_long[state2]) == 0 {
                    // Short rep: one byte at rep0.
                    state = if state < 7 { 9 } else { 11 };
                    if rep0 >= pos {
                        return err("lzma: match distance out of range");
                    }
                    out[pos] = out[pos - rep0 - 1];
                    pos += 1;
                    continue;
                }
            } else {
                let dist;
                if rc.bit(&mut is_rep_g1[state]) == 0 {
                    dist = rep1;
                } else {
                    if rc.bit(&mut is_rep_g2[state]) == 0 {
                        dist = rep2;
                    } else {
                        dist = rep3;
                        rep3 = rep2;
                    }
                    rep2 = rep1;
                }
                rep1 = rep0;
                rep0 = dist;
            }
            len = decode_len(rc, &mut rep_len_probs, pos_state);
            state = if state < 7 { 8 } else { 11 };
        } else {
            rep3 = rep2;
            rep2 = rep1;
            rep1 = rep0;
            len = decode_len(rc, &mut len_probs, pos_state);
            state = if state < 7 { 7 } else { 10 };
            // Distance.
            let len_state = len.min(3) as usize;
            let slot = rc.bit_tree(&mut pos_slot[len_state << 6..], 6);
            if slot < 4 {
                rep0 = slot as usize;
            } else {
                let num_direct_bits = (slot >> 1) - 1;
                let mut dist = (2 | (slot & 1)) << num_direct_bits;
                if slot < END_POS_MODEL_INDEX {
                    let base = (dist - slot) as usize;
                    dist = dist.wrapping_add(rc.bit_tree_reverse(&mut pos_decoders, base, num_direct_bits));
                } else {
                    let high = rc.direct(num_direct_bits - NUM_ALIGN_BITS);
                    dist = dist.wrapping_add(high.wrapping_mul(1 << NUM_ALIGN_BITS));
                    dist = dist.wrapping_add(rc.bit_tree_reverse(&mut align, 0, NUM_ALIGN_BITS));
                }
                rep0 = dist as usize;
                if dist == u32::MAX {
                    break; // end marker
                }
            }
            if rep0 >= pos {
                return err("lzma: match distance out of range");
            }
        }

        if rep0 >= pos {
            return err("lzma: match distance out of range");
        }
        let len = len as usize + MATCH_MIN_LEN;
        let mut from = pos - rep0 - 1;
        let end = (pos + len).min(out_size);
        while pos < end {
            out[pos] = out[from];
            pos += 1;
            from += 1;
        }
    }
    Ok(out)
}

/// Valve's lzma_header_t id ('LZMA' little-endian).
pub const LZMA_ID: u32 = 0x414d_5a4c;

pub fn is_valve_lzma(bytes: &[u8]) -> bool {
    bytes.len() >= 17 && bytes.starts_with(b"LZMA")
}

/// Valve's container: u32 'LZMA', u32 actualSize, u32 lzmaSize, u8 properties[5], then the raw stream.
pub fn decode_valve_lzma(bytes: &[u8]) -> Result<Vec<u8>> {
    if !is_valve_lzma(bytes) {
        return err("lzma: missing LZMA header");
    }
    let actual_size = u32_at(bytes, 4)? as usize;
    lzma_decode_raw(bytes, 17, &bytes[12..17], actual_size)
}
