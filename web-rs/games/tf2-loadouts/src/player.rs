//! The player and the items to turn around: what each shows, which files that takes, and the controls below.

use kit::{Html, act, html};
use tf2_loadout::bodygroups;
use tf2_loadout::catalog::{CatalogItem, TfClass};
use tf2_loadout::loadout::LoadoutEntry;
use tf2_loadout::models::{Team, anim_url, clip_label, model_url};
use tf2_loadout::warpaint::war_paint;
use tf2_loadout::worn::{self, EffectSpec, Worn};
use tf2_ui::{Tab, Tabs, t};

use crate::bench::Bench;
use crate::customize::is_taunt;
use crate::find::{Line, Search};
use crate::stage::{Part, Player, Seen, Show, place};
use crate::{Msg, Shared};

/// What a player stands there with.
#[derive(Default)]
pub struct Look<'a> {
    pub worn: Vec<Worn>,
    pub taunt: Option<i32>,
    /// The taunt's unusual effect.
    pub effect: Option<EffectSpec>,
    /// The clip picked from the list.
    pub clip: Option<&'a str>,
}

pub fn seen(class: TfClass, look: &Look, shared: &Shared) -> Seen {
    let Some(models) = &shared.models else { return Seen::Checking };
    let Some(body) = models.class(class) else {
        return Seen::None(t().s("player-unavailable", "The 3D player is not available yet."));
    };
    let parts = look.worn.iter().filter_map(|worn| {
        let file = models.pick(worn.item, Some(class), worn.style)?;
        Some(Part {
            key: [&worn.key, ":", &file].concat(),
            url: model_url(&file),
            tint: worn.tint.clone(),
            effect: worn.effect.clone(),
            paint: worn.paint.clone(),
            festive: worn.festive,
        })
    });
    // The body's own pose is with the class's usual weapon: another kind of weapon has a pose of its own.
    let stance = look.worn.iter().find_map(|worn| worn.stance);
    let clip = shared.clips.playing(class, look.clip, look.taunt, stance);
    Seen::Some(Show::Player(Box::new(Player {
        class,
        team: shared.team,
        body: model_url(&body),
        groups: bodygroups::merge(look.worn.iter().filter_map(|worn| worn.bodygroups.as_ref())),
        parts: parts.collect(),
        effect: look.effect.clone(),
        clip: clip.map(|clip| anim_url(class, &clip)),
    })))
}

/// The player with the switch of teams below, and `more` below that.
pub fn player(id: &str, class: TfClass, look: &Look, shared: &Shared, high: &str, more: Html) -> Html {
    let t = t();
    let seen = seen(class, look, shared);
    let there = matches!(seen, Seen::Some(_));
    let tab = |team, label| Tab { label, icon: None, count: None, press: act(&Msg::Team(team)), on: shared.team == team };
    let menu = ["team-", id].concat();
    html! {
        div class="flex flex-col gap-1 lg:shrink-0" {
            (place(id, &seen, shared.draws, None, &[high, " rounded-app"].concat()))
            @if there {
                (Tabs {
                    id: &menu, label: t.s("player-team", "Team colours"), small: true, open: shared.is_open(&menu),
                    toggle: act(&Msg::Menu(menu.clone())), close: act(&Msg::Close),
                    tabs: vec![tab(Team::Red, t.s("team-red", "RED")), tab(Team::Blu, t.s("team-blu", "BLU"))],
                }.html())
            }
            (more)
        }
    }
}

/// The list of all the class can do.
pub fn clips(bench: &Bench, shared: &Shared) -> Html {
    let t = t();
    let all = shared.clips.of(bench.class);
    if all.is_empty() {
        return html! {};
    }
    let labels: Vec<String> = all.iter().map(|clip| clip_label(clip)).collect();
    let at = bench.clip.as_ref().and_then(|clip| all.iter().position(|had| had == clip));
    let line = |at: usize| Line::new(at as i32, &labels[at]);
    Search {
        id: "clip",
        label: t.s("animation-pick", "Animation"),
        none: t.s("animation-auto", "Animation: automatic"),
        hint: t.s("animation-search", "Search animations"),
        chosen: at.map(line),
    }
    .html(shared, || (0..labels.len()).map(line).collect(), |at| {
        act(&Msg::Clip(at.and_then(|at| usize::try_from(at).ok())))
    })
}

/// One item as `entry` has it, or as it is. A taunt is performed by the class.
pub fn item(
    id: &str,
    item: &CatalogItem,
    entry: Option<&LoadoutEntry>,
    bench: &Bench,
    shared: &Shared,
    high: &str,
) -> Html {
    let (index, class) = (&bench.index, bench.class);
    let plain = LoadoutEntry::plain(item.id);
    let entry = entry.unwrap_or(&plain);
    let effect = worn::effect(index, entry);
    if is_taunt(item, class) {
        let look = Look { taunt: Some(item.model_id()), effect, ..Look::default() };
        return player(id, class, &look, shared, high, html! {});
    }
    let paint = entry.paint.filter(|_| item.paintable).and_then(|id| index.paint(id));
    let seen = match &shared.models {
        None => Seen::Checking,
        Some(models) => match models.pick(item.model_id(), Some(class), entry.style) {
            None => Seen::None(t().s("model-none", "No 3D model for this item yet.")),
            Some(file) => Seen::Some(Show::Item(class, Box::new(Part {
                url: model_url(&file),
                key: file,
                tint: paint.map(|paint| paint.rgb.clone()),
                effect,
                paint: war_paint(index, entry),
                festive: entry.festive == Some(true),
            }))),
        },
    };
    place(id, &seen, shared.draws, Some(item), &[high, " rounded-app-sm"].concat())
}

/// The file an item is likely to want next, were it put on.
pub fn file_of(item: &CatalogItem, class: TfClass, shared: &Shared) -> Option<String> {
    if is_taunt(item, class) {
        return shared.clips.taunt(item.id, class).map(|clip| anim_url(class, clip));
    }
    shared.models.as_ref()?.pick(item.model_id(), Some(class), None).map(|file| model_url(&file))
}
