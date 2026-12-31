//! Personalization (`PersonalizeApp.tsx`): every change applies at once and is saved with the desktop.

use kit::{Html, T};
use maud::html;
use serde::{Deserialize, Serialize};

use crate::ui::app::{App, At, Ctx};
use crate::ui::msg::Msg as Desktop;
use crate::ui::sfx::Sfx;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Wallpaper(String),
    Night(String),
    Glass(String),
    Transparency(String),
    IconSize(String),
    Gadgets(String),
    Arrange(String),
    Saver(f64),
    TextScale(f64),
    Contrast(String),
    Sounds,
}

pub struct Personalize;

fn wall_name(t: T, wall: &str) -> &'static str {
    match wall {
        "meadow" => t.s("pz-wall-meadow", "Bliss Meadow"),
        "arrakis" => t.s("pz-wall-arrakis", "Arrakis Dunes"),
        "aurora" => t.s("pz-wall-aurora", "Aurora"),
        _ => t.s("pz-wall-harmony", "Harmony"),
    }
}

fn glass_name(t: T, glass: &str) -> &'static str {
    match glass {
        "sky" => t.s("pz-glass-sky", "Sky"),
        "twilight" => t.s("pz-glass-twilight", "Twilight"),
        "seafoam" => t.s("pz-glass-seafoam", "Sea foam"),
        "leaf" => t.s("pz-glass-leaf", "Leaf"),
        "ruby" => t.s("pz-glass-ruby", "Ruby"),
        "gold" => t.s("pz-glass-gold", "Gold"),
        "slate" => t.s("pz-glass-slate", "Slate"),
        _ => t.s("pz-glass-violet", "Violet"),
    }
}

impl App for Personalize {
    type Msg = Msg;

    fn open(_: &mut Ctx<Msg>) -> Self {
        Self
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        let on = |value: &str| value == "true";
        match msg {
            Msg::Night(value) => return ctx.desk.book.state.night = on(&value),
            Msg::Sounds => return ctx.desktop(Desktop::Mute),
            _ => ctx.sfx(Sfx::Tick),
        }
        let prefs = &mut ctx.desk.os.prefs;
        match msg {
            Msg::Wallpaper(wall) => prefs.wallpaper = wall,
            Msg::Glass(glass) => prefs.glass = glass,
            Msg::Transparency(value) => prefs.transparency = on(&value),
            Msg::IconSize(size) => prefs.icon_size = size,
            Msg::Gadgets(value) => prefs.show_gadgets = on(&value),
            Msg::Arrange(value) => prefs.auto_arrange = on(&value),
            Msg::Saver(minutes) => prefs.screensaver_min = minutes,
            Msg::TextScale(scale) => prefs.text_scale = scale,
            Msg::Contrast(value) => prefs.high_contrast = on(&value),
            Msg::Night(_) | Msg::Sounds => {}
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let prefs = &at.desk.os.prefs;
        let choice = |label: &str, options: Vec<(bool, &str, Msg)>| {
            html! {
                fieldset class="ds-pz-choice" {
                    legend { (label) }
                    @for (on, name, msg) in options {
                        label class="ds-check" {
                            input type="radio" checked[on] data-input=(at.act(msg));
                            (name)
                        }
                    }
                }
            }
        };
        let check = |on: bool, label: &str, msg: fn(String) -> Msg| {
            html! {
                label class="ds-check" {
                    input type="checkbox" checked[on] data-input=(at.act(msg("$value".into())));
                    (label)
                }
            }
        };
        let size = |value: &str, key: &str, english: &'static str| {
            (prefs.icon_size == value, t.s(key, english), Msg::IconSize(value.to_owned()))
        };
        let saver = |value: f64, key: &str, english: &'static str| {
            (prefs.screensaver_min == value, t.s(key, english), Msg::Saver(value))
        };
        let scale = |value: f64, key: &str, english: &'static str| {
            (prefs.text_scale == value, t.s(key, english), Msg::TextScale(value))
        };
        html! {
            div class="ds-pz" {
                h1 { (t.s("pz-heading", "Change the visuals and sounds on your computer")) }
                section aria-labelledby="pz-bg" {
                    h2 id="pz-bg" { (t.s("pz-background", "Desktop Background")) }
                    div class="ds-pz-walls" role="radiogroup" aria-labelledby="pz-bg" {
                        @for wall in ["meadow", "arrakis", "aurora", "harmony"] {
                            @let on = prefs.wallpaper == wall;
                            button type="button" role="radio" aria-checked=(if on { "true" } else { "false" })
                                class={ (if on { "ds-pz-wall ds-pz-wall--on" } else { "ds-pz-wall" }) }
                                data-do=(at.act(Msg::Wallpaper(wall.to_owned()))) {
                                span class={ "ds-pz-thumb ds-pz-thumb--" (wall) } aria-hidden="true" {}
                                span { (wall_name(t, wall)) }
                            }
                        }
                    }
                    (check(at.desk.book.state.night, t.s("pz-night", "Night sky (dark mode)"), Msg::Night))
                }
                section aria-labelledby="pz-color" {
                    h2 id="pz-color" { (t.s("pz-window-color", "Window Color")) }
                    div class="ds-pz-swatches" role="radiogroup" aria-labelledby="pz-color" {
                        @for glass in ["sky", "twilight", "seafoam", "leaf", "ruby", "gold", "slate", "violet"] {
                            @let on = prefs.glass == glass;
                            button type="button" role="radio" aria-checked=(if on { "true" } else { "false" })
                                aria-label=(glass_name(t, glass)) title=(glass_name(t, glass))
                                class={ "ds-pz-swatch ds-pz-swatch--" (glass) (if on { " ds-pz-swatch--on" } else { "" }) }
                                data-do=(at.act(Msg::Glass(glass.to_owned()))) {}
                        }
                    }
                    (check(prefs.transparency, t.s("pz-transparency", "Enable transparency"), Msg::Transparency))
                }
                div class="ds-pz-cols" {
                    section {
                        h2 { (t.s("pz-desktop", "Desktop")) }
                        (choice(t.s("pz-icon-size", "Icon size"), vec![
                            size("small", "pz-small", "Small"),
                            size("medium", "pz-medium", "Medium"),
                            size("large", "pz-large", "Large"),
                        ]))
                        (check(prefs.show_gadgets, t.s("pz-gadgets", "Show desktop gadgets"), Msg::Gadgets))
                        (check(prefs.auto_arrange, t.s("pz-arrange", "Auto arrange icons"), Msg::Arrange))
                        (choice(t.s("pz-saver", "Screen saver (Bubbles)"), vec![
                            saver(0.0, "pz-none", "None"),
                            saver(1.0, "pz-1min", "After 1 minute"),
                            saver(5.0, "pz-5min", "After 5 minutes"),
                            saver(15.0, "pz-15min", "After 15 minutes"),
                        ]))
                    }
                    section {
                        h2 { (t.s("pz-ease", "Ease of Access")) }
                        (choice(t.s("pz-text-size", "Text size"), vec![
                            scale(1.0, "pz-text-100", "Smaller – 100%"),
                            scale(1.25, "pz-text-125", "Medium – 125%"),
                            scale(1.5, "pz-text-150", "Larger – 150%"),
                        ]))
                        (check(prefs.high_contrast, t.s("pz-contrast", "High contrast"), Msg::Contrast))
                        label class="ds-check" {
                            input type="checkbox" checked[!at.desk.muted] data-input=(at.act(Msg::Sounds));
                            (t.s("pz-sounds", "Play Dunesday 7 sounds"))
                        }
                    }
                }
            }
        }
    }
}
