//! The page as markup, from what is held. Every control says what it is by `data-act` (pressed) or `data-f` (written
//! in), and whose it is by `data-i` (a file) or `data-g` (a group).

use std::fmt::Write as _;

use super::super::kit::Tool;
use super::{Model, Problem};
use crate::calc::html::esc;
use crate::calc::tool::metadata::fields::{self, Family, Input, Name, choices, input_of, label_key, layout};
use crate::calc::tool::metadata::save::{self, bytes, info_line};
use crate::calc::tool::metadata::session::{self as s, Draft, Group, Id, Loaded, Picture};
use crate::icons::{Icon, markup};
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM, GHOST_SM, PRIMARY};
use crate::ui::history::{switch_class, thumb_class};

pub struct Page {
    pub notes: String,
    pub groups: String,
    pub saving: String,
    pub bar: String,
}

/// The tool's words, escaped for markup.
pub struct W<'a>(pub &'a Tool);

impl W<'_> {
    pub fn s(&self, key: &str) -> String {
        esc(&self.0.say(key))
    }

    pub fn n(&self, key: &str, n: usize) -> String {
        esc(&self.0.count(key, n as f64, &[]))
    }

    pub fn fill(&self, key: &str, values: &[(&str, &str)]) -> String {
        esc(&self.0.fill(key, values))
    }

    pub fn label(&self, field: &str, family: Family) -> String {
        self.s(label_key(field, family))
    }

    /// What a set answer is called, unescaped.
    pub fn name(&self, name: Name) -> String {
        match name {
            Name::Key(key) => self.0.say(key),
            Name::Stars(n) => self.0.count("md-stars", f64::from(n), &[]),
            Name::Own(word) => word.to_owned(),
        }
    }
}

pub fn button(act: &str, icon: Option<Icon>, words: &str, attrs: &str) -> String {
    let icon = icon.map(|i| markup(i, "")).unwrap_or_default();
    format!(
        r#"<button type="button" data-slot="button" data-variant="default" class="{DEFAULT_SM}" data-act="{act}" {attrs}>{icon}<span>{words}</span></button>"#
    )
}

fn ghost(act: &str, icon: Option<Icon>, words: &str, attrs: &str) -> String {
    let icon = icon.map(|i| markup(i, "")).unwrap_or_default();
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" class="{GHOST_SM}" data-act="{act}" {attrs}>{icon}<span>{words}</span></button>"#
    )
}

fn icon_button(act: &str, icon: Icon, label: &str, attrs: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM}" data-act="{act}" aria-label="{label}" title="{label}" {attrs}>{}</button>"#,
        markup(icon, "")
    )
}

pub fn switch(act: &str, label: &str, on: bool, hint: &str, attrs: &str) -> String {
    let hint = if hint.is_empty() { String::new() } else { format!(r#"<span class="t-meta">{hint}</span>"#) };
    format!(
        r#"<label class="md-switch"><button type="button" role="switch" aria-checked="{on}" data-act="{act}" data-slot="switch" class="{}" {attrs}><span aria-hidden="true" class="{}"></span></button><span><span class="t-body">{label}</span>{hint}</span></label>"#,
        switch_class(on),
        thumb_class(on)
    )
}

/// A native list. `options` are each a value and its words, unescaped.
pub fn select(attrs: &str, value: &str, options: &[(String, String)]) -> String {
    let options: String = options.iter().fold(String::new(), |mut out, (v, words)| {
        let on = if v == value { " selected" } else { "" };
        let _ = write!(out, r#"<option value="{}"{on}>{}</option>"#, esc(v), esc(words));
        out
    });
    format!(r#"<select class="md-input" {attrs}>{options}</select>"#)
}

/// One field, for one file or for several at once. `mixed` files keep their own values until something is typed.
struct Control<'a> {
    /// `f` and a file's id, or `g` and a group's.
    scope: char,
    id: Id,
    field: &'a str,
    family: Family,
    value: &'a str,
    mixed: bool,
    edited: bool,
    required: bool,
}

fn control(w: &W, c: Control) -> String {
    let Control { scope, id, field, family, value, mixed, edited, required } = c;
    let key = format!("md-{scope}{id}-{field}");
    let kind = input_of(field);
    let set = choices(field);
    let problem = match kind {
        Input::Date if !value.is_empty() && !fields::valid_date(value) => Some("md-bad-date"),
        Input::Place if !value.is_empty() && !fields::valid_place(value) => Some("md-bad-place"),
        _ => (required && value.is_empty() && !mixed).then_some("md-required"),
    };
    let whose = if scope == 'f' { "data-i" } else { "data-g" };
    let mut attrs = format!(r#"id="{key}" data-fk="{key}" data-f="field" data-field="{field}" {whose}="{id}""#);
    if problem.is_some() {
        let _ = write!(attrs, r#" aria-invalid="true" aria-describedby="{key}-problem""#);
    }
    let holder = if mixed { format!(r#" placeholder="{}""#, w.s("md-mixed")) } else { String::new() };
    let control = if !set.is_empty() {
        let none = if mixed { w.0.say("md-mixed") } else { w.0.say("md-not-set") };
        let mut options = vec![(String::new(), none)];
        if !value.is_empty() && !set.iter().any(|(v, _)| *v == value) {
            options.push((value.to_owned(), value.to_owned()));
        }
        options.extend(set.into_iter().map(|(v, name)| (v.to_owned(), w.name(name))));
        select(&attrs, value, &options)
    } else if kind == Input::Long {
        let rows = value.split('\n').count().clamp(3, 12);
        format!(r#"<textarea class="md-input" rows="{rows}" dir="auto" {attrs}{holder}>{}</textarea>"#, esc(value))
    } else {
        let dir = if matches!(kind, Input::Number | Input::Date | Input::Place) { "ltr" } else { "auto" };
        let mode = if kind == Input::Number { r#" inputmode="numeric""# } else { "" };
        let list = if kind == Input::Genre { r#" list="md-genres""# } else { "" };
        format!(
            r#"<input class="md-input" type="text" value="{}" dir="{dir}" autocomplete="off" spellcheck="false" {mode}{list} {attrs}{holder}>"#,
            esc(value)
        )
    };
    let edited = if edited { format!(r#"<span class="md-mark">{}</span>"#, w.s("md-edited")) } else { String::new() };
    let problem =
        problem.map(|p| format!(r#"<p id="{key}-problem" class="md-problem">{}</p>"#, w.s(p))).unwrap_or_default();
    let wide = if kind == Input::Long { " data-wide" } else { "" };
    format!(
        r#"<div class="md-field" data-key="{key}"{wide}><span class="md-label"><label for="{key}">{}</label>{edited}</span>{control}{problem}</div>"#,
        w.label(field, family)
    )
}

/// A small picture beside a row.
fn thumb(m: &Model, url: Option<&String>) -> String {
    let inner = match url.filter(|u| !m.broken.contains(*u)) {
        Some(url) => format!(r#"<img src="{url}" alt="" loading="lazy">"#),
        None => markup(Icon::Image, ""),
    };
    format!(r#"<span class="md-thumb" aria-hidden="true">{inner}</span>"#)
}

/// The cover: what is there now, and every way to change it.
fn cover_box(w: &W, m: &Model, scope: char, id: Id, covers: &[Picture], without: usize, count: usize) -> String {
    let cover = covers.first();
    let url = cover.and_then(|c| m.pictures.get(&c.data)).filter(|u| !m.broken.contains(*u));
    let status = if covers.len() > 1 {
        w.n("md-covers-differ", covers.len())
    } else if let Some(cover) = cover {
        if without > 0 {
            w.n("md-covers-missing", without)
        } else {
            let size = (cover.width > 0).then(|| format!("{}\u{a0}×\u{a0}{}", cover.width, cover.height));
            let weight = bytes(cover.size).replace(' ', "\u{a0}");
            // The figures keep their order in a right-to-left line.
            let parts: Vec<String> = size.into_iter().chain([weight]).collect();
            esc(&["\u{2066}", &parts.join(", "), "\u{2069}"].concat())
        }
    } else if count > 1 {
        w.s("md-cover-goes-on-all")
    } else {
        String::new()
    };
    let face = match url {
        Some(url) => format!(r#"<img src="{url}" alt="">"#),
        None => format!(r#"<span>{}{}</span>"#, markup(Icon::ImagePlus, ""), w.s("md-cover-add")),
    };
    let label = w.s(if cover.is_some() { "md-cover-replace" } else { "md-cover-add" });
    let empty = if url.is_none() { " data-empty" } else { "" };
    let menu = match cover {
        Some(_) => icon_button(
            "cover-menu",
            Icon::MoreHorizontal,
            &w.s("md-cover-menu"),
            &format!(r#"aria-haspopup="menu" data-fk="cover-menu-{scope}{id}""#),
        ),
        // A phone or tablet has no Ctrl+V.
        None if coarse() => icon_button("picture-paste", Icon::ClipboardPaste, &w.s("md-picture-paste"), ""),
        None => String::new(),
    };
    format!(
        r#"<div class="md-cover" data-key="cover" data-cover data-scope="{scope}" data-id="{id}"><div><button type="button" class="md-face" data-act="cover-pick" data-fk="cover-{scope}{id}" aria-label="{label}"{empty}>{face}</button><input type="file" accept="image/*" class="sr-only" tabindex="-1" aria-hidden="true"></div><div class="md-cover-line"><span class="t-meta" role="status"><span class="md-when-over">{}</span><span class="md-when-not">{status}</span></span>{menu}</div></div>"#,
        w.s("md-cover-drop")
    )
}

fn coarse() -> bool {
    leptos::prelude::window().match_media("(pointer: coarse)").ok().flatten().is_some_and(|m| m.matches())
}

/// A picture that stands for the file and cannot be changed.
fn still(m: &Model, url: Option<&String>, caption: &str) -> String {
    let face = match url.filter(|u| !m.broken.contains(*u)) {
        Some(url) => format!(r#"<img src="{url}" alt="">"#),
        None => markup(Icon::Image, ""),
    };
    let caption = if caption.is_empty() {
        String::new()
    } else {
        format!(r#"<figcaption class="t-meta">{caption}</figcaption>"#)
    };
    format!(r#"<figure class="md-cover" data-key="cover"><span class="md-face">{face}</span>{caption}</figure>"#)
}

/// Back covers, booklet pages and the rest, which stay with the file when its front cover changes.
fn other_pictures(w: &W, m: &Model, id: Id, pictures: &[Picture]) -> String {
    let main = s::cover_of(pictures).map(std::ptr::from_ref::<Picture>);
    let rows: String = pictures
        .iter()
        .enumerate()
        .filter(|(_, p)| Some(std::ptr::from_ref(*p)) != main)
        .map(|(at, p)| {
            let kind = if fields::PICTURE_TYPES.iter().any(|(k, _)| *k == p.kind) { p.kind } else { 0 };
            let kinds: Vec<(String, String)> =
                fields::PICTURE_TYPES.iter().map(|(k, key)| (k.to_string(), w.0.say(key))).collect();
            let attrs = format!(
                r#"data-f="picture-type" data-i="{id}" data-at="{at}" data-fk="md-pic-{id}-{at}" aria-label="{}""#,
                w.s("md-picture-type")
            );
            format!(
                r#"<div class="md-line" data-key="pic-{at}">{}{}{}{}</div>"#,
                thumb(m, m.pictures.get(&p.data)),
                select(&attrs, &kind.to_string(), &kinds),
                icon_button(
                    "picture-save",
                    Icon::Download,
                    &w.s("md-cover-save"),
                    &format!(r#"data-i="{id}" data-at="{at}""#)
                ),
                icon_button(
                    "picture-remove",
                    Icon::Trash2,
                    &w.s("md-picture-remove"),
                    &format!(r#"data-i="{id}" data-at="{at}""#)
                ),
            )
        })
        .collect();
    let paste =
        if coarse() { ghost("picture-paste", Some(Icon::ClipboardPaste), &w.s("sd-paste"), "") } else { String::new() };
    let add =
        button("picture-add", Some(Icon::Plus), &w.s("md-picture-add"), &format!(r#"data-fk="picture-add-{id}""#));
    let title = w.s("md-other-pictures");
    format!(
        r#"<div role="group" class="md-part" data-key="others" data-others data-scope="f" data-id="{id}" aria-label="{title}"><h3 class="t-label">{title}</h3>{rows}<div class="md-line"><span>{add}<input type="file" accept="image/*" class="sr-only" tabindex="-1" aria-hidden="true"></span>{paste}</div></div>"#
    )
}

/// Tags by any name, for what the fields have no place for.
fn custom_tags(w: &W, id: Id, draft: &Draft) -> String {
    let rows: String = draft
        .tags
        .custom
        .iter()
        .enumerate()
        .map(|(at, tag)| {
            let input = |f: &str, words: &str, value: &str, dir: &str| {
                format!(
                    r#"<input class="md-input md-{f}" type="text" data-f="{f}" data-i="{id}" data-at="{at}" data-fk="{f}-{id}-{at}" aria-label="{words}" placeholder="{words}" value="{}" dir="{dir}" spellcheck="false">"#,
                    esc(value)
                )
            };
            format!(
                r#"<div class="md-line" data-key="tag-{at}">{}{}{}</div>"#,
                input("tag-key", &w.s("md-tag-name"), &tag.key, "ltr"),
                input("tag-value", &w.s("md-tag-value"), &tag.value, "auto"),
                icon_button("tag-remove", Icon::Trash2, &w.s("md-tag-remove"), &format!(r#"data-i="{id}" data-at="{at}""#)),
            )
        })
        .collect();
    let add =
        button("tag-add", Some(Icon::Plus), &w.s("md-tag-add"), &format!(r#"data-i="{id}" data-fk="tag-add-{id}""#));
    let title = w.s("md-other-tags");
    format!(
        r#"<div role="group" class="md-part" data-key="tags" aria-label="{title}"><h3 class="t-label">{title}</h3>{rows}<div>{add}</div></div>"#
    )
}

fn more_button(w: &W, act: &str, open: bool, words: String, attrs: &str) -> String {
    let (icon, words) = if open { (Icon::ChevronUp, w.s("md-less")) } else { (Icon::ChevronDown, words) };
    format!(
        r#"<div data-key="more-button">{}</div>"#,
        ghost(act, Some(icon), &words, &format!(r#"aria-expanded="{open}" {attrs}"#))
    )
}

/// Everything one file can hold.
fn details(w: &W, m: &Model, file: &Loaded, draft: &Draft) -> String {
    let id = file.id;
    let (main, more) = fields::family_fields(file.family, |f| file.format.has(f));
    let edited = s::changed_fields(file, draft);
    let field = |f: &&str| {
        control(
            w,
            Control {
                scope: 'f',
                id,
                field: f,
                family: file.family,
                value: draft.tags.fields.get(*f).map_or("", String::as_str),
                mixed: false,
                edited: edited.contains(*f),
                required: file.format.required.iter().any(|r| r == f),
            },
        )
    };
    let pictures = &draft.tags.pictures;
    let front = s::cover_of(pictures).cloned();
    let face = if file.format.covers() {
        cover_box(w, m, 'f', id, front.as_slice(), 0, 1)
    } else if let Some(preview) = &file.preview {
        still(m, m.pictures.get(&preview.data), &w.s("md-comic-cover"))
    } else if file.family == Family::Image {
        still(m, m.previews.get(&id), "")
    } else {
        String::new()
    };
    let open = m.more_files.contains(&id);
    let hidden = more.iter().filter(|f| draft.tags.fields.contains_key(**f)).count()
        + draft.tags.custom.len()
        + pictures.len().saturating_sub(usize::from(front.is_some()));
    let main: String = main.iter().map(field).collect();
    let mut out = format!(r#"<div class="md-top-row" data-key="top">{face}<div class="md-grid">{main}</div></div>"#);
    if open {
        let _ =
            write!(out, r#"<div class="md-grid" data-key="more">{}</div>"#, more.iter().map(field).collect::<String>());
        if file.format.pictures == "types" {
            out += &other_pictures(w, m, id, pictures);
        }
        if file.format.custom {
            out += &custom_tags(w, id, draft);
        }
    }
    if !more.is_empty() || file.format.custom {
        let words = if hidden > 0 { w.n("md-more-filled", hidden) } else { w.s("md-more") };
        out += &more_button(w, "more-file", open, words, &format!(r#"data-i="{id}" data-fk="more-{id}""#));
    }
    let name = draft.name.as_deref().unwrap_or(&file.name);
    let _ = write!(
        out,
        r#"<div class="md-field md-name" data-key="name"><span class="md-label"><label for="md-name-{id}">{}</label></span><input class="md-input" type="text" id="md-name-{id}" data-fk="md-name-{id}" data-f="file-name" data-i="{id}" value="{}" spellcheck="false" autocomplete="off" dir="auto"><p class="t-meta"><bdi>{}</bdi></p><p class="t-meta">{}</p></div>"#,
        w.s("md-file-name"),
        esc(name),
        esc(&info_line(&file.info, file.size)),
        w.s("md-semicolons")
    );
    out
}

struct Row<'a> {
    file: &'a Loaded,
    draft: &'a Draft,
    at: usize,
    numbered: bool,
    changed: bool,
    show_thumb: bool,
}

fn row(w: &W, m: &Model, r: Row) -> String {
    let Row { file, draft, at, numbered, changed, show_thumb } = r;
    let (id, family) = (file.id, file.family);
    let l = layout(family);
    let fields = &draft.tags.fields;
    let of = |f: &str| fields.get(f).map_or("", String::as_str);
    let name = if of("title").is_empty() { &file.name } else { of("title") };
    let stem =
        file.name.rfind('.').filter(|d| file.name.len() - d <= 9).map_or(file.name.as_str(), |d| &file.name[..d]);
    let input = |f: &str, holder: &str, class: &str, more: &str| {
        format!(
            r#"<input class="md-input {class}" type="text" data-f="field" data-field="{f}" data-i="{id}" data-fk="md-r{id}-{f}" aria-label="{}" placeholder="{}" value="{}" autocomplete="off" {more}>"#,
            w.label(f, family),
            esc(holder),
            esc(of(f))
        )
    };
    let tick = if m.picked.contains(&id) { " checked" } else { "" };
    let mut out = format!(
        r#"<li data-key="row-{id}" data-row="{id}" class="md-row"><div class="md-row-line"><span class="md-row-main"><label class="md-tick"><input type="checkbox" data-slot="checkbox" data-act="tick" data-i="{id}" data-fk="tick-{id}" aria-label="{}"{tick}></label>"#,
        w.fill("md-select", &[("name", name)])
    );
    if let Some(order) = l.order {
        let _ = write!(
            out,
            r#"<button type="button" class="md-grip" data-grip="{id}" data-fk="grip-{id}" aria-label="{}">{}</button>"#,
            w.fill("md-grip", &[("name", name)]),
            markup(Icon::GripVertical, "")
        );
        if numbered {
            let _ = write!(out, r#"<span class="md-number">{}</span>"#, esc(of(order)));
        } else {
            out += &input(order, "–", "md-number", r#"inputmode="numeric" dir="ltr""#);
        }
    }
    if show_thumb {
        let url = match s::cover_of(&draft.tags.pictures).or(file.preview.as_ref()) {
            Some(p) => m.pictures.get(&p.data),
            None => m.previews.get(&id),
        };
        out += &thumb(m, url);
    }
    out += &input("title", stem, "md-title", r#"dir="auto""#);
    out += r#"</span><span class="md-row-rest">"#;
    if l.row.contains(&"artist") {
        let holder = if of("albumArtist").is_empty() {
            w.0.say(label_key("artist", family))
        } else {
            of("albumArtist").to_owned()
        };
        out += &input("artist", &holder, "md-artist", r#"dir="auto""#);
    } else {
        let _ = write!(out, r#"<span class="t-meta md-file" dir="auto">{}</span>"#, esc(&file.name));
    }
    let saved = m.saved_as.get(&id).is_some_and(|d| m.doc().drafts.get(&id) == Some(d));
    let state = changed.then(|| w.s(if saved { "md-saved" } else { "md-edited" }));
    let open = m.open.contains(&id);
    let chevron = if open { Icon::ChevronUp } else { Icon::ChevronDown };
    let _ = write!(
        out,
        r#"<span class="md-state">{}</span>{}{}</span>"#,
        state.map_or(String::new(), |state| format!(
            r#"<span title="{state}">{}<span class="sr-only">{state}</span></span>"#,
            markup(if saved { Icon::Check } else { Icon::PencilLine }, "")
        )),
        icon_button(
            "toggle",
            chevron,
            &w.fill(if open { "md-close" } else { "md-open" }, &[("name", name)]),
            &format!(r#"aria-expanded="{open}" data-i="{id}" data-fk="toggle-{id}""#)
        ),
        icon_button(
            "row-menu",
            Icon::MoreHorizontal,
            &w.fill("md-row-menu", &[("name", name)]),
            &format!(r#"aria-haspopup="menu" data-i="{id}" data-fk="menu-{id}""#)
        ),
    );
    if let Some(new) = &draft.name {
        let _ = write!(
            out,
            r#"<span class="t-meta md-renamed" dir="auto">{}</span>"#,
            w.fill("md-renamed", &[("name", new)])
        );
    }
    out += "</div>";
    if open {
        let _ = write!(out, r#"<div class="md-open">{}</div>"#, details(w, m, file, draft));
    }
    let _ = at;
    out + "</li>"
}

/// The name a group goes by: its album or show while its files agree on one, and otherwise its kind.
pub fn group_title(w: &W, m: &Model, group: &Group) -> String {
    let field = match group.family {
        Family::Audio => Some("album"),
        Family::Video => Some("show"),
        _ => None,
    };
    let name = field.and_then(|f| s::shared_value(m.doc(), &m.files, &group.files, f)).filter(|n| !n.is_empty());
    name.unwrap_or_else(|| w.0.say(&group.family.label()))
}

fn group(w: &W, m: &Model, g: &Group, changed: &std::collections::HashSet<Id>) -> String {
    let id = g.id;
    let doc = m.doc();
    let l = layout(g.family);
    let single = g.files.len() == 1;
    let title = esc(&group_title(w, m, g));
    let count = if single {
        String::new()
    } else {
        format!(r#"<p class="t-meta">{}</p>"#, w.n(g.family.counted(), g.files.len()))
    };
    let tools = button(
        "tools",
        Some(Icon::Wrench),
        &w.s("md-tools"),
        &format!(r#"aria-haspopup="menu" data-g="{id}" data-fk="tools-{id}""#),
    );
    let mut out = format!(
        r#"<section class="md-group" data-key="group-{id}" data-family="{}"><div class="md-head"><div><h2 class="md-album" dir="auto">{title}</h2>{count}</div>{tools}</div>"#,
        g.family.name()
    );
    if single {
        if let Some((file, draft)) = m.files.get(&g.files[0]).zip(doc.drafts.get(&g.files[0])) {
            let _ = write!(
                out,
                r#"<div class="md-single" data-key="single-{}">{}</div>"#,
                file.id,
                details(w, m, file, draft)
            );
        }
        return out + "</section>";
    }
    let selected = m.selected(id);
    let targets = m.targets(id);
    let supported = s::supported(&m.files, &targets);
    let (covers, without) = s::shared_covers(doc, &targets);
    let parts = s::parts_of(doc, g);
    let discs = parts.iter().any(|p| *p != parts[0]);
    let applies =
        if selected.is_empty() { w.n("md-applies-all", g.files.len()) } else { w.n("md-applies-some", selected.len()) };
    let clear = if selected.is_empty() {
        String::new()
    } else {
        ghost("unpick", None, &w.s("md-clear-selection"), &format!(r#"data-g="{id}""#))
    };
    let _ = write!(
        out,
        r#"<div class="md-applies" data-key="applies"><p class="t-body" aria-live="polite">{applies}</p>{clear}</div>"#
    );

    let (main, more) = fields::family_fields(g.family, |f| supported.contains(f));
    let per_file = |f: &str| l.row.contains(&f) || l.order == Some(f) || l.total == Some(f);
    let rest = main.iter().chain(&more).filter(|f| !l.shared.contains(f) && !per_file(f));
    let shared = |field: &&str| {
        let value = s::shared_value(doc, &m.files, &targets, field);
        control(
            w,
            Control {
                scope: 'g',
                id,
                field,
                family: g.family,
                value: value.as_deref().unwrap_or_default(),
                mixed: value.is_none(),
                edited: false,
                required: false,
            },
        )
    };
    let open = m.more_groups.contains(&id);
    let has_cover = matches!(g.family, Family::Audio | Family::Video)
        && g.files.iter().any(|f| m.files.get(f).is_some_and(|f| f.format.covers()));
    let cover = if has_cover { cover_box(w, m, 'g', id, &covers, without, targets.len()) } else { String::new() };
    let mut grid: String = l.shared.iter().filter(|f| supported.contains(**f)).map(shared).collect();
    if open {
        grid.extend(rest.map(shared));
    }
    let offer = (without > 0 && targets.len() == g.files.len())
        .then(|| {
            m.offers.iter().find(|(folder, ..)| {
                g.files.iter().all(|f| {
                    let of = m.files.get(f).map_or("", |f| f.folder.as_str());
                    s::album_folder(of) == s::album_folder(folder)
                })
            })
        })
        .flatten()
        .map(|(_, picked, name)| {
            format!(
                r#"<div class="md-line"><p class="t-body">{}</p>{}</div>"#,
                w.fill("md-cover-offer", &[("name", name)]),
                ghost("cover-offer", None, &w.s("md-cover-offer-use"), &format!(r#"data-g="{id}" data-i="{picked}""#))
            )
        })
        .unwrap_or_default();
    let more_words = w.s("md-more");
    let _ = write!(
        out,
        r#"<div class="md-top-row" data-key="shared">{cover}<div class="md-shared"><div class="md-grid">{grid}</div>{offer}{}</div></div>"#,
        more_button(w, "more-group", open, more_words, &format!(r#"data-g="{id}" data-fk="more-g{id}""#))
    );

    if l.order.is_some() {
        let numbering = g.numbering;
        let hint = w.s(if numbering.is_some() { "md-number-on" } else { "md-number-off" });
        let _ = write!(
            out,
            r#"<div class="md-numbering" data-key="numbering">{}"#,
            switch(
                "number-by-order",
                &w.s("md-number-by-order"),
                numbering.is_some(),
                &hint,
                &format!(r#"data-g="{id}" data-fk="order-{id}""#)
            )
        );
        if let Some(n) = numbering {
            let _ = write!(
                out,
                r#"<div class="md-line" data-key="options"><div class="md-field md-start"><span class="md-label"><label for="md-start-{id}">{}</label></span><input class="md-input" type="number" min="0" step="1" id="md-start-{id}" data-fk="md-start-{id}" data-f="start" data-g="{id}" value="{}" dir="ltr"></div>"#,
                w.s("md-number-start"),
                n.start
            );
            if l.total.is_some() {
                out += &switch(
                    "totals",
                    &w.s("md-number-totals"),
                    n.totals,
                    "",
                    &format!(r#"data-g="{id}" data-fk="totals-{id}""#),
                );
            }
            if discs {
                out += &switch(
                    "restart",
                    &w.s("md-number-restart"),
                    n.restart,
                    "",
                    &format!(r#"data-g="{id}" data-fk="restart-{id}""#),
                );
            }
            out += "</div>";
        }
        out += "</div>";
    }

    let show_thumbs = match g.family {
        Family::Audio => covers.len() > 1,
        Family::Video => !covers.is_empty(),
        Family::Document => false,
        _ => true,
    };
    let all = if selected.len() == g.files.len() { " checked" } else { "" };
    let _ = write!(
        out,
        r#"<div class="md-list" data-key="list"><label class="md-all"><span class="md-tick"><input type="checkbox" data-slot="checkbox" data-f="all" data-g="{id}" data-fk="all-{id}"{all}></span><span class="t-meta">{}</span></label><ol>"#,
        w.s("md-select-all")
    );
    for (at, file) in g.files.iter().enumerate() {
        let Some((file, draft)) = m.files.get(file).zip(doc.drafts.get(file)) else { continue };
        if discs && (at == 0 || parts[at] != parts[at - 1]) {
            let number = parts[at].to_string();
            let _ = write!(
                out,
                r#"<li class="md-disc t-label" data-key="disc-{at}">{}</li>"#,
                w.fill("md-disc-heading", &[("number", &number)])
            );
        }
        out += &row(
            w,
            m,
            Row {
                file,
                draft,
                at,
                numbered: g.numbering.is_some(),
                changed: changed.contains(&file.id),
                show_thumb: show_thumbs,
            },
        );
    }
    out + "</ol></div></section>"
}

/// Files that something went wrong with, each with why.
fn problems(w: &W, list: &[Problem], title: &str, key: &str) -> String {
    if list.is_empty() {
        return String::new();
    }
    let rows: String = list
        .iter()
        .map(|p| {
            format!(r#"<li class="t-meta"><bdi>{}</bdi> {}</li>"#, esc(&p.name), w.s(&["md-fail-", &p.reason].concat()))
        })
        .collect();
    format!(
        r#"<div class="md-notice" role="alert" data-key="{key}">{}<div><p class="t-body">{}</p><ul>{rows}</ul></div></div>"#,
        markup(Icon::AlertTriangle, ""),
        w.s(title)
    )
}

fn notes(w: &W, m: &Model) -> String {
    let mut out = String::new();
    if m.reading > 0 {
        let _ =
            write!(out, r#"<p class="t-meta" role="status" data-key="reading">{}</p>"#, w.n("md-reading", m.reading));
    }
    if !m.refused.is_empty() {
        let names: Vec<String> = m.refused.iter().map(|n| format!("<bdi>{}</bdi>", esc(n))).collect();
        let _ = write!(
            out,
            r#"<div class="md-notice" role="alert" data-key="refused">{}<div><p class="t-body">{}</p><p class="t-meta">{}</p></div></div>"#,
            markup(Icon::AlertTriangle, ""),
            w.s("md-refused"),
            names.join(", ")
        );
    }
    out + &problems(w, &m.problems, "md-could-not-open", "open")
}

/// How the files are saved: only the choices that these files have.
fn saving(w: &W, m: &Model) -> String {
    if m.files.is_empty() {
        return String::new();
    }
    let files: Vec<&Loaded> = m.files.values().collect();
    let settings = &m.settings;
    let in_place = files.iter().any(|f| f.in_place);
    let save_as = if settings.save_as == "original" && !in_place { "zip" } else { &settings.save_as };
    let list = |key: &str, title: &str, value: &str, options: Vec<(String, String)>, hints: String| {
        let attrs = format!(r#"id="md-{key}" data-fk="md-{key}" data-f="{key}""#);
        format!(
            r#"<div class="md-field" data-key="{key}"><span class="md-label"><label for="md-{key}">{title}</label></span>{}{hints}</div>"#,
            select(&attrs, value, &options)
        )
    };
    let option = |value: &str, key: &str| (value.to_owned(), w.0.say(key));
    let mut out = String::new();
    if files.len() > 1 || in_place {
        let mut options = vec![option("zip", "md-save-zip"), option("separate", "md-save-separate")];
        if in_place {
            options.push(option("original", "md-save-original"));
        }
        let mut hints = String::new();
        if save_as != "separate" && files.iter().any(|f| f.from.is_some()) {
            let _ = write!(hints, r#"<p class="t-meta">{}</p>"#, w.s("md-save-archive"));
        }
        if save_as == "original" {
            let loose = files.iter().filter(|f| !f.in_place).count();
            let words = if loose > 0 { w.n("md-save-original-loose", loose) } else { w.s("md-save-original-hint") };
            let _ = write!(hints, r#"<p class="t-meta">{words}</p>"#);
        }
        out += &list("save-as", &w.s("md-save-as"), save_as, options, hints);
    }
    if files.iter().any(|f| f.format.covers()) {
        let options = save::COVER_LIMITS
            .iter()
            .map(|&px| {
                let words = if px == 0 {
                    w.0.say("md-cover-limit-none")
                } else {
                    w.0.fill("md-cover-limit-px", &[("px", &px.to_string())])
                };
                (px.to_string(), words)
            })
            .collect();
        out += &list("cover-limit", &w.s("md-cover-limit"), &settings.cover_limit.to_string(), options, String::new());
    }
    if files.iter().any(|f| matches!(f.format.id.as_str(), "mp3" | "aac" | "wav" | "aiff")) {
        let options = vec![option("keep", "md-id3-keep"), option("2.3", "md-id3-23"), option("2.4", "md-id3-24")];
        out += &list("id3", &w.s("md-id3"), &settings.id3, options, String::new());
    }
    if files.iter().any(|f| matches!(f.format.id.as_str(), "mp3" | "aac")) {
        let options = vec![
            option("keep", "md-id3v1-keep"),
            option("always", "md-id3v1-always"),
            option("never", "md-id3v1-never"),
        ];
        out += &list("id3v1", &w.s("md-id3v1"), &settings.id3v1, options, String::new());
    }
    let failed = m.report.as_ref().map(|r| problems(w, &r.failed, "md-could-not-save", "save")).unwrap_or_default();
    let title = w.s("md-saving");
    let section = if out.is_empty() {
        String::new()
    } else {
        format!(
            r#"<section class="md-settings" data-key="settings"><h2 class="t-label">{title}</h2><div class="md-grid">{out}</div></section>"#
        )
    };
    section + &failed
}

/// Undo, how much has changed, and Save, in reach however long the list is.
fn bar(w: &W, m: &Model, changed: usize) -> String {
    if m.files.is_empty() {
        return String::new();
    }
    let status = match (m.saving, &m.report) {
        (Some((done, total)), _) => {
            w.fill("md-save-progress", &[("done", &done.to_string()), ("total", &total.to_string())])
        }
        (None, Some(r)) if r.saved > 0 => {
            w.n(if r.original { "md-saved-original" } else { "md-saved-copies" }, r.saved)
        }
        _ if changed > 0 => {
            w.fill("md-changed", &[("changed", &changed.to_string()), ("total", &m.files.len().to_string())])
        }
        _ => w.s("md-no-changes"),
    };
    let off = |yes: bool| if yes { "disabled" } else { "" };
    let busy = if m.saving.is_some() { r#" aria-busy="true""# } else { "" };
    format!(
        r#"<div class="md-bar" role="toolbar" aria-label="{}" data-key="bar">{}{}<span class="md-status" role="status">{status}</span><button type="button" data-slot="button" data-variant="primary" class="{PRIMARY}" data-act="save" data-fk="save" {}{busy}>{}<span>{}</span></button></div>"#,
        w.s("md-save-bar"),
        icon_button(
            "undo",
            Icon::Undo2,
            &w.s("md-undo"),
            &[r#"data-fk="undo" "#, off(m.history.past.is_empty())].concat()
        ),
        icon_button(
            "redo",
            Icon::Redo2,
            &w.s("md-redo"),
            &[r#"data-fk="redo" "#, off(m.history.future.is_empty())].concat()
        ),
        off(changed == 0 || m.saving.is_some()),
        markup(Icon::Save, ""),
        w.s("md-save")
    )
}

pub fn page(tool: &Tool, m: &Model) -> Page {
    let w = W(tool);
    let changed = m.changed();
    let mut groups: String = m.doc().groups.iter().map(|g| group(&w, m, g, &changed)).collect();
    if !m.files.is_empty() {
        let genres: String = fields::GENRES.split('|').fold(String::new(), |mut out, g| {
            let _ = write!(out, r#"<option value="{}"></option>"#, esc(g));
            out
        });
        let _ = write!(groups, r#"<datalist id="md-genres" data-key="genres">{genres}</datalist>"#);
    }
    Page { notes: notes(&w, m), groups, saving: saving(&w, m), bar: bar(&w, m, changed.len()) }
}
