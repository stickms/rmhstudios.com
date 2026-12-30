//! `net/bitbuf.ts` (bf_write / bf_read): bits packed least-significant first, with Source's varints,
//! quantized floats, angles, coords, normals and strings. The reader never panics: past the end it gives
//! zeros and sets `overflowed`. Numbers are `f64` where the TypeScript's are numbers.

use crate::game::v::js;

pub const COORD_INTEGER_BITS: u32 = 14;
pub const COORD_FRACTIONAL_BITS: u32 = 5;
pub const COORD_FRACTIONAL_BITS_MP_LOWPRECISION: u32 = 3;
pub const MAX_COORD: f64 = (1u32 << COORD_INTEGER_BITS) as f64;
pub const NORMAL_FRACTIONAL_BITS: u32 = 11;
const NORMAL_DENOMINATOR: f64 = ((1u32 << NORMAL_FRACTIONAL_BITS) - 1) as f64;

fn pow2(n: u32) -> f64 {
    (1u64 << n) as f64
}


/// JavaScript's `ToUint32` (`x >>> 0`).
pub fn to_uint32(x: f64) -> u32 {
    js::to_int32(x) as u32
}

/// The value a coord write followed by a read gives.
pub fn quantize_coord(v: f64, frac_bits: u32) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let scale = pow2(frac_bits);
    let max = MAX_COORD - 1.0 / scale;
    let c = if v > max {
        max
    } else if v < -max {
        -max
    } else {
        v
    };
    let out = js::round(c.abs() * scale) / scale;
    if c < 0.0 && out != 0.0 { -out } else { out }
}

/// Degrees into [0, 360).
pub fn angle_mod(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let r = v % 360.0;
    if r < 0.0 { r + 360.0 } else { r }
}

/// The value an angle write of `bits` followed by a read gives, in (−180, 180].
pub fn quantize_angle(v: f64, bits: u32) -> f64 {
    let n = pow2(bits);
    let q = js::round((angle_mod(v) * n) / 360.0) % n;
    let deg = (q * 360.0) / n;
    if deg > 180.0 { deg - 360.0 } else { deg }
}

#[derive(Clone, Debug, Default)]
pub struct BitWriter {
    buf: Vec<u8>,
    bit: usize,
    /// Byte cap; 0 is none.
    limit: usize,
    pub overflowed: bool,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limit(limit: usize) -> Self {
        Self { limit, ..Self::default() }
    }

    /// Forgets everything written and takes a new byte cap.
    pub fn reset(&mut self, limit: usize) {
        self.buf.clear();
        self.bit = 0;
        self.limit = limit;
        self.overflowed = false;
    }

    pub fn bit_length(&self) -> usize {
        self.bit
    }

    pub fn byte_length(&self) -> usize {
        self.bit.div_ceil(8)
    }

    pub fn bits_left(&self) -> usize {
        if self.limit > 0 { (self.limit * 8).saturating_sub(self.bit) } else { usize::MAX }
    }

    pub fn mark(&self) -> usize {
        self.bit
    }

    /// Discards everything written after `mark` and clears overflow.
    pub fn rollback(&mut self, mark: usize) {
        if mark >= self.bit {
            return;
        }
        self.buf.truncate(mark.div_ceil(8));
        if !mark.is_multiple_of(8)
            && let Some(last) = self.buf.last_mut()
        {
            *last &= (1u8 << (mark % 8)) - 1;
        }
        self.bit = mark;
        self.overflowed = false;
    }

    fn ensure(&mut self, bits: usize) -> bool {
        let need = self.bit + bits;
        if self.limit > 0 && need > self.limit * 8 {
            self.overflowed = true;
            return false;
        }
        if need.div_ceil(8) > self.buf.len() {
            self.buf.resize(need.div_ceil(8), 0);
        }
        true
    }

    /// Writes the low `n` (0 to 32) bits of `value`.
    pub fn write_bits(&mut self, value: u32, n: u32) {
        if n == 0 || self.overflowed || !self.ensure(n as usize) {
            return;
        }
        let mut v = u64::from(value) & ((1u64 << n) - 1);
        let mut left = n;
        while left > 0 {
            let off = (self.bit % 8) as u32;
            let take = (8 - off).min(left);
            self.buf[self.bit / 8] |= ((v & ((1u64 << take) - 1)) << off) as u8;
            v >>= take;
            self.bit += take as usize;
            left -= take;
        }
    }

    pub fn write_bit(&mut self, b: bool) {
        self.write_bits(u32::from(b), 1);
    }

    pub fn write_u8(&mut self, v: f64) {
        self.write_bits(to_uint32(v) & 0xff, 8);
    }

    pub fn write_u16(&mut self, v: f64) {
        self.write_bits(to_uint32(v) & 0xffff, 16);
    }

    pub fn write_u32(&mut self, v: f64) {
        self.write_bits(to_uint32(v), 32);
    }

    /// Unsigned varint: 7 bits a group, high bit for more.
    pub fn write_var_uint(&mut self, v: f64) {
        let mut x = if v > 0.0 && v.is_finite() { v.floor() } else { 0.0 };
        while x >= 128.0 {
            self.write_bits((x % 128.0) as u32 | 0x80, 8);
            x = (x / 128.0).floor();
        }
        self.write_bits(x as u32, 8);
    }

    /// Signed varint, zigzag.
    pub fn write_var_int(&mut self, v: f64) {
        let x = if v.is_finite() { js::round(v) } else { 0.0 };
        self.write_var_uint(if x >= 0.0 { x * 2.0 } else { -x * 2.0 - 1.0 });
    }

    pub fn write_float32(&mut self, v: f64) {
        self.write_bits((v as f32).to_bits(), 32);
    }

    pub fn write_float64(&mut self, v: f64) {
        let b = v.to_bits();
        self.write_bits(b as u32, 32);
        self.write_bits((b >> 32) as u32, 32);
    }

    /// `v` in [min, max] quantized to `bits`.
    pub fn write_quantized(&mut self, v: f64, min: f64, max: f64, bits: u32) {
        let steps = pow2(bits) - 1.0;
        let t = if v.is_finite() { (v - min) / (max - min) } else { 0.0 };
        let t = if t < 0.0 {
            0.0
        } else if t > 1.0 {
            1.0
        } else {
            t
        };
        self.write_bits(to_uint32(js::round(t * steps)), bits);
    }

    pub fn write_angle(&mut self, deg: f64, bits: u32) {
        let n = pow2(bits);
        self.write_bits(to_uint32(js::round((angle_mod(deg) * n) / 360.0) % n), bits);
    }

    pub fn write_coord(&mut self, v: f64, frac_bits: u32) {
        let q = quantize_coord(v, frac_bits);
        let scale = pow2(frac_bits);
        let total = js::round(q.abs() * scale);
        let int = (total / scale).floor();
        let frac = total - int * scale;
        self.write_bit(int != 0.0);
        self.write_bit(frac != 0.0);
        if int != 0.0 || frac != 0.0 {
            self.write_bit(q < 0.0);
            if int != 0.0 {
                self.write_bits(int as u32 - 1, COORD_INTEGER_BITS);
            }
            if frac != 0.0 {
                self.write_bits(frac as u32, frac_bits);
            }
        }
    }

    pub fn write_normal_component(&mut self, v: f64) {
        let c = if v.is_finite() { js::max(-1.0, js::min(1.0, v)) } else { 0.0 };
        self.write_bit(c < 0.0);
        self.write_bits(js::round(c.abs() * NORMAL_DENOMINATOR) as u32, NORMAL_FRACTIONAL_BITS);
    }

    /// x and y, and the sign of z.
    pub fn write_normal(&mut self, x: f64, y: f64, z: f64) {
        let has_x = x.abs() >= 1.0 / NORMAL_DENOMINATOR;
        let has_y = y.abs() >= 1.0 / NORMAL_DENOMINATOR;
        self.write_bit(has_x);
        self.write_bit(has_y);
        if has_x {
            self.write_normal_component(x);
        }
        if has_y {
            self.write_normal_component(y);
        }
        self.write_bit(z < 0.0);
    }

    /// UTF-8 bytes with a varint length; longer strings are cut at `max_bytes`.
    pub fn write_string(&mut self, s: &str, max_bytes: usize) {
        let bytes = &s.as_bytes()[..s.len().min(max_bytes)];
        self.write_var_uint(bytes.len() as f64);
        self.write_byte_array(bytes);
    }

    pub fn write_byte_array(&mut self, bytes: &[u8]) {
        if !self.ensure(bytes.len() * 8) {
            return;
        }
        for &b in bytes {
            self.write_bits(u32::from(b), 8);
        }
    }

    /// Appends the first `bit_length` bits of a packed buffer.
    pub fn write_bits_from(&mut self, src: &[u8], bit_length: usize) {
        if bit_length == 0 || !self.ensure(bit_length) {
            return;
        }
        let whole = bit_length / 8;
        for &b in &src[..whole] {
            self.write_bits(u32::from(b), 8);
        }
        let rest = (bit_length % 8) as u32;
        if rest > 0 {
            self.write_bits(u32::from(src[whole]), rest);
        }
    }

    pub fn view(&self) -> &[u8] {
        &self.buf[..self.byte_length()]
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.view().to_vec()
    }
}

#[derive(Clone, Debug)]
pub struct BitReader<'a> {
    buf: &'a [u8],
    bit: usize,
    end: usize,
    pub overflowed: bool,
}

impl<'a> BitReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, bit: 0, end: buf.len() * 8, overflowed: false }
    }

    pub fn bit_position(&self) -> usize {
        self.bit
    }

    pub fn bits_left(&self) -> usize {
        self.end - self.bit
    }

    fn fail(&mut self) {
        self.overflowed = true;
        self.bit = self.end;
    }

    /// Reads `n` (0 to 32) bits.
    pub fn read_bits(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        if self.bit + n as usize > self.end {
            self.fail();
            return 0;
        }
        let mut out = 0u64;
        let mut shift = 0;
        let mut left = n;
        while left > 0 {
            let off = (self.bit % 8) as u32;
            let take = (8 - off).min(left);
            let part = (u64::from(self.buf[self.bit / 8]) >> off) & ((1u64 << take) - 1);
            out |= part << shift;
            shift += take;
            self.bit += take as usize;
            left -= take;
        }
        out as u32
    }

    pub fn read_bit(&mut self) -> bool {
        self.read_bits(1) == 1
    }

    pub fn read_u8(&mut self) -> u32 {
        self.read_bits(8)
    }

    pub fn read_var_uint(&mut self) -> f64 {
        let mut out = 0.0;
        let mut mul = 1.0;
        for _ in 0..8 {
            let b = self.read_bits(8);
            out += f64::from(b & 0x7f) * mul;
            if b & 0x80 == 0 {
                return out;
            }
            mul *= 128.0;
        }
        self.overflowed = true;
        out
    }

    pub fn read_var_int(&mut self) -> f64 {
        let z = self.read_var_uint();
        if z % 2.0 == 0.0 { z / 2.0 } else { -(z + 1.0) / 2.0 }
    }

    pub fn read_float32(&mut self) -> f64 {
        f64::from(f32::from_bits(self.read_bits(32)))
    }

    pub fn read_float64(&mut self) -> f64 {
        let lo = u64::from(self.read_bits(32));
        let hi = u64::from(self.read_bits(32));
        f64::from_bits(hi << 32 | lo)
    }

    pub fn read_quantized(&mut self, min: f64, max: f64, bits: u32) -> f64 {
        let steps = pow2(bits) - 1.0;
        min + (f64::from(self.read_bits(bits)) / steps) * (max - min)
    }

    /// Degrees in (−180, 180].
    pub fn read_angle(&mut self, bits: u32) -> f64 {
        let deg = (f64::from(self.read_bits(bits)) * 360.0) / pow2(bits);
        if deg > 180.0 { deg - 360.0 } else { deg }
    }

    pub fn read_coord(&mut self, frac_bits: u32) -> f64 {
        let has_int = self.read_bit();
        let has_frac = self.read_bit();
        if !has_int && !has_frac {
            return 0.0;
        }
        let neg = self.read_bit();
        let int = if has_int { self.read_bits(COORD_INTEGER_BITS) + 1 } else { 0 };
        let frac = if has_frac { self.read_bits(frac_bits) } else { 0 };
        let v = f64::from(int) + f64::from(frac) / pow2(frac_bits);
        if neg { -v } else { v }
    }

    pub fn read_normal_component(&mut self) -> f64 {
        let neg = self.read_bit();
        let v = f64::from(self.read_bits(NORMAL_FRACTIONAL_BITS)) / NORMAL_DENOMINATOR;
        if neg { -v } else { v }
    }

    pub fn read_normal(&mut self) -> crate::Vec3 {
        let has_x = self.read_bit();
        let has_y = self.read_bit();
        let x = if has_x { self.read_normal_component() } else { 0.0 };
        let y = if has_y { self.read_normal_component() } else { 0.0 };
        let neg_z = self.read_bit();
        let zz = 1.0 - x * x - y * y;
        let z = if zz > 0.0 { zz.sqrt() } else { 0.0 };
        crate::Vec3::new(x, y, if neg_z { -z } else { z })
    }

    pub fn read_string(&mut self, max_bytes: usize) -> String {
        let len = self.read_var_uint();
        if len > max_bytes as f64 || len * 8.0 > self.bits_left() as f64 {
            self.fail();
            return String::new();
        }
        let bytes = self.read_byte_array(len as usize);
        // TextDecoder drops a leading byte order mark.
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        String::from_utf8_lossy(bytes).into_owned()
    }

    pub fn read_byte_array(&mut self, len: usize) -> Vec<u8> {
        if len.saturating_mul(8) > self.bits_left() {
            self.fail();
            return Vec::new();
        }
        (0..len).map(|_| self.read_bits(8) as u8).collect()
    }
}
