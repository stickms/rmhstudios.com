//! Photo mode (`components/games/PhotoMode.tsx`, `lib/game/photo-mode.ts`): the run is paused, the camera is the
//! reader's, and one picture is taken of the road at up to twice the screen's pixels, with a look baked in.

use kit::js::short;
use kit::{Cx, Html, act, html, use_t};

use super::view::svg;
use super::{Driftway, Msg as Game, device};
use crate::engine::constants::ICONS;
use crate::engine::game::Phase;

/// `PhotoCamera`: degrees, but for `rise` and `back`, which are metres from the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub fov: f64,
    pub rise: f64,
    pub back: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: 0.0, roll: 0.0, fov: 62.0, rise: 0.0, back: 0.0 }
    }
}

/// The sliders in order: key, English, lowest, highest, step.
const CONTROLS: [(&str, &str, f64, f64, &str); 6] = [
    ("photo-yaw", "Turn", -180.0, 180.0, "1"),
    ("photo-pitch", "Tilt up/down", -45.0, 45.0, "1"),
    ("photo-roll", "Roll", -30.0, 30.0, "1"),
    ("photo-fov", "Zoom (FOV)", 25.0, 100.0, "1"),
    ("photo-rise", "Height", 0.0, 3.0, "0.05"),
    ("photo-back", "Pull back", 0.0, 4.0, "0.05"),
];

/// `PHOTO_LOOKS`: key, English, CSS filter.
const LOOKS: [(&str, &str, &str); 4] = [
    ("photo-look-none", "Natural", "none"),
    ("photo-look-noir", "Noir", "grayscale(1) contrast(1.25)"),
    ("photo-look-warm", "Warm", "sepia(0.35) saturate(1.2) brightness(1.05)"),
    ("photo-look-vivid", "Vivid", "saturate(1.6) contrast(1.1)"),
];

impl Camera {
    fn value(&mut self, at: usize) -> &mut f64 {
        match at {
            0 => &mut self.yaw,
            1 => &mut self.pitch,
            2 => &mut self.roll,
            3 => &mut self.fov,
            4 => &mut self.rise,
            _ => &mut self.back,
        }
    }
}

#[derive(Default)]
pub struct Photo {
    pub camera: Camera,
    pub look: usize,
    /// The picture taken: its address, its file name and whether the browser can share it.
    pub shot: Option<device::Shot>,
    /// Asked for: the CSS filter the next frame is taken with.
    pub wanted: Option<&'static str>,
    pub busy: bool,
    /// Counts the resets, so that the sliders are made anew.
    resets: u32,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub enum Msg {
    Open,
    Close,
    Reset,
    Set { key: usize, value: String },
    Look(usize),
    Take,
    Again,
    Share,
}

impl Driftway {
    /// `openPhotoMode`: alone, with one eye, during a run.
    pub(super) fn can_photograph(&self) -> bool {
        self.driving()
            && !self.engine.is_multiplayer
            && !self.stereo()
            && matches!(self.engine.state, Phase::Playing | Phase::Paused)
    }

    pub(super) fn close_photo(&mut self) {
        if self.photo.take().is_some() {
            device::drop_shot();
        }
    }

    pub(super) fn photo_msg(&mut self, msg: Msg, _cx: &mut Cx<Game>) {
        if let Msg::Open = msg {
            if self.photo.is_none() && self.can_photograph() {
                self.engine.pause();
                self.release();
                self.photo = Some(Photo::default());
            }
            return;
        }
        if let Msg::Close = msg {
            self.close_photo();
            return;
        }
        let Some(photo) = &mut self.photo else { return };
        match msg {
            Msg::Reset => {
                photo.camera = Camera::default();
                photo.resets += 1;
            }
            Msg::Set { key, value } => {
                if let (Some(control), Ok(value)) = (CONTROLS.get(key), value.parse::<f64>())
                    && value.is_finite()
                {
                    *photo.camera.value(key) = value.clamp(control.2, control.3);
                }
            }
            Msg::Look(look) => photo.look = look.min(LOOKS.len() - 1),
            Msg::Take => {
                photo.busy = true;
                photo.wanted = Some(LOOKS[photo.look].2);
            }
            Msg::Again => {
                photo.shot = None;
                device::drop_shot();
            }
            Msg::Share => device::share_shot("Neon Driftway"),
            Msg::Open | Msg::Close => {}
        }
    }

    /// The picture, once the browser has written it.
    pub(super) fn collect_shot(&mut self) {
        let Some(photo) = self.photo.as_mut().filter(|p| p.busy) else { return };
        if let Some(shot) = device::shot() {
            photo.busy = false;
            photo.shot = shot;
        }
    }
}

const ICON_BUTTON: &str =
    "inline-flex min-h-11 min-w-11 items-center justify-center rounded-full text-site-text hover:bg-site-surface-hover";

pub fn panel(game: &Driftway) -> Html {
    let Some(photo) = &game.photo else { return html! {} };
    let t = use_t("c-game");
    let press = |msg: Msg| act(&Game::Photo(msg));
    let mut camera = photo.camera;
    html! {
        div data-key="photo" class="surface-overlay pointer-events-auto absolute bottom-[calc(var(--safe-bottom,0px)+0.75rem)] left-1/2 z-50 max-h-[92dvh] w-[min(94vw,26rem)] -translate-x-1/2 space-y-3 overflow-y-auto rounded-site p-5" role="dialog" aria-label=(t.s("photo-mode", "Photo mode")) {
            div class="flex items-center justify-between" {
                p class="flex items-center gap-2 text-sm font-semibold text-site-text" {
                    (svg(&ICONS.camera, "h-4 w-4")) (t.s("photo-mode", "Photo mode"))
                }
                div class="flex items-center gap-1" {
                    button type="button" data-do=(press(Msg::Reset)) class=(ICON_BUTTON) aria-label=(t.s("photo-reset", "Reset camera")) { (svg(&ICONS.rotate, "h-4 w-4")) }
                    button type="button" data-do=(press(Msg::Close)) class=(ICON_BUTTON) aria-label=(t.s("photo-exit", "Leave photo mode")) { (svg(&ICONS.x, "h-4 w-4")) }
                }
            }
            @if let Some(shot) = &photo.shot {
                div class="space-y-2" {
                    img src=(shot.url) alt=(t.s("photo-preview", "Captured photo")) class="max-h-[50dvh] w-full rounded-site-sm object-contain";
                    div class="flex gap-2" {
                        a href=(shot.url) download=(shot.name) class="flex min-h-11 flex-1 items-center justify-center gap-1.5 rounded-full bg-site-accent text-sm font-medium text-site-accent-fg hover:opacity-90" {
                            (svg(&ICONS.download, "h-4 w-4")) (t.s("photo-download", "Download"))
                        }
                        @if shot.shares {
                            button type="button" data-do=(press(Msg::Share)) class="flex min-h-11 items-center gap-1.5 rounded-full border border-site-border px-3 text-sm text-site-text" {
                                (svg(&ICONS.share, "h-4 w-4")) (t.s("photo-share", "Share"))
                            }
                        }
                        button type="button" data-do=(press(Msg::Again)) class="flex min-h-11 items-center justify-center rounded-full px-3 text-sm text-site-text-muted hover:bg-site-surface-hover hover:text-site-text" { (t.s("photo-again", "Again")) }
                    }
                }
            } @else {
                div class="grid grid-cols-2 gap-x-4 gap-y-2" {
                    @for (at, (key, english, min, max, step)) in CONTROLS.iter().enumerate() {
                        label data-key={ (key) "-" (photo.resets) } class="space-y-1 text-xs text-site-text-muted" {
                            span { (t.s(key, english)) }
                            input type="range" class="ndw-range" min=(short(*min)) max=(short(*max)) step=(step) value=(short(*camera.value(at)))
                                data-input=(act(&Game::Photo(Msg::Set { key: at, value: "$value".into() })));
                        }
                    }
                }
                div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label=(t.s("photo-look", "Look")) {
                    @for (at, (key, english, _)) in LOOKS.iter().enumerate() {
                        button type="button" role="radio" aria-checked=(if photo.look == at { "true" } else { "false" }) data-do=(press(Msg::Look(at)))
                            class={ "min-h-11 rounded-full px-3 py-1 text-xs " (if photo.look == at { "bg-site-accent font-medium text-site-accent-fg" } else { "border border-site-border text-site-text-muted hover:text-site-text" }) } {
                            (t.s(key, english))
                        }
                    }
                }
                button type="button" data-do=(press(Msg::Take)) disabled[photo.busy] class="flex min-h-11 w-full items-center justify-center gap-2 py-2 text-site-text hover:bg-site-bg-subtle disabled:opacity-50" {
                    (svg(&ICONS.camera, "h-4 w-4")) (t.s("photo-capture", "Take photo"))
                }
            }
        }
    }
}
