//! The bar over the preview: which page, on what screen, how large, and what of it is drawn (`PreviewToolbar.tsx`,
//! `LanguageControl.tsx`).

use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use tf2_hud::cond::ENVS;
use tf2_hud::language::{LANGUAGES, Words, language_file};
use tf2_hud::layout::Screen;
use tf2_hud::pages::{self, PAGES};
use tf2_hud::view::{CUSTOM, SCREENS, SHAPES, ZOOMS, in_units, screen_id, screen_label, shape, width_for};
use tf2_ui::{Choice, IconBtn, Select, Tone, icons, t};

use crate::Msg as All;
use crate::core::{Core, Ready};
use crate::{io, preview};

/// The language file that was picked, on its way here from the browser.
pub const LANGUAGE_FILE: &str = "language-file";

#[derive(Default)]
pub struct Toolbar {}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Page(String),
    Resolution(String),
    Wide(String),
    Tall(String),
    /// Wide becomes tall.
    Swap,
    /// Of [`SHAPES`], by its place.
    Shape(usize),
    /// As large as the reader's own screen.
    Mine,
    /// One step smaller, or larger.
    Zoom(bool),
    /// Of [`ZOOMS`], by its place. None is as large as there is room.
    ZoomTo(Option<usize>),
    Hidden,
    Models,
    Player,
    Play,
    Bounds,
    Minmode,
    Platform(String),
    Language(String),
    /// A language file was picked.
    LanguageFile,
}

fn on(msg: Msg) -> String {
    act(&All::Toolbar(msg))
}

/// The next of the steps, or the last there is.
fn step(now: Option<f64>, larger: bool) -> f64 {
    let now = now.unwrap_or(1.0);
    let next = if larger {
        ZOOMS.into_iter().find(|zoom| *zoom > now + 1e-6)
    } else {
        ZOOMS.into_iter().rfind(|zoom| *zoom < now - 1e-6)
    };
    next.unwrap_or(ZOOMS[if larger { ZOOMS.len() - 1 } else { 0 }])
}

impl Toolbar {
    pub fn update(&mut self, msg: Msg, core: &mut Core, cx: &mut Cx<All>) {
        core.menu = None;
        let view = &mut core.view;
        match msg {
            Msg::Page(id) => core.show_page(&id),
            Msg::Resolution(id) => view.resolution = id,
            // An empty field is about to have another number in it.
            Msg::Wide(typed) => view.custom.w = typed.parse().unwrap_or(view.custom.w),
            Msg::Tall(typed) => view.custom.h = typed.parse().unwrap_or(view.custom.h),
            Msg::Swap => view.custom = Screen { w: view.custom.h, h: view.custom.w },
            Msg::Shape(at) => {
                if let Some((_, shape)) = SHAPES.get(at) {
                    view.custom.w = width_for(*shape, view.custom.h);
                }
            }
            Msg::Mine => cx.command("preview:screen", &()),
            Msg::Zoom(larger) => view.zoom = Some(step(view.zoom, larger)),
            Msg::ZoomTo(at) => view.zoom = at.and_then(|at| ZOOMS.get(at).copied()),
            Msg::Hidden => view.show_hidden = !view.show_hidden,
            Msg::Models => view.models3d = !view.models3d,
            Msg::Player => view.player3d = !view.player3d,
            Msg::Play if view.play => preview::stop(core),
            Msg::Play => core.play(true),
            Msg::Bounds => view.show_bounds = !view.show_bounds,
            Msg::Minmode => view.minmode = !view.minmode,
            Msg::Platform(id) => {
                if let Some((id, _)) = ENVS.into_iter().find(|(env, _)| *env == id) {
                    view.env = id;
                }
            }
            Msg::Language(id) => core.prefer(cx, |prefs| prefs.language = id),
            Msg::LanguageFile => cx.command("preview:language", &()),
        }
    }

    pub fn view(&self, core: &Core) -> Html {
        let t = t();
        let view = &core.view;
        let screen = view.screen();
        let units = in_units(screen.w, screen.h);
        let list = |id: &str, label: &str, choices: Vec<Choice>, class: &str| {
            Select {
                id,
                label,
                open: core.menu.as_deref() == Some(id),
                toggle: act(&All::Menu(id.to_owned())),
                close: act(&All::Close),
                choices,
                class,
                off: false,
            }
            .html()
        };
        let button = |shape, label: &str, now: Option<bool>, msg| {
            IconBtn { icon: Some(shape), label, on: now, press: on(msg), ..IconBtn::default() }.html()
        };
        let side = |label: &str, now: f64, input: &str| {
            html! {
                input type="number" inputmode="numeric" aria-label=(label) value=(kit::js::short(now)) min="320" max="7680" data-input=(input)
                    class="h-8 w-16 rounded-app-sm border border-app-border-bright bg-app-bg px-1.5 text-xs pointer-coarse:h-11 pointer-coarse:w-20 pointer-coarse:text-base";
            }
        };
        let zooms: Vec<String> = ZOOMS.iter().map(|zoom| [&kit::js::short(zoom * 100.0), "%"].concat()).collect();
        let fits = view.zoom.is_none();
        html! {
            div class="flex shrink-0 flex-wrap items-center gap-2 border-b border-app-border bg-app-bg-subtle px-3 py-2" {
                (list("tool-page", t.s("page", "HUD page"), pages(core), "h-8 w-48"))
                (list("tool-resolution", t.s("resolution", "Resolution"), resolutions(&view.resolution, &labels()), "h-8 w-44"))
                @if view.resolution == CUSTOM {
                    div class="flex flex-wrap items-center gap-1 text-xs text-app-text-muted" {
                        (side(t.s("width", "Width"), view.custom.w, r#"{"Toolbar":{"Wide":"$value"}}"#))
                        "×"
                        (side(t.s("height", "Height"), view.custom.h, r#"{"Toolbar":{"Tall":"$value"}}"#))
                        (button(icons::ARROW_LEFT_RIGHT, t.s("swap-orientation", "Swap width and height"), None, Msg::Swap))
                        (list("tool-shape", t.s("snap-aspect", "Snap to aspect ratio"), shapes(), "h-8 w-24"))
                        (button(icons::MONITOR_SMARTPHONE, t.s("match-screen", "Use this screen’s resolution"), None, Msg::Mine))
                    }
                }
                span class="hidden font-mono text-[11px] text-app-text-dim xl:inline" dir="ltr"
                    title=(t.s("virtual-hint", "Proportional values lay out on a canvas 480 units high; this is its width.")) {
                    (shape(screen.w, screen.h)) " · " (units.w) "×" (units.h)
                }
                div class="flex items-center" {
                    (button(icons::ZOOM_OUT, t.s("zoom-out", "Zoom out"), None, Msg::Zoom(false)))
                    (list("tool-zoom", t.s("zoom", "Zoom"), std::iter::once(Choice { label: t.s("fit", "Fit"), pick: on(Msg::ZoomTo(None)), on: fits, group: "" })
                        .chain(zooms.iter().enumerate().map(|(at, label)| Choice { label, pick: on(Msg::ZoomTo(Some(at))), on: view.zoom == Some(ZOOMS[at]), group: "" }))
                        .collect(), "h-8 w-20"))
                    (button(icons::ZOOM_IN, t.s("zoom-in", "Zoom in"), None, Msg::Zoom(true)))
                    (button(if fits { icons::MINIMIZE_2 } else { icons::MAXIMIZE }, t.s("fit-screen", "Fit to window"), Some(fits), Msg::ZoomTo(None)))
                }
                div class="ms-auto flex flex-wrap items-center gap-1" {
                    (language(core, &list))
                    (button(if view.show_hidden { icons::EYE } else { icons::EYE_OFF }, t.s("show-hidden", "Show hidden panels"), Some(view.show_hidden), Msg::Hidden))
                    (button(icons::BOX, t.s("models-3d", "Show 3D models and a backpack of items in the panels that use them"), Some(view.models3d), Msg::Models))
                    (button(icons::USER_ROUND, t.s("player-3d", "Show a 3D player behind the HUD"), Some(view.player3d), Msg::Player))
                    (button(icons::PLAY, t.s("play-mode", "Play mode: click buttons and run a little match"), Some(view.play), Msg::Play))
                    (button(icons::SCAN, t.s("show-bounds", "Show panel bounds"), Some(view.show_bounds), Msg::Bounds))
                    @let look = if view.minmode { "bg-app-accent-dim text-app-accent-text" } else { "text-app-text-muted hover:bg-app-surface-hover" };
                    button type="button" aria-pressed=(if view.minmode { "true" } else { "false" }) data-do=(on(Msg::Minmode))
                        title=(t.s("minmode-hint", "Preview the compact \"minmode\" layout"))
                        class={ "h-8 rounded-app-sm px-2 text-xs font-semibold pointer-coarse:h-11 " (look) } { (t.s("minmode", "Minmode")) }
                    (list("tool-platform", t.s("platform", "Platform conditionals"), platforms(view.env), "h-8 w-28"))
                }
            }
        }
    }
}

type List<'a> = &'a dyn Fn(&str, &str, Vec<Choice>, &str) -> Html;

fn pages(core: &Core) -> Vec<Choice<'_>> {
    let now = &core.tour.page;
    let mut out = Vec::new();
    for group in PAGES.groups.iter() {
        out.extend(PAGES.pages.iter().filter(|page| page.group == *group).map(|page| Choice {
            label: page.label.0,
            pick: on(Msg::Page(page.id.0.to_owned())),
            on: page.id.0 == now,
            group: group.0,
        }));
    }
    // A file that is looked at by itself. Its name is its path without the folders that all have.
    if let Some(path) = now.strip_prefix("file:").filter(|_| pages::shown(now).is_some()) {
        let short = path.strip_prefix("resource/").unwrap_or(path);
        out.push(Choice {
            label: short.strip_prefix("ui/").unwrap_or(short),
            pick: on(Msg::Page(now.clone())),
            on: true,
            group: t().s("single-file", "Single file"),
        });
    }
    out
}

fn labels() -> Vec<(String, String)> {
    // In a page from right to left the numbers would change places without the marks around them.
    let label = |screen| ["\u{2066}", &screen_label(screen), "\u{2069}"].concat();
    SCREENS.into_iter().map(|screen| (screen_id(screen), label(screen))).collect()
}

fn resolutions<'a>(now: &str, labels: &'a [(String, String)]) -> Vec<Choice<'a>> {
    let line = |id: &str, label| Choice { label, pick: on(Msg::Resolution(id.to_owned())), on: now == id, group: "" };
    let custom = line(CUSTOM, t().s("custom-res", "Custom…"));
    labels.iter().map(|(id, label)| line(id, label.as_str())).chain([custom]).collect()
}

fn shapes() -> Vec<Choice<'static>> {
    let first = Choice { label: t().s("aspect", "Aspect"), pick: act(&All::Close), on: true, group: "" };
    let shape = |(at, (label, _))| Choice { label, pick: on(Msg::Shape(at)), on: false, group: "" };
    std::iter::once(first).chain(SHAPES.into_iter().enumerate().map(shape)).collect()
}

fn platforms(now: &str) -> Vec<Choice<'static>> {
    let label = |id| match id {
        "linux" => "Linux",
        "mac" => "macOS",
        "x360" => "Console",
        _ => "Windows",
    };
    let line = |(id, _): (&'static str, _)| Choice {
        label: label(id),
        pick: on(Msg::Platform(id.to_owned())),
        on: id == now,
        group: "",
    };
    ENVS.into_iter().map(line).collect()
}

/// The language of the HUD's `#Token`s. One is there when its file is: of the base, of the project, or given here.
fn language(core: &Core, list: List) -> Html {
    let t = t();
    let now = core.language();
    let is_there = |id| core.ready != Ready::Yes || core.has(&language_file(id));
    let labels: Vec<_> = LANGUAGES
        .iter()
        .map(|language| match (is_there(language.id.0), language.label.0) {
            (true, label) => label.to_owned(),
            (false, label) => [label, " · ", t.s("no-file", "no file")].concat(),
        })
        .collect();
    let choices = LANGUAGES.iter().zip(&labels).map(|(language, label)| Choice {
        label,
        pick: on(Msg::Language(language.id.0.to_owned())),
        on: language.id.0 == now,
        group: "",
    });
    let load = t.s("load-language", "Load a TF2 language file (tf_english.txt…)");
    html! {
        div class="flex items-center" {
            span class="contents" title=(t.s("language-hint", "Language for #Token labels. Strings come from resource/tf_<language>.txt; English is used when a token is missing.")) {
                (list("tool-language", t.s("language", "Language for #tokens"), choices.collect(), "h-8 w-36"))
            }
            button type="button" aria-label=(load) title=(load) data-pick="language-file"
                class="inline-flex size-8 shrink-0 items-center justify-center rounded-app-sm border border-transparent text-app-text-muted transition-[color,background-color] duration-(--app-duration-fast) hover:bg-app-surface-hover hover:text-app-text pointer-coarse:size-11" {
                (tf2_ui::icon(icons::UPLOAD, "size-4"))
            }
            input id="language-file" type="file" accept=".txt,text/plain" class="sr-only" tabindex="-1" aria-hidden="true" data-files=(on(Msg::LanguageFile));
        }
    }
}

/// The file that was picked is read. It is kept on this device, and is no part of what is downloaded.
pub fn language_came(core: &mut Core, cx: &mut Cx<All>) {
    let t = t();
    let Some(bytes) = io::take(LANGUAGE_FILE) else { return };
    let said = Words::read(&bytes).language.map(|language| language.to_lowercase());
    let Some(language) = LANGUAGES.iter().find(|language| Some(language.id.0) == said.as_deref()) else {
        let bad = t.s("language-file-bad", "That is not a TF2 language file (expected tf_english.txt or similar).");
        return core.say(cx, Tone::Error, bad);
    };
    let id = language.id.0;
    let path = language_file(id);
    let mut files: Vec<_> = core.assets.iter().map(|(path, bytes)| (path.clone(), bytes.to_vec())).collect();
    files.retain(|(had, _)| *had != path);
    files.push((path, bytes));
    io::ASSETS.set(Some(files.clone()));
    core.give_assets(files);
    cx.command("preview:keep-assets", &());
    core.prefer(cx, |prefs| prefs.language = id.to_owned());
    core.say(cx, Tone::Success, t.with("language-loaded", "Loaded {{name}} strings", &[("name", &id)]));
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn a_zoom_goes_from_step_to_step() {
        assert_eq!(
            [step(None, true), step(None, false), step(Some(2.0), true), step(Some(0.25), false)],
            [1.5, 0.75, 2.0, 0.25]
        );
    }
}
