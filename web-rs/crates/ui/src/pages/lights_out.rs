//! /lights-out/boards, /lights-out/new and /lights-out/b/:id (`components/lights-out/`): member-made boards. The boards
//! are a wall of their own shapes; one board is lamps as large as the window allows, with the count beside them.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::lights::{Shape, verdict};
use crate::i18n::use_t;
use crate::icons::{Icon, icon, markup};
use crate::link::Link;
use crate::ui::button::{DEFAULT, PRIMARY, Size, Variant};
use crate::ui::{PageTabs, Tab};
use crate::viewer::use_user;

/// A `<button>` as html. `extra` is more attributes, `label` is html already.
pub(super) fn button(variant: Variant, size: Size, extra: &str, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant.name(),
        r#"" data-size=""#,
        size.name(),
        r#"" class=""#,
        variant.class(size),
        r#"" "#,
        extra,
        r#"><span data-slot="button-label" class="contents">"#,
        label,
        "</span></button>",
    ]
    .concat()
}

fn act(variant: Variant, name: &str, label: &str) -> String {
    button(variant, Size::Default, &[r#"data-act=""#, name, "\""].concat(), label)
}

const FIELD: &str = "flex h-11 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text";

#[derive(Deserialize)]
struct Stored {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    rows: usize,
    #[serde(default)]
    cols: usize,
    #[serde(default)]
    size: usize,
    #[serde(default)]
    label: String,
}

impl Stored {
    fn shape(&self) -> Option<Shape> {
        match self.kind.as_str() {
            "rect" => Shape::rect(self.rows, self.cols),
            "triangle" => Shape::triangle(self.size),
            "custom" => Shape::custom(&self.label),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

impl Author {
    fn said(&self) -> &str {
        self.name.as_deref().filter(|n| !n.is_empty()).or(self.handle.as_deref()).unwrap_or_default()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    author: Author,
    shape: Stored,
    optimal_moves: usize,
    plays: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    items: Vec<Summary>,
    next_cursor: Option<String>,
}

fn tab(address: &Address) -> &'static str {
    match address.query("tab") {
        Some("played") => "played",
        Some("mine") => "mine",
        _ => "recent",
    }
}

pub(super) fn list_asks(address: &Address) -> Vec<String> {
    let mut ask = ["/api/lights-out/b?tab=", tab(address)].concat();
    if let Some(cursor) = address.query("cursor") {
        ask += &["&cursor=", &segment(cursor)].concat();
    }
    vec![ask]
}

/// A board's shape as small lamps, all dark: the thing itself, at a glance.
fn silhouette(shape: Shape) -> String {
    let mut out = format!(r#"<span class="lo-mini" aria-hidden="true" style="--cols:{}">"#, shape.cols);
    for r in 0..shape.rows {
        for c in 0..shape.cols {
            out += if shape.active(r, c) { "<i></i>" } else { "<b></b>" };
        }
    }
    out + "</span>"
}

fn rows(list: &List) -> String {
    let t = use_t("lights-out-maker");
    let mut out = String::new();
    for board in &list.items {
        let shape = board.shape.shape();
        out += &[
            r#"<li><a class="lo-card" href=""#,
            &crate::link::localized(&["/lights-out/b/", &segment(&board.id)].concat()),
            "\">",
            &shape.map(silhouette).unwrap_or_default(),
            r#"<span class="lo-card__title" dir="auto">"#,
            &esc(&board.title),
            r#"</span><span class="lo-card__meta">"#,
            &esc(t.s("row-by", "by")),
            " <bdi>",
            &esc(board.author.said()),
            "</bdi>",
            &shape.map(|s| [" \u{b7} <bdi>", &esc(&s.name()), "</bdi>"].concat()).unwrap_or_default(),
            r#"</span><span class="lo-card__meta">"#,
            &esc(&t.count("row-best", "best possible {{count}}", "best possible {{count}}", board.optimal_moves)),
            " \u{b7} ",
            &esc(&t.count("row-plays", "{{count}} play", "{{count}} plays", board.plays)),
            r#"</span><span class="lo-card__n" aria-hidden="true">"#,
            &board.optimal_moves.to_string(),
            "</span></a></li>",
        ]
        .concat();
    }
    out
}

fn more(list: &List, tab: &str) -> String {
    let t = use_t("lights-out-maker");
    let Some(cursor) = &list.next_cursor else { return String::new() };
    let extra = [r#"data-act="more" data-tab=""#, tab, r#"" data-cursor=""#, &esc(cursor), "\""].concat();
    button(Variant::Default, Size::Default, &extra, &esc(t.s("show-more", "Show more")))
}

/// The next rows, for "Show more".
pub(super) fn list_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let list: List = answers.found(0)?;
    let out = [r#"<ul class="lo-wall">"#, &rows(&list), "</ul>", &more(&list, tab(address))].concat();
    drawn(view! { <div inner_html=out></div> })
}

pub(super) fn list(address: &Address, answers: &Answers) -> Option<Drawn> {
    let found: List = answers.found(0)?;
    let t = use_t("lights-out-maker");
    let signed_in = use_user().is_some();
    let current = tab(address);
    let title = t.s("boards-title", "Lights Out boards");
    let tabs = [
        ("recent", t.s("tab-recent", "Recently made"), "/lights-out/boards"),
        ("played", t.s("tab-played", "Most played"), "/lights-out/boards?tab=played"),
        ("mine", t.s("tab-mine", "Yours"), "/lights-out/boards?tab=mine"),
    ]
    .into_iter()
    .filter(|(id, ..)| signed_in || *id != "mine")
    .map(|(id, label, to)| Tab { label: label.to_owned(), to: to.to_owned(), current: id == current })
    .collect::<Vec<_>>();
    let body = if found.items.is_empty() {
        let empty = if current == "mine" {
            t.s("empty-mine-title", "You have not made a board yet")
        } else {
            t.s("empty-title", "No boards yet")
        };
        view! {
            <div class="lo-empty">
                <p class="lo-empty__title">{empty}</p>
                <p>{t.s("empty-description", "Make the first one and send it to a friend.")}</p>
            </div>
        }
        .into_any()
    } else {
        view! {
            <ul class="lo-wall" inner_html=rows(&found)></ul>
            <div class="lo-more" inner_html=more(&found, current)></div>
        }
        .into_any()
    };

    drawn(view! {
        <div data-slot="site-main-column" class="lo-page lo-boards w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="lo-head">
                <h1 class="lo-title" style=crate::layout::poster(title)>{title}</h1>
                <a data-slot="button" data-variant="primary" class=format!("{PRIMARY} h-11 px-5")
                    href=crate::link::localized("/lights-out/new")>
                    {t.s("make-board", "Make a board")}
                </a>
            </header>
            <PageTabs label=t.s("tabs-label", "Which boards") tabs=tabs />
            {body}
        </div>
    })
}

fn back() -> impl IntoView {
    let t = use_t("lights-out-maker");
    view! {
        <Link to="/lights-out/boards" class="lo-back">
            {icon(Icon::ArrowLeft, "")}
            <span>{t.s("back", "Boards")}</span>
        </Link>
    }
}

/// The maker's picker of shapes and sides.
fn pickers() -> String {
    let t = use_t("lights-out-maker");
    let option = |value: &str, label: &str, chosen: bool| {
        [r#"<option value=""#, &esc(value), if chosen { r#"" selected>"# } else { r#"">"# }, &esc(label), "</option>"]
            .concat()
    };
    let field = |name: &str, label: &str, options: String| {
        [
            r#"<label class="lo-field lo-field--"#,
            name,
            r#""><span>"#,
            &esc(label),
            r#"</span><select data-slot="select" name=""#,
            name,
            r#"" class=""#,
            FIELD,
            r#"">"#,
            &options,
            "</select></label>",
        ]
        .concat()
    };
    let mut shapes = option("rect", t.s("shape-rect", "Rectangle"), true);
    for shape in Shape::daily_choices() {
        shapes += &option(&shape.value(), &shape.name(), false);
    }
    let sides: String = (3..=7).map(|n| option(&n.to_string(), &n.to_string(), n == 5)).collect();
    [
        field("shape", t.s("shape-label", "Shape"), shapes),
        field("rows", t.s("rows-label", "Rows"), sides.clone()),
        field("cols", t.s("cols-label", "Columns"), sides),
    ]
    .concat()
}

pub(super) fn maker(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("lights-out-maker");
    let title = t.s("title", "Make a Lights Out board");
    let shape = Shape::rect(5, 5)?;
    let body = if use_user().is_none() {
        view! {
            <div class="lo-empty">
                <p class="lo-empty__title">{t.s("signed-out-title", "Sign in to make a board")}</p>
                <p>{t.s("signed-out-description", "Boards you make can be played by anyone with the link.")}</p>
                <a data-slot="button" data-variant="default" class=format!("{DEFAULT} h-11 px-5")
                    href="/login?callbackURL=%2Flights-out%2Fnew">
                    {use_t("common").s("sign-in", "Sign in")}
                </a>
            </div>
        }
        .into_any()
    } else {
        let actions = [
            act(Variant::Default, "scramble", &esc(t.s("scramble", "Scramble"))),
            act(Variant::Default, "clear", &esc(t.s("clear", "Clear"))),
        ]
        .concat();
        let publish = button(
            Variant::Primary,
            Size::Default,
            r#"data-act="publish" disabled"#,
            &esc(t.s("publish", "Publish board")),
        );
        view! {
            <div class="lo-stage" data-maker="">
                <div class="lo-field-board" inner_html=shape.board(0, false)></div>
                <div class="lo-side">
                    <p class="lo-verdict" role="status" aria-live="polite">{verdict(shape, 0).0}</p>
                    <div class="lo-pickers" inner_html=pickers()></div>
                    <div class="lo-actions" inner_html=actions></div>
                    <label class="lo-field">
                        <span>{t.s("title-label", "Title")}</span>
                        <input data-slot="input" name="title" dir="auto" maxlength="60" class=FIELD autocomplete="off" />
                    </label>
                    <div class="lo-actions" inner_html=publish></div>
                </div>
            </div>
        }
        .into_any()
    };
    drawn(view! {
        <div data-slot="site-main-column" class="lo-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="lo-head lo-head--one">
                {back()}
                <h1 class="lo-title lo-title--small" style=crate::layout::poster(title)>{title}</h1>
            </header>
            {body}
        </div>
    })
}

#[derive(Deserialize)]
struct Found {
    board: Board,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    title: String,
    author: Author,
    shape: Stored,
    optimal_moves: usize,
    cells: String,
    is_author: bool,
    mine: Option<Mine>,
    fewest: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    best_moves: Option<usize>,
}

#[derive(Deserialize)]
struct Row {
    rank: usize,
    name: Option<String>,
    handle: Option<String>,
    moves: usize,
}

pub(super) fn play_asks(address: &Address) -> Vec<String> {
    vec![["/api/lights-out/b/", &segment(address.param("id"))].concat()]
}

/// The ten fewest, under the best that can be done.
fn fewest(board: &Board) -> String {
    let t = use_t("lights-out-maker");
    let mut out = [
        r#"<h2 id="lo-fewest" class="t-heading">"#,
        &esc(t.s("fewest-heading", "Fewest moves")),
        r#"</h2><p class="lo-note">"#,
        &esc(&t.count("best-possible", "Best possible: {{count}}", "Best possible: {{count}}", board.optimal_moves)),
        "</p>",
    ]
    .concat();
    if board.fewest.is_empty() {
        out += &[r#"<p class="lo-note">"#, &esc(t.s("fewest-empty", "No one has solved this board yet.")), "</p>"]
            .concat();
    } else {
        out += r#"<ol class="lo-ranks">"#;
        for row in &board.fewest {
            let name = row.name.as_deref().filter(|n| !n.is_empty()).or(row.handle.as_deref()).unwrap_or_default();
            out += &[
                r#"<li><span>"#,
                &row.rank.to_string(),
                "</span><bdi>",
                &esc(name),
                "</bdi><span>",
                &esc(&t.count("row-moves", "{{count}} move", "{{count}} moves", row.moves)),
                "</span></li>",
            ]
            .concat();
        }
        out += "</ol>";
    }
    if let Some(best) = board.mine.as_ref().and_then(|m| m.best_moves) {
        out += &[
            r#"<p class="lo-note">"#,
            &esc(&t.count("mine-best", "Your best: {{count}}", "Your best: {{count}}", best)),
            "</p>",
        ]
        .concat();
    }
    out
}

/// The list alone, for after a solve.
pub(super) fn fewest_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let found: Found = answers.found(0)?;
    drawn(view! { <section inner_html=fewest(&found.board)></section> })
}

pub(super) fn play(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("lights-out-maker");
    let id = segment(address.param("id"));
    let head = Head {
        title: "Lights Out Board | RMH Studios".into(),
        description: "Solve a member-made Lights Out board in the fewest moves.".into(),
        path: ["/lights-out/b/", &id].concat(),
        ..Head::default()
    };
    let Said::Found(found) = answers.said::<Found>(0)? else {
        let page = view! {
            <div data-slot="site-main-column" class="lo-page w-full min-w-0 pb-dock">
                <header data-slot="page-header" class="lo-head lo-head--one">{back()}</header>
                <div class="lo-empty">
                    <h1 class="lo-empty__title">{t.s("missing-title", "This board is not available")}</h1>
                    <p>{t.s("missing-description", "It may have been removed.")}</p>
                    <a data-slot="button" data-variant="default" class=format!("{DEFAULT} h-11 px-5")
                        href=crate::link::localized("/lights-out/boards")>
                        {t.s("see-boards", "See other boards")}
                    </a>
                </div>
            </div>
        };
        return drawn(page).map(|p| p.with_head(head).with_status(404));
    };
    let board = found.board;
    let signed_in = use_user().is_some();
    let shape = board.shape.shape();
    let lit = shape.and_then(|s| s.decode(&board.cells));
    let lamps = shape.zip(lit).map(|(s, lit)| s.board(lit, false)).unwrap_or_default();

    let labelled = |variant: Variant, name: &str, mark: Icon, label: &str| {
        act(variant, name, &[markup(mark, ""), esc(label)].concat())
    };
    let mut actions = [
        labelled(Variant::Default, "copy", Icon::Share2, t.s("copy-link", "Copy link")),
        act(Variant::Default, "post", &esc(t.s("post-it", "Post it"))),
    ]
    .concat();
    if board.is_author {
        actions += &labelled(Variant::Ghost, "delete", Icon::Trash2, t.s("delete", "Delete"));
    } else if signed_in {
        actions += &labelled(Variant::Ghost, "report", Icon::Flag, t.s("report", "Report"));
    }
    let restart = labelled(Variant::Default, "restart", Icon::RotateCcw, t.s("restart", "Restart"));
    let share = t.with("share-text", "Can you turn every light off on \"{{title}}\"?", &[("title", &board.title)]);
    let shape_name = shape.map(Shape::name);
    let ranks = fewest(&board);

    drawn(view! {
        <div data-slot="site-main-column" class="lo-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="lo-head lo-head--one">
                {back()}
                <h1 class="lo-title lo-title--small" dir="auto" style=crate::layout::poster(&board.title)>
                    {board.title.clone()}
                </h1>
                <p class="lo-byline">
                    {t.s("by", "by")} " " <bdi>{board.author.said().to_owned()}</bdi>
                    {shape_name.map(|name| view! { " \u{b7} " <bdi>{name}</bdi> })}
                </p>
            </header>
            <div class="lo-stage" data-play=id data-signed=signed_in.then_some("") data-share-text=share.into_owned()>
                <div class="lo-field-board" inner_html=lamps></div>
                <div class="lo-side">
                    <p class="lo-count" aria-live="polite">
                        <span class="lo-count__n" aria-hidden="true">"0"</span>
                        <span class="lo-count__words">
                            {t.count("moves-line", "{{count}} move", "{{count}} moves", 0).into_owned()}
                        </span>
                    </p>
                    <p class="lo-outcome" hidden></p>
                    {(!signed_in)
                        .then(|| view! {
                            <p class="lo-record" hidden>
                                <a href=["/login?callbackURL=%2Flights-out%2Fb%2F", &segment(address.param("id"))]
                                    .concat()>
                                    {t.s("sign-in-to-record", "Sign in to record your moves")}
                                </a>
                            </p>
                        })}
                    <div class="lo-actions" inner_html=restart></div>
                    <section class="lo-fewest" aria-labelledby="lo-fewest" inner_html=ranks></section>
                    <div class="lo-actions" inner_html=actions></div>
                </div>
            </div>
        </div>
    })
    .map(|p| p.with_head(head))
}
