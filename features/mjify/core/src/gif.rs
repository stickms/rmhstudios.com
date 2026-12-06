//! GIF export (design 7.6): a private sim in the 400-unit space, one palette trained on the seed colors, and
//! nearest-seed frames, with the reference's size guard and stop rule.

use color_quant::NeuQuant;
use gif::{Encoder, Frame, Repeat};

use crate::consts::*;
use crate::raster::Rasterizer;
use crate::sim::Sim;

const FRAME_PIXELS: usize = GIF_SIZE * GIF_SIZE;

pub struct GifExport {
    sim: Sim,
    raster: Rasterizer,
    /// Palette index of each seed (source cell).
    seed_index: Vec<u8>,
    encoder: Option<Encoder<Vec<u8>>>,
    nearest: Vec<u32>,
    frame: Vec<u8>,
    /// Frames attempted; a frame refused for size still counts.
    frames: u32,
    /// A frame did not fit; every later one would not either.
    refused: bool,
    finished: bool,
    bytes: Vec<u8>,
}

impl GifExport {
    /// `src_rgb`: n*n*3. `assignments`: n*n (target cell -> source cell). Trains the palette, writes the header and
    /// runs the warm-up steps. `None` only when the encoder refuses its header.
    pub fn new(n: usize, src_rgb: &[u8], assignments: &[u32], reverse: bool) -> Option<Self> {
        let mut sim = Sim::new(n, GIF_SIZE as f32);
        sim.set_assignments(assignments);
        sim.set_dst_force(APP_DST_FORCE);
        sim.prepare_play(reverse);
        sim.step(GIF_WARMUP_STEPS);

        let rgba: Vec<u8> = src_rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
        let quant = NeuQuant::new(GIF_PALETTE_SAMPLEFAC, GIF_PALETTE_COLORS, &rgba);
        let seed_index = rgba.chunks_exact(4).map(|c| quant.index_of(c) as u8).collect();
        let mut encoder = Encoder::new(Vec::new(), GIF_SIZE as u16, GIF_SIZE as u16, &quant.color_map_rgb()).ok()?;
        encoder.set_repeat(Repeat::Infinite).ok()?;
        Some(Self {
            sim,
            raster: Rasterizer::new(n, GIF_SIZE as f32),
            seed_index,
            encoder: Some(encoder),
            nearest: vec![0; FRAME_PIXELS],
            frame: vec![0; FRAME_PIXELS],
            frames: 0,
            refused: false,
            finished: false,
            bytes: Vec::new(),
        })
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Advance, rasterize and encode up to `frames` frames. Returns whether the file is complete.
    pub fn step(&mut self, frames: u32) -> bool {
        for _ in 0..frames {
            if self.finished {
                break;
            }
            self.one_frame();
        }
        self.finished
    }

    fn one_frame(&mut self) {
        let Some(encoder) = self.encoder.as_mut() else { return };
        // The reference's guard adds the raw frame size, not the encoded one.
        if encoder.get_ref().len() + FRAME_PIXELS + GIF_FRAME_SLACK > GIF_MAX_BYTES {
            self.refused = true;
        }
        if !self.refused {
            self.raster.build(self.sim.positions());
            self.raster.nearest(GIF_SIZE, &mut self.nearest);
            for (px, &seed) in self.frame.iter_mut().zip(&self.nearest) {
                *px = self.seed_index[seed as usize];
            }
            let mut frame = Frame::from_indexed_pixels(GIF_SIZE as u16, GIF_SIZE as u16, &self.frame[..], None);
            frame.delay = GIF_DELAY_CS;
            if encoder.write_frame(&frame).is_err() {
                self.refused = true;
            } else {
                self.sim.step(GIF_STEPS_PER_FRAME);
            }
        }
        self.frames += 1;
        if self.frames >= GIF_MAX_FRAMES || (self.frames >= GIF_MIN_FRAMES && self.refused) {
            // Writes into a Vec cannot fail, so the trailer always lands.
            self.bytes = self.encoder.take().and_then(|e| e.into_inner().ok()).unwrap_or_default();
            self.finished = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::fixtures::rgb;

    fn export(n: usize, reverse: bool) -> GifExport {
        let assign: Vec<u32> = (0..(n * n) as u32).rev().collect();
        GifExport::new(n, &rgb(n, 1), &assign, reverse).expect("encoder")
    }

    #[test]
    fn a_16x16_gif_is_well_formed_with_140_frames() {
        let mut g = export(16, false);
        let mut calls = 0;
        while !g.step(4) {
            calls += 1;
            assert!(calls < 100);
        }
        let b = g.bytes();
        assert_eq!(&b[..6], b"GIF89a");
        assert_eq!((u16::from_le_bytes([b[6], b[7]]), u16::from_le_bytes([b[8], b[9]])), (400, 400));
        assert_eq!(*b.last().unwrap(), 0x3B);
        assert_eq!(g.frames(), 140);

        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::Indexed);
        let mut dec = opts.read_info(b).expect("decodes");
        assert_eq!(dec.global_palette().map(|p| p.len()), Some(256 * 3));
        let mut count = 0;
        while let Some(frame) = dec.read_next_frame().expect("frame") {
            assert_eq!((frame.width, frame.height, frame.delay), (400, 400, 8));
            count += 1;
        }
        assert_eq!(count, 140);
    }

    #[test]
    fn step_budget_is_respected_and_finished_is_sticky() {
        let mut g = export(16, true);
        assert!(!g.step(4));
        assert_eq!(g.frames(), 4);
        while !g.step(50) {}
        assert!(g.step(10));
        assert_eq!(g.frames(), 140);
    }

    #[test]
    fn frames_that_do_not_fit_stop_the_file_at_the_minimum() {
        let mut g = export(16, false);
        g.step(3);
        // Pretend the file is already at the cap: every frame from here on is refused.
        g.encoder.as_mut().unwrap().get_mut().extend(std::iter::repeat_n(0u8, GIF_MAX_BYTES));
        while !g.step(10) {}
        assert_eq!(g.frames(), GIF_MIN_FRAMES);
        assert_eq!(*g.bytes().last().unwrap(), 0x3B);
    }

    #[test]
    fn the_sim_in_the_gif_moves() {
        let mut g = export(16, false);
        let before = g.sim.positions().to_vec();
        g.step(2);
        assert_ne!(before, g.sim.positions());
    }
}
