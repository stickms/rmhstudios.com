//! The Properties sheet (`PropertiesApp.tsx`) of a title on the watch list (`title`) or of a file (`node`).

use kit::Html;
use kit::words::number;
use maud::html;
use serde::{Deserialize, Serialize};

use crate::ui::titles::common;
use crate::engine::apps::AppId;
use crate::engine::os::params;
use crate::engine::schedule::minutes;
use crate::engine::vfs::{self, Kind, Node};
use crate::ui::app::{App, At, Ctx};
use crate::ui::dom;
use crate::ui::icons::{drawn, icon};
use crate::ui::sfx::Sfx;

use super::planner::parts::fmt_day;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Runtime(String),
    Included,
    Watched,
    Episodes(String),
    Ask,
    Ok,
}

pub struct Properties;

impl App for Properties {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let name = match ctx.param("title") {
            Some(id) => ctx.desk.book.state.title(&id).map(|x| x.title),
            None => ctx.param("node").and_then(|id| ctx.desk.os.vfs.get(&id)).map(|n| n.name.clone()),
        };
        if let Some(name) = name {
            let title = ctx.desk.words().with("props-title", "{{name}} Properties", &[("name", &name)]).into_owned();
            ctx.title(title);
        }
        Self
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        if matches!(msg, Msg::Ok) {
            return ctx.close();
        }
        let Some(title) = ctx.param("title").and_then(|id| ctx.desk.book.state.title(&id)) else { return };
        let today = ctx.desk.book.today.clone();
        match msg {
            Msg::Runtime(text) => {
                let n = crate::engine::round(text.trim().parse().unwrap_or(0.0));
                if (1.0..=6000.0).contains(&n) {
                    ctx.desk.book.state.set_runtime(&title.id, (n != title.minutes).then_some(n));
                }
            }
            Msg::Included => {
                ctx.sfx(Sfx::Tick);
                ctx.desk.book.state.toggle_included(&title.id);
            }
            Msg::Watched => {
                let watched = ctx.desk.book.state.is_watched(&title);
                ctx.sfx(if watched { Sfx::Undo } else { Sfx::Chime });
                ctx.desk.book.state.toggle_watched(&title.id, &today);
            }
            Msg::Episodes(n) => {
                if let (Ok(n), Some(total)) = (n.parse(), title.episodes) {
                    ctx.desk.book.state.set_episodes(&title.id, n, total, &today);
                }
            }
            Msg::Ask => {
                let question = ctx.desk.words().with(
                    "ask-about-q",
                    "Tell me about {{title}} — why does it matter for Dunesday?",
                    &[("title", &title.title)],
                );
                ctx.open(AppId::Messenger, params(&[("ask", &question)]));
            }
            Msg::Ok => {}
        }
    }

    fn view(&self, at: &At<Msg>) -> Html {
        match at.param("title") {
            Some(id) => title(at, id),
            None => node(at, at.param("node").unwrap_or_default()),
        }
    }
}

fn row(label: &str, value: Html) -> Html {
    html! { div class="ds-props-row" { dt { (label) } dd { (value) } } }
}

fn foot(at: &At<Msg>) -> Html {
    html! {
        div class="ds-dialog-foot" {
            button type="button" class="ds-btn7" data-do=(at.act(Msg::Ok)) { (at.t.s("ok", "OK")) }
        }
    }
}

fn title(at: &At<Msg>, id: &str) -> Html {
    let t = at.t;
    let state = &at.desk.book.state;
    let Some(x) = state.title(id) else {
        return html! { p class="ds-props-missing" { (t.s("props-missing", "This title no longer exists.")) } };
    };
    let watched = state.is_watched(&x);
    let included = state.is_included(&x);
    let seen = state.episodes_watched.get(&x.id).copied().unwrap_or(0.0);
    let runtime = state.runtime(&x);
    let episodes = x.episodes.unwrap_or(0.0) as i64;
    let kind = match x.kind {
        "series" => t
            .count("props-series", "Series · {{n}} episode", "Series · {{n}} episodes", episodes)
            .replace("{{n}}", &episodes.to_string()),
        "special" => t.s("type-special", "Special").to_owned(),
        _ => t.s("type-film", "Film").to_owned(),
    };
    let saga = match x.franchise {
        "dune" => "Dune".to_owned(),
        "extra" => t.s("group-extra", "Your extras").to_owned(),
        _ => t.with("group-phase", "MCU Phase {{n}}", &[("n", &x.phase)]).into_owned(),
    };
    let glyph = if watched {
        "film-watched"
    } else if x.kind == "series" {
        "series"
    } else {
        "film"
    };
    let released = if x.released.starts_with("9999") {
        "—".to_owned()
    } else {
        fmt_day(x.released, &[("month", "long"), ("day", "numeric"), ("year", "numeric")])
    };
    html! {
        div class="ds-props" {
            div class="ds-props-head" { (icon(glyph, 48)) strong { (x.title) } }
            p class="ds-props-hook" { (x.hook) }
            dl {
                (row(t.s("props-type", "Type:"), html! {
                    (kind)
                    @if x.animated { " · " (t.s("props-animated", "Animated")) }
                }))
                (row(t.s("props-franchise", "Saga:"), html! { (saga) }))
                (row(t.s("props-released", "Released:"), html! { (released) }))
                (row(t.s("props-runtime", "Length:"), html! {
                    span class="ds-props-runtime" {
                        input class="ds-field7" type="number" min="1" max="6000" value=(kit::js::short(runtime))
                            aria-label=(t.s("props-runtime-min", "Length in minutes")) data-controlled
                            data-change=(at.act(Msg::Runtime("$value".into())));
                        (t.s("props-min", "min")) " (" (minutes(runtime))
                        @if x.approx { ", " (t.s("props-approx", "estimated")) }
                        ")"
                    }
                }))
                @if x.essential {
                    (row(t.s("props-track", "Track:"), html! { (t.s("fav-essentials", "Essentials")) }))
                }
            }
            hr;
            fieldset class="ds-props-attrs" {
                legend { (t.s("props-attributes", "Attributes:")) }
                label class="ds-check" {
                    input type="checkbox" checked[included] data-change=(at.act(Msg::Included));
                    (t.s("props-in-plan", "In my plan"))
                }
                label class="ds-check" {
                    input type="checkbox" checked[watched] data-change=(at.act(Msg::Watched));
                    (t.s("status-watched", "Watched"))
                }
                @if episodes > 0 {
                    label class="ds-props-eps" {
                        (t.with("props-eps", "Episodes watched: {{n}} of {{total}}",
                            &[("n", &kit::js::short(seen)), ("total", &episodes)]))
                        input type="range" min="0" max=(episodes) value=(kit::js::short(seen))
                            data-input=(at.act(Msg::Episodes("$value".into())));
                    }
                }
            }
            div class="ds-row" {
                button type="button" class="ds-btn7" data-do=(at.act(Msg::Ask)) {
                    (icon("messenger", 16))
                    (t.s("ask-about", "Ask Messenger about this"))
                }
            }
            (foot(at))
        }
    }
}

fn type_of(at: &At<Msg>, node: &Node) -> String {
    let t = at.t;
    match node.kind {
        Kind::Folder => return t.s("type-folder", "File folder").to_owned(),
        Kind::Shortcut => return common().s("type-shortcut", "Shortcut").to_owned(),
        Kind::File => {}
    }
    match vfs::ext(&node.name).as_str() {
        "txt" => common().s("type-txt", "Text Document").to_owned(),
        "png" => common().s("type-png", "PNG image").to_owned(),
        "svg" => common().s("type-svg", "SVG image").to_owned(),
        "" => common().s("type-file", "File").to_owned(),
        ext => format!("{} {}", ext.to_uppercase(), common().s("type-file", "File")),
    }
}

fn node(at: &At<Msg>, id: &str) -> Html {
    let t = at.t;
    let files = &at.desk.os.vfs;
    let Some(node) = files.get(id) else {
        return html! { p class="ds-props-missing" { (t.s("props-missing-file", "This item no longer exists.")) } };
    };
    let when = |ms: f64| dom::date_text(ms, &[("dateStyle", "long"), ("timeStyle", "short")]);
    let size = node.content.as_deref().map_or(0, str::len);
    let size = format!("{} KB", number(size.div_ceil(1024).max(1) as f64));
    html! {
        div class="ds-props" {
            div class="ds-props-head" {
                (drawn(at.desk.icon_of(node), 48, node.kind == Kind::Shortcut))
                strong { (node.name) }
            }
            hr;
            dl {
                (row(t.s("props-type", "Type:"), html! { (type_of(at, node)) }))
                (row(t.s("props-location", "Location:"), html! {
                    (node.parent.as_deref().map_or_else(|| "—".to_owned(), |p| vfs::path_of(files, p)))
                }))
                @if let Some(target) = node.target.as_deref().filter(|x| node.kind == Kind::Shortcut && !x.is_empty()) {
                    (row(t.s("props-target", "Target:"), html! { (target) }))
                }
                @if node.kind != Kind::Folder {
                    (row(t.s("props-size", "Size:"), html! { (if node.kind == Kind::File { size.as_str() } else { "" }) }))
                }
            }
            hr;
            dl {
                (row(t.s("props-created", "Created:"), html! { (when(node.created)) }))
                (row(t.s("props-modified", "Modified:"), html! { (when(node.modified)) }))
            }
            (foot(at))
        }
    }
}
