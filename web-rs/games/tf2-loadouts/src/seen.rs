//! The page of a loadout that was shared: its player, its items, and a copy, a like or a report of it.

use kit::{Answer, Cx, Html, act, html, number, use_t};
use serde::Deserialize;
use tf2_loadout::api::{Loadout, Visibility};
use tf2_loadout::catalog::{Index, wear_name};
use tf2_loadout::loadout::{LoadoutEntry, taunt_keys};
use tf2_loadout::rules::{self, Warning};
use tf2_loadout::worn::{taunt, taunt_effect, worn};
use tf2_ui::report::Report;
use tf2_ui::{Btn, Header, Hue, Kind, Size, Tone, encode, header, icon, icons, pill, t, tile};

use crate::picker::kit_name;
use crate::player::{self, Look};
use crate::{Msg, Need, Shared, build, class_name, loadout_url, stage, why};

pub struct Seen {
    /// What the address calls it.
    pub name: String,
    loadout: Option<Box<Loadout>>,
    /// Made once the catalog is here too.
    warnings: Option<Vec<Warning>>,
    failed: Option<&'static str>,
    /// A copy, or a like, is under way.
    busy: bool,
    liking: bool,
    report: Option<Report>,
}

impl Seen {
    pub fn new(name: String) -> Self {
        Self { name, loadout: None, warnings: None, failed: None, busy: false, liking: false, report: None }
    }

    pub fn came(&mut self, answer: Answer) {
        let t = t();
        let missing = answer.status == 404;
        self.loadout = answer.found().map(Box::new);
        self.failed = match (&self.loadout, missing) {
            (Some(_), _) => None,
            (None, true) => Some(t.s("loadout-not-found", "This loadout does not exist or is private.")),
            (None, false) => Some(t.s("loadout-load-failed", "Could not load this loadout.")),
        };
    }

    /// Either came: what the game would not do is looked for once.
    pub fn look(&mut self, index: Option<&Index>) {
        if let (Some(loadout), Some(index), None) = (&self.loadout, index, &self.warnings) {
            self.warnings = Some(rules::warnings(index, loadout.tf_class, &loadout.slots));
        }
    }

    pub fn update(&mut self, msg: Msg, shared: &mut Shared, cx: &mut Cx<Msg>) {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Likes {
            liked: bool,
            like_count: u32,
        }
        #[derive(Deserialize)]
        struct Made {
            id: String,
        }
        let Some(loadout) = &mut self.loadout else { return };
        let t = t();
        match msg {
            Msg::Like | Msg::Copy if !shared.member => {
                shared.need = Some(if matches!(msg, Msg::Like) { Need::Like } else { Need::Copy });
            }
            Msg::Like if !loadout.removed && !self.liking => {
                self.liking = true;
                cx.send("POST", &loadout_url(&loadout.id, "/like"), None::<&()>, Msg::Liked);
            }
            Msg::Liked(answer) => {
                self.liking = false;
                match answer.found::<Likes>() {
                    Some(likes) => (loadout.liked, loadout.like_count) = (likes.liked, likes.like_count),
                    None => shared.say(cx, Tone::Error, t.s("like-failed", "Could not update your like.")),
                }
            }
            Msg::Copy if !loadout.is_owner && !self.busy => {
                self.busy = true;
                cx.send("POST", &loadout_url(&loadout.id, "/fork"), None::<&()>, Msg::Copied);
            }
            Msg::Copied(answer) => {
                let said = why(&answer);
                match answer.found::<Made>() {
                    // It stays busy until the page is gone: a second press would make a second copy.
                    Some(made) => cx.go(&["/tf2/loadout?id=", &encode(&made.id)].concat()),
                    None => {
                        self.busy = false;
                        let said = said.unwrap_or_else(|| t.s("fork-failed", "Could not copy the loadout.").into());
                        shared.say(cx, Tone::Error, said);
                    }
                }
            }
            Msg::Share => cx.command("share", &["/tf2/loadout/l/", &encode(&loadout.slug)].concat()),
            Msg::Reporting(open) => {
                self.report = (open && shared.member).then(|| Report::new("tf2-loadout", &loadout.id));
            }
            Msg::Report(msg) => {
                if let Some(problem) = self.report.as_mut().and_then(|report| report.update(msg, cx, Msg::Report)) {
                    shared.say(cx, Tone::Error, problem);
                }
            }
            _ => {}
        }
    }

    pub fn stages(&self, shared: &Shared) -> Vec<(&'static str, stage::Seen)> {
        let both = self.loadout.as_ref().zip(shared.index.as_ref());
        both.map(|(loadout, index)| ("player", player::seen(loadout.tf_class, &look(loadout, index), shared)))
            .into_iter()
            .collect()
    }

    pub fn view(&self, shared: &Shared) -> Html {
        let t = t();
        let title = self.loadout.as_ref().map_or(t.s("loadout", "Loadout"), |loadout| &loadout.title);
        html! {
            div class="app-page min-h-dvh bg-app-bg text-app-text" {
                (header(Header { title, back: ("/tf2/workshop?type=loadouts", t.s("workshop-back", "Workshop")), actions: html! {}, heading: true }))
                main class="mx-auto w-full max-w-4xl space-y-6 px-4 py-8" {
                    @match (&self.loadout, self.failed) {
                        (Some(loadout), _) => { (self.all(loadout, shared)) }
                        (None, Some(failed)) => { p role="alert" class="arrive py-12 text-center text-sm text-app-danger" { (failed) } }
                        (None, None) => { p role="status" class="py-12 text-center text-sm text-app-text-muted" { (t.s("loading", "Loading…")) } }
                    }
                }
            }
            @if let Some(report) = &self.report { (report.view(&act(&Msg::Reporting(false)), |msg| act(&Msg::Report(msg)))) }
        }
    }

    fn all(&self, loadout: &Loadout, shared: &Shared) -> Html {
        html! {
            div class="arrive space-y-6" {
                (self.head(loadout, shared))
                @match &shared.index {
                    Some(index) => {
                        (player::player("player", loadout.tf_class, &look(loadout, index), shared, "h-72 sm:h-80", html! {}))
                        @if let Some(warnings) = self.warnings.as_ref().filter(|all| !all.is_empty()) { (build::warnings(warnings, index)) }
                        (items(loadout, index))
                    }
                    // Without the catalog its items have no names: that is said, and it can be asked for again.
                    None if shared.lost => { (build::waiting(shared)) }
                    None => {}
                }
            }
        }
    }

    fn head(&self, loadout: &Loadout, shared: &Shared) -> Html {
        let t = t();
        let reports = use_t("workshop-reports");
        let like = if loadout.liked { t.s("liked", "Liked") } else { t.s("like", "Like") };
        let like = [like, " · ", &number(f64::from(loadout.like_count))].concat();
        html! {
            header class="space-y-2" {
                div class="flex flex-wrap items-center gap-2" {
                    h2 dir="auto" class="tf2hud-title min-w-0 text-4xl break-words" { (loadout.title) }
                    (pill(Hue::Accent, class_name(loadout.tf_class)))
                }
                p class="text-sm text-app-text-dim" {
                    @if let Some(author) = &loadout.author { (t.with("by", "by {{name}}", &[("name", &author.name)])) }
                    @if let Some(of) = &loadout.fork_of {
                        " · " (t.s("fork-of-link", "fork of")) " "
                        a href={ "/tf2/loadout/l/" (encode(&of.slug)) } class="underline" { (of.title) }
                    }
                }
                @if !loadout.description.is_empty() { p dir="auto" class="max-w-prose text-sm break-words text-app-text-muted" { (loadout.description) } }
                @if loadout.removed && loadout.is_owner {
                    p role="status" class="text-sm font-semibold text-app-danger" {
                        (reports.s("removed-loadout", "Removed by a moderator. This loadout is private and cannot be published, renamed or copied."))
                    }
                }
                div class="flex flex-wrap items-center gap-2 pt-1" {
                    (Btn { size: Size::Md, icon: Some(icons::HEART), text: &like, press: act(&Msg::Like), off: loadout.removed, pressed: Some(loadout.liked), ..Btn::default() }.html())
                    @if loadout.is_owner {
                        a href={ "/tf2/loadout?id=" (encode(&loadout.id)) } class="inline-flex h-10 items-center gap-1.5 rounded-app-sm bg-app-accent px-4 text-sm font-semibold text-app-accent-fg hover:bg-app-accent-hover pointer-coarse:h-11" {
                            (icon(icons::PENCIL, "size-4")) (t.s("edit", "Edit"))
                        }
                    } @else {
                        (Btn { kind: Kind::Primary, size: Size::Md, icon: Some(icons::GIT_FORK), text: t.s("edit-copy", "Edit a copy"), press: act(&Msg::Copy), off: self.busy, ..Btn::default() }.html())
                    }
                    (Btn { size: Size::Md, icon: Some(icons::COPY), text: t.s("copy-link", "Copy link"), press: act(&Msg::Share), ..Btn::default() }.html())
                    @if shared.member && !loadout.is_owner && loadout.visibility != Visibility::Private {
                        (Btn { size: Size::Md, icon: Some(icons::FLAG), text: reports.s("report-loadout", "Report this loadout"), press: act(&Msg::Reporting(true)), ..Btn::default() }.html())
                    }
                }
            }
        }
    }
}

fn look(loadout: &Loadout, index: &Index) -> Look<'static> {
    let slots = &loadout.slots;
    Look {
        worn: worn(index, slots, &build::worn_keys(slots), None, None),
        taunt: taunt(slots).map(|entry| entry.item),
        effect: taunt_effect(index, slots),
        clip: None,
    }
}

fn items(loadout: &Loadout, index: &Index) -> Html {
    let t = t();
    let weapons = index.weapon_slots(loadout.tf_class).into_iter().map(|slot| slot.word().to_owned()).collect();
    let groups: [(&str, Vec<String>); 3] = [
        (t.s("weapons", "Weapons"), weapons),
        (t.s("cosmetics", "Cosmetics"), build::worn_keys(&loadout.slots)),
        (t.s("taunts", "Taunts"), std::iter::once("action".to_owned()).chain(taunt_keys()).collect()),
    ];
    html! {
        @for (title, keys) in &groups {
            @let worn: Vec<_> = keys.iter().filter_map(|key| loadout.slots.get(key.as_str())).collect();
            @if !worn.is_empty() {
                section aria-label=(title) {
                    h3 class="tf2hud-panel-head mb-2" { (title) }
                    ul class="grid grid-cols-3 gap-3 sm:grid-cols-4 md:grid-cols-6" { @for entry in worn { (one(entry, index)) } }
                }
            }
        }
    }
}

fn one(entry: &LoadoutEntry, index: &Index) -> Html {
    let t = t();
    let item = index.item(entry.item);
    let paint = entry.paint.and_then(|id| index.paint(id));
    let kit = kit_name(index, item, entry);
    let festive = entry.festive == Some(true);
    let wear = entry.wear.and_then(wear_name).filter(|_| kit.is_some() || festive);
    let parts = [
        paint.map(|paint| paint.name.as_str()),
        entry.style.and_then(|key| item?.style(key)).map(|style| style.name.as_str()),
        entry.effect.and_then(|id| index.effect(id)).map(|effect| effect.name.as_str()),
        kit.as_deref(),
        wear,
        festive.then(|| t.s("festivized", "Festivized")),
    ];
    let parts: Vec<&str> = parts.into_iter().flatten().collect();
    html! {
        li class="flex min-w-0 flex-col gap-1" {
            @match item {
                Some(item) => { (tile(item, paint)) }
                None => { span class="flex aspect-[5/4] items-center justify-center rounded-app-sm border-2 border-dashed border-app-border-bright text-xs text-app-text-dim" { "#" (entry.item) } }
            }
            span class="truncate text-xs" { (item.map_or(t.s("unknown-item", "Item no longer in the game"), |item| &item.name)) }
            @if !parts.is_empty() { span class="truncate text-[11px] text-app-text-dim" { (parts.join(" · ")) } }
        }
    }
}
