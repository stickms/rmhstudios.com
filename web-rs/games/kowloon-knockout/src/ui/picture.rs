//! What is drawn on the canvas, screen by screen: the match, the menu's street and duel, the chosen fighter
//! (`GameView.tsx`, `MenuBackdrop.tsx`, `FighterPreview3D.tsx`). And what is said when nothing can be drawn.

use kit::{Cx, Html, act, html, use_t};

use super::{App, Msg, NS, Screen};
use crate::scene::World;
use crate::scene::arena::{Nameplate, Tier, Watch};
use crate::scene::fighter::Shown;
use crate::scene::script::{self, Mode as Look};
use crate::scene::stage::MenuNow;

/// The pictures' own state.
#[derive(Default)]
pub struct Show {
    /// Made at the first frame: a cover and a test that looks at no picture make none.
    world: Option<Box<World>>,
    #[cfg(target_arch = "wasm32")]
    renderer: Option<gl::Renderer>,
    watch: Watch,
    /// The automatic tier, as this device can have it.
    auto: Option<Tier>,
    last: Option<f64>,
    drawn_at: f64,
    /// The canvas as it was last seen, in CSS pixels.
    size: (f64, f64),
    ratio: f64,
    portrait: bool,
    still: bool,
    mobile: bool,
    /// The menu's street has been painted at least once.
    painted: bool,
    /// The picture on the canvas is behind what the scene holds.
    due: bool,
    /// The browser has no WebGL 2.
    missing: bool,
    /// The graphics card is away.
    lost: bool,
    /// CSS pixels at the canvas's foot that the touch pad covers.
    band: f64,
    plates: Vec<Nameplate>,
}

impl Show {
    pub fn new_match(&mut self) {
        if let Some(world) = &mut self.world {
            world.arena.new_match(&mut world.scene);
        }
        self.watch.rest();
        self.plates.clear();
        self.last = None;
    }

    pub fn dance(&mut self) {
        let Some(world) = &mut self.world else { return };
        for fighter in &mut world.arena.fighters {
            fighter.dancing = !fighter.dancing;
        }
    }

    pub fn plates(&self) -> &[Nameplate] {
        &self.plates
    }

    pub fn world(&self) -> Option<&World> {
        self.world.as_deref()
    }

    fn quality(&self, app: &App) -> script::Quality {
        let setting = match app.screen {
            // The preview never switches off: it is the thing being chosen.
            Screen::Select if app.graphics.menu_fighters == "off" => "auto",
            _ => &app.graphics.menu_fighters,
        };
        let ratio = if self.ratio > 0.0 { self.ratio } else { 1.0 };
        script::menu_quality(setting, &app.graphics.preference, self.mobile, ratio)
    }

    /// (drawn, in chunky pixels) of the menu's canvas.
    pub fn menu_canvas(&self, app: &App) -> (bool, bool) {
        (self.painted && !self.missing, self.quality(app).mode == Look::Pixel)
    }

    /// The overlay over a match that cannot be seen.
    pub fn notice(&self) -> Html {
        let t = use_t(NS);
        let message = if self.lost {
            t.s("graphics-lost", "Graphics were interrupted by your device.")
        } else if self.missing {
            t.s("graphics-unavailable", "3D graphics could not start on this device.")
        } else {
            return html! {};
        };
        html! {
            div.kk-overlay role="alert" {
                div.kk-overlay__card {
                    p.kk-overlay__msg { (message) }
                    div.kk-overlay__actions {
                        @if self.missing {
                            button.kk-overlay__btn type="button" data-do=(act(&Msg::Reload)) {
                                (t.s("reload", "Reload"))
                            }
                        }
                        button.kk-overlay__btn type="button" data-do=(act(&Msg::Exit)) {
                            (t.s("back-to-menu", "Back to menu"))
                        }
                    }
                }
            }
        }
    }
}

/// Motion set to still, the window taller than wide, the screen's pixels.
#[cfg(target_arch = "wasm32")]
fn page() -> (bool, bool, f64) {
    let Some(window) = web_sys::window() else { return (false, false, 1.0) };
    let root = window.document().and_then(|document| document.document_element());
    let still = root.and_then(|root| root.get_attribute("data-jelly-motion")).as_deref() == Some("still");
    let height = window.inner_height().ok().and_then(|v| v.as_f64());
    let portrait = height >= window.inner_width().ok().and_then(|v| v.as_f64());
    (still, portrait, window.device_pixel_ratio())
}

#[cfg(not(target_arch = "wasm32"))]
fn page() -> (bool, bool, f64) {
    (false, false, 1.0)
}

impl App {
    /// Whether frames are asked for.
    pub(super) fn animates(&self) -> bool {
        let show = &self.show;
        match self.screen {
            Screen::Fight => self.session.is_some(),
            // Still: until the one picture is there.
            Screen::Menu => !show.missing && (!show.still || !show.painted || show.due),
            Screen::Select => {
                !show.missing && (!show.still || show.due || !show.world().is_some_and(|w| w.preview.ready()))
            }
            Screen::Lobby | Screen::Result => false,
        }
    }

    pub(super) fn sharp(&self) -> f64 {
        match self.screen {
            Screen::Fight => {
                if self.touch() {
                    1.5
                } else {
                    2.0
                }
            }
            Screen::Menu => self.show.quality(self).dpr.max(1.0),
            _ => {
                let quality = self.show.quality(self);
                if quality.mode == Look::Pixel { 1.0 } else { quality.dpr }
            }
        }
    }

    /// A frame: the clock of the match, and what moves on the screen.
    pub(super) fn picture(&mut self, cx: &mut Cx<Msg>) {
        let now = cx.now;
        let passed = self.show.last.map_or(1000.0 / 60.0, |last| now - last);
        self.show.last = Some(now);
        let dt = (passed / 1000.0).clamp(0.0, 0.1) as f32;
        (self.show.still, self.show.portrait, self.show.ratio) = page();
        self.show.mobile = self.touch();
        match self.screen {
            Screen::Fight => {
                // Nothing will ever paint: no match plays on behind the words.
                if !self.show.missing {
                    self.run(cx);
                }
                self.fight_picture(dt, now, passed as f32);
            }
            Screen::Menu => self.menu_picture(now),
            Screen::Select => self.preview_picture(now),
            Screen::Lobby | Screen::Result => {}
        }
    }

    fn fight_picture(&mut self, dt: f32, now: f64, passed: f32) {
        let chosen = Tier::of(&self.graphics.preference);
        let show = &mut self.show;
        let auto = *show.auto.get_or_insert_with(|| detected(show.mobile));
        if chosen.is_none() && show.watch.tick(passed) {
            show.auto = Some(auto.lower());
        }
        let tier = chosen.or(show.auto).unwrap_or_default();
        let Some(session) = &mut self.session else { return };
        let shown: Vec<Shown> = session.drawn(now).into_iter().map(Shown::of).collect();
        let events = session.take_events();
        let hitboxes = session.training().is_some_and(|room| room.show_hitbox);
        let world = show.world.get_or_insert_default();
        let World { scene, library, arena, .. } = &mut **world;
        arena.set_tier(scene, tier);
        let roster = &self.roster;
        let sources = |id: &str| roster.url(id);
        arena.step(scene, library, &sources, &shown, &events, hitboxes, dt, now, show.still);
        let (width, height) = (show.size.0, show.size.1 - show.band);
        if width > 0.0 && height > 0.0 {
            show.plates = arena.plates(scene, (width / height) as f32);
            for plate in &mut show.plates {
                (plate.x, plate.y) = (plate.x * 100.0, plate.y * 100.0 * height / show.size.1);
            }
        }
        show.due = true;
    }

    /// The menu draws at its own, slower pace.
    fn menu_picture(&mut self, now: f64) {
        let quality = self.show.quality(self);
        let show = &mut self.show;
        let fps = match quality.mode {
            Look::Off if self.graphics.preference == "low" => 15.0,
            Look::Off => 30.0,
            _ => quality.fps,
        };
        let since = now - show.drawn_at;
        if show.painted && since < 1000.0 / fps - 2.0 {
            return;
        }
        show.drawn_at = now;
        let roster = self.roster.ids();
        let size = if show.size.0 > 0.0 { show.size } else { (1280.0, 720.0) };
        let mut quality = quality;
        // Until the site has said what it holds, nobody stands on the street.
        if roster.is_empty() {
            quality.mode = Look::Off;
        }
        let menu = MenuNow { quality, size, still: show.still, roster: &roster };
        let world = show.world.get_or_insert_default();
        let World { scene, library, menu: stage, .. } = &mut **world;
        let held = &self.roster;
        let sources = |id: &str| held.url(id);
        stage.step(scene, library, &sources, &menu, (since.min(100.0) / 1000.0) as f32, now);
        show.painted = true;
        show.due = true;
    }

    fn preview_picture(&mut self, now: f64) {
        let quality = self.show.quality(self);
        let (class, chosen) = (self.class(), self.model);
        let show = &mut self.show;
        let since = now - show.drawn_at;
        if show.world().is_some_and(|w| w.preview.ready()) && since < 1000.0 / quality.fps - 2.0 {
            return;
        }
        show.drawn_at = now;
        let still = show.still;
        let world = show.world.get_or_insert_default();
        let World { scene, library, preview, .. } = &mut **world;
        let held = &self.roster;
        let sources = |id: &str| held.url(id);
        let dt = (since.min(100.0) / 1000.0) as f32;
        preview.step(scene, library, &sources, class, chosen, quality.lights, dt, now, still);
        show.due = true;
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn paint(&mut self, on: &kit::browser::Canvas) {
        let screen = self.screen;
        let band = if screen == Screen::Fight && self.show.portrait { band(&on.element) } else { 0.0 };
        let quality = self.show.quality(self);
        let show = &mut self.show;
        let resized = show.size != (on.width, on.height);
        show.size = (on.width, on.height);
        show.band = band;
        if !(show.due || on.fresh || resized) {
            return;
        }
        let Some(world) = &mut show.world else { return };
        let World { scene, arena, menu, preview, .. } = &mut **world;
        let frame = match screen {
            Screen::Fight => {
                // Upright on a touch screen the pad has the bottom band: the ring is drawn above it.
                let mut frame = arena.frame();
                if let Some(view) = frame.views.last_mut() {
                    let low = show.band as f32 / on.height.max(1.0) as f32;
                    view.part = (low > 0.0).then(|| gl::vec4(0.0, low, 1.0, 1.0 - low));
                }
                frame
            }
            Screen::Menu => menu.frame(scene, show.size, show.portrait),
            Screen::Select => preview.frame(),
            Screen::Lobby | Screen::Result => return,
        };
        let antialias = screen == Screen::Fight || quality.antialias;
        let renderer = show.renderer.get_or_insert_with(|| gl::Renderer::new(gl::Quality::HIGH));
        renderer.quality = gl::Quality {
            scale: on.scale,
            samples: if antialias { 4 } else { 0 },
            shadows: screen == Screen::Fight,
            shadow_size: arena.tier.shadow(),
            post: true,
            density: 1.0,
        };
        let drew = renderer.draw(on, scene, &frame);
        show.missing = renderer.missing();
        show.lost = !drew && !show.missing;
        show.due = !drew;
    }
}

/// How much of the canvas's foot lies under the pad.
#[cfg(target_arch = "wasm32")]
fn band(canvas: &web_sys::HtmlCanvasElement) -> f64 {
    let pad = canvas.closest(".kk-arena").ok().flatten().and_then(|arena| arena.query_selector(".kk-pad").ok()?);
    pad.map_or(0.0, |pad| (canvas.get_bounding_client_rect().bottom() - pad.get_bounding_client_rect().top()).max(0.0))
}

/// Where the automatic choice starts: a phone or a browser that draws in software gets the least.
fn detected(mobile: bool) -> Tier {
    #[cfg(target_arch = "wasm32")]
    let software = gl::Governor::for_device().quality() == gl::Quality::LOW;
    #[cfg(not(target_arch = "wasm32"))]
    let software = false;
    if mobile || software { Tier::Low } else { Tier::Medium }
}
