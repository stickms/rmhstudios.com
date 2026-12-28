//! The war paint compositor's pixels (`pnpm paint:wasm`). ../warpaint-compose.ts walks a kit's tree and draws the seed's
//! random values; this keeps the textures and the stack of layers the tree is worked out on, and does the arithmetic.
//!
//! A layer is `size x size` pixels of four 32-bit floats, 0 to 1: red, green, blue and one unused.

mod pixel;

use core::cell::UnsafeCell;
use pixel::Pixel;

struct Texture {
    width: usize,
    height: usize,
    rgba: Vec<[u8; 4]>,
}

#[derive(Default)]
struct Compositor {
    textures: Vec<Option<Texture>>,
    size: usize,
    stack: Vec<Vec<Pixel>>,
    /// layers taken off the stack, kept for the next ones
    spare: Vec<Vec<Pixel>>,
    out: Vec<[u8; 4]>,
}

struct Slot(UnsafeCell<Option<Compositor>>);
// SAFETY: a WebAssembly instance without shared memory has one thread.
unsafe impl Sync for Slot {}
static STATE: Slot = Slot(UnsafeCell::new(None));

fn state() -> &'static mut Compositor {
    // SAFETY: single-threaded, and no export calls another while it holds the reference.
    unsafe { (*STATE.0.get()).get_or_insert_with(Compositor::default) }
}

/// How a texture is laid over the layer, and its levels.
struct Lookup {
    cos: f64,
    sin: f64,
    scale: f64,
    du: f64,
    dv: f64,
    /// black point and offset, 0 to 255
    black: f64,
    offset: f64,
    gamma: f64,
}

/// Steps of the levels table; a value between two is interpolated.
const LEVELS: usize = 4096;

impl Compositor {
    fn push(&mut self) -> &mut Vec<Pixel> {
        let mut layer = self.spare.pop().unwrap_or_default();
        layer.resize(self.size * self.size, Pixel::splat(0.0));
        self.stack.push(layer);
        self.stack.last_mut().expect("just pushed")
    }

    fn pop(&mut self) -> Vec<Pixel> {
        self.stack.pop().expect("a layer to take")
    }

    fn texture(&mut self, id: usize, look: &Lookup) {
        let size = self.size;
        self.push();
        let layer = self.stack.last_mut().expect("just pushed");
        let tex = self.textures[id].as_ref().expect("a loaded texture");
        // Along a row the place in the texture moves by the same amount per pixel, so it is kept as a 32-bit fraction of
        // the texture and stepped: overflow is the wrap-around of a repeating pattern, and nothing is rounded per pixel.
        let step = 1.0 / size as f64;
        let (along_u, along_v) = (fraction(look.cos * look.scale * step), fraction(-look.sin * look.scale * step));
        for (y, row) in layer.chunks_exact_mut(size).enumerate() {
            let px = 0.5 * step - 0.5;
            let py = (y as f64 + 0.5) * step - 0.5;
            let u = (look.cos * px + look.sin * py) * look.scale + 0.5 + look.du;
            let v = (look.cos * py - look.sin * px) * look.scale + 0.5 + look.dv;
            // Half a texel back: a texel's own colour is at its centre.
            let mut u = fraction(u - 0.5 / tex.width as f64);
            let mut v = fraction(v - 0.5 / tex.height as f64);
            for out in row {
                *out = tex.sample(u, v);
                u = u.wrapping_add(along_u);
                v = v.wrapping_add(along_v);
            }
        }
        if look.black != 0.0 || look.offset != 0.0 || look.gamma != 1.0 {
            let table = levels(look);
            for p in layer.iter_mut() {
                *p = p.through(&table);
            }
        }
    }

    /// White where the texture's red, an id, is within 2 of a wanted one (a lossy copy can be a level or two off).
    fn mask(&mut self, id: usize, wanted: &[u8; 256]) {
        let size = self.size;
        self.push();
        let layer = self.stack.last_mut().expect("just pushed");
        let tex = self.textures[id].as_ref().expect("a loaded texture");
        for (y, row) in layer.chunks_exact_mut(size).enumerate() {
            let ty = (((y as f32 + 0.5) / size as f32) * tex.height as f32) as usize;
            let from = &tex.rgba[ty.min(tex.height - 1) * tex.width..][..tex.width];
            for (x, out) in row.iter_mut().enumerate() {
                let tx = (((x as f32 + 0.5) / size as f32) * tex.width as f32) as usize;
                let id = from[tx.min(tex.width - 1)][0];
                *out = Pixel::splat(f32::from(wanted[id as usize]));
            }
        }
    }

    fn combine(&mut self, f: impl Fn(Pixel, Pixel) -> Pixel) {
        let top = self.pop();
        let under = self.stack.last_mut().expect("a layer under it");
        for (a, &b) in under.iter_mut().zip(&top) {
            *a = f(*a, b);
        }
        self.spare.push(top);
    }
}

impl Texture {
    /// Bilinear, repeating. `u` and `v` are the place of the first of the four texels, as fractions.
    #[inline(always)]
    fn sample(&self, u: u32, v: u32) -> Pixel {
        let (xa, xb, fx) = between(u, self.width);
        let (ya, yb, fy) = between(v, self.height);
        let at = |x: usize, y: usize| Pixel::from_rgba(self.rgba[y * self.width + x]);
        let top = at(xa, ya).lerp(at(xb, ya), fx);
        let bottom = at(xa, yb).lerp(at(xb, yb), fx);
        top.lerp(bottom, fy).mul(Pixel::splat(1.0 / 255.0))
    }
}

/// The part of `v` after the point, in 1 / 2^32ths.
fn fraction(v: f64) -> u32 {
    ((v - v.floor()) * 4_294_967_296.0) as u64 as u32
}

/// The texel at fraction `at` of `n`, the one after it, and how far it is to that one.
#[inline(always)]
fn between(at: u32, n: usize) -> (usize, usize, Pixel) {
    let place = u64::from(at) * n as u64;
    let a = (place >> 32) as usize;
    let b = if a + 1 == n { 0 } else { a + 1 };
    let part = ((place as u32) >> 8) as i32 as f32 * (1.0 / 16_777_216.0);
    (a, b, Pixel::splat(part))
}

fn levels(look: &Lookup) -> Vec<f32> {
    let span = 255.0 - look.black;
    (0..=LEVELS + 1)
        .map(|i| {
            let mut v = i.min(LEVELS) as f64 / LEVELS as f64;
            if look.black > 0.0 {
                v = if span > 0.0 { (v * 255.0 - look.black).max(0.0) / span } else { 0.0 };
            }
            if look.gamma != 1.0 {
                v = v.clamp(0.0, 1.0).powf(look.gamma);
            }
            (v + look.offset / 255.0).clamp(0.0, 1.0) as f32
        })
        .collect()
}

#[no_mangle]
pub extern "C" fn paint_abi_version() -> u32 {
    1
}

/// Room for a texture's 8-bit RGBA in slot `id`; JavaScript writes the pixels.
#[no_mangle]
pub extern "C" fn paint_texture_new(id: u32, width: u32, height: u32) -> *mut u8 {
    let textures = &mut state().textures;
    let id = id as usize;
    if textures.len() <= id {
        textures.resize_with(id + 1, || None);
    }
    let (width, height) = (width as usize, height as usize);
    let texture = textures[id].insert(Texture { width, height, rgba: vec![[0; 4]; width * height] });
    texture.rgba.as_mut_ptr().cast()
}

#[no_mangle]
pub extern "C" fn paint_texture_free(id: u32) {
    state().textures[id as usize] = None;
}

/// Start a picture of `size` pixels a side with nothing on the stack.
#[no_mangle]
pub extern "C" fn paint_begin(size: u32) {
    let s = state();
    s.spare.append(&mut s.stack);
    s.size = size as usize;
}

/// Push a texture.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn paint_push_texture(
    id: u32,
    cos: f64,
    sin: f64,
    scale: f64,
    du: f64,
    dv: f64,
    black: f64,
    offset: f64,
    gamma: f64,
) {
    state().texture(id as usize, &Lookup { cos, sin, scale, du, dv, black, offset, gamma });
}

/// Push a mask. The wanted ids are a set of 256 bits, 32 to a word, lowest first.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn paint_push_mask(id: u32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32, g: u32, h: u32) {
    let words = [a, b, c, d, e, f, g, h];
    let wanted = core::array::from_fn(|i| (words[i / 32] >> (i % 32) & 1) as u8);
    state().mask(id as usize, &wanted);
}

/// Push one value everywhere.
#[no_mangle]
pub extern "C" fn paint_push_fill(value: f32) {
    state().push().fill(Pixel::splat(value));
}

/// Take the top layer off and multiply the next by it.
#[no_mangle]
pub extern "C" fn paint_multiply() {
    state().combine(|a, b| a.mul(b));
}

/// Take the top layer off and add it to the next, up to 1.
#[no_mangle]
pub extern "C" fn paint_add() {
    state().combine(|a, b| a.add(b).clamp01());
}

/// Take off a mask and the layer under it, and blend that layer over the next by the mask.
#[no_mangle]
pub extern "C" fn paint_blend() {
    let s = state();
    let mask = s.pop();
    let over = s.pop();
    let base = s.stack.last_mut().expect("a base");
    for ((a, &b), &m) in base.iter_mut().zip(&over).zip(&mask) {
        *a = a.lerp(b, m);
    }
    s.spare.extend([mask, over]);
}

/// Take off the layer under the top one.
#[no_mangle]
pub extern "C" fn paint_drop_under() {
    let s = state();
    let top = s.pop();
    let under = s.pop();
    s.spare.push(under);
    s.stack.push(top);
}

/// The top layer as 8-bit RGBA, opaque: `size * size * 4` bytes, good until the next call.
#[no_mangle]
pub extern "C" fn paint_finish() -> *const u8 {
    let s = state();
    let top = s.pop();
    s.out.clear();
    s.out.extend(top.iter().map(|p| p.to_rgba()));
    s.spare.push(top);
    s.out.as_ptr().cast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_a_texel_the_next_one_and_the_way_between() {
        let place = |v: f64, n: usize| {
            let (a, b, part) = between(fraction(v), n);
            (a, b, part.to_array()[0])
        };
        assert_eq!(place(0.0, 4), (0, 1, 0.0));
        assert_eq!(place(0.375, 4), (1, 2, 0.5));
        assert_eq!(place(-0.125, 4), (3, 0, 0.5), "before the edge is the far side");
        assert_eq!(place(7.25, 3), (0, 1, 0.75), "whole turns fall away");
    }
}
