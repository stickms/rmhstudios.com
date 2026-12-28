//! Four floats worked on together: SIMD in the WebAssembly build, an array in the native tests.

#[cfg(target_arch = "wasm32")]
mod imp {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    pub struct Pixel(v128);

    impl Pixel {
        #[inline(always)]
        pub fn splat(v: f32) -> Self {
            Pixel(f32x4_splat(v))
        }
        /// 0 to 255, as stored.
        #[inline(always)]
        pub fn from_rgba(p: [u8; 4]) -> Self {
            let bytes = u32x4_splat(u32::from_le_bytes(p));
            let wide = u32x4_extend_low_u16x8(u16x8_extend_low_u8x16(bytes));
            Pixel(f32x4_convert_i32x4(wide))
        }
        #[inline(always)]
        pub fn mul(self, o: Self) -> Self {
            Pixel(f32x4_mul(self.0, o.0))
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            Pixel(f32x4_add(self.0, o.0))
        }
        #[inline(always)]
        pub fn lerp(self, o: Self, t: Self) -> Self {
            Pixel(f32x4_add(self.0, f32x4_mul(f32x4_sub(o.0, self.0), t.0)))
        }
        #[inline(always)]
        pub fn clamp01(self) -> Self {
            Pixel(f32x4_pmin(f32x4_pmax(self.0, f32x4_splat(0.0)), f32x4_splat(1.0)))
        }
        #[inline(always)]
        pub fn to_array(self) -> [f32; 4] {
            let v = self.0;
            [f32x4_extract_lane::<0>(v), f32x4_extract_lane::<1>(v), f32x4_extract_lane::<2>(v), f32x4_extract_lane::<3>(v)]
        }
        #[inline(always)]
        pub fn from_array(v: [f32; 4]) -> Self {
            Pixel(f32x4(v[0], v[1], v[2], v[3]))
        }
        #[inline(always)]
        pub fn to_rgba(self) -> [u8; 4] {
            let scaled = f32x4_nearest(f32x4_mul(self.clamp01().0, f32x4_splat(255.0)));
            let words = i32x4_trunc_sat_f32x4(scaled);
            let bytes = u8x16_narrow_i16x8(i16x8_narrow_i32x4(words, words), words);
            (u32x4_extract_lane::<0>(bytes) | 0xff00_0000).to_le_bytes()
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    #[derive(Clone, Copy)]
    pub struct Pixel([f32; 4]);

    impl Pixel {
        pub fn splat(v: f32) -> Self {
            Pixel([v; 4])
        }
        pub fn from_rgba(p: [u8; 4]) -> Self {
            Pixel(p.map(f32::from))
        }
        pub fn mul(self, o: Self) -> Self {
            Pixel(core::array::from_fn(|i| self.0[i] * o.0[i]))
        }
        pub fn add(self, o: Self) -> Self {
            Pixel(core::array::from_fn(|i| self.0[i] + o.0[i]))
        }
        pub fn lerp(self, o: Self, t: Self) -> Self {
            Pixel(core::array::from_fn(|i| self.0[i] + (o.0[i] - self.0[i]) * t.0[i]))
        }
        pub fn clamp01(self) -> Self {
            Pixel(self.0.map(|c| c.clamp(0.0, 1.0)))
        }
        pub fn to_array(self) -> [f32; 4] {
            self.0
        }
        pub fn from_array(v: [f32; 4]) -> Self {
            Pixel(v)
        }
        pub fn to_rgba(self) -> [u8; 4] {
            let [r, g, b, _] = self.clamp01().0.map(|c| (c * 255.0).round_ties_even() as u8);
            [r, g, b, 255]
        }
    }
}

pub use imp::Pixel;

impl Pixel {
    /// Each value looked up in a table over 0 to 1 (its last entry repeated once), between two steps.
    #[inline(always)]
    pub fn through(self, table: &[f32]) -> Self {
        let steps = (table.len() - 2) as f32;
        Pixel::from_array(self.to_array().map(|v| {
            let at = v.clamp(0.0, 1.0) * steps;
            let i = (at as usize).min(table.len() - 2);
            table[i] + (table[i + 1] - table[i]) * (at - i as f32)
        }))
    }
}
