//! A QR code for a short address: byte mode, error correction M, versions 1 to 10 (213 bytes). It draws the same
//! modules as `qrcode-generator` does for React's `components/feed/QrCode.tsx`, mask choice included.

/// Per version: error correction bytes a block, then how many blocks of how many data bytes, then the longer blocks
/// (one byte more) that follow them.
const BLOCKS: [(usize, usize, usize, usize); 10] = [
    (10, 1, 16, 0),
    (16, 1, 28, 0),
    (26, 1, 44, 0),
    (18, 2, 32, 0),
    (24, 2, 43, 0),
    (16, 4, 27, 0),
    (18, 4, 31, 0),
    (22, 2, 38, 2),
    (22, 3, 36, 2),
    (26, 4, 43, 1),
];

#[derive(Clone)]
pub struct Code {
    pub size: usize,
    cells: Vec<Option<bool>>,
}

impl Code {
    pub fn dark(&self, row: usize, col: usize) -> bool {
        self.cells[row * self.size + col] == Some(true)
    }

    fn set(&mut self, row: usize, col: usize, dark: bool) {
        self.cells[row * self.size + col] = Some(dark);
    }
}

fn times(a: u8, b: u8) -> u8 {
    let (mut a, mut b, mut product) = (a, b, 0u8);
    while b > 0 {
        if b & 1 == 1 {
            product ^= a;
        }
        let high = a & 0x80 != 0;
        a <<= 1;
        if high {
            a ^= 0x1d;
        }
        b >>= 1;
    }
    product
}

/// Reed-Solomon's remainder of `data` for `count` correction bytes.
fn correction(data: &[u8], count: usize) -> Vec<u8> {
    let mut generator = vec![1u8];
    let mut root = 1u8;
    for _ in 0..count {
        generator.push(0);
        for at in (1..generator.len()).rev() {
            generator[at] ^= times(generator[at - 1], root);
        }
        root = times(root, 2);
    }
    let mut rest = vec![0u8; count];
    for byte in data {
        let lead = byte ^ rest[0];
        rest.rotate_left(1);
        rest[count - 1] = 0;
        for (r, g) in rest.iter_mut().zip(&generator[1..]) {
            *r ^= times(*g, lead);
        }
    }
    rest
}

/// The bytes that go into the symbol, interleaved.
fn codewords(data: &[u8], version: usize) -> Vec<u8> {
    let (extra, blocks, each, longer) = BLOCKS[version - 1];
    let room = blocks * each + longer * (each + 1);
    let mut bytes = Vec::with_capacity(room);
    let mut held: u32 = 0;
    let mut bits = 0;
    let mut push = |value: usize, width: u32, bytes: &mut Vec<u8>| {
        for at in (0..width).rev() {
            held = (held << 1) | ((value >> at) & 1) as u32;
            bits += 1;
            if bits == 8 {
                bytes.push(held as u8);
                (held, bits) = (0, 0);
            }
        }
    };
    push(0b0100, 4, &mut bytes);
    push(data.len(), if version < 10 { 8 } else { 16 }, &mut bytes);
    for byte in data {
        push(usize::from(*byte), 8, &mut bytes);
    }
    // The terminator also fills the half byte the header left.
    if bytes.len() < room {
        push(0, 4, &mut bytes);
    }
    for pad in [0xec, 0x11].into_iter().cycle() {
        if bytes.len() >= room {
            break;
        }
        bytes.push(pad);
    }
    let mut split = Vec::new();
    let mut at = 0;
    for block in 0..blocks + longer {
        let length = each + usize::from(block >= blocks);
        split.push(&bytes[at..at + length]);
        at += length;
    }
    let checks: Vec<Vec<u8>> = split.iter().map(|block| correction(block, extra)).collect();
    let mut out = Vec::new();
    for column in 0..each + 1 {
        out.extend(split.iter().filter_map(|block| block.get(column)));
    }
    for column in 0..extra {
        out.extend(checks.iter().map(|check| check[column]));
    }
    out
}

fn bch(value: u32, generator: u32) -> u32 {
    let width = |v: u32| 32 - v.leading_zeros();
    let shift = width(generator) - 1;
    let mut rest = value << shift;
    while width(rest) >= width(generator) {
        rest ^= generator << (width(rest) - width(generator));
    }
    (value << shift) | rest
}

/// Finders, timing, alignment and the two information strips. `trial` leaves the strips blank, as they are while a
/// mask is being judged.
fn frame(version: usize, mask: u32, trial: bool) -> Code {
    let size = version * 4 + 17;
    let mut code = Code { size, cells: vec![None; size * size] };
    for (top, left) in [(0, 0), (size - 7, 0), (0, size - 7)] {
        for row in -1i32..=7 {
            for col in -1i32..=7 {
                let (r, c) = (top as i32 + row, left as i32 + col);
                if r < 0 || c < 0 || r >= size as i32 || c >= size as i32 {
                    continue;
                }
                let ring = ((0..=6).contains(&row) && (col == 0 || col == 6))
                    || ((0..=6).contains(&col) && (row == 0 || row == 6));
                let eye = (2..=4).contains(&row) && (2..=4).contains(&col);
                code.set(r as usize, c as usize, ring || eye);
            }
        }
    }
    let step = if version < 7 { size - 13 } else { (size - 13) / 2 };
    let mut at = vec![6];
    if version > 1 {
        at.extend((1..if version < 7 { 2 } else { 3 }).map(|n| 6 + n * step));
    }
    for &row in &at {
        for &col in &at {
            if code.cells[row * size + col].is_some() {
                continue;
            }
            for r in 0..5 {
                for c in 0..5 {
                    let dark = r == 0 || r == 4 || c == 0 || c == 4 || (r == 2 && c == 2);
                    code.set(row + r - 2, col + c - 2, dark);
                }
            }
        }
    }
    for n in 8..size - 8 {
        if code.cells[n * size + 6].is_none() {
            code.set(n, 6, n.is_multiple_of(2));
        }
        if code.cells[6 * size + n].is_none() {
            code.set(6, n, n.is_multiple_of(2));
        }
    }
    // Error correction M is 00.
    let format = bch(mask, 0x537) ^ 0x5412;
    for n in 0..15 {
        let dark = !trial && (format >> n) & 1 == 1;
        let row = if n < 6 {
            n
        } else if n < 8 {
            n + 1
        } else {
            size - 15 + n
        };
        code.set(row, 8, dark);
        let col = if n < 8 {
            size - n - 1
        } else if n < 9 {
            15 - n
        } else {
            14 - n
        };
        code.set(8, col, dark);
    }
    code.set(size - 8, 8, !trial);
    if version >= 7 {
        let number = bch(version as u32, 0x1f25);
        for n in 0..18 {
            let dark = !trial && (number >> n) & 1 == 1;
            code.set(n / 3, n % 3 + size - 11, dark);
            code.set(n % 3 + size - 11, n / 3, dark);
        }
    }
    code
}

fn masked(mask: u32, i: usize, j: usize) -> bool {
    match mask {
        0 => (i + j).is_multiple_of(2),
        1 => i.is_multiple_of(2),
        2 => j.is_multiple_of(3),
        3 => (i + j).is_multiple_of(3),
        4 => (i / 2 + j / 3).is_multiple_of(2),
        5 => (i * j) % 2 + (i * j) % 3 == 0,
        6 => ((i * j) % 2 + (i * j) % 3).is_multiple_of(2),
        _ => ((i * j) % 3 + (i + j) % 2).is_multiple_of(2),
    }
}

/// The data, up and down in columns of two from the right.
fn fill(code: &mut Code, data: &[u8], mask: u32) {
    let size = code.size;
    let (mut row, mut up, mut bit) = (size - 1, true, 0usize);
    let mut right = size - 1;
    while right > 0 {
        if right == 6 {
            right -= 1;
        }
        loop {
            for col in [right, right - 1] {
                if code.cells[row * size + col].is_none() {
                    let set = data.get(bit / 8).is_some_and(|byte| (byte >> (7 - bit % 8)) & 1 == 1);
                    code.set(row, col, set != masked(mask, row, col));
                    bit += 1;
                }
            }
            if up && row == 0 || !up && row == size - 1 {
                break;
            }
            row = if up { row - 1 } else { row + 1 };
        }
        up = !up;
        right = right.saturating_sub(2);
    }
}

/// How hard a mask would be to read: the less the better.
fn penalty(code: &Code) -> f64 {
    let size = code.size;
    let mut lost = 0usize;
    for row in 0..size {
        for col in 0..size {
            let dark = code.dark(row, col);
            let mut same = 0;
            for r in row.saturating_sub(1)..=(row + 1).min(size - 1) {
                for c in col.saturating_sub(1)..=(col + 1).min(size - 1) {
                    same += usize::from((r, c) != (row, col) && code.dark(r, c) == dark);
                }
            }
            if same > 5 {
                lost += same - 2;
            }
        }
    }
    for row in 0..size - 1 {
        for col in 0..size - 1 {
            let count = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|(r, c)| code.dark(row + r, col + c)).count();
            if count == 0 || count == 4 {
                lost += 3;
            }
        }
    }
    const FINDER: [bool; 7] = [true, false, true, true, true, false, true];
    for line in 0..size {
        for start in 0..size - 6 {
            if (0..7).all(|n| code.dark(line, start + n) == FINDER[n]) {
                lost += 40;
            }
            if (0..7).all(|n| code.dark(start + n, line) == FINDER[n]) {
                lost += 40;
            }
        }
    }
    let dark = code.cells.iter().filter(|cell| **cell == Some(true)).count();
    let ratio = (100.0 * dark as f64 / size as f64 / size as f64 - 50.0).abs() / 5.0;
    lost as f64 + ratio * 10.0
}

/// None for more than version 10 holds.
pub fn encode(text: &str) -> Option<Code> {
    let data = text.as_bytes();
    let version = (1..=BLOCKS.len()).find(|&version| {
        let (_, blocks, each, longer) = BLOCKS[version - 1];
        let header = if version < 10 { 2 } else { 3 };
        data.len() + header <= blocks * each + longer * (each + 1)
    })?;
    let bytes = codewords(data, version);
    let mut best = (f64::MAX, 0);
    for mask in 0..8 {
        let mut trial = frame(version, mask, true);
        fill(&mut trial, &bytes, mask);
        let lost = penalty(&trial);
        if lost < best.0 {
            best = (lost, mask);
        }
    }
    let mut code = frame(version, best.1, false);
    fill(&mut code, &bytes, best.1);
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A checksum of the modules, to hold them against `qrcode-generator`'s.
    fn sum(code: &Code) -> u32 {
        (0..code.size * code.size).fold(0u32, |sum, at| {
            sum.wrapping_mul(31).wrapping_add(u32::from(code.dark(at / code.size, at % code.size)))
        })
    }

    const EXPECTED: [(usize, u32); 4] = [(21, 2274702916), (29, 1853062246), (45, 2995421796), (57, 2266795470)];

    fn addresses() -> [String; 4] {
        [10, 40, 110, 200].map(|length| "https://rmhstudios.com/u/someone/post/".repeat(10)[..length].to_owned())
    }

    #[test]
    fn draws_what_qrcode_generator_draws() {
        let drawn: Vec<(usize, u32)> =
            addresses().iter().filter_map(|text| encode(text)).map(|code| (code.size, sum(&code))).collect();
        assert_eq!(drawn, EXPECTED);
        assert!(encode(&"x".repeat(214)).is_none());
    }
}
