//! Photo mode (`components/games/PhotoMode.tsx`, `lib/game/photo-mode.ts`): the run stands still, the camera is moved
//! by sliders and one picture is taken.

use kit::js::short;
use kit::{Html, act, html, use_t};

use super::Msg;
use super::screens::icon;

/// Offsets on the chase camera: degrees, and metres.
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

/// `(least, most, step)` of each slider, in the order of the fields.
const LIMITS: [(f64, f64, f64); 6] = [
    (-180.0, 180.0, 1.0),
    (-45.0, 45.0, 1.0),
    (-30.0, 30.0, 1.0),
    (25.0, 100.0, 1.0),
    (0.0, 3.0, 0.05),
    (0.0, 4.0, 0.05),
];

/// The CSS filter baked into a capture.
pub const LOOKS: [&str; 4] = [
    "none",
    "grayscale(1) contrast(1.25)",
    "sepia(0.35) saturate(1.2) brightness(1.05)",
    "saturate(1.6) contrast(1.1)",
];

/// A picture taken.
#[derive(Clone, Debug, Default)]
pub struct Shot {
    /// The address of the blob.
    pub url: String,
    pub name: String,
    /// The browser can hand the file to another app.
    pub can_share: bool,
}

#[derive(Default)]
pub struct Photo {
    pub camera: Camera,
    pub look: usize,
    pub busy: bool,
    pub shot: Option<Shot>,
}

impl Photo {
    fn field(&mut self, at: u8) -> Option<&mut f64> {
        let camera = &mut self.camera;
        [&mut camera.yaw, &mut camera.pitch, &mut camera.roll, &mut camera.fov, &mut camera.rise, &mut camera.back]
            .into_iter()
            .nth(usize::from(at))
    }

    /// True when a picture is wanted.
    pub(super) fn update(&mut self, msg: &Msg) -> bool {
        match msg {
            Msg::PhotoReset => self.camera = Camera::default(),
            Msg::PhotoCam(at, value) => {
                let limit = LIMITS.get(usize::from(*at));
                if let (Some(value), Some(&(least, most, _))) = (kit::json::read::<f64>(value), limit)
                    && let Some(field) = self.field(*at)
                {
                    *field = value.clamp(least, most);
                }
            }
            Msg::PhotoLook(look) => self.look = usize::from(*look).min(LOOKS.len() - 1),
            Msg::PhotoTake if !self.busy => {
                self.busy = true;
                return true;
            }
            Msg::PhotoAgain => self.shot = None,
            _ => {}
        }
        false
    }

    pub(super) fn panel(&self) -> Html {
        let t = use_t("c-game");
        let c = self.camera;
        let sliders = [
            (t.s("photo-yaw", "Turn"), c.yaw),
            (t.s("photo-pitch", "Tilt up/down"), c.pitch),
            (t.s("photo-roll", "Roll"), c.roll),
            (t.s("photo-fov", "Zoom (FOV)"), c.fov),
            (t.s("photo-rise", "Height"), c.rise),
            (t.s("photo-back", "Pull back"), c.back),
        ];
        let looks = [
            t.s("photo-look-none", "Natural"),
            t.s("photo-look-noir", "Noir"),
            t.s("photo-look-warm", "Warm"),
            t.s("photo-look-vivid", "Vivid"),
        ];
        let title = t.s("photo-mode", "Photo mode");
        let small = "hit-slop flex size-9 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle pointer-coarse:size-11";
        html! {
            div class="surface-overlay pointer-events-auto absolute bottom-[calc(var(--safe-bottom,0px)+0.75rem)] left-1/2 z-50 w-[min(94vw,26rem)] -translate-x-1/2 space-y-3 rounded-site p-5"
                data-key="photo" role="dialog" aria-label=(title) {
                div class="flex items-center justify-between" {
                    p class="flex items-center gap-2 text-sm font-semibold text-site-text" {
                        (icon("Camera", "h-4 w-4")) (title)
                    }
                    div class="flex items-center gap-1" {
                        button type="button" class=(small) aria-label=(t.s("photo-reset", "Reset camera"))
                            data-do=(act(&Msg::PhotoReset)) { (icon("RotateCcw", "h-4 w-4")) }
                        button type="button" class=(small) aria-label=(t.s("photo-exit", "Leave photo mode"))
                            data-do=(act(&Msg::PhotoClose)) { (icon("X", "h-4 w-4")) }
                    }
                }
                @if let Some(shot) = &self.shot {
                    div class="space-y-2" {
                        img src=(shot.url) alt=(t.s("photo-preview", "Captured photo")) class="w-full rounded-site-sm";
                        div class="flex gap-2" {
                            a href=(shot.url) download=(shot.name)
                                class="flex h-9 flex-1 items-center justify-center gap-1.5 rounded-full bg-site-accent text-sm font-medium text-site-accent-fg transition-opacity hover:opacity-90 pointer-coarse:h-11" {
                                (icon("Download", "h-4 w-4")) (t.s("photo-download", "Download"))
                            }
                            @if shot.can_share {
                                button type="button" data-do=(act(&Msg::PhotoShare))
                                    class="inline-flex h-9 items-center justify-center gap-1 rounded-full border border-site-border bg-site-surface px-3 text-xs font-medium text-site-text pointer-coarse:h-11" {
                                    (icon("Share2", "h-4 w-4")) (t.s("photo-share", "Share"))
                                }
                            }
                            button type="button" data-do=(act(&Msg::PhotoAgain))
                                class="flex h-9 items-center justify-center rounded-full px-3 text-sm text-site-text-muted transition-colors hover:bg-site-surface-hover hover:text-site-text pointer-coarse:h-11" {
                                (t.s("photo-again", "Again"))
                            }
                        }
                    }
                } @else {
                    div class="grid grid-cols-2 gap-x-4 gap-y-2" {
                        @for (at, ((label, value), (least, most, step))) in sliders.into_iter().zip(LIMITS).enumerate() {
                            label class="space-y-1 text-xs text-site-text-muted" {
                                span { (label) }
                                input type="range" class="block h-6 w-full accent-(--site-accent) pointer-coarse:h-11"
                                    min=(short(least)) max=(short(most)) step=(short(step)) value=(short(value))
                                    aria-label=(label) data-input=(act(&Msg::PhotoCam(at as u8, "$value".into())));
                            }
                        }
                    }
                    div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label=(t.s("photo-look", "Look")) {
                        @for (i, label) in looks.into_iter().enumerate() {
                            button type="button" role="radio" aria-checked=(if self.look == i { "true" } else { "false" })
                                data-do=(act(&Msg::PhotoLook(i as u8)))
                                class=(if self.look == i {
                                    "rounded-full bg-site-accent px-3 py-1 text-xs font-medium text-site-accent-fg pointer-coarse:min-h-11"
                                } else {
                                    "rounded-full border border-site-border px-3 py-1 text-xs text-site-text-muted transition-colors hover:text-site-text pointer-coarse:min-h-11"
                                }) {
                                (label)
                            }
                        }
                    }
                    button type="button" data-do=(act(&Msg::PhotoTake)) disabled[self.busy]
                        class="flex min-h-11 w-full items-center justify-center gap-2 rounded-site-sm px-3 text-sm text-site-text hover:bg-site-surface-hover" {
                        (icon("Camera", "h-4 w-4")) (t.s("photo-capture", "Take photo"))
                    }
                }
            }
        }
    }
}
