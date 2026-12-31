//! The frame every tool sits in (`components/toolbox/ToolFrame.tsx`), and the fields, results and rows its form is made
//! of. The server writes every word; `browser/toolkit.rs` reads the fields and fills the results in.

use std::fmt::Write as _;

use leptos::prelude::*;

use super::tools::{Tool, catalogue};
use super::{Drawn, drawn};
use crate::calc::html::esc;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, markup};
use crate::link::localized;
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM, GHOST_SM, PRIMARY};
use crate::ui::history::{switch_class, tab_class, thumb_class};

const LABEL: &str = "text-sm font-medium leading-snug tracking-[-0.01em] text-site-text";
const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
const AREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
const SELECT: &str = "flex w-full cursor-pointer appearance-none items-center justify-between gap-2 transition-colors duration-(--m1) ease-[ease] h-10 px-3 py-2 pe-9 disabled:cursor-not-allowed disabled:opacity-50 [&>span:first-child]:min-w-0 [&>span:first-child]:truncate [&>span:first-child]:text-start rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm aria-invalid:border-site-danger";

/// What a form is written with.
pub struct Form {
    pub t: T,
    /// The words the browser fills in: `data-say-<name>` on the tool.
    says: String,
}

impl Form {
    /// The catalog's word, safe in markup.
    pub fn s(&self, key: &str, english: &'static str) -> String {
        esc(self.t.s(key, english))
    }

    /// Words for the browser, with their `{{…}}` left in.
    /// A `{{name}}` of theirs is written `%{name}`: a page as sent has no unfilled placeholder in it.
    pub fn say(&mut self, name: &str, text: &str) {
        let text = text.replace("{{", "%{").replace("}}", "}");
        // Two drop zones on one page say the same words: an element has one attribute of a name.
        if self.says.contains(&format!(" data-say-{name}=")) {
            return;
        }
        let _ = write!(self.says, r#" data-say-{name}="{}""#, esc(&text));
    }

    /// Every plural form the reader's language has of a counted phrase.
    pub fn say_count(&mut self, name: &str, key: &str, one: &'static str, other: &'static str) {
        let t = self.t;
        let other = t.own(&format!("{key}_other")).unwrap_or(other);
        for form in ["zero", "one", "two", "few", "many"] {
            match t.own(&format!("{key}_{form}")) {
                Some(word) => self.say(&format!("{name}-{form}"), word),
                None if form == "one" => {
                    self.say(&format!("{name}-one"), if t.own(key).is_some() { other } else { one })
                }
                None => {}
            }
        }
        self.say(&format!("{name}-other"), other);
    }
}

/// A label over `control`, and a hint under it.
pub fn field(name: &str, label: &str, control: &str, hint: &str) -> String {
    let hint = if hint.is_empty() { String::new() } else { format!(r#"<p class="t-meta">{hint}</p>"#) };
    format!(
        r#"<div class="tl-field" data-field="{name}"><label class="{LABEL}" data-slot="label" for="tl-{name}">{label}</label>{control}{hint}</div>"#
    )
}

/// An input with no label of its own. `attrs` are written as they are.
pub fn bare(name: &str, kind: &str, value: &str, attrs: &str) -> String {
    format!(
        r#"<input id="tl-{name}" data-slot="input" class="{INPUT}" type="{kind}" data-f="{name}" value="{}" autocomplete="off" {attrs}>"#,
        esc(value)
    )
}

/// `NumberField`.
pub fn number(name: &str, label: &str, value: &str, attrs: &str) -> String {
    let input = bare(name, "number", value, &["inputmode=\"decimal\" dir=\"ltr\" step=\"any\" ", attrs].concat());
    field(name, label, &input, "")
}

/// `LabeledInput`.
pub fn input(name: &str, label: &str, kind: &str, value: &str, attrs: &str) -> String {
    let input = bare(name, kind, value, &["spellcheck=\"false\" dir=\"ltr\" ", attrs].concat());
    field(name, label, &input, "")
}

/// `AreaField`: its label, a copy button (and `action` before it), and the area. `copy` is off for a field that is only
/// typed into where React offers none.
pub fn area(f: &Form, name: &str, label: &str, value: &str, rows: u8, attrs: &str, action: &str) -> String {
    let copy = copy_button(f, name);
    format!(
        r#"<div class="tl-field" data-field="{name}"><div class="flex min-h-9 items-center justify-between gap-3"><label class="{LABEL}" data-slot="label" for="tl-{name}">{label}</label><span class="flex items-center gap-1">{action}{copy}</span></div><textarea id="tl-{name}" data-slot="textarea" class="{AREA} font-mono" data-f="{name}" rows="{rows}" spellcheck="false" dir="ltr" {attrs}>{}</textarea></div>"#,
        esc(value)
    )
}

/// The kit's `Select`, without a label. `browser/toolkit.rs` opens its list from `data-options`.
pub fn pick(name: &str, value: &str, options: &[(&str, String)], attrs: &str) -> String {
    let shown = options.iter().find(|(v, _)| *v == value).map_or("", |(_, label)| label.as_str());
    let list: Vec<[&str; 2]> = options.iter().map(|(v, label)| [*v, label.as_str()]).collect();
    let list = serde_json::to_string(&list).unwrap_or_default();
    format!(
        r#"<span class="relative block" data-slot="select-control"><button type="button" role="combobox" aria-expanded="false" aria-haspopup="listbox" aria-autocomplete="none" data-state="closed" data-slot="select" id="tl-{name}" data-f="{name}" data-value="{value}" data-options="{}" class="{SELECT}" {attrs}><span>{}</span>{}</button></span>"#,
        esc(&list),
        esc(shown),
        markup(Icon::ChevronDown, "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2")
    )
}

/// `LabeledSelect`. The labels are plain text.
pub fn select(name: &str, label: &str, value: &str, options: &[(&str, String)]) -> String {
    field(name, label, &pick(name, value, options, ""), "")
}

/// `ToolSwitch`.
pub fn switch(name: &str, label: &str, on: bool, hint: &str) -> String {
    let (described, hint) = if hint.is_empty() {
        (String::new(), String::new())
    } else {
        (
            format!(r#" aria-describedby="tl-{name}-hint""#),
            format!(r#"<span id="tl-{name}-hint" class="t-meta">{hint}</span>"#),
        )
    };
    format!(
        r#"<div class="flex min-h-11 items-center gap-3" data-field="{name}"><button type="button" role="switch" aria-checked="{on}" aria-labelledby="tl-{name}-label"{described} data-f="{name}" data-slot="switch" class="{}"><span aria-hidden="true" class="{}"></span></button><span class="flex min-w-0 flex-col"><span id="tl-{name}-label" class="t-body">{label}</span>{hint}</span></div>"#,
        switch_class(on),
        thumb_class(on)
    )
}

/// `CopyButton`, of what `data-o="name"` shows, or of the field `name`.
pub fn copy_button(_: &Form, name: &str) -> String {
    let t = use_t("c-ui");
    let label = esc(t.s("copy", "Copy"));
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" aria-label="{label}" title="{label}" data-copy="{name}" data-done="{}">{}{}<span class="sr-only" role="status" aria-live="polite"></span></button>"#,
        esc(t.s("copied", "Copied")),
        markup(Icon::Copy, "tl-idle"),
        markup(Icon::Check, "tl-did text-site-success")
    )
}

/// A labelled area with no copy button beside it.
pub fn plain_area(name: &str, label: &str, value: &str, rows: u8, attrs: &str) -> String {
    let control = format!(
        r#"<textarea id="tl-{name}" data-slot="textarea" class="{AREA} font-mono" data-f="{name}" rows="{rows}" spellcheck="false" dir="ltr" {attrs}>{}</textarea>"#,
        esc(value)
    );
    field(name, label, &control, "")
}

/// A `ResultRow`: its value is whatever the browser writes into `name`.
pub fn row(label: &str, name: &str, after: &str) -> String {
    format!(
        r#"<div class="tl-row" data-row="{name}"><span class="t-body text-site-text-muted">{label}</span><span class="flex min-w-0 items-center gap-2"><span class="min-w-0 break-all text-end font-mono text-sm" dir="auto" data-o="{name}">—</span>{after}</span></div>"#
    )
}

/// The one answer a tool is for, large.
pub fn big(name: &str, after: &str) -> String {
    format!(r#"<p class="tl-big" aria-live="polite"><bdi data-o="{name}">—</bdi></p>{after}"#)
}

/// `ToolSection`. An empty `title` gives a part with no heading.
pub fn section(title: &str, action: &str, body: &str) -> String {
    let head = if title.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="flex min-h-9 items-center justify-between gap-3"><h2 class="t-label">{title}</h2>{action}</div>"#
        )
    };
    format!(r#"<section class="tl-part">{head}{body}</section>"#)
}

/// What is typed, beside what comes of it where there is room for both.
pub fn io(inputs: &str, results: &str) -> String {
    format!(r#"<div class="tl-io"><div class="tl-in">{inputs}</div><div class="tl-out">{results}</div></div>"#)
}

pub fn grid(columns: u8, body: &str) -> String {
    format!(r#"<div class="tl-grid" data-columns="{columns}">{body}</div>"#)
}

/// Shown when the browser says so (`data-if`).
pub fn when(name: &str, body: &str) -> String {
    format!(r#"<div class="tl-when" data-if="{name}" hidden>{body}</div>"#)
}

/// `FieldError`, shown with the text the browser gives it, or its own.
pub fn error(name: &str, text: &str) -> String {
    format!(r#"<p role="alert" class="t-body text-site-danger" data-if="{name}" data-o="{name}" hidden>{text}</p>"#)
}

/// A strip of tabs over panels of the same tool (`data-panel`).
pub fn tabs(name: &str, label: &str, at: &str, tabs: &[(&str, String)]) -> String {
    let buttons: String = tabs
        .iter()
        .map(|(id, label)| {
            let on = *id == at;
            format!(
                r#"<button type="button" role="tab" aria-selected="{on}" tabindex="{}" data-tab="{id}" class="{}"><span class="relative z-1">{label}</span></button>"#,
                if on { 0 } else { -1 },
                tab_class(on)
            )
        })
        .collect();
    format!(
        r#"<div role="tablist" aria-label="{label}" data-tabs="{name}" data-f="{name}" data-value="{at}" class="tl-tabs">{buttons}</div>"#
    )
}

pub fn panel(of: &str, id: &str, shown: bool, body: &str) -> String {
    let hidden = if shown { "" } else { " hidden" };
    format!(r#"<div class="tl-panel" data-panel="{of}:{id}" role="tabpanel"{hidden}>{body}</div>"#)
}

#[derive(Clone, Copy)]
pub enum Look {
    Primary,
    Default,
    Ghost,
}

/// A button that does `act`.
pub fn button(act: &str, label: &str, icon: Option<Icon>, look: Look, attrs: &str) -> String {
    let (class, variant) = match look {
        Look::Primary => (PRIMARY, "primary"),
        Look::Default => (DEFAULT_SM, "default"),
        Look::Ghost => (GHOST_SM, "ghost"),
    };
    let icon = icon.map(|i| markup(i, "")).unwrap_or_default();
    format!(
        r#"<button type="button" data-slot="button" data-variant="{variant}" class="{class}" data-act="{act}" {attrs}>{icon}<span>{label}</span></button>"#
    )
}

/// A table the browser writes the rows of.
pub fn table(name: &str, heads: &[String]) -> String {
    let heads: String = heads.iter().map(|h| format!(r#"<th scope="col" class="t-label">{h}</th>"#)).collect();
    format!(
        r#"<div class="tl-table"><table><thead><tr>{heads}</tr></thead><tbody data-o="{name}"></tbody></table></div>"#
    )
}

/// The libraries a tool may load, by its address (`browser/toolbox/kit.rs`, `library`).
fn libraries(slug: &str) -> &'static [&'static str] {
    match slug {
        "codeformat" => &["codeformat"],
        "sql" => &["sql"],
        "clip" | "compress" | "convert" | "crop" | "downloader" => &["ffmpeg"],
        "metadata" => &["metadata"],
        "ocr" => &["ocr"],
        "pdf" => &["pdf"],
        _ => &[],
    }
}

/// Where files come in (`FileDrop`): a button over the native field, the whole area as a drop target, pasting anywhere
/// on the page and, on a phone, a Paste button. `browser/toolbox/kit.rs` (`files`) works it.
pub fn drop_zone(
    f: &mut Form,
    name: &str,
    label: &str,
    hint: &str,
    button: &str,
    accept: &str,
    multiple: bool,
) -> String {
    let t = f.t;
    f.say(
        "paste-blocked",
        t.s("paste-blocked", "The clipboard could not be read. Allow pasting when the browser asks, or choose a file."),
    );
    f.say("paste-empty", t.s("paste-empty", "There is no picture on the clipboard. Copy one and try again."));
    let many = if multiple { " multiple" } else { "" };
    format!(
        r#"<div class="tl-drop" data-drop="{name}">{upload}<p class="tl-drop-label">{label}</p><p class="t-meta">{hint}</p><div class="tl-buttons"><button type="button" data-slot="button" data-variant="primary" class="{PRIMARY}" data-choose="{name}">{button}</button><button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-paste="{name}" hidden>{paste_icon}<span>{paste}</span></button></div><p class="t-meta tl-drop-idle">{also}</p><p class="t-meta tl-drop-over" aria-live="polite" data-release="{release}"></p><input type="file" class="sr-only" tabindex="-1" aria-hidden="true" data-file="{name}" accept="{accept}"{many}></div>"#,
        upload = markup(Icon::Upload, "tl-drop-icon"),
        paste_icon = markup(Icon::ClipboardPaste, ""),
        paste = f.s("sd-paste", "Paste"),
        also = f.s("fc-drop-paste", "You can also drop files here or paste them."),
        release = f.s("fc-drop-release", "Drop to add"),
    )
}

fn drawing(tool: &Tool, class: &str) -> String {
    tool.icon.replacen(" size-5", class, 1)
}

/// The tool `slug`'s page: its form inside the frame. `part` names the lazy part that works it.
pub fn frame(slug: &'static str, part: &'static str, form: fn(&mut Form) -> String) -> Option<Drawn> {
    let t = use_t("toolbox");
    let tool = catalogue().items.iter().find(|tool| tool.slug == slug)?;
    let mut f = Form { t, says: String::new() };
    let work = form(&mut f);
    for name in libraries(slug) {
        if let Some(src) = catalogue().widgets.get(*name) {
            let _ = write!(f.says, r#" data-lib-{name}="{}""#, esc(src));
        }
    }
    let name = esc(t.s(&tool.name.0, &tool.name.1));
    let description = esc(t.s(&tool.description.0, &tool.description.1));
    let html = format!(
        r#"<div class="tl-root" data-tool="{slug}" data-tool-part="{part}"{says}><header class="tl-head"><a class="tl-back" href="{hub}">{back_icon}<span>{back}</span></a><div class="tl-title-row"><span class="tl-well" aria-hidden="true"><span class="tl-lifted">{icon}</span></span><div class="tl-names"><h1 class="tl-title">{name}</h1><p class="tl-desc">{description}</p>{local}</div></div></header><div class="tl-work">{work}</div>{more}</div>"#,
        says = f.says,
        hub = localized("/tools"),
        back_icon = markup(Icon::ArrowLeft, ""),
        back = f.s("back-to-toolbox", "Toolbox"),
        icon = drawing(tool, ""),
        // The downloader is the one tool here whose work goes through the server.
        local = if slug == "downloader" {
            String::new()
        } else {
            format!(
                r#"<p class="tl-local">{}<span>{}</span></p>"#,
                markup(Icon::Lock, ""),
                f.s("frame-local", "Runs on your device")
            )
        },
        more = more(slug),
    );
    column(html)
}

/// The tools beside `slug` in its drawer, for a page that keeps the head and draws the rest itself.
pub fn more(slug: &str) -> String {
    let t = use_t("toolbox");
    let Some(tool) = catalogue().items.iter().find(|tool| tool.slug == slug) else { return String::new() };
    let near: Vec<&Tool> = catalogue().items.iter().filter(|other| other.category == tool.category).collect();
    let at = near.iter().position(|other| other.slug == slug).unwrap_or(0);
    let more: String = near
        .iter()
        .cycle()
        .skip(at + 1)
        .take(near.len().saturating_sub(1).min(6))
        .map(|other| {
            format!(
                r#"<li><a class="tl-near" href="{}"><span class="tl-cut" aria-hidden="true">{}</span><span>{}</span></a></li>"#,
                localized(&["/tools/", &other.slug].concat()),
                drawing(other, ""),
                esc(t.s(&other.name.0, &other.name.1))
            )
        })
        .collect();
    format!(
        r#"<nav class="tl-more" aria-labelledby="tl-more"><h2 id="tl-more" class="t-label">{}</h2><ul>{more}</ul></nav>"#,
        esc(t.s("frame-more", "More from this drawer"))
    )
}

/// The page whose whole column is `html`.
pub fn column(html: String) -> Option<Drawn> {
    drawn(view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div inner_html=html></div>
        </div>
    })
}
