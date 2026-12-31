//! The bingo pages as html, written once for both sides: the server draws the first paint with these, and the browser
//! draws again with them when something changes.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::Deserialize;

use super::sync::{Owner, Saving, View};
use super::{Card, Cell, Face, Goal, Kind, Play, Setup};
use crate::calc::html::esc;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, markup};
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM, GHOST_SM, PRIMARY};
use crate::ui::history::{switch_class, tab_class, thumb_class};

pub const LABEL: &str = "text-sm font-medium leading-snug text-site-text";
pub const INPUT: &str = "flex h-11 w-full min-w-0 rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted";
const AREA: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text";

/// Winning cards named one by one; past this the rest are counted.
const NAMED_WINNERS: usize = 30;
/// Past this many a list gets a search.
pub const SEARCH_FROM: usize = 9;
const VISIBILITIES: [&str; 4] = ["PRIVATE", "INVITED", "UNLISTED", "PUBLIC"];

/// What a page is written with: the words, where the library is in this language, and who reads.
pub struct Ctx {
    pub t: T,
    /// `/tools/bingo`, with the address's language.
    pub home: String,
    pub session: bool,
}

impl Ctx {
    pub fn new(home: String, session: bool) -> Ctx {
        Ctx { t: use_t("toolbox"), home, session }
    }

    pub fn s(&self, key: &str, english: &'static str) -> String {
        esc(self.t.s(key, english))
    }

    pub fn name(&self, title: &str) -> String {
        let title = super::trim(title);
        if title.is_empty() { self.t.s("bingo-untitled", "Untitled set").to_owned() } else { title.to_owned() }
    }

    pub fn login(&self, back: &str) -> String {
        let mut out = String::from("/login?callbackURL=");
        for byte in back.bytes() {
            match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(byte as char),
                _ => {
                    let _ = write!(out, "%{byte:02X}");
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Primary,
    Default,
    Ghost,
}

pub fn button(look: Look, act: &str, icon: Option<Icon>, label: &str, attrs: &str) -> String {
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

pub fn icon_button(act: &str, icon: Icon, label: &str, attrs: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{GHOST_ICON_SM} bg-icon" data-act="{act}" aria-label="{label}" title="{label}" {attrs}>{}</button>"#,
        markup(icon, ""),
        label = esc(label)
    )
}

fn link(href: &str, class: &str, body: &str) -> String {
    format!(r#"<a class="{class}" href="{}">{body}</a>"#, esc(href))
}

pub fn alert(words: &str) -> String {
    format!(
        r#"<p role="alert" class="t-body text-site-danger bg-alert">{}<span>{words}</span></p>"#,
        markup(Icon::AlertTriangle, "")
    )
}

fn empty(title: &str, about: &str, action: &str) -> String {
    let action = if action.is_empty() { String::new() } else { format!(r#"<div>{action}</div>"#) };
    format!(
        r#"<div class="bg-empty"><p class="t-heading">{title}</p><p class="t-body text-site-text-muted">{about}</p>{action}</div>"#
    )
}

fn label(of: &str, words: &str) -> String {
    format!(r#"<label class="{LABEL}" for="{of}">{words}</label>"#)
}

fn field(name: &str, words: &str, kind: &str, value: &str, attrs: &str, hint: &str) -> String {
    let (described, hint) = if hint.is_empty() {
        (String::new(), String::new())
    } else {
        (
            format!(r#"aria-describedby="bg-{name}-hint""#),
            format!(r#"<p id="bg-{name}-hint" class="t-meta">{hint}</p>"#),
        )
    };
    format!(
        r#"<div class="bg-field" data-field="{name}">{}<input id="bg-{name}" class="{INPUT}" type="{kind}" data-f="{name}" value="{}" autocomplete="off" {attrs} {described}>{hint}</div>"#,
        label(&format!("bg-{name}"), words),
        esc(value)
    )
}

pub fn switch(name: &str, words: &str, on: bool, hint: &str) -> String {
    let (described, hint) = if hint.is_empty() {
        (String::new(), String::new())
    } else {
        (
            format!(r#" aria-describedby="bg-{name}-hint""#),
            format!(r#"<span id="bg-{name}-hint" class="t-meta">{hint}</span>"#),
        )
    };
    format!(
        r#"<div class="flex min-h-11 items-center gap-3" data-field="{name}"><button type="button" role="switch" aria-checked="{on}" aria-labelledby="bg-{name}-label"{described} data-f="{name}" data-slot="switch" class="{}"><span aria-hidden="true" class="{}"></span></button><span class="flex min-w-0 flex-col"><span id="bg-{name}-label" class="t-body">{words}</span>{hint}</span></div>"#,
        switch_class(on),
        thumb_class(on)
    )
}

/// A row of choices, one of them on: filled and ticked, so it is not told by colour alone.
pub fn chips(name: &str, words: &str, value: &str, options: &[(&str, String)]) -> String {
    let buttons: String = options
        .iter()
        .map(|(id, shown)| {
            format!(
                r#"<button type="button" class="bg-chip" data-act="chip" data-chip="{name}" data-id="{id}" aria-pressed="{}">{}<span>{shown}</span></button>"#,
                *id == value,
                markup(Icon::Check, "")
            )
        })
        .collect();
    format!(r#"<div class="bg-chips" role="group" aria-label="{words}" data-chips="{name}">{buttons}</div>"#)
}

fn chip_field(name: &str, words: &str, value: &str, options: &[(&str, String)]) -> String {
    format!(
        r#"<div class="bg-field"><span aria-hidden="true" class="{LABEL}">{words}</span>{}</div>"#,
        chips(name, words, value, options)
    )
}

pub fn tabs(name: &str, words: &str, at: &str, options: &[(&str, String)]) -> String {
    let buttons: String = options
        .iter()
        .map(|(id, shown)| {
            let on = *id == at;
            format!(
                r#"<button type="button" role="tab" id="bg-tab-{id}" aria-controls="bg-panel-{id}" aria-selected="{on}" tabindex="{}" data-tab="{id}" class="{}"><span class="relative z-1">{shown}</span></button>"#,
                if on { 0 } else { -1 },
                tab_class(on)
            )
        })
        .collect();
    format!(
        r#"<div role="tablist" aria-label="{words}" data-tabs="{name}" data-f="{name}" data-value="{at}" class="bg-tabs">{buttons}</div>"#
    )
}

pub fn panel(of: &str, id: &str, shown: bool, body: &str) -> String {
    let hidden = if shown { "" } else { " hidden" };
    format!(
        r#"<div class="bg-panel" id="bg-panel-{id}" role="tabpanel" aria-labelledby="bg-tab-{id}" data-panel="{of}:{id}"{hidden}>{body}</div>"#
    )
}

/* ── A card ───────────────────────────────────────────────────────────────────────────────────────────────────────── */

pub struct Marks<'a> {
    pub marked: &'a BTreeSet<usize>,
    pub locked: &'a BTreeSet<usize>,
    pub won: &'a [usize],
}

/// What a card says that is not its squares.
pub struct Heads<'a> {
    pub title: &'a str,
    pub header: &'a str,
    pub free_text: &'a str,
    pub accent: &'a str,
    pub seed: &'a str,
}

impl<'a> From<&'a Setup> for Heads<'a> {
    fn from(s: &'a Setup) -> Self {
        Heads { title: &s.title, header: &s.header, free_text: &s.free_text, accent: &s.accent, seed: &s.seed }
    }
}

pub fn free_label(c: &Ctx, typed: &str) -> String {
    let typed = super::trim(typed);
    if typed.is_empty() { c.t.s("bingo-free-default", "Free").to_owned() } else { typed.to_owned() }
}

pub fn card_name(c: &Ctx, index: usize) -> String {
    c.t.with("bingo-card-n", "Card {{n}}", &[("n", &(index + 1))]).into_owned()
}

pub fn set_code(c: &Ctx, seed: &str) -> String {
    c.t.with("bingo-set-code", "Set {{code}}", &[("code", &seed)]).into_owned()
}

/// One card, sized to its box. With `marks`, its squares are toggles.
pub fn card(c: &Ctx, card: &Card, index: usize, heads: &Heads, marks: Option<&Marks>) -> String {
    let title = super::trim(heads.title);
    let header = super::trim(heads.header);
    let letters = super::header_letters(header, card.cols);
    let ratio = super::cell_ratio(card.cols);
    let free = free_label(c, heads.free_text);
    let mut out = format!(
        r#"<div class="bingo-card" style="--bingo-cols:{};--bingo-ratio:{ratio};--bingo-accent:{};--bingo-accent-ink:{}"><div class="bingo-card__sheet">"#,
        card.cols,
        esc(heads.accent),
        super::ink_on(heads.accent)
    );
    if !title.is_empty() {
        let size = super::title_size(title);
        let _ = write!(
            out,
            r#"<div class="bingo-card__title" dir="auto" style="font-size:{size}cqw">{}</div>"#,
            esc(title)
        );
    }
    if !header.is_empty() && letters.is_none() {
        let size = (80.0 / super::estimate_width(header).max(1.0)).min(5.6);
        let _ = write!(
            out,
            r#"<div class="bingo-card__banner" dir="auto" style="font-size:{size}cqw">{}</div>"#,
            esc(header)
        );
    }
    let _ = write!(out, r#"<div role="table" dir="ltr" aria-label="{}">"#, esc(&card_name(c, index)));
    if let Some(letters) = letters {
        out.push_str(r#"<div role="row" class="bingo-card__row">"#);
        for letter in letters {
            let _ = write!(
                out,
                r#"<span role="columnheader" class="bingo-card__letter">{}</span>"#,
                esc(&letter.to_string())
            );
        }
        out.push_str("</div>");
    }
    out.push_str(r#"<div role="rowgroup" class="bingo-card__body">"#);
    for (r, row) in card.cells.chunks(card.cols.max(1)).enumerate() {
        out.push_str(r#"<div role="row" class="bingo-card__row">"#);
        for (col, cell) in row.iter().enumerate() {
            let i = r * card.cols + col;
            let (kind, text) = match cell {
                Cell::Blank => {
                    out.push_str(r#"<div role="cell" class="bingo-card__cell" data-type="blank"></div>"#);
                    continue;
                }
                Cell::Free => ("free", free.as_str()),
                Cell::Item { value } => ("item", value.as_str()),
            };
            let fit = super::fit_text(text, super::max_fit(text), ratio, &super::estimate_width);
            let marked = marks.is_some_and(|m| *cell == Cell::Free || m.marked.contains(&i));
            let won = marks.is_some_and(|m| m.won.contains(&i));
            let lines: Vec<String> =
                fit.lines.iter().map(|line| format!(r#"<span dir="auto">{}</span>"#, esc(line))).collect();
            let lines = lines.join(" ");
            let face = format!(
                r#"class="bingo-card__face"{} style="--bingo-fit:{}""#,
                if marked { " data-marked" } else { "" },
                fit.size
            );
            let won = if won { " data-won" } else { "" };
            let _ = write!(out, r#"<div role="cell" class="bingo-card__cell" data-type="{kind}"{won}>"#);
            if marks.is_some_and(|m| matches!(cell, Cell::Item { .. }) && !m.locked.contains(&i)) {
                let _ = write!(
                    out,
                    r#"<button type="button" aria-pressed="{marked}" aria-label="{}" data-act="square" data-cell="{i}" {face}>{lines}</button>"#,
                    esc(text)
                );
            } else {
                let said = if marked {
                    format!(r#"<span class="sr-only">{}</span>"#, c.s("bingo-marked", "Marked"))
                } else {
                    String::new()
                };
                let _ = write!(out, "<div {face}>{lines}{said}</div>");
            }
            out.push_str("</div>");
        }
        out.push_str("</div>");
    }
    let _ = write!(
        out,
        r#"</div></div><div class="bingo-card__foot"><span>{}</span><span>{}</span></div></div></div>"#,
        esc(&card_name(c, index)),
        esc(&set_code(c, heads.seed))
    );
    out
}

/// Previous and next card, and where you are between them.
pub fn pager(c: &Ctx, index: usize, count: usize) -> String {
    let of = c.t.with("bingo-card-of", "Card {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &count)]);
    let off = |yes: bool| if yes { "disabled" } else { "" };
    format!(
        r#"<div class="bg-pager">{}<span class="t-body tabular-nums" aria-live="polite">{}</span>{}</div>"#,
        icon_button("prev", Icon::ChevronLeft, c.t.s("bingo-prev", "Previous card"), off(index == 0)),
        esc(&of),
        icon_button("next", Icon::ChevronRight, c.t.s("bingo-next", "Next card"), off(index + 1 >= count)),
    )
}

/* ── The library ──────────────────────────────────────────────────────────────────────────────────────────────────── */

/// What a new set can start as: an empty word set, the two number games, and three filled lists.
pub fn templates(c: &Ctx) -> Vec<(&'static str, String, Setup)> {
    let t = c.t;
    let filled = |id: &'static str, label: &str, accent: &str, text: &str| {
        let setup = Setup { title: label.to_owned(), accent: accent.into(), text: text.into(), ..Setup::default() };
        (id, label.to_owned(), setup)
    };
    let mut balls75 = filled("75", t.s("bingo-kind-75", "75-ball"), "#1d4ed8", "");
    balls75.2.kind = Kind::Balls75;
    let mut balls90 = filled("90", t.s("bingo-kind-90", "90-ball"), "#a21a4c", "");
    balls90.2.kind = Kind::Balls90;
    balls90.2.header = String::new();
    vec![
        ("blank", t.s("bingo-new-blank", "Blank").to_owned(), Setup::default()),
        balls75,
        balls90,
        filled(
            "trip",
            t.s("bingo-example-trip", "Road trip"),
            "#1c6b48",
            t.s("bingo-example-trip-list", "Red car\nRoad works\nCow\nCaravan\nPolice car\nTunnel\nSomeone asks for food\nMotorbike\nBridge\nHorse\nTractor\nWrong turn\nAre we there yet?\nPetrol station\nAeroplane\nRiver\nDog in a car\nRainbow\nTraffic jam\nSinging along\nWindmill\nLorry with a face\nToilet stop\nSheep\nHot air balloon\nRoundabout\nYellow car\nCastle\nTrain\nSomeone falls asleep"),
        ),
        filled(
            "meeting",
            t.s("bingo-example-meeting", "Video meeting"),
            "#5b3fa0",
            t.s("bingo-example-meeting-list", "You are on mute\nCan everyone see my screen?\nDog barks\nSorry, go ahead\nLet us circle back\nSomeone joins late\nChild walks in\nFrozen face\nCan you hear me?\nQuick win\nTake it offline\nWrong window shared\nTyping noises\nAwkward silence\nNext slide, please\nDoorbell rings\nHard stop at the hour\nWho just joined?\nEcho\nCamera off\nLow hanging fruit\nCoffee refill\nLet me share my screen\nI will follow up by email\nTwo people talk at once\nCat on the keyboard\nThis could be an email\nMy internet is slow\nAny other business?\nRunning five minutes over"),
        ),
        filled(
            "film",
            t.s("bingo-example-film", "Film night"),
            "#8a5a00",
            t.s("bingo-example-film-list", "Car chase\nSlow motion\nSomeone says the title\nHero walks from an explosion\nPhone has no signal\nVillain explains the plan\nTraining montage\nFake name\nDramatic rain\nOne last job\nSplit up to search\nA mirror scare\nThe dog survives\nMaking a toast\nFlashback\nBreaking the fourth wall\nCountdown timer\nSomeone falls in water\nDisguise\nA map on the wall\nRooftop scene\nBroken glass\nA kiss\nSpit take\nSecret door\nSunset\nLast second rescue\nCameo\nSomeone faints\nSequel hint"),
        ),
    ]
}

/// A set too short for a card yet: the grid it will fill.
fn blank_card() -> Card {
    Card { rows: 5, cols: 5, cells: vec![Cell::Blank; 25] }
}

/// The first card of a set, cropped: what the set looks like, not something to read.
pub fn thumb(c: &Ctx, face: &Face, plus: bool) -> String {
    let wide = if face.card.as_ref().is_some_and(|k| k.cols == 9) { " data-wide" } else { "" };
    let inner = if plus {
        format!(r#"<span class="bingo-thumb__plus">{}</span>"#, markup(Icon::Plus, ""))
    } else {
        let heads = Heads {
            title: "",
            header: &face.header,
            free_text: &face.free_text,
            accent: &face.accent,
            seed: &face.seed,
        };
        let drawn = face.card.clone().unwrap_or_else(blank_card);
        format!(r#"<span class="bingo-thumb__card">{}</span>"#, card(c, &drawn, 0, &heads, None))
    };
    format!(r#"<span aria-hidden="true" inert class="bingo-thumb"{wide}>{inner}</span>"#)
}

/// Six ways to start, dealt on the table. Pressing one makes the set and opens it.
pub fn start_row(c: &Ctx) -> String {
    let title = c.s("bingo-new", "Start a new set");
    let items: String = templates(c)
        .iter()
        .enumerate()
        .map(|(i, (id, label, setup))| {
            format!(
                r#"<li style="--deal:{i}"><button type="button" class="bingo-start" data-act="start" data-id="{id}">{}<span class="truncate"><bdi>{}</bdi></span></button></li>"#,
                thumb(c, &Face::of(setup), *id == "blank"),
                esc(label)
            )
        })
        .collect();
    format!(
        r#"<section class="bg-table" aria-labelledby="bg-new"><h2 id="bg-new" class="t-label">{title}</h2><ul class="bg-deal">{items}</ul></section>"#
    )
}

/// `BingoSetRow`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub title: String,
    pub visibility: String,
    pub role: String,
    pub updated_at: String,
    pub face: Face,
    pub owner: Option<Owner>,
}

/// A set kept on this device.
#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub setup: Setup,
    pub at: f64,
}

/// The four levels as every page names and draws them.
pub fn visibility(c: &Ctx, level: &str) -> (Icon, String, String) {
    match level {
        "INVITED" => (
            Icon::Users,
            c.s("bingo-vis-invited", "Invited only"),
            c.s("bingo-vis-invited-hint", "Everyone you invite, to edit or to view"),
        ),
        "UNLISTED" => (
            Icon::Link2,
            c.s("bingo-vis-unlisted", "Unlisted"),
            c.s("bingo-vis-unlisted-hint", "Anyone with the link can view"),
        ),
        "PUBLIC" => (
            Icon::Globe,
            c.s("bingo-vis-public", "Public"),
            c.s("bingo-vis-public-hint", "Anyone can view, and it is listed under Public sets"),
        ),
        _ => (
            Icon::Lock,
            c.s("bingo-vis-private", "Private"),
            c.s("bingo-vis-private-hint", "You, and the people you let edit"),
        ),
    }
}

pub fn visibilities() -> &'static [&'static str] {
    &VISIBILITIES
}

fn tile(c: &Ctx, order: usize, id: &str, title: &str, face: &Face, meta: &str) -> String {
    let name = c.name(title);
    let actions = c.t.with("bingo-menu", "Actions for {{name}}", &[("name", &name)]);
    format!(
        r#"<li class="bingo-tile" style="--deal:{order}">{}<div class="flex items-start gap-1"><div class="min-w-0 flex-1">{}<p class="t-meta flex min-w-0 items-center gap-1.5">{meta}</p></div>{}</div></li>"#,
        thumb(c, face, false),
        link(
            &[c.home.as_str(), "/", id].concat(),
            "bingo-tile__link",
            &format!(r#"<bdi class="block truncate">{}</bdi>"#, esc(&name))
        ),
        icon_button(
            "menu",
            Icon::MoreHorizontal,
            &actions,
            &format!(r#"aria-haspopup="menu" aria-expanded="false" data-id="{}""#, esc(id))
        ),
    )
}

pub fn row_tile(c: &Ctx, order: usize, row: &Row) -> String {
    let mut meta = match &row.owner {
        Some(owner) => format!(r#"<bdi class="truncate">{}</bdi>"#, esc(owner.shown())),
        None => {
            let (icon, label, _) = visibility(c, &row.visibility);
            format!(
                r#"<span class="inline-flex shrink-0 items-center gap-1">{}{label}</span>"#,
                markup(icon, "size-3.5")
            )
        }
    };
    if let Some(at) = Moment::read(&row.updated_at) {
        let _ = write!(
            meta,
            r#"<span aria-hidden="true">·</span><time class="shrink-0" datetime="{}" data-ago="">{}</time>"#,
            at.iso(),
            esc(&at.day(Day::Short))
        );
    }
    tile(c, order, &row.id, &row.title, &row.face, &meta)
}

pub fn device_tile(c: &Ctx, order: usize, set: &Device) -> String {
    let meta = format!(
        r#"{}<span class="truncate">{}</span>"#,
        markup(Icon::MonitorSmartphone, "size-3.5 shrink-0"),
        c.s("bingo-on-device", "On this device")
    );
    tile(c, order, &set.id, &set.setup.title, &Face::of(&set.setup), &meta)
}

pub fn home_skeleton() -> String {
    let one = r#"<li aria-hidden="true" class="flex flex-col gap-2"><span class="bg-blank aspect-square w-full"></span><span class="bg-blank h-10 w-3/4"></span></li>"#;
    format!(r#"<ul class="bingo-grid" aria-busy="true">{}</ul>"#, one.repeat(4))
}

pub enum Public<'a> {
    Waiting,
    Failed,
    Sets { rows: &'a [Row], more: bool, loading: bool },
}

/// What the library has read: None for what it has not yet.
pub struct Library<'a> {
    pub tab: &'a str,
    pub search: &'a str,
    pub device: Option<&'a [Device]>,
    /// The account's sets; an error when they could not be loaded.
    pub account: Option<Result<&'a [Row], ()>>,
    pub public: Public<'a>,
}

fn failed(c: &Ctx) -> String {
    format!(
        r#"<div class="flex flex-col items-start gap-3">{}{}</div>"#,
        alert(&c.s("bingo-list-failed", "The sets could not be loaded.")),
        button(Look::Default, "retry", None, &c.s("bingo-retry", "Try again"), "")
    )
}

fn grid(body: &str) -> String {
    format!(r#"<ul class="bingo-grid">{body}</ul>"#)
}

/// How many sets the open tab holds, for the search field.
pub fn total(lib: &Library) -> usize {
    let rows = lib.account.and_then(Result::ok).unwrap_or_default();
    match lib.tab {
        "mine" => rows.iter().filter(|r| r.role == "owner").count() + lib.device.map_or(0, <[Device]>::len),
        "shared" => rows.iter().filter(|r| r.role != "owner").count(),
        _ => 0,
    }
}

/// The tab's sets.
pub fn home_panel(c: &Ctx, lib: &Library) -> String {
    if lib.tab == "public" {
        return match &lib.public {
            Public::Waiting => home_skeleton(),
            Public::Failed => failed(c),
            Public::Sets { rows: [], .. } => empty(
                &c.s("bingo-public-empty", "No public sets yet"),
                &c.s("bingo-public-empty-body", "Open one of your sets, press Share and choose Public to put it here."),
                "",
            ),
            Public::Sets { rows, more, loading } => {
                let tiles: String = rows.iter().enumerate().map(|(i, row)| row_tile(c, i, row)).collect();
                let more = if *more {
                    let attrs = if *loading { "disabled aria-busy=\"true\"" } else { "" };
                    format!(
                        "<div>{}</div>",
                        button(Look::Default, "more", None, &c.s("bingo-more", "Show more"), attrs)
                    )
                } else {
                    String::new()
                };
                grid(&tiles) + &more
            }
        };
    }
    let waiting = lib.device.is_none() || (c.session && lib.account.is_none());
    if waiting {
        return home_skeleton();
    }
    if c.session && matches!(lib.account, Some(Err(()))) {
        return failed(c);
    }
    draw_owned(c, lib)
}

/// The member's and this device's sets, from what is known.
pub fn draw_owned(c: &Ctx, lib: &Library) -> String {
    let rows = lib.account.and_then(Result::ok).unwrap_or_default();
    let device = lib.device.unwrap_or_default();
    let count = total(lib);
    let searching = count >= SEARCH_FROM;
    let wanted = super::trim(lib.search).to_lowercase();
    let matches = |title: &str| !searching || c.name(title).to_lowercase().contains(&wanted);
    let none =
        format!(r#"<p class="t-body text-site-text-muted">{}</p>"#, c.s("bingo-search-none", "No set has that name."));
    let shared = lib.tab == "shared";
    let all = rows.iter().filter(|r| (r.role != "owner") == shared);
    if count == 0 {
        return if shared {
            empty(
                &c.s("bingo-shared-empty", "Nothing shared with you"),
                &c.s("bingo-shared-empty-body", "When someone invites you to a set, it appears here."),
                "",
            )
        } else {
            empty(
                &c.s("bingo-mine-empty", "No sets yet"),
                &c.s("bingo-mine-empty-body", "Pick a card above to start one."),
                "",
            )
        };
    }
    let mut tiles = String::new();
    let mut order = 0;
    if !shared {
        for set in device.iter().filter(|set| matches(&set.setup.title)) {
            tiles.push_str(&device_tile(c, order, set));
            order += 1;
        }
    }
    for row in all.filter(|row| matches(&row.title)) {
        tiles.push_str(&row_tile(c, order, row));
        order += 1;
    }
    if tiles.is_empty() { none } else { grid(&tiles) }
}

pub fn home_tabs(c: &Ctx) -> String {
    let mut options = vec![("mine", c.s("bingo-tab-mine", "Your sets"))];
    if c.session {
        options.push(("shared", c.s("bingo-tab-shared", "Shared with you")));
    }
    options.push(("public", c.s("bingo-tab-public", "Public sets")));
    tabs("library", &c.s("bingo-library", "Bingo sets"), "mine", &options)
}

/// Over the member's tab: what is only on this device.
pub fn device_note(c: &Ctx, count: usize, busy: bool) -> String {
    if count == 0 {
        return String::new();
    }
    if !c.session {
        return format!(
            r#"<p class="t-body text-site-text-muted">{} {}</p>"#,
            link(&c.login("/tools/bingo"), "underline bg-inline", &c.s("bingo-ai-sign-in", "Sign in")),
            c.s("bingo-device-note", "to keep these on your account and share them.")
        );
    }
    let words = c.t.count(
        "bingo-device-count",
        "{{count}} set is only on this device.",
        "{{count}} sets are only on this device.",
        count,
    );
    let attrs = if busy { "disabled aria-busy=\"true\"" } else { "" };
    format!(
        r#"<div class="flex flex-wrap items-center gap-3"><p class="t-body text-site-text-muted">{}</p>{}</div>"#,
        esc(&words),
        button(Look::Default, "keep-all", None, &c.s("bingo-keep", "Save to your account"), attrs)
    )
}

/* ── One set ──────────────────────────────────────────────────────────────────────────────────────────────────────── */

/// Where the set stands: who can open it, and whether what is on the page is kept.
pub fn standing(c: &Ctx, view: &View, saving: Saving, device: bool) -> String {
    let (icon, label, _) = visibility(c, &view.visibility);
    let (icon, label) =
        if device { (Icon::MonitorSmartphone, c.s("bingo-on-device", "On this device")) } else { (icon, label) };
    let mut out = format!(r#"<span class="inline-flex items-center gap-1.5">{}{label}</span>"#, markup(icon, "size-4"));
    if let Some(owner) = view.owner.as_ref().filter(|_| view.role != "owner") {
        let _ = write!(out, r#"<span>{} <bdi>{}</bdi></span>"#, c.s("bingo-by", "By"), esc(owner.shown()));
    }
    let can_edit = !view.viewer();
    if !can_edit {
        let _ = write!(out, "<span>{}</span>", c.s("bingo-view-only", "View only"));
    }
    if can_edit && saving != Saving::Closed {
        let (icon, words) = match saving {
            Saving::Saving => (Icon::LoaderCircle, c.s("bingo-saving", "Saving")),
            Saving::Trying => (Icon::CloudOff, c.s("bingo-trying", "Not saved yet, trying again")),
            _ => (Icon::Check, c.s("bingo-saved", "Saved")),
        };
        let _ = write!(
            out,
            r#"<span role="status" class="inline-flex items-center gap-1.5">{}{words}</span>"#,
            markup(icon, "size-4")
        );
    }
    out
}

pub fn actions(c: &Ctx, view: &View, device: bool, keeping: bool) -> String {
    let mut out = String::new();
    if !view.viewer() && !device {
        out += &button(Look::Primary, "share", Some(Icon::UserPlus), &c.s("bingo-share", "Share"), "");
    }
    if device && c.session {
        let attrs = if keeping { "disabled aria-busy=\"true\"" } else { "" };
        out += &button(Look::Primary, "keep", None, &c.s("bingo-keep-share", "Save and share"), attrs);
    }
    if view.viewer() {
        out += &button(Look::Default, "copy-set", Some(Icon::Copy), &c.s("bingo-make-copy", "Make a copy"), "");
    }
    // A visitor who may only look, was not invited and cannot report has nothing in it.
    let linkable = matches!(view.visibility.as_str(), "UNLISTED" | "PUBLIC");
    if !view.viewer() || view.member || (linkable && c.session) {
        let name = c.name(&view.setup.title);
        let actions = c.t.with("bingo-menu", "Actions for {{name}}", &[("name", &name)]);
        out += &icon_button("menu", Icon::MoreHorizontal, &actions, r#"aria-haspopup="menu" aria-expanded="false""#);
    }
    out
}

pub fn set_skeleton() -> String {
    r#"<div aria-busy="true" class="flex flex-col gap-6"><span class="bg-blank h-11 w-64"></span><div class="bg-desk"><span class="bg-blank h-96"></span><span class="bg-blank aspect-square w-full"></span></div></div>"#.to_owned()
}

/// "You cannot open this set".
pub fn missing(c: &Ctx, id: &str, device: bool) -> String {
    let about = if device {
        c.s("bingo-missing-device", "It was made on another device, or deleted from this one.")
    } else if c.session {
        c.s("bingo-missing-body", "It is private, or it no longer exists. Ask its owner to invite you.")
    } else {
        c.s(
            "bingo-missing-signed-out",
            "It is private, or it no longer exists. If you were invited, sign in to open it.",
        )
    };
    let action = if !c.session && !device {
        link(&c.login(&super::path(id, None)), "bg-action bg-action--primary", &c.s("bingo-ai-sign-in", "Sign in"))
    } else {
        link(&c.home, "bg-action", &c.s("bingo-all-sets", "All sets"))
    };
    empty(&c.s("bingo-missing", "You cannot open this set"), &about, &action)
}

pub fn unopened(c: &Ctx) -> String {
    alert(&c.s("bingo-link-failed", "That set could not be opened. Check your connection and reload the page."))
}

pub fn notices(c: &Ctx, id: &str, view: &View, saving: Saving, device: bool) -> String {
    let mut out = String::new();
    if view.hidden {
        out += &alert(&c.s(
            "bingo-hidden",
            "Moderators removed this set after a report. You can still open it, and nobody else can.",
        ));
    }
    if saving == Saving::Closed {
        let _ = write!(
            out,
            r#"<div class="flex flex-col items-start gap-3">{}{}</div>"#,
            alert(
                &c.s("bingo-closed", "You can no longer change this set. What you changed since is only on this page.")
            ),
            button(Look::Default, "copy-set", Some(Icon::Copy), &c.s("bingo-make-copy", "Make a copy"), "")
        );
    }
    if device && !c.session {
        let _ = write!(
            out,
            r#"<p class="t-body text-site-text-muted">{} {}</p>"#,
            link(&c.login(&super::path(id, None)), "underline bg-inline", &c.s("bingo-ai-sign-in", "Sign in")),
            c.s("bingo-device-note-one", "to keep this set on your account and share it.")
        );
    }
    out
}

/// The tab in force: the one asked for where it is open to this reader, else by who they are.
pub fn tab_of(asked: Option<&str>, can_edit: bool, player: bool) -> &'static str {
    match asked {
        Some("edit") if can_edit => "edit",
        Some("print") => "print",
        Some("play") => "play",
        _ if can_edit && !player => "edit",
        _ => "play",
    }
}

pub fn set_tabs(c: &Ctx, can_edit: bool, at: &str) -> String {
    let mut options = Vec::new();
    if can_edit {
        options.push(("edit", c.s("bingo-tab-edit", "Edit")));
    }
    options.push(("print", c.s("bingo-tab-print", "Print")));
    options.push(("play", c.s("bingo-tab-play", "Play")));
    tabs("view", &c.s("bingo-view", "Bingo"), at, &options)
}

pub fn no_cards(c: &Ctx, can_edit: bool) -> String {
    let action = if can_edit {
        button(Look::Primary, "to-edit", None, &c.s("bingo-no-cards-go", "Add squares"), "")
    } else {
        String::new()
    };
    empty(
        &c.s("bingo-no-cards", "No cards yet"),
        &c.s("bingo-no-cards-body", "The list of squares is too short for a card."),
        &action,
    )
}

pub fn copy_link(c: &Ctx, id: &str) -> String {
    format!(
        "<div>{}</div>",
        button(
            Look::Default,
            "copy-link",
            Some(Icon::Copy),
            &c.s("bingo-copy-link", "Copy link"),
            &format!(r#"data-path="{}""#, esc(&super::path(id, None)))
        )
    )
}

/* The editor. */

pub fn square_count(c: &Ctx, n: usize) -> String {
    esc(&c.t.count("bingo-squares-count", "{{count}} square", "{{count}} squares", n))
}

/// What the list says of its own length.
pub fn list_hint(c: &Ctx, setup: &Setup, n: usize) -> String {
    let needed = super::items_needed(setup);
    if n >= super::MAX_ITEMS {
        c.s("bingo-list-max", "That is the most a set can hold.")
    } else if needed > n {
        esc(&c.t.count("bingo-list-short", "A card needs {{count}} more.", "A card needs {{count}} more.", needed - n))
    } else if n < needed + 6 {
        c.s("bingo-list-few", "Every card holds nearly the same squares. Add a few to tell them apart.")
    } else {
        String::new()
    }
}

/// The AI helper's buttons: one way to write an empty list, two ways to change one.
pub fn ai_buttons(c: &Ctx, has_items: bool, ready: bool, busy: Option<&str>) -> String {
    let attrs = |mode: &str| {
        let off = if ready { "" } else { "disabled" };
        let on = if busy == Some(mode) { r#" aria-busy="true""# } else { "" };
        format!(r#"data-mode="{mode}" {off}{on}"#)
    };
    if has_items {
        button(Look::Default, "ai", Some(Icon::Sparkles), &c.s("bingo-ai-add", "Add squares"), &attrs("add"))
            + &button(
                Look::Default,
                "ai",
                Some(Icon::Sparkles),
                &c.s("bingo-ai-replace", "Replace the list"),
                &attrs("replace"),
            )
    } else {
        button(Look::Default, "ai", Some(Icon::Sparkles), &c.s("bingo-ai-write", "Write squares"), &attrs("replace"))
    }
}

fn ai(c: &Ctx, has_items: bool) -> String {
    let head = format!(
        r#"<h3 class="flex items-center gap-2 text-sm font-semibold">{}{}</h3>"#,
        markup(Icon::Sparkles, "size-4 text-site-accent"),
        c.s("bingo-ai", "Write squares with AI")
    );
    let body = if c.session {
        format!(
            r#"<form class="flex flex-col gap-3" data-ai>{}<input id="bg-topic" class="{INPUT}" dir="auto" data-f="topic" maxlength="{}" autocomplete="off" placeholder="{}"><div class="bg-row" data-o="ai-buttons">{}</div><p class="t-meta">{}</p><div data-o="ai-failed" hidden>{}</div><p class="t-body empty:hidden" role="status" data-o="ai-added"></p></form>"#,
            label("bg-topic", &c.s("bingo-ai-topic", "Topic")),
            super::AI_TOPIC_MAX,
            c.s("bingo-ai-placeholder", "A family road trip with two small children"),
            ai_buttons(c, has_items, false, None),
            c.s("bingo-ai-privacy", "Your topic, and your list when adding to it, go to our AI service when you press a button. Nothing is sent otherwise."),
            alert(&c.s("bingo-ai-error", "The AI helper could not write any squares. Reword the topic, or try again shortly.")),
        )
    } else {
        format!(
            r#"<p class="t-body text-site-text-muted">{} {}</p>"#,
            link("/login", "underline bg-inline", &c.s("bingo-ai-sign-in", "Sign in")),
            c.s("bingo-ai-sign-in-rest", "to have the AI helper fill the list from a topic.")
        )
    };
    format!(r#"<div class="bg-ai">{head}{body}</div>"#)
}

fn section(title: &str, aside: &str, body: &str) -> String {
    format!(
        r#"<section class="bg-sheet"><div class="bg-sheet__head"><h2 class="t-label">{title}</h2>{aside}</div>{body}</section>"#
    )
}

/// The card the set makes, large, and its pager. `shuffle` adds the button that deals again.
pub fn preview(c: &Ctx, setup: &Setup, cards: &[Card], index: usize, shuffle: bool) -> String {
    let Some(drawn) = cards.get(index) else { return String::new() };
    let again = if shuffle {
        button(Look::Default, "shuffle", Some(Icon::Shuffle), &c.s("bingo-shuffle", "Shuffle cards"), "")
    } else {
        String::new()
    };
    let wide = if drawn.cols == 9 { " data-wide" } else { "" };
    format!(
        r#"<div class="bg-sheet__head"><h2 class="t-label">{}</h2>{again}</div><div class="bg-big"{wide}>{}</div>{}"#,
        c.s("bingo-preview", "Preview"),
        card(c, drawn, index, &Heads::from(setup), None),
        pager(c, index, cards.len())
    )
}

pub fn edit_panel(c: &Ctx, setup: &Setup, cards: &[Card], pool: usize, index: usize) -> String {
    let words = setup.kind == Kind::Words;
    let mut controls = field(
        "title",
        &c.s("bingo-title", "Title"),
        "text",
        &setup.title,
        &format!(
            r#"dir="auto" maxlength="{}" placeholder="{}""#,
            super::TITLE_MAX,
            c.s("bingo-untitled", "Untitled set")
        ),
        &c.s("bingo-title-hint", "Names the set, and heads every card"),
    );
    if words {
        controls += &section(
            &c.s("bingo-squares", "Squares"),
            &format!(r#"<span class="t-meta" data-o="count">{}</span>"#, square_count(c, pool)),
            &format!(
                r#"<div class="bg-field">{}<textarea id="bg-text" class="{AREA}" data-f="text" dir="auto" rows="12" maxlength="{}" aria-describedby="bg-text-hint">{}</textarea><p id="bg-text-hint" class="t-meta empty:hidden" aria-live="polite" data-o="hint">{}</p></div>{}"#,
                label("bg-text", &c.s("bingo-list", "Squares, one per line")),
                super::TEXT_MAX,
                esc(&setup.text),
                list_hint(c, setup, pool),
                ai(c, pool > 0)
            ),
        );
    }
    let mut design = String::new();
    if words {
        design += &chip_field(
            "size",
            &c.s("bingo-size", "Size"),
            &setup.size.to_string(),
            &[("3", "3 × 3".into()), ("4", "4 × 4".into()), ("5", "5 × 5".into())],
        );
    }
    let count_hint = esc(&c.t.with("bingo-count-hint", "Up to {{max}}", &[("max", &super::MAX_CARDS)]));
    let free_hidden = if super::has_free(setup) { "" } else { " hidden" };
    let _ = write!(
        design,
        r#"<div class="bg-fields">{}{}{}<div data-if="free-text"{free_hidden}>{}</div></div>"#,
        field(
            "header",
            &c.s("bingo-header", "Header"),
            "text",
            &setup.header,
            &format!(r#"dir="auto" maxlength="{}""#, super::HEADER_MAX),
            &c.s("bingo-header-hint", "One letter per column when the count matches")
        ),
        field(
            "cards",
            &c.s("bingo-count", "Number of cards"),
            "number",
            &setup.cards.to_string(),
            &format!(r#"inputmode="numeric" dir="ltr" min="1" max="{}" step="1""#, super::MAX_CARDS),
            &count_hint
        ),
        field("accent", &c.s("bingo-colour", "Colour"), "color", &setup.accent, "", ""),
        field(
            "freeText",
            &c.s("bingo-free-text", "Free square says"),
            "text",
            &setup.free_text,
            &format!(
                r#"dir="auto" maxlength="{}" placeholder="{}""#,
                super::FREE_MAX,
                c.s("bingo-free-default", "Free")
            ),
            ""
        ),
    );
    if setup.kind != Kind::Balls90 {
        let hidden = if words && setup.size == 4 { " hidden" } else { "" };
        let _ = write!(
            design,
            r#"<div data-if="free"{hidden}>{}</div>"#,
            switch("free", &c.s("bingo-free", "Free square in the middle"), setup.free, "")
        );
    }
    controls += &section(&c.s("bingo-design", "Card"), "", &design);
    format!(
        r#"<div class="bg-desk"><div class="bg-controls">{controls}</div><div class="bg-shown" data-o="preview">{}</div></div>"#,
        preview(c, setup, cards, index, true)
    )
}

/* Paper. */

/// How a page is filled: cards on it, columns, the widest a card may be, and which way the paper goes.
pub struct Layout {
    pub per_page: u32,
    pub across: u32,
    pub width: &'static str,
    pub landscape: bool,
}

const fn layout(per_page: u32, across: u32, width: &'static str, landscape: bool) -> Layout {
    Layout { per_page, across, width, landscape }
}

/// Widths leave a card with a two-line title inside both A4 and Letter at a 1 cm margin.
pub fn layouts(kind: Kind) -> &'static [Layout] {
    const TICKETS: [Layout; 3] =
        [layout(1, 1, "26cm", true), layout(3, 1, "11.7cm", false), layout(8, 2, "8.4cm", false)];
    const CARDS: [Layout; 3] =
        [layout(1, 1, "17.5cm", false), layout(2, 2, "12.2cm", true), layout(4, 2, "8.8cm", false)];
    if kind == Kind::Balls90 { &TICKETS } else { &CARDS }
}

pub fn layout_chips(c: &Ctx, kind: Kind, at: usize) -> String {
    let all = layouts(kind);
    let ids: Vec<String> = all.iter().map(|l| l.per_page.to_string()).collect();
    let options: Vec<(&str, String)> = ids.iter().map(|id| (id.as_str(), id.clone())).collect();
    chip_field("per-page", &c.s("bingo-per-page", "Cards on a page"), &ids[at.min(ids.len() - 1)], &options)
}

pub fn print_panel(c: &Ctx, setup: &Setup, cards: &[Card], index: usize, at: usize, call_list: bool) -> String {
    let settings = format!(
        r#"<div data-o="per-page">{}</div>{}<div>{}</div><div class="bg-ai"><div class="bg-row">{}{}</div><div data-o="save-failed" hidden>{}</div></div>"#,
        layout_chips(c, setup.kind, at),
        switch(
            "call-list",
            &c.s("bingo-call-list", "Add a call list"),
            call_list,
            &c.s("bingo-call-list-hint", "A last page for the caller to tick off")
        ),
        button(Look::Primary, "print", Some(Icon::Printer), &c.s("bingo-print", "Print or save PDF"), ""),
        button(Look::Default, "png", Some(Icon::Download), &c.s("bingo-png", "This card (PNG)"), ""),
        button(Look::Default, "zip", Some(Icon::FileArchive), &c.s("bingo-zip", "All cards (ZIP)"), ""),
        alert(&c.s("bingo-save-error", "The picture could not be made. Try again, or print the card to a PDF.")),
    );
    format!(
        r#"<div class="bg-desk"><div class="bg-controls">{}</div><div class="bg-shown" data-o="paper">{}</div></div>"#,
        section(&c.s("bingo-print-section", "Print and download"), "", &settings),
        preview(c, setup, cards, index, false)
    )
}

/// The printed sheets: what stands on `<body>` that only paper shows.
pub fn sheets(c: &Ctx, setup: &Setup, cards: &[Card], at: usize, call_list: &[String]) -> String {
    let all = layouts(setup.kind);
    let layout = &all[at.min(all.len() - 1)];
    let mut out = format!(
        "<style>@page {{ size: {}; margin: 1cm; }}</style>",
        if layout.landscape { "landscape" } else { "portrait" }
    );
    let per = layout.per_page as usize;
    for (p, page) in cards.chunks(per).enumerate() {
        let _ = write!(
            out,
            r#"<div class="bingo-print__page" style="--bingo-across:{};--bingo-width:{}">"#,
            layout.across, layout.width
        );
        for (i, drawn) in page.iter().enumerate() {
            out += &card(c, drawn, p * per + i, &Heads::from(setup), None);
        }
        out.push_str("</div>");
    }
    if !call_list.is_empty() {
        let dense = if setup.kind == Kind::Words { "" } else { " data-dense" };
        let title = c.t.with("bingo-call-list-title", "Call list, set {{code}}", &[("code", &setup.seed)]);
        let items: String = call_list
            .iter()
            .map(|v| format!(r#"<li dir="auto">{} {}</li>"#, super::call_letter(setup.kind, v), esc(v)))
            .collect();
        let _ = write!(
            out,
            r#"<div><h1 class="t-heading pb-4">{}</h1><ul class="bingo-print__list"{dense}>{items}</ul></div>"#,
            esc(&title)
        );
    }
    out
}

/* The game. */

pub fn goal_name(c: &Ctx, goal: Goal) -> String {
    match goal {
        Goal::Line => c.s("bingo-goal-line", "One line"),
        Goal::TwoLines => c.s("bingo-goal-two", "Two lines"),
        Goal::Corners => c.s("bingo-goal-corners", "Four corners"),
        Goal::Full => c.s("bingo-goal-full", "Full card"),
    }
}

pub fn goal_chips(c: &Ctx, kind: Kind, goal: Goal) -> String {
    let options: Vec<(&str, String)> = super::goals_for(kind).iter().map(|g| (g.id(), goal_name(c, *g))).collect();
    chips("goal", &c.s("bingo-goal", "Playing for"), goal.id(), &options)
}

pub fn called_of(c: &Ctx, n: usize, total: usize) -> String {
    esc(&c.t.with("bingo-called-of", "{{n}} of {{total}} called", &[("n", &n), ("total", &total)]))
}

/// The last call, huge: a ball for a number, the words for a word.
pub fn stage(c: &Ctx, kind: Kind, called: &[String]) -> String {
    let last = called.last();
    let none = c.s("bingo-no-calls", "Nothing called yet");
    if kind == Kind::Words {
        let shown = last.map_or(none, |v| esc(v));
        let empty = if last.is_none() { " data-empty" } else { "" };
        return format!(r#"<p class="bg-word bingo-call" dir="auto"{empty}>{shown}</p>"#);
    }
    match last {
        None => format!(r#"<div class="bingo-ball bingo-call" data-empty><span class="sr-only">{none}</span></div>"#),
        Some(value) => {
            let letter = super::call_letter(kind, value);
            let letter = if letter.is_empty() {
                String::new()
            } else {
                format!(r#"<span class="bingo-ball__letter">{letter}</span>"#)
            };
            format!(
                r#"<div class="bingo-ball bingo-call">{letter}<span class="bingo-ball__number">{}</span></div>"#,
                esc(value)
            )
        }
    }
}

pub fn before(c: &Ctx, kind: Kind, called: &[String]) -> String {
    let n = called.len();
    let past: Vec<String> = called[n.saturating_sub(6)..n.saturating_sub(1)]
        .iter()
        .rev()
        .map(|v| super::trim(&format!("{} {v}", super::call_letter(kind, v))).to_owned())
        .collect();
    if past.is_empty() {
        return String::new();
    }
    format!(
        r#"<h3 class="t-label">{}</h3><p class="t-body text-site-text-muted break-words tabular-nums" dir="auto">{}</p>"#,
        c.s("bingo-before", "Before that"),
        esc(&past.join(", "))
    )
}

pub fn calls(c: &Ctx, left: usize, called: usize, marked: bool) -> String {
    let off = |yes: bool| if yes { "disabled" } else { "" };
    let next = if left > 0 { c.s("bingo-call", "Call next") } else { c.s("bingo-all-called", "All called") };
    button(Look::Primary, "call", Some(Icon::Megaphone), &next, off(left == 0))
        + &button(Look::Default, "undo", Some(Icon::Undo2), &c.s("bingo-undo", "Undo"), off(called == 0))
        + &button(
            Look::Default,
            "restart",
            Some(Icon::RotateCcw),
            &c.s("bingo-restart", "New game"),
            off(called == 0 && !marked),
        )
}

/// Which cards have bingo and how many are one short, by the calls alone.
pub fn winners(c: &Ctx, standing: &[usize], index: usize) -> String {
    let won: Vec<usize> = standing.iter().enumerate().filter(|(_, m)| **m == 0).map(|(i, _)| i).collect();
    let close = standing.iter().filter(|m| **m == 1).count();
    let mut words = if won.is_empty() {
        c.t.s("bingo-no-winner", "No card has bingo yet.").to_owned()
    } else {
        c.t.count("bingo-winners", "{{count}} card has bingo.", "{{count}} cards have bingo.", won.len()).into_owned()
    };
    if close > 0 {
        words.push(' ');
        words += &c.t.count("bingo-close", "{{count}} card needs one more.", "{{count}} cards need one more.", close);
    }
    let mut out = format!(r#"<p class="t-body">{}</p>"#, esc(&words));
    if !won.is_empty() {
        out.push_str(r#"<div class="bg-row">"#);
        for &i in won.iter().take(NAMED_WINNERS) {
            let current = if i == index { r#"aria-current="true""# } else { "" };
            out += &button(
                Look::Default,
                "winner",
                Some(Icon::Check),
                &esc(&card_name(c, i)),
                &format!(r#"data-card="{i}" {current}"#),
            );
        }
        if won.len() > NAMED_WINNERS {
            let more = c.t.with("bingo-more-winners", "and {{n}} more", &[("n", &(won.len() - NAMED_WINNERS))]);
            let _ = write!(out, r#"<span class="t-meta self-center">{}</span>"#, esc(&more));
        }
        out.push_str("</div>");
    }
    out
}

/// Every square that can be called, to press as it is drawn by hand. A 75-ball board reads B to O.
pub fn board(kind: Kind, pool: &[String], called: &[String]) -> String {
    let on: std::collections::HashSet<&String> = called.iter().collect();
    let keys: String = pool
        .iter()
        .map(|value| {
            let is = on.contains(value);
            let letter = super::call_letter(kind, value);
            let name = format!("{letter} {value}");
            format!(
                r#"<button type="button" class="bg-key" data-act="ball" data-value="{}" aria-pressed="{is}" aria-label="{}">{}<span dir="auto">{}</span></button>"#,
                esc(value),
                esc(super::trim(&name)),
                markup(Icon::Check, ""),
                esc(value)
            )
        })
        .collect();
    let kind = match kind {
        Kind::Words => "words",
        Kind::Balls75 => "balls75",
        Kind::Balls90 => "balls90",
    };
    format!(r#"<div dir="ltr" class="bingo-board" data-kind="{kind}">{keys}</div>"#)
}

pub struct Game<'a> {
    pub setup: &'a Setup,
    pub cards: &'a [Card],
    pub pool: &'a [String],
    pub play: &'a Play,
    pub index: usize,
    pub goal: Goal,
    pub follow: bool,
}

impl Game<'_> {
    /// The marks on the card in play, and those the caller made for the player.
    pub fn marks(&self) -> (BTreeSet<usize>, BTreeSet<usize>) {
        let mut locked = BTreeSet::new();
        if self.follow
            && let Some(card) = self.cards.get(self.index)
        {
            for (i, cell) in card.cells.iter().enumerate() {
                if matches!(cell, Cell::Item { value } if self.play.called.contains(value)) {
                    locked.insert(i);
                }
            }
        }
        let own = self.play.marks.get(&(self.index as u32)).into_iter().flatten().copied();
        (own.chain(locked.iter().copied()).collect(), locked)
    }

    /// How far every card is by the calls alone, which is what a caller goes by.
    pub fn standing(&self) -> Vec<usize> {
        let called: std::collections::HashSet<&str> = self.play.called.iter().map(String::as_str).collect();
        self.cards.iter().map(|card| super::progress(card, self.goal, |_, v| called.contains(v)).0).collect()
    }
}

/// The card in play, and how far it is.
pub fn hand(c: &Ctx, game: &Game) -> (String, String) {
    let Some(drawn) = game.cards.get(game.index) else { return Default::default() };
    let (marked, locked) = game.marks();
    let (missing, won) = super::progress(drawn, game.goal, |i, _| marked.contains(&i));
    let marks = Marks { marked: &marked, locked: &locked, won: &won };
    let wide = if drawn.cols == 9 { " data-wide" } else { "" };
    let card = format!(
        r#"<div class="bingo-play"{wide}>{}</div>"#,
        card(c, drawn, game.index, &Heads::from(game.setup), Some(&marks))
    );
    let status = if missing == 0 {
        format!(
            r#"<p class="t-heading bg-won" role="status">{}{}</p>"#,
            markup(Icon::Check, "size-6"),
            esc(&c.t.with("bingo-won", "Bingo on card {{n}}", &[("n", &(game.index + 1))]))
        )
    } else {
        format!(
            r#"<p class="t-body text-site-text-muted" role="status">{}</p>"#,
            esc(&c.t.count("bingo-to-go", "{{count}} square to go", "{{count}} squares to go", missing))
        )
    };
    (card, pager(c, game.index, game.cards.len()) + &status)
}

pub fn play_panel(c: &Ctx, game: &Game, player: bool) -> String {
    let standing = game.standing();
    let called = &game.play.called;
    let left = game.pool.iter().filter(|v| !called.contains(v)).count();
    let (card, under) = hand(c, game);
    let clear = if game.play.marks.get(&(game.index as u32)).is_some_and(|m| !m.is_empty()) { "" } else { "disabled" };
    let caller = format!(
        r#"<section class="bg-hall"><div class="bg-sheet__head"><h2 class="t-label">{}</h2><span class="t-meta" data-o="called">{}</span></div><div class="bg-stage"><div role="status" class="min-w-0" data-o="stage">{}</div><div class="bg-before" data-o="before">{}</div></div><div class="bg-row" data-o="calls">{}</div><div class="bg-field"><span aria-hidden="true" class="{LABEL}">{}</span><div data-o="goals">{}</div></div><div class="flex flex-col gap-2" aria-live="polite" data-o="winners">{}</div><div class="bg-ai"><h3 class="text-sm font-semibold">{}</h3><p class="t-meta">{}</p><div data-o="board">{}</div></div></section>"#,
        c.s("bingo-caller", "Caller"),
        called_of(c, called.len(), game.pool.len()),
        stage(c, game.setup.kind, called),
        before(c, game.setup.kind, called),
        calls(c, left, called.len(), !game.play.marks.is_empty()),
        c.s("bingo-goal", "Playing for"),
        goal_chips(c, game.setup.kind, game.goal),
        winners(c, &standing, game.index),
        c.s("bingo-board", "Board"),
        c.s("bingo-board-hint", "Using your own balls or slips? Press what was drawn."),
        board(game.setup.kind, game.pool, called),
    );
    let hand = format!(
        r#"<section class="bg-hand"><div class="bg-sheet__head"><h2 class="t-label">{}</h2>{}</div><div data-o="card">{card}</div><div class="bg-under" data-o="under">{under}</div>{}</section>"#,
        c.s("bingo-your-card", "Card in play"),
        button(Look::Ghost, "clear-marks", None, &c.s("bingo-clear-marks", "Clear marks"), clear),
        switch(
            "follow",
            &c.s("bingo-follow", "Mark called squares for me"),
            game.follow,
            &c.s("bingo-follow-hint", "Follows the caller on this device")
        ),
    );
    let (first, second, who) = if player { (hand, caller, " data-player") } else { (caller, hand, "") };
    format!(r#"<div class="bg-game"{who}>{first}{second}</div>"#)
}
