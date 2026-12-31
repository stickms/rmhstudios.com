//! The canvas's sixteen colours (`CANVAS_PALETTE`, `lib/canvas/shared.ts`). A pixel is its place in them.

pub const PALETTE: [&str; 16] = [
    "#ffffff", "#e4e4e4", "#888888", "#222222", "#ffa7d1", "#e50000", "#e59500", "#a06a42", "#e5d900", "#94e044",
    "#02be01", "#00d3dd", "#0083c7", "#0000ea", "#cf6ee4", "#820080",
];

/// The board's bytes as the pixels of a picture: red, green, blue and full.
pub fn rgba(state: &[u8], pixels: usize) -> Vec<u8> {
    let colours: [[u8; 4]; 16] = std::array::from_fn(|i| {
        let n = u32::from_str_radix(&PALETTE[i][1..], 16).unwrap_or(0xff_ffff);
        [(n >> 16) as u8, (n >> 8) as u8, n as u8, 255]
    });
    (0..pixels).flat_map(|i| colours[usize::from(state.get(i).copied().unwrap_or(0)).min(15)]).collect()
}
