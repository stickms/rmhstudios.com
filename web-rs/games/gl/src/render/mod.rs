//! WebGL 2. What the graphics card has is made from the scene, and made again when the card forgets it.

use kit::browser::Canvas;

use crate::pool::Id;
use crate::quality::Quality;
use crate::scene::{Node, Scene};
use crate::view::Frame;

/// Of the last picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub draws: u32,
    pub triangles: u32,
    /// Pictures still on their way.
    pub waiting: u32,
}

/// Draws a scene on the game's canvas. One for a game, kept as long as it runs.
pub struct Renderer {
    pub quality: Quality,
    stats: Stats,
}

impl Renderer {
    pub fn new(quality: Quality) -> Self {
        Self { quality, stats: Stats::default() }
    }

    /// False when nothing could be drawn: there is no WebGL 2 here ([`Renderer::missing`]), or the graphics card is
    /// away for a moment. Then the next picture draws everything anew by itself.
    pub fn draw(&mut self, _on: &Canvas, _scene: &mut Scene, _frame: &Frame) -> bool {
        false
    }

    /// Builds the shaders and sends the geometry and pictures of what is under `root`, so that the first picture does
    /// not wait. Gives how many pictures are still on their way: 0 when all is there.
    pub fn prepare(&mut self, _on: &Canvas, _scene: &mut Scene, _frame: &Frame, _root: Id<Node>) -> u32 {
        0
    }

    /// The browser has no WebGL 2: the game shows its words for that.
    pub fn missing(&self) -> bool {
        false
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// What `Environment::Of` shows has changed.
    pub fn surroundings_changed(&mut self) {}
}

/// Which quality this device begins with.
pub fn probe() -> Quality {
    Quality::HIGH
}
