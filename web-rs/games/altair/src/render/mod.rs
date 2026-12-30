//! Drawing: `engine/renderer.ts`, `webgl/`, `sprites/`, `TileGenerator.renderTiles`/`renderProps`, the menu's
//! corridor and `SpriteIcon`.
//!
//! # For the screens
//!
//! Keep one [`Scene`] in the game's struct (`Scene::default()`; it exists in tests too, and draws only in the
//! browser). `const CANVAS: bool = true`, and in `Game::draw`:
//!
//! ```ignore
//! // A run, solo or co-op. Solo passes `&[]`; co-op passes `&view.world` and `&view.markers`.
//! self.scene.draw_game(canvas, &world, &tile_gen, &[]);
//! // The main menu (and whatever else shows the corridor). `pointer` is `cx.hands.at`, kept in `frame`, or None.
//! self.scene.draw_menu_backdrop(canvas, pointer);
//! ```
//!
//! The markup: [`game_canvas`] for a run, [`backdrop`] for the corridor. Use them, or give the two canvases
//! different `data-key`s as they do: one element cannot be both WebGL and 2D. There is only ever one
//! `canvas[data-canvas]` on the page. The corridor moves by itself: `moving()` is true while it shows.
//!
//! - There is no overlay canvas: text, the minimap (held `tab` in `world.input_state.keys`) and the boss arrow
//!   are drawn on the same canvas. The screens add no element for them.
//! - **The viewport** is not the canvas's size. It is [`view_size`] of the window ([`window_size`]) and the zoom
//!   setting: the screens write it to `world.camera.width`/`height` (and `run.set_viewport`), before the tiles
//!   are updated and whenever the window or the zoom changes. What the camera holds is stretched over the canvas.
//! - Interpolation is the caller's: apply it, draw, restore.
//! - [`Scene::reset`] when another run or match begins. [`Scene::lost`]: the WebGL context is gone.
//! - **Sprites**: [`loading`] starts the pictures and says how many have arrived or failed, `(settled, total)`;
//!   the run starts when they are equal (after 20 s they are, whatever happened). One that is missing is drawn
//!   as shapes.
//! - **Icons** in markup (HUD, level-up, class choice): [`sprite_icon`], with `data::SPRITES.weapon_icons`,
//!   `passive_icons`, `catalyst_icons`, or [`class_sheet`] and frame 0.

pub mod batch;
pub mod corridor;
#[cfg(target_arch = "wasm32")]
mod gpu;
pub mod world;

use kit::{Html, html};

/// The pictures of the main menu's corridor as markup (`MenuBackdrop.tsx`). Place it first in the screen.
pub fn backdrop() -> Html {
    html! {
        div.altair-corridor aria-hidden="true" {
            canvas.altair-corridor__canvas data-canvas data-ready="true" data-key="corridor" {}
        }
    }
}

/// The canvas of a run (`GameScreen.tsx`).
pub fn game_canvas() -> Html {
    html! {
        canvas.block data-canvas data-key="playfield" data-jelly-zone="playfield"
            style="width:100vw;height:100dvh;image-rendering:pixelated" {}
    }
}

/// `resizeCanvas`: the world's pixels a window of this many CSS pixels shows, `(width, height)`.
pub fn view_size(css_width: f64, css_height: f64, zoom_tiles: f64) -> (f64, f64) {
    let (w, h) = (css_width.max(1.0), css_height.max(1.0));
    let scale = (64.0 * zoom_tiles * 2.0 / w.min(h)).max(1.0);
    ((w * scale).round().max(1.0), (h * scale).round().max(1.0))
}

/// The window in CSS pixels. 1280 by 720 in a test.
pub fn window_size() -> (f64, f64) {
    #[cfg(target_arch = "wasm32")]
    return gpu::window_size();
    #[cfg(not(target_arch = "wasm32"))]
    (1280.0, 720.0)
}

/// Starts loading every sprite sheet, and says how many have settled of how many.
pub fn loading() -> (usize, usize) {
    #[cfg(target_arch = "wasm32")]
    return gpu::loading();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let total = crate::engine::data::SPRITES.sheets.len();
        (total, total)
    }
}

/// The character sheet of a class (`ClassSelectScreen.tsx` shows its frame 0).
pub fn class_sheet(class_id: &str) -> String {
    format!("/sprites/altair/characters/{}.png", class_id.replace('_', "-"))
}

/// `SpriteIcon.tsx` as markup: one 16 px frame of a sheet, `size` CSS pixels square. An icon sheet is one row; a
/// character sheet is four frames wide.
pub fn sprite_icon(src: &str, frame: u32, size: u32, class: &str) -> Html {
    let (col, row, wide) = if src.contains("/icons/") {
        (frame, 0, "auto".to_owned())
    } else {
        (frame % 4, frame / 4, format!("{}px", 4 * size))
    };
    let tall = if src.contains("/icons/") { format!("{size}px") } else { "auto".to_owned() };
    let style = format!(
        "display:inline-block;width:{size}px;height:{size}px;image-rendering:pixelated;background:url({src}) -{}px -{}px / {wide} {tall} no-repeat",
        col * size,
        row * size,
    );
    html! { span class=(class) style=(style) aria-hidden="true" {} }
}

/// What is kept between frames: where the smoothed player was drawn, and the GPU's things.
#[derive(Default)]
pub struct Scene {
    state: world::State,
    #[cfg(target_arch = "wasm32")]
    gpu: gpu::Gpu,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets the last run.
    pub fn reset(&mut self) {
        self.state = world::State::default();
    }

    /// The browser took the WebGL context away (`webglcontextlost`).
    pub fn lost(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        return self.gpu.lost();
        #[cfg(not(target_arch = "wasm32"))]
        false
    }
}
