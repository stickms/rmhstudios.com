//! Pictures as pixels: one read from an address ([`crate::Cx::picture`]), the game's own shown on
//! `canvas data-pixels` ([`crate::Game::pixels`]), and a PNG made of them.

/// A picture read from an address.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    /// What the picture says of itself; (0, 0) when it says nothing, as an SVG with no size does.
    pub natural: (u32, u32),
    /// The size of `rgba`: `natural` (or the size asked for in its place), no side longer than asked.
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel, row after row. Empty when only the size was asked for.
    pub rgba: Vec<u8>,
}

/// What a `canvas data-pixels` shows.
pub struct Pixels<'a> {
    pub width: u32,
    pub height: u32,
    /// Another number whenever the pixels are others.
    pub version: u32,
    pub rgba: &'a [u8],
}

/// A PNG `data:` address of the pixels, as the browser writes one. None where it cannot. In a test the text is no real
/// PNG: it names the size and a sum of the pixels.
pub fn png(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    return crate::browser::pictures::png(width, height, rgba);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let sum = rgba.iter().fold(2_166_136_261_u32, |sum, &b| (sum ^ u32::from(b)).wrapping_mul(16_777_619));
        Some(format!("data:image/png;base64,{width}x{height}x{sum}"))
    }
}
