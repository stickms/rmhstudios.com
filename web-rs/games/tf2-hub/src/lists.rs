//! The workshop, and a reader's own HUDs and loadouts.

use kit::{Html, act, html};
use tf2_ui::icons;
use tf2_ui::{Choice, Header, Select, Tab, Tabs, dates, empty_note, header, search, sign_in, t};

use crate::feed::{Feed, State};
use crate::{Hub, Msg, cards, landing};

/// By the names the game has for them, in its order.
pub const CLASSES: [(&str, &str, &str); 9] = [
    ("scout", "class-scout", "Scout"),
    ("soldier", "class-soldier", "Soldier"),
    ("pyro", "class-pyro", "Pyro"),
    ("demoman", "class-demoman", "Demoman"),
    ("heavy", "class-heavy", "Heavy"),
    ("engineer", "class-engineer", "Engineer"),
    ("medic", "class-medic", "Medic"),
    ("sniper", "class-sniper", "Sniper"),
    ("spy", "class-spy", "Spy"),
];

const NEW: &str = "inline-flex h-10 items-center rounded-app-sm bg-app-accent px-4 text-sm font-semibold text-app-accent-fg hover:bg-app-accent-hover pointer-coarse:h-11";

fn menu(id: &str) -> String {
    act(&Msg::Menu(id.into()))
}

impl Hub {
    fn is_open(&self, id: &str) -> bool {
        self.menu.as_deref() == Some(id)
    }

    pub(crate) fn workshop(&self) -> Html {
        let t = t();
        let tab = |label, icon, on| Tab {
            label,
            icon: Some(icon),
            count: None,
            press: act(&Msg::Loadouts(on)),
            on: self.loadouts == on,
        };
        html! {
            (header(Header { title: t.s("workshop-title", "TF2 Workshop"), back: ("/tf2", t.s("tf2-menu", "Team Fortress 2")), actions: html! {}, heading: true }))
            main class="mx-auto w-full max-w-5xl px-4 pb-16" {
                div class="pt-6" {
                    (Tabs {
                        id: "kind", label: t.s("workshop-kind", "Workshop section"), small: false, open: self.is_open("kind"), toggle: menu("kind"), close: act(&Msg::Close),
                        tabs: vec![tab(t.s("workshop-huds", "HUDs"), icons::LAYOUT_DASHBOARD, false), tab(t.s("workshop-loadouts", "Loadouts"), icons::SHIRT, true)],
                    }.html())
                }
                @if self.loadouts { (self.loadout_half()) } @else { (self.hud_half()) }
            }
        }
    }

    fn sorts(&self, now: &str, all: &[(&'static str, &'static str)]) -> Html {
        let tabs = all.iter().map(|&(id, label)| Tab {
            label,
            icon: None,
            count: None,
            press: act(&Msg::Sort(id.into())),
            on: now == id,
        });
        Tabs {
            id: "sort",
            label: t().s("sort", "Sort"),
            small: true,
            tabs: tabs.collect(),
            open: self.is_open("sort"),
            toggle: menu("sort"),
            close: act(&Msg::Close),
        }
        .html()
    }

    fn classes(&self) -> Html {
        let t = t();
        let pick = |id: &str| act(&Msg::Class(id.into()));
        let mut choices = vec![Choice {
            label: t.s("all-classes", "All classes"),
            pick: pick(""),
            on: self.sets.class.is_empty(),
            group: "",
        }];
        choices.extend(CLASSES.iter().map(|&(id, key, name)| Choice {
            label: t.s(key, name),
            pick: pick(id),
            on: self.sets.class == id,
            group: "",
        }));
        Select {
            id: "class",
            label: t.s("class", "Class"),
            open: self.is_open("class"),
            toggle: menu("class"),
            close: act(&Msg::Close),
            choices,
            class: "h-10 w-40",
            off: false,
        }
        .html()
    }

    fn hud_half(&self) -> Html {
        let t = t();
        let sorts = [
            ("top", t.s("sort-top", "Top")),
            ("new", t.s("sort-new", "Newest")),
            ("forks", t.s("sort-forks", "Most forked")),
        ];
        let none = if self.huds.asked.is_empty() {
            t.s("workshop-empty", "No public HUDs yet — publish the first one!").into()
        } else {
            t.with("workshop-no-match", "No HUDs match “{{q}}”.", &[("q", &self.huds.asked)])
        };
        html! {
            div class="flex flex-wrap items-center gap-3 py-6" {
                div class="min-w-0 flex-1 sm:max-w-xs" { (self.sorts(&self.huds.sort, &sorts)) }
                div class="relative min-w-48 flex-1" { (search(&self.huds.query, t.s("search-huds", "Search HUDs or tags"), TYPED)) }
                a href="/tf2/hud-editor/editor" class=(NEW) { (t.s("new-hud", "New HUD")) }
            }
            (list(&self.huds, "h-40", t.s("workshop-error", "Could not load the workshop."), &none, |hud| cards::hud(hud, false)))
        }
    }

    fn loadout_half(&self) -> Html {
        let t = t();
        let sorts = [("top", t.s("sort-top", "Top")), ("new", t.s("sort-new", "Newest"))];
        let none = if self.sets.asked.is_empty() && self.sets.class.is_empty() {
            t.s("loadouts-empty", "No public loadouts yet — publish the first one!")
        } else {
            t.s("loadouts-no-match", "No loadouts match.")
        };
        html! {
            div class="flex flex-wrap items-center gap-3 py-6" {
                div class="min-w-0 sm:max-w-xs" { (self.sorts(&self.sets.sort, &sorts)) }
                (self.classes())
                div class="relative min-w-48 flex-1" { (search(&self.sets.query, t.s("search-loadouts", "Search loadouts"), TYPED)) }
                a href="/tf2/loadout" class=(NEW) { (t.s("new-loadout-long", "New loadout")) }
            }
            (list(&self.sets, "h-48", t.s("workshop-error", "Could not load the workshop."), none, |set| cards::loadout(set, self.catalog.as_ref(), false)))
        }
    }

    pub(crate) fn my_huds(&self) -> Html {
        let t = t();
        let typed = self.huds.query.trim().to_lowercase();
        let drafts: Vec<_> =
            self.drafts.iter().flatten().filter(|draft| draft.name.to_lowercase().contains(&typed)).collect();
        html! {
            (header(Header { title: t.s("my-huds", "My HUDs"), back: ("/tf2/hud-editor", "TF2 HUD Editor"), actions: html! {}, heading: true }))
            main class="mx-auto w-full max-w-5xl space-y-10 px-4 py-8" {
                div class="relative" { (search(&self.huds.query, t.s("search-my-huds", "Search your HUDs and drafts"), TYPED)) }
                section aria-labelledby="mine-saved" {
                    h2 id="mine-saved" class="tf2hud-panel-head mb-2" { (t.s("saved-account-title", "Saved to your account")) }
                    @if self.huds.state == State::Loading && self.huds.items.is_empty() && self.member {
                        p role="status" class="px-3 py-6 text-center text-xs text-app-text-dim" { (t.s("loading", "Loading…")) }
                    } @else if self.huds.items.is_empty() {
                        (empty_note(t.s("none-saved", "Nothing saved yet. Use “Save & share” in the editor.")))
                    } @else {
                        ul class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3" {
                            @for hud in &self.huds.items { li data-key=(hud.id) class="contents" { (cards::hud(hud, true)) } }
                        }
                    }
                    (end(&self.huds))
                }
                section aria-labelledby="mine-drafts" {
                    h2 id="mine-drafts" class="tf2hud-panel-head mb-2" { (t.s("local-drafts", "Drafts on this device")) }
                    @if drafts.is_empty() {
                        (empty_note(t.s("no-drafts", "No local drafts.")))
                    } @else {
                        ul class="arrive divide-y divide-app-border rounded-app border border-app-border" {
                            @for draft in drafts {
                                li data-key=(draft.id) class="flex items-center gap-3 px-3 py-2" {
                                    (landing::draft(draft))
                                    span class="shrink-0 text-xs text-app-text-dim" { (dates::moment(draft.updated)) }
                                    (landing::forget(draft))
                                }
                            }
                        }
                    }
                }
            }
            @if !self.member && !self.unsigned {
                (sign_in(t.s("feature-mine", "See your saved HUDs"), "/tf2/hud-editor/mine", &act(&Msg::Unsigned)))
            }
            @if self.removing.is_some() {
                (tf2_ui::confirm(
                    &t.with("delete-hud-title", "Delete “{{name}}”?", &[("name", &self.removing_title())]),
                    t.s("delete-hud-body", "This permanently deletes the HUD, its history and its share links. Forks other people made stay."),
                    t.s("delete", "Delete"), true, &act(&Msg::Keep), act(&Msg::Removes),
                ))
            }
        }
    }

    pub(crate) fn my_loadouts(&self) -> Html {
        let t = t();
        let none = if self.sets.asked.is_empty() && self.sets.class.is_empty() {
            t.s("no-loadouts-saved", "Nothing saved yet. Build a loadout and press “Save loadout”.")
        } else {
            t.s("loadouts-no-match", "No loadouts match.")
        };
        html! {
            (header(Header { title: t.s("my-loadouts", "My loadouts"), back: ("/tf2/loadout", t.s("loadout-previewer", "TF2 Loadout Previewer")), actions: html! {}, heading: true }))
            main class="mx-auto w-full max-w-5xl px-4 pb-16" {
                div class="flex flex-wrap items-center gap-3 py-6" {
                    (self.classes())
                    div class="relative min-w-48 flex-1" { (search(&self.sets.query, t.s("search-my-loadouts", "Search by title or item name"), TYPED)) }
                }
                @if self.member {
                    (list(&self.sets, "h-48", t.s("mine-error", "Could not load your loadouts."), none, |set| cards::loadout(set, self.catalog.as_ref(), true)))
                } @else {
                    (empty_note(none))
                }
            }
            @if !self.member && !self.unsigned {
                (sign_in(t.s("feature-mine-loadouts", "See your saved loadouts"), "/tf2/loadout/mine", &act(&Msg::Unsigned)))
            }
            @if self.removing.is_some() {
                (tf2_ui::confirm(
                    t.s("delete-loadout-title", "Delete this loadout?"),
                    &[self.removing_title(), ". ", t.s("delete-loadout-body", "It will also disappear from the workshop and any shared links.")].concat(),
                    t.s("delete", "Delete"), true, &act(&Msg::Keep), act(&Msg::Removes),
                ))
            }
        }
    }
}

const TYPED: &str = r#"{"Typed":"$value"}"#;

/// Asks for more as the end comes near. Each page has an end of its own, or one still in sight would not be seen again.
fn end<T>(of: &Feed<T>) -> Html {
    html! {
        @if of.more_follows() && of.state == State::Ready {
            div data-key={ "end-" (of.items.len()) } data-seen=(act(&Msg::More)) aria-hidden="true" class="h-10" {}
        }
    }
}

fn list<T: Card>(of: &Feed<T>, high: &str, failed: &str, none: &str, card: impl Fn(&T) -> Html) -> Html {
    if of.state == State::Failed {
        return html! {
            p role="alert" class="arrive py-12 text-center text-sm text-app-danger" {
                (failed) " "
                button type="button" class="underline pointer-coarse:min-h-11" data-do=(act(&Msg::Again)) { (t().s("retry", "Retry")) }
            }
        };
    }
    if of.items.is_empty() && of.state == State::Ready {
        return html! { p class="arrive py-12 text-center text-sm text-app-text-muted" { (none) } };
    }
    let loading = of.state == State::Loading;
    html! {
        ul class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3" aria-busy=(if loading { "true" } else { "false" }) {
            @for one in &of.items { li data-key=(one.id()) class="contents" { (card(one)) } }
            @if loading {
                @for at in 0..if of.items.is_empty() { 6 } else { 3 } {
                    li data-key={ "waiting-" (at) } aria-hidden="true" class={ "flex flex-col gap-2 rounded-app border border-app-border bg-app-bg-subtle p-4 " (high) } {
                        span class="block h-5 w-2/3 rounded-app bg-app-border" {}
                        span class="block h-3 w-1/3 rounded-app bg-app-border" {}
                        span class="block h-3.5 w-full rounded-app bg-app-border" {}
                        span class="block h-3.5 w-4/5 rounded-app bg-app-border" {}
                        span class="mt-auto block h-3 w-24 rounded-app bg-app-border" {}
                    }
                }
            }
        }
        (end(of))
    }
}

trait Card {
    fn id(&self) -> &str;
}
impl Card for crate::Hud {
    fn id(&self) -> &str {
        &self.id
    }
}
impl Card for crate::Loadout {
    fn id(&self) -> &str {
        &self.id
    }
}
