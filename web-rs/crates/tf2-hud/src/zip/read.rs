//! A zip that somebody chose from their disk. Of it only the list at its end is read, and a file when it is asked for.
//! It takes and refuses what `fflate` does, which the site reads zips with.

use std::collections::BTreeMap;

use crate::project::text::decode;

/// A file, as the list of the zip says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// What it says it is once it is unpacked. It is never unpacked to more.
    pub size: u64,
    packed: usize,
    start: usize,
    method: u16,
}

#[derive(Debug)]
pub struct Zip<'a> {
    data: &'a [u8],
    /// Without folders. Of two with one name the last is there, where the first was.
    pub files: Vec<Entry>,
}

/// Deflate makes nothing smaller than this.
const MOST_RATIO: u64 = 1032;
/// The longest comment there can be after the end of the list, and the end itself.
const MOST_END: usize = 65559;

/// A number of `len` bytes. What is past the end is 0.
fn number(data: &[u8], at: u64, len: u64) -> u64 {
    let byte = |at: u64| usize::try_from(at).ok().and_then(|at| data.get(at)).copied().unwrap_or(0);
    (0..len).fold(0, |n, i| n | u64::from(byte(at.saturating_add(i))) << (8 * i))
}

impl<'a> Zip<'a> {
    pub fn read(data: &'a [u8]) -> Option<Self> {
        let b2 = |at| number(data, at, 2);
        let b4 = |at| number(data, at, 4);
        let b8 = |at| number(data, at, 8);
        let last = data.len().checked_sub(22)?;
        let first = data.len().saturating_sub(MOST_END);
        let end = (first..=last).rev().find(|at| b4(*at as u64) == 0x0605_4b50)? as u64;
        let (mut count, mut at) = (b2(end + 8), b4(end + 16));
        // A list too long for the old numbers has its place written before the end.
        if end >= 20 && b4(end - 20) == 0x0706_4b50 {
            let long = b8(end - 12);
            if b4(long) == 0x0606_4b50 {
                (count, at) = (b4(long.saturating_add(32)), b8(long.saturating_add(48)));
            }
        }
        let len = data.len() as u64;
        let mut files: Vec<Entry> = Vec::new();
        let mut places = BTreeMap::new();
        for _ in 0..count {
            let name_len = b2(at.saturating_add(28));
            let extra = b2(at.saturating_add(30));
            let name_at = at.saturating_add(46);
            let part = |at: u64| usize::try_from(at).map_or(data.len(), |at| at.min(data.len()));
            let bytes = &data[part(name_at)..part(name_at.saturating_add(name_len))];
            let name = if b2(at.saturating_add(8)) & 2048 != 0 {
                decode(bytes.strip_prefix("\u{feff}".as_bytes()).unwrap_or(bytes)).to_string()
            } else {
                bytes.iter().map(|byte| char::from(*byte)).collect()
            };
            let method = b2(at.saturating_add(10)) as u16;
            let mut sizes = [b4(at.saturating_add(24)), b4(at.saturating_add(20)), b4(at.saturating_add(42))];
            let after = name_at.saturating_add(name_len).saturating_add(extra);
            if sizes.contains(&0xffff_ffff) {
                let mut from = after - extra;
                while from + 4 < after {
                    if b2(from) == 1 {
                        // Only those that did not fit are written here, one after the other.
                        let mut place = from + 4;
                        for size in sizes.iter_mut().filter(|size| **size == 0xffff_ffff) {
                            *size = b8(place);
                            place += 8;
                        }
                        break;
                    }
                    from += 4 + b2(from + 2);
                }
            }
            let [size, packed, head] = sizes;
            let start = head
                .saturating_add(30)
                .saturating_add(b2(head.saturating_add(26)))
                .saturating_add(b2(head.saturating_add(28)));
            at = after.saturating_add(b2(at.saturating_add(32)));
            if at > len || start.saturating_add(packed) > len {
                return None;
            }
            if method == 8 && size > packed * MOST_RATIO {
                return None;
            }
            if name.ends_with('/') {
                continue;
            }
            let entry = Entry { size, packed: packed as usize, start: start as usize, method, name };
            match places.get(&entry.name) {
                Some(&place) => files[place] = entry,
                None => {
                    places.insert(entry.name.clone(), files.len());
                    files.push(entry);
                }
            }
        }
        Some(Self { data, files })
    }

    /// None for one that is broken, or packed in a way nobody uses.
    pub fn unpack(&self, entry: &Entry) -> Option<Vec<u8>> {
        let packed = self.data.get(entry.start..entry.start + entry.packed)?;
        match entry.method {
            0 => Some(packed.to_vec()),
            8 => inflate(packed, usize::try_from(entry.size).ok()?),
            _ => None,
        }
    }
}

struct Bits<'a> {
    data: &'a [u8],
    /// In bits.
    at: usize,
}

impl Bits<'_> {
    /// At least 17 that come next, the first lowest.
    fn peek(&self) -> u32 {
        let from = self.at / 8;
        let byte = |at: usize| u32::from(self.data.get(at).copied().unwrap_or(0));
        (byte(from) | byte(from + 1) << 8 | byte(from + 2) << 16) >> (self.at % 8)
    }
    fn take(&mut self, count: u8) -> usize {
        let value = self.peek() & ((1 << count) - 1);
        self.at += usize::from(count);
        value as usize
    }
    fn past_end(&self) -> bool {
        self.at > self.data.len() * 8
    }
}

/// What the next bits stand for, by the next `bits` of them: `symbol << 4 | length`, and 0 for nothing.
struct Codes {
    bits: u8,
    table: Vec<u16>,
}

impl Codes {
    /// By how long the code of each symbol is. Lengths that make no whole code are taken as they are: a broken file is
    /// found out when it uses what is not there.
    fn new(lengths: &[u8]) -> Self {
        let bits = lengths.iter().copied().max().unwrap_or(0);
        let mut counts = [0_u16; 17];
        for len in lengths.iter().filter(|len| **len > 0) {
            counts[usize::from(*len)] += 1;
        }
        let mut next = [0_u16; 17];
        for len in 2..=usize::from(bits) {
            next[len] = next[len - 1].wrapping_add(counts[len - 1]) << 1;
        }
        let mut table = vec![0; 1 << bits];
        for (symbol, len) in lengths.iter().enumerate().filter(|(_, len)| **len > 0) {
            let code = &mut next[usize::from(*len)];
            let first = u32::from(*code) << (bits - len);
            *code = code.wrapping_add(1);
            for code in first..first + (1 << (bits - len)) {
                // A code is written from its highest bit, and everything else from its lowest.
                let place = if code < 0x8000 { (code as u16).reverse_bits() >> (16 - bits) } else { 0 };
                table[usize::from(place)] = (symbol << 4) as u16 | u16::from(*len);
            }
        }
        Self { bits, table }
    }

    fn next(&self, from: &mut Bits) -> Option<usize> {
        let found = self.table[(from.peek() & ((1 << self.bits) - 1)) as usize];
        from.at += usize::from(found & 15);
        (found != 0 && !from.past_end()).then_some(usize::from(found >> 4))
    }
}

/// The shortest copy of each length code from 257, and the nearest place of each distance code. The bits after the code
/// say how much more. Those past 285 and 29 have no meaning, and are what they come to.
pub(super) fn ranges<const N: usize>(from: u16, more: impl Fn(usize) -> u8) -> [(u16, u8); N] {
    let mut next = from;
    std::array::from_fn(|code| {
        let range = (next, more(code));
        next = next.wrapping_add(1 << range.1);
        range
    })
}

/// Unpacks deflate, and stops at `size` bytes: the size a file says it has is the most it gets.
pub fn inflate(data: &[u8], size: usize) -> Option<Vec<u8>> {
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut out = Vec::new();
    if data.is_empty() {
        return Some(out);
    }
    if data.len() > usize::MAX / 16 {
        return None;
    }
    let mut lengths: [_; 31] = ranges(3, |code| if (8..28).contains(&code) { (code / 4 - 1) as u8 } else { 0 });
    lengths[28].0 = 258;
    let distances: [_; 31] = ranges(1, |code| if (4..30).contains(&code) { (code / 2 - 1) as u8 } else { 0 });

    let mut from = Bits { data, at: 0 };
    loop {
        let last = from.take(1) == 1;
        let (codes, places) = match from.take(2) {
            0 => {
                let start = from.at.div_ceil(8) + 4;
                let len =
                    data.get(start - 4..start - 2).map_or(0, |len| usize::from(len[0]) | usize::from(len[1]) << 8);
                let part = data.get(start..start + len)?;
                out.extend_from_slice(&part[..len.min(size - out.len())]);
                from.at = (start + len) * 8;
                if last || out.len() >= size {
                    return Some(out);
                }
                continue;
            }
            1 => {
                let len = |symbol| match symbol {
                    144..256 => 9,
                    256..280 => 7,
                    _ => 8,
                };
                (Codes::new(&std::array::from_fn::<_, 288, _>(len)), Codes::new(&[5; 32]))
            }
            2 => {
                let (symbols, places) = (from.take(5) + 257, from.take(5) + 1);
                let mut small = [0; 19];
                for place in &ORDER[..from.take(4) + 4] {
                    small[*place] = from.take(3) as u8;
                }
                let codes = Codes::new(&small);
                let mut all = Vec::with_capacity(symbols + places + 138);
                while all.len() < symbols + places {
                    // One that is no code reads as a length of 0 here, as `fflate` has it.
                    let found = codes.table[(from.peek() & ((1 << codes.bits) - 1)) as usize];
                    from.at += usize::from(found & 15);
                    let (again, times) = match found >> 4 {
                        16 => (all.last().copied().unwrap_or(0), 3 + from.take(2)),
                        17 => (0, 3 + from.take(3)),
                        18 => (0, 11 + from.take(7)),
                        len => (len as u8, 1),
                    };
                    all.extend(std::iter::repeat_n(again, times));
                }
                (Codes::new(&all[..symbols]), Codes::new(&all[symbols..symbols + places]))
            }
            _ => return None,
        };
        if from.past_end() {
            return None;
        }
        // How far the block goes, which can be past `size`: it is read to its end, to know that it is whole.
        let mut at = out.len();
        loop {
            let symbol = codes.next(&mut from)?;
            if symbol < 256 {
                if at < size {
                    out.push(symbol as u8);
                }
                at += 1;
                continue;
            }
            if symbol == 256 {
                break;
            }
            let (len, more) = *lengths.get(symbol - 257)?;
            let len = usize::from(len) + from.take(more);
            // Distance 31 does not exist, and is a copy of nothing.
            let place = places.next(&mut from)?;
            let back = distances.get(place).map(|(back, more)| usize::from(*back) + from.take(*more));
            if from.past_end() || back.is_some_and(|back| back > at) {
                return None;
            }
            for _ in 0..len.min(size.saturating_sub(at)) {
                out.push(back.map_or(0, |back| out[out.len() - back]));
            }
            at += len;
        }
        if last || at >= size {
            return Some(out);
        }
    }
}
