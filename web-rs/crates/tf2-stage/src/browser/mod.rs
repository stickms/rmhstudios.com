//! A stage on a canvas: loads, draws and listens.

mod cards;
mod hands;
mod viewers;

use gl::{Id, Quality, Renderer, Texture};
use kit::browser::{Canvas, now};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl};

use crate::world::{Event, World};
use crate::{Press, Stage};
use cards::Cards;
use hands::{Did, Hands};
pub use viewers::show;

/// Pixels drawn for one of CSS, at most.
const SHARPEST: f64 = 1.5;
const QUALITY: Quality =
    Quality { scale: SHARPEST, samples: 4, shadows: false, shadow_size: 0, post: false, density: 1.0 };

/// Holds one canvas as long as it lives. When it is dropped the graphics card has all of it back, so the canvas goes
/// with it: another viewer needs another canvas.
pub struct Viewer {
    canvas: HtmlCanvasElement,
    world: World,
    renderer: Renderer,
    cards: Cards,
    hands: Hands,
    last: Option<f64>,
    size: (u32, u32),
    /// How far everything is, and how it looks: for effects that fade into it, or bend it.
    behind: [Option<Id<Texture>>; 2],
    /// None before the first picture.
    drew: Option<bool>,
    missing: bool,
}

/// Whether this browser has WebGL 2 at all, to know before there is a canvas.
pub fn supported() -> bool {
    let canvas = kit::browser::document().create_element("canvas").ok().map(JsCast::unchecked_into);
    let gl = canvas.and_then(|canvas: HtmlCanvasElement| canvas.get_context("webgl2").ok()?);
    gl.map(JsCast::unchecked_into).inspect(lose).is_some()
}

/// Gives a context back at once. A browser has few of them, and would take one from another canvas.
fn lose(gl: &Gl) {
    if let Ok(Some(card)) = gl.get_extension("WEBGL_lose_context") {
        let end = js_sys::Reflect::get(&card, &"loseContext".into()).ok().and_then(|end| end.dyn_into().ok());
        let _ = end.and_then(|end: js_sys::Function| end.call0(&card).ok());
    }
}

impl Viewer {
    /// The page gives the canvas its size, a name, and, unless the stage is bare, `tabindex="0"` for the keys and
    /// `touch-action: none`, or a finger scrolls the page and does not turn the model.
    pub fn new(canvas: HtmlCanvasElement) -> Self {
        Self {
            hands: Hands::new(&canvas),
            canvas,
            world: World::new(now),
            renderer: Renderer::new(QUALITY),
            cards: Cards::default(),
            last: None,
            size: (0, 0),
            behind: [None; 2],
            drew: None,
            missing: false,
        }
    }

    pub fn set(&mut self, stage: &Stage) {
        self.hands.bare.set(stage.bare);
        self.world.set(stage);
    }

    pub fn reset_view(&mut self) {
        self.world.reset_view();
    }

    /// What happened since it was last asked.
    pub fn events(&mut self) -> Vec<Event> {
        self.world.events()
    }

    /// Draws, if there is anything new to see. `at` is the page's clock in milliseconds. Gives whether it wants to be
    /// asked again in the next frame. After false it does only once it was told something, touched or resized: a page
    /// that asks at every frame anyway loses little by it.
    pub fn draw(&mut self, at: f64, still: bool) -> bool {
        if self.missing {
            return false;
        }
        for did in self.hands.done() {
            match did {
                Did::Press(press) => self.world.orbit.iter_mut().for_each(|orbit| orbit.press(press)),
                Did::Key(key) if key == "0" || key == "Home" => self.world.reset_view(),
                Did::Key(key) => self.world.orbit.iter_mut().for_each(|orbit| _ = orbit.key(&key)),
            }
        }
        self.world.set_still(still);
        let Some(on) = Canvas::of(self.canvas.clone(), SHARPEST).filter(|_| self.is_in_sight()) else {
            // It goes on where it was, and not where it would be by now.
            self.last = None;
            return true;
        };
        if self.size != (self.canvas.width(), self.canvas.height()) {
            self.size = (self.canvas.width(), self.canvas.height());
            self.world.resize(on.width as f32, on.height as f32);
        }
        let dt = self.last.replace(at).map_or(0.0, |last| (at - last) / 1000.0);
        self.world.step(dt as f32);
        for (url, bytes) in self.world.undecoded() {
            self.hands.decode(url, bytes);
        }
        for (url, picture) in self.hands.decoded() {
            self.world.decoded(&url, picture);
        }
        if !self.world.is_moving() && !self.cards.waits && self.drew == Some(true) {
            return false;
        }
        self.picture(&on);
        true
    }

    fn picture(&mut self, on: &Canvas) {
        let frame = self.world.frame(None, false);
        if let Some(pantry) = self.world.pantry()
            && self.renderer.prepare(on, &mut self.world.scene, &frame, pantry) == 0
            && !self.renderer.missing()
            && self.drew != Some(false)
        {
            self.world.pictures_came();
        }
        let gl: Option<Gl> = on.gl(&[]).map(JsCast::unchecked_into).filter(|gl: &Gl| !gl.is_context_lost());
        let needs = self.world.effects_shown().fold([false; 2], |all, effect| {
            let one = effect.needs();
            [all[0] || one[0], all[1] || one[1]]
        });
        let mut behind = [None, None];
        for (which, needed) in needs.into_iter().enumerate() {
            let scene = &mut self.world.scene;
            let (width, height) = self.size;
            let fits = |id: &Id<Texture>| {
                scene.get_texture(*id).is_some_and(|texture| match texture.source {
                    gl::texture::Source::Target { width: w, height: h } => (w, h) == (width, height),
                    _ => false,
                })
            };
            if !needed || !self.behind[which].as_ref().is_some_and(fits) {
                if let Some(old) = self.behind[which].take() {
                    scene.drop_texture(old);
                }
                if !needed {
                    continue;
                }
                self.behind[which] = Some(scene.texture(Texture::target(width, height)));
            }
            let frame = self.world.frame(self.behind[which], which == 0);
            if self.renderer.draw(on, &mut self.world.scene, &frame) {
                behind[which] = gl.as_ref().and_then(drawn_into);
            }
        }
        let frame = self.world.frame(None, false);
        let there = self.renderer.draw(on, &mut self.world.scene, &frame);
        if self.renderer.missing() {
            self.missing = true;
            self.world.tell(Event::NoWebGl);
            return;
        }
        if there {
            if let Some(gl) = &gl {
                let camera = frame.views[0].camera;
                self.cards.draw(gl, self.world.effects_shown(), &camera, self.size, &behind);
            }
            self.world.drawn();
        }
        match (self.drew.replace(there), there) {
            (None | Some(true), false) => {
                self.cards.forget();
                self.world.lost();
                self.world.tell(Event::Lost);
            }
            (Some(false), true) => self.world.tell(Event::Back),
            _ => {}
        }
    }

    /// Files or pictures of an unusual effect are still on their way.
    pub fn awaits_effects(&self) -> bool {
        self.cards.waits || self.world.awaits_effects()
    }

    fn is_in_sight(&self) -> bool {
        let at = self.canvas.get_bounding_client_rect();
        let high = kit::browser::window().inner_height().ok().and_then(|high| high.as_f64()).unwrap_or(f64::MAX);
        at.bottom() > 0.0 && at.top() < high
    }

    /// Turns, shifts or zooms it, for buttons of the page.
    pub fn press(&mut self, press: Press) {
        self.world.orbit.iter_mut().for_each(|orbit| orbit.press(press));
    }
}

/// The texture the renderer has just drawn into. It keeps its own to itself, but the context says which it is.
fn drawn_into(gl: &Gl) -> Option<web_sys::WebGlTexture> {
    let of = |what| gl.get_framebuffer_attachment_parameter(Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, what).ok();
    gl.get_parameter(Gl::FRAMEBUFFER_BINDING).ok().filter(JsValue::is_object)?;
    of(Gl::FRAMEBUFFER_ATTACHMENT_OBJECT_NAME)?.dyn_into().ok()
}

impl Drop for Viewer {
    fn drop(&mut self) {
        // Asked without a canvas of its own it would make one, so only where there was a picture.
        if self.drew.is_some()
            && let Ok(Some(gl)) = self.canvas.get_context("webgl2")
        {
            lose(gl.unchecked_ref());
        }
    }
}
