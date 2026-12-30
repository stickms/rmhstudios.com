//! /tools/bingo and /tools/bingo/$id (`components/toolbox/bingo/`): the maker's table of starts over the sets, and one
//! set to edit, print and call. The html of both is in `calc/tool/bingo/view.rs`, which the browser draws with too;
//! `browser/toolbox/bingo/` works them. A set's page is for one reader and is never kept.

use serde::Deserialize;

use super::super::tool::{column, more};
use super::super::tools::catalogue;
use super::super::{Answers, Drawn, Head};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::tool::bingo::sync::{Saving, View};
use crate::calc::tool::bingo::view::{self, Ctx, Library, Public, Row};
use crate::calc::tool::bingo::{self as cards, Kind, Play};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::link::localized;
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Sets {
    sets: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Opened {
    set: Option<View>,
}

fn head(id: &str, back: (&str, &str), title: &str, under: &str, actions: &str) -> String {
    let icon = catalogue().items.iter().find(|tool| tool.slug == "bingo").map(|tool| tool.icon.replacen(" size-5", "", 1));
    format!(
        r#"<header class="tl-head bg-head"><a class="tl-back" href="{}">{}<span>{}</span></a><div class="tl-title-row"><span class="tl-well" aria-hidden="true"><span class="tl-lifted">{}</span></span><div class="tl-names"><h1 class="tl-title"{id} dir="auto">{title}</h1>{under}</div>{actions}</div></header>"#,
        esc(back.0),
        markup(Icon::ArrowLeft, ""),
        esc(back.1),
        icon.unwrap_or_default(),
    )
}

/// `data`, written so that it stands in an attribute.
fn seed(data: &impl serde::Serialize) -> String {
    format!(r#" data-seed="{}""#, esc(&serde_json::to_string(data).unwrap_or_default()))
}

pub fn home(_: &Address, answers: &Answers) -> Option<Drawn> {
    let session = use_user().is_some();
    let c = Ctx::new(localized("/tools/bingo"), session);
    let t = use_t("toolbox");
    let tool = catalogue().items.iter().find(|tool| tool.slug == "bingo")?;
    let asked: Option<Vec<serde_json::Value>> =
        if session { Some(answers.found::<Sets>(0)?.sets) } else { None };
    let rows: Option<Vec<Row>> = asked
        .as_ref()
        .map(|sets| sets.iter().filter_map(|set| serde_json::from_value(set.clone()).ok()).collect());
    let lib = Library {
        tab: "mine",
        search: "",
        device: None,
        account: rows.as_deref().map(Ok),
        public: Public::Waiting,
    };
    // A member's sets are in the first paint; what is only on their device joins them in the browser.
    let owned = view::total(&lib);
    let panel = if owned > 0 { view::draw_owned(&c, &lib) } else { view::home_skeleton() };
    let searching = if owned >= view::SEARCH_FROM { "" } else { " hidden" };
    let name = esc(t.s(&tool.name.0, &tool.name.1));
    let under = format!(r#"<p class="tl-desc">{}</p>"#, esc(t.s(&tool.description.0, &tool.description.1)));
    let back = c.s("back-to-toolbox", "Toolbox");
    let search = c.s("bingo-search", "Search sets");
    let html = format!(
        r#"<div class="tl-root bg-root" data-tool="bingo" data-tool-part="tool_bingo" data-bingo="home" data-home="{}" data-no-keep{}>{}<div class="tl-work"><div data-if="bad-link" hidden>{}</div>{}<div class="bg-library">{}<div data-if="search"{searching}><input type="search" class="{} bg-search" data-f="search" aria-label="{search}" placeholder="{search}" autocomplete="off"></div><div data-o="note"></div><div role="tabpanel" id="bg-panel-mine" aria-labelledby="bg-tab-mine" data-o="panel">{panel}</div></div></div>{}</div>"#,
        esc(&c.home),
        asked.map(|sets| seed(&sets)).unwrap_or_default(),
        head("", (&localized("/tools"), &back), &name, &under, ""),
        view::alert(&c.s("bingo-link-broken", "That link is incomplete. Ask for a new one.")),
        view::start_row(&c),
        view::home_tabs(&c),
        view::INPUT,
        more("bingo"),
    );
    column(html)
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = address.param("id");
    if cards::is_device(id) { Vec::new() } else { vec![["/api/toolbox/bingo-sets/", &segment(id)].concat()] }
}

pub fn set(address: &Address, answers: &Answers) -> Option<Drawn> {
    let id = address.param("id");
    let session = use_user().is_some();
    let c = Ctx::new(localized("/tools/bingo"), session);
    let device = cards::is_device(id);
    let player = address
        .query("card")
        .and_then(|card| card.parse::<usize>().ok())
        .filter(|card| (1..=200).contains(card))
        .map(|card| card - 1);
    let tab = address.query("tab");
    let mut status = 200;
    let mut opened = None;
    if !device {
        match answers.said::<Opened>(0)? {
            super::super::Said::Found(answer) => opened = Some(answer.set?),
            super::super::Said::Missing => status = 404,
        }
    }
    let name = opened.as_ref().map_or_else(|| c.t.s("bingo-set", "Bingo set").to_owned(), |v| c.name(&v.setup.title));
    let (mut standing, mut actions) = (String::new(), String::new());
    let body = match &opened {
        None if device => view::set_skeleton(),
        None => view::missing(&c, id, false),
        Some(shown) => {
            standing = view::standing(&c, shown, Saving::Saved, false);
            actions = view::actions(&c, shown, false, false);
            let setup = &shown.setup;
            let can_edit = !shown.viewer();
            let at = view::tab_of(tab, can_edit, player.is_some());
            let dealt = cards::deal_cards(setup);
            let pool = cards::call_pool(setup);
            let index = player.unwrap_or(0).min(dealt.len().saturating_sub(1));
            let play = Play::empty(&cards::deal_key(setup));
            let panel = match at {
                "edit" => view::edit_panel(&c, setup, &dealt, pool.len(), index),
                _ if dealt.is_empty() => view::no_cards(&c, can_edit),
                "print" => view::print_panel(&c, setup, &dealt, index, 0, true),
                _ => {
                    let goal = cards::goal_of(setup.kind, setup.goal);
                    let game = view::Game { setup, cards: &dealt, pool: &pool, play: &play, index, goal, follow: true };
                    view::play_panel(&c, &game, player.is_some())
                }
            };
            let panels: String = ["edit", "print", "play"]
                .into_iter()
                .filter(|id| can_edit || *id != "edit")
                .map(|id| view::panel("view", id, id == at, if id == at { &panel } else { "" }))
                .collect();
            let linkable = matches!(shown.visibility.as_str(), "UNLISTED" | "PUBLIC");
            let copy = if shown.viewer() && linkable { view::copy_link(&c, id) } else { String::new() };
            let accent = if setup.kind == Kind::Words || !setup.accent.is_empty() { &setup.accent } else { "" };
            format!(
                r#"<div class="bg-notices" data-o="notices">{}</div>{}<div class="bg-panels" style="--bingo-accent:{}">{panels}</div>{copy}"#,
                view::notices(&c, id, shown, Saving::Saved, false),
                view::set_tabs(&c, can_edit, at),
                esc(accent),
            )
        }
    };
    let under = format!(r#"<div class="bg-standing t-meta" data-o="standing">{standing}</div>"#);
    let actions = format!(r#"<div class="bg-actions" data-o="actions">{actions}</div>"#);
    let back = c.s("bingo-all-sets", "All sets");
    let html = format!(
        r#"<div class="tl-root bg-root" data-tool="bingo" data-tool-part="tool_bingo" data-bingo="set" data-id="{}" data-home="{}" data-no-keep{}>{}<div class="tl-work bg-room" data-o="room">{body}</div></div>"#,
        esc(id),
        esc(&c.home),
        opened.as_ref().map(seed).unwrap_or_default(),
        head(r#" data-o="name""#, (&c.home, &back), &esc(&name), &under, &actions),
    );
    let head = Head {
        title: "Bingo set | RMH Studios".into(),
        description: "A set of bingo cards to print, or to play and call on this page.".into(),
        path: ["/tools/bingo/", &segment(id)].concat(),
        hidden: true,
        ..Head::default()
    };
    Some(column(html)?.with_head(head).with_status(status))
}
