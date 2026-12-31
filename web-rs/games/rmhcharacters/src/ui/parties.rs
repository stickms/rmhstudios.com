//! The parties you run or play in, the form that starts one, and the screen an invite link opens.

use kit::{Cx, act, use_t};
use maud::{Html, html};
use serde::{Deserialize, Serialize};

use super::widgets::{self, S, V};
use super::{App, Msg as Top, Route, icons, refusal};
use crate::engine::party::{
    CreatePartyBody, JoinPartyBody, JoinPreviewAnswer, PARTIES_PATH, PARTY_JOIN_PATH, PARTY_MAX_RUN, PARTY_NAME_MAX,
    PartyJoinPreview, PartyList, PartyListItem,
};
use crate::engine::summary::system_label;
use crate::engine::types::*;

#[derive(Default)]
pub struct Parties {
    /// What was last heard: kept while the page is open. `Err` when it could not be read.
    list: Option<Result<Vec<PartyListItem>, ()>>,
    system: Option<GameSystem>,
    busy: bool,
    code: String,
    preview: Option<Result<PartyJoinPreview, ()>>,
    character: String,
    share: bool,
}

impl Parties {
    pub fn leave(&mut self) {
        self.busy = false;
        self.character = String::new();
        self.share = false;
    }

    pub fn open(&mut self, cx: &mut Cx<Top>) {
        if matches!(self.list, Some(Err(()))) {
            self.list = None;
        }
        cx.get(PARTIES_PATH, |a| Top::Parties(Msg::List(a.status, a.text)));
    }

    pub fn preview(&mut self, code: &str, cx: &mut Cx<Top>) {
        if self.code != code {
            self.preview = None;
        }
        self.code = code.into();
        cx.get(&format!("{PARTY_JOIN_PATH}?code={code}"), |a| Top::Parties(Msg::Preview(a.status, a.text)));
    }

    /// The list is stale: it is asked for again when next shown.
    pub fn changed(&mut self, cx: &mut Cx<Top>) {
        cx.get(PARTIES_PATH, |a| Top::Parties(Msg::List(a.status, a.text)));
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    List(u16, String),
    Retry,
    System(String),
    Create,
    #[serde(skip)]
    Created(u16, String),
    #[serde(skip)]
    Preview(u16, String),
    Pick(String),
    Share(bool),
    Join,
    #[serde(skip)]
    Joined(u16, String),
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

fn made(status: u16, text: &str) -> Option<String> {
    (200..300).contains(&status).then(|| kit::json::read::<Id>(text)).flatten().map(|i| i.id)
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    match msg {
        Msg::List(status, text) => match kit::json::read::<PartyList>(&text).filter(|_| (200..300).contains(&status)) {
            Some(list) => app.parties.list = Some(Ok(list.parties)),
            None if !matches!(app.parties.list, Some(Ok(_))) => app.parties.list = Some(Err(())),
            None => {}
        },
        Msg::Retry => {
            app.parties.list = None;
            app.parties.open(cx);
        }
        Msg::System(s) => app.parties.system = GameSystem::from_word(&s),
        Msg::Create => {
            let name = app.draft("party-name").trim().to_owned();
            if name.is_empty() || app.parties.busy {
                return;
            }
            app.parties.busy = true;
            let body = CreatePartyBody { name, system: app.parties.system.unwrap_or(GameSystem::Dnd5e) };
            cx.send("POST", PARTIES_PATH, Some(&body), |a| Top::Parties(Msg::Created(a.status, a.text)));
        }
        Msg::Created(status, text) => {
            app.parties.busy = false;
            match made(status, &text) {
                Some(id) => {
                    app.drafts.remove("party-name");
                    app.parties.changed(cx);
                    app.go(Route::Party { id }, cx);
                }
                None => app.toast(true, refusal(&text), cx),
            }
        }
        Msg::Preview(status, text) => {
            app.parties.preview = Some(
                kit::json::read::<JoinPreviewAnswer>(&text)
                    .filter(|_| (200..300).contains(&status))
                    .map(|a| a.party)
                    .ok_or(()),
            );
        }
        Msg::Pick(id) => app.parties.character = id,
        Msg::Share(on) => app.parties.share = on,
        Msg::Join => {
            if app.parties.character.is_empty() || app.parties.busy {
                return;
            }
            app.parties.busy = true;
            let body = JoinPartyBody {
                code: app.parties.code.clone(),
                character_id: app.parties.character.clone(),
                sheet_shared: app.parties.share,
            };
            cx.send("POST", PARTY_JOIN_PATH, Some(&body), |a| Top::Parties(Msg::Joined(a.status, a.text)));
        }
        Msg::Joined(status, text) => {
            app.parties.busy = false;
            match made(status, &text) {
                Some(id) => {
                    app.parties.changed(cx);
                    app.go(Route::Party { id }, cx);
                }
                None => app.toast(true, refusal(&text), cx),
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let t = use_t("character-party");
    let p = &app.parties;
    let name = app.draft("party-name");
    let system = p.system.unwrap_or(GameSystem::Dnd5e);
    let run = p.list.as_ref().and_then(|l| l.as_ref().ok()).map_or(0, |l| l.iter().filter(|p| p.role == "gm").count());
    let game = t.s("parties.systemLabel", "Game");
    html! {
        div class="flex flex-col gap-6" {
            header class="flex flex-col gap-2 border-b border-app-border pb-4" {
                div {
                    (widgets::button(V::Ghost, S::Default, &Top::Go(Route::Roster),
                        html! { (icons::arrow_left("")) " " (t.s("parties.back", "Characters")) }))
                }
                h1 class="text-2xl font-semibold text-app-text" { (t.s("parties.title", "Parties")) }
                p class="max-w-2xl text-sm text-app-text-muted" {
                    (t.s("parties.intro", "A party gathers the characters at your table. Everyone in it sees each character’s armor class, hit points, conditions, Perception, speed and initiative; the game master keeps the turn order."))
                }
            }
            form class="flex flex-col gap-3 border-b border-app-border pb-6 sm:flex-row sm:items-end" {
                label class="flex min-w-0 flex-1 flex-col gap-1 text-sm" {
                    span class="font-medium text-app-text-muted" { (t.s("parties.nameLabel", "Party name")) }
                    input data-slot="input" class=(widgets::INPUT) value=(name) maxlength=(PARTY_NAME_MAX) dir="auto"
                        placeholder=(t.s("parties.namePlaceholder", "Tuesday night")) data-input=(act(&Top::Draft("party-name".into(), "$value".into())));
                }
                label class="flex flex-col gap-1 text-sm" {
                    span class="font-medium text-app-text-muted" { (game) }
                    select class=(widgets::select_class(true)) aria-label=(game) data-value=(system.word()) data-change=(act(&Top::Parties(Msg::System("$value".into())))) {
                        (widgets::option("dnd5e", system.word(), system_label(GameSystem::Dnd5e)))
                        (widgets::option("pf2e", system.word(), system_label(GameSystem::Pf2e)))
                    }
                }
                (widgets::submit(V::Primary, &Top::Parties(Msg::Create), p.busy || name.trim().is_empty() || run >= PARTY_MAX_RUN,
                    html! { (icons::plus("")) " " (t.s("parties.create", "Start a party")) }))
            }
            @match &p.list {
                None => {
                    div class="flex flex-col gap-2" role="status" aria-label=(t.s("parties.loading", "Loading your parties…")) {
                        (widgets::skeleton("h-12 w-full"))
                        (widgets::skeleton("h-12 w-full"))
                    }
                }
                Some(Err(())) => {
                    div class="flex flex-col items-start gap-3 py-4" {
                        p role="alert" class="text-sm text-app-text" { (t.s("parties.loadFailed", "Your parties could not be loaded.")) }
                        (widgets::button(V::Default, S::Default, &Top::Parties(Msg::Retry), html! { (t.s("parties.retry", "Try again")) }))
                    }
                }
                Some(Ok(list)) if list.is_empty() => {
                    div class="flex flex-col items-start gap-2 py-4" {
                        p class="text-base font-medium text-app-text" { (t.s("parties.emptyTitle", "No parties yet")) }
                        p class="text-sm text-app-text-muted" {
                            (t.s("parties.empty", "Start one above and send its link to your players, or open a link a game master sent you."))
                        }
                    }
                }
                Some(Ok(list)) => {
                    ul class="flex flex-col" { @for party in list { (row(party)) } }
                }
            }
        }
    }
}

fn row(party: &PartyListItem) -> Html {
    let t = use_t("character-party");
    html! {
        li class="border-b border-app-border" data-key=(party.id) {
            button type="button" data-slot="list-row" data-do=(act(&Top::Go(Route::Party { id: party.id.clone() })))
                class="flex min-h-11 w-full items-center py-2 text-start text-site-text transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle flex-col gap-0.5" {
                span class="truncate text-base font-medium text-app-text" dir="auto" { (party.name) }
                span class="flex flex-wrap items-center gap-x-3 text-sm text-app-text-muted" {
                    span {
                        @if party.role == "gm" { (t.s("parties.roleGm", "You are the game master")) }
                        @else { (t.with("parties.rolePlayer", "Game master: {{name}}", &[("name", &party.gm)])) }
                    }
                    span class="font-mono text-xs" { (system_label(party.system)) }
                    span class="font-mono text-xs" { (t.count("parties.players", "{{count}} players", "{{count}} players", party.players.into())) }
                }
            }
        }
    }
}

pub fn join_view(app: &App) -> Html {
    let t = use_t("character-party");
    let p = &app.parties;
    let cancel = widgets::button(
        V::Ghost,
        S::Default,
        &Top::Go(Route::Parties),
        html! { (icons::arrow_left("")) " " (t.s("join.back", "Characters")) },
    );
    let sees = html! {
        section class="flex flex-col gap-2 border-b border-app-border pb-5" {
            h2 class="text-lg font-semibold text-app-text" { (t.s("join.sees", "What the party sees")) }
            p class="max-w-2xl text-sm text-app-text-muted" {
                (t.s("join.seesBody", "Everyone in the party sees your character’s name, class and level, armor class, hit points, conditions, Perception, speed and initiative bonus. They never see your portrait, notes, backstory, inventory or money. You can leave at any time."))
            }
        }
    };
    let party = match &p.preview {
        None => {
            return html! {
                div class="flex flex-col gap-6" aria-busy="true" {
                    p role="status" class="sr-only" { (t.s("join.loading", "Opening the invitation…")) }
                    div { (cancel) }
                    header aria-hidden="true" class="flex flex-col gap-1 border-b border-app-border pb-4" {
                        span class="flex h-[1lh] items-center text-2xl" { (widgets::skeleton("h-[0.72em] w-64 max-w-full")) }
                        span class="flex h-[1lh] items-center text-sm" { (widgets::skeleton("h-[0.72em] w-48")) }
                    }
                    (sees)
                    (widgets::skeleton("h-32 w-full"))
                }
            };
        }
        Some(Err(())) => {
            return html! {
                div class="flex flex-col items-start gap-3" {
                    (cancel)
                    p class="text-base font-medium text-app-text" { (t.s("join.invalidTitle", "This invitation does not work")) }
                    p role="alert" class="max-w-xl text-sm text-app-text-muted" { (t.s("join.invalid", "The link may be old: ask your game master for a new one.")) }
                }
            };
        }
        Some(Ok(party)) => party,
    };
    let own: Vec<&Character> = app.roster.characters.iter().filter(|c| c.system() == party.system).collect();
    let pick = t.s("join.pick", "Character to bring");
    let share = t.s("join.share", "Let the game master open my full sheet");
    html! {
        div class="flex flex-col gap-6" {
            div { (cancel) }
            header class="flex flex-col gap-1 border-b border-app-border pb-4" {
                h1 class="text-2xl font-semibold text-app-text" dir="auto" { (t.with("join.title", "Join {{name}}", &[("name", &party.name)])) }
                p class="text-sm text-app-text-muted" { (system_label(party.system)) " · " (t.s("join.gm", "Game master")) ": " bdi { (party.gm) } }
            }
            (sees)
            section class="flex flex-col gap-3 border-b border-app-border pb-5" {
                h2 class="text-lg font-semibold text-app-text" { (t.s("join.bring", "Your character")) }
                @if own.is_empty() {
                    p class="text-sm text-app-text-muted" {
                        (t.s("join.noCharacters-v2", "You have no character for this game yet. Make one in RMH Dungeons & Finders, then open the link again."))
                    }
                } @else {
                    label class="flex max-w-sm flex-col gap-1 text-sm" {
                        span class="font-medium text-app-text-muted" { (pick) }
                        select class=(widgets::select_class(true)) aria-label=(pick) data-value=(p.character) data-change=(act(&Top::Parties(Msg::Pick("$value".into())))) {
                            option value="" { (t.s("join.choose", "Choose a character")) }
                            @for c in &own {
                                option value=(c.id) selected[c.id == p.character] {
                                    @if c.name.is_empty() { (t.s("join.unnamed", "Unnamed character")) } @else { (c.name) }
                                }
                            }
                        }
                    }
                }
            }
            section class="flex flex-col gap-2 border-b border-app-border pb-5" {
                div class="flex items-start gap-3" {
                    (widgets::switch(p.share, share, Some("join-share-hint"), &Top::Parties(Msg::Share(!p.share))))
                    div class="flex flex-col gap-1" {
                        span class="text-sm font-medium text-app-text" { (share) }
                        span id="join-share-hint" class="max-w-xl text-sm text-app-text-muted" {
                            (t.s("join.shareHint", "Off unless you turn it on. When on, only the game master can open your whole sheet, read only. Your private notes and portrait are never sent. You can turn it off on the party page."))
                        }
                    }
                }
            }
            div class="flex flex-wrap gap-2" {
                (widgets::button_off(V::Primary, S::Default, &Top::Parties(Msg::Join), p.character.is_empty() || p.busy,
                    html! { (t.s("join.confirm", "Join party")) }))
                (widgets::button(V::Ghost, S::Default, &Top::Go(Route::Parties), html! { (t.s("join.cancel", "Not now")) }))
            }
        }
    }
}
