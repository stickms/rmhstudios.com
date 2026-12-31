//! One scheduled watch party, `/rmhtube/party/<code>` (`components/rmhtube/party/PartyPage.tsx`).

use kit::words::language;
use kit::{Answer, Cx, Html, act, html, json, use_t};
use serde::{Deserialize, Serialize};

use super::api::{Person, Refusal};
use super::dates::{local_input, parse, party_time, relative, relative_start};
use super::parts::{button_class, dialog, header, skeleton};
use super::party_icons::icon;
use super::party_report;
use super::{Dialog, FLASH, Loaded, Schedule, Stage, Status, WENT, encode};
use crate::engine::party::can_join;

const PREFIX: &str = "/rmhtube/party/";
/// `GOING_AVATARS` is the server's: it sends no more.
const DEFAULT_AVATAR: &str = "/images/social/default_avatar.png";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Going {
    id: String,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Detail {
    room_id: String,
    name: String,
    description: Option<String>,
    scheduled_for: String,
    is_public: bool,
    max_members: u32,
    host: Person,
    going_count: i64,
    first_going: Vec<Going>,
    viewer_going: bool,
    viewer_is_host: bool,
    closed: bool,
}

#[derive(Deserialize)]
struct One {
    party: Detail,
}

pub struct Page {
    room: String,
    party: Loaded<Detail>,
    /// A moderator removed it, which its refusal says.
    moderated: bool,
    /// Going or not is being answered, or the party cancelled.
    busy: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Msg {
    #[serde(skip)]
    Loaded(Answer),
    Going(bool),
    #[serde(skip)]
    Answered(Answer),
    Join,
    Copy,
    #[serde(skip)]
    Copied(bool),
    Edit,
    AskCancel,
    Cancel,
    #[serde(skip)]
    Cancelled(Answer),
    Report,
    Reporting(party_report::Msg),
}

/// The code in the address, if the address is a party's.
pub fn code_of(path: &str) -> Option<String> {
    let code = path.strip_prefix(PREFIX)?;
    (!code.is_empty() && !code.contains('/')).then(|| crate::engine::media::decode(code))
}

fn page(msg: Msg) -> super::Msg {
    super::Msg::PartyPage(msg)
}

fn does(msg: Msg) -> String {
    act(&page(msg))
}

fn api(room: &str) -> String {
    ["/api/rmhtube/parties/", &encode(room)].concat()
}

#[cfg(target_arch = "wasm32")]
fn origin() -> String {
    kit::browser::window().location().origin().unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn origin() -> String {
    "https://example.test".into()
}

#[derive(Serialize)]
struct Nothing {}

impl Page {
    pub fn new(room: String, cx: &mut Cx<super::Msg>) -> Self {
        cx.get(&api(&room), |answer| page(Msg::Loaded(answer)));
        Self { room, party: Loaded::Waiting, moderated: false, busy: false }
    }

    fn party(&self) -> Option<&Detail> {
        match &self.party {
            Loaded::Ready(party) => Some(party),
            _ => None,
        }
    }

    /// The host, for the list of those the reader follows.
    pub fn host(&self, id: &str) -> Option<&Person> {
        self.party().map(|p| &p.host).filter(|host| host.id == id)
    }

    /// The edit form's answer: the party as it now is.
    pub fn saved(&mut self, text: &str) {
        if let Some(one) = json::read::<One>(text) {
            self.party = Loaded::Ready(one.party);
        }
    }
}

impl Stage {
    pub(super) fn party_update(&mut self, msg: Msg, cx: &mut Cx<super::Msg>) {
        let t = use_t("watch-parties");
        let Some(it) = &mut self.party_page else { return };
        match msg {
            Msg::Loaded(answer) => {
                let refusal: Refusal = json::read(&answer.text).unwrap_or_default();
                it.moderated = refusal.reason.as_deref() == Some("MODERATED");
                it.party = Loaded::from(answer.found::<One>().map(|one| one.party));
            }
            Msg::Going(next) => {
                if !it.busy {
                    it.busy = true;
                    let path = [&api(&it.room), "/rsvp"].concat();
                    let method = if next { "PUT" } else { "DELETE" };
                    cx.send(method, &path, None::<&Nothing>, |answer| page(Msg::Answered(answer)));
                }
            }
            Msg::Answered(answer) => {
                it.busy = false;
                if let Some(one) = answer.clone().found::<One>() {
                    it.party = Loaded::Ready(one.party);
                } else {
                    let refusal: Refusal = json::read(&answer.text).unwrap_or_default();
                    let text = if refusal.reason.as_deref() == Some("CLOSED") {
                        t.s("error-closed", "This party is closed.")
                    } else {
                        t.s("error-going", "Could not update your answer. Try again.")
                    };
                    self.toast(cx, "error", text.into());
                }
            }
            Msg::Join => {
                // The landing, come back to, leaves this room as React's does.
                cx.store(WENT, &it.room);
                cx.go(&["/rmhtube/", &encode(&it.room)].concat());
            }
            Msg::Copy => {
                let link = [&origin(), PREFIX, &it.room].concat();
                cx.copy(&link, |done| page(Msg::Copied(done)));
            }
            Msg::Copied(true) => self.toast(cx, "success", t.s("link-copied", "Link copied").into()),
            Msg::Copied(false) => self.toast(cx, "error", t.s("link-copy-failed", "Could not copy the link").into()),
            Msg::Edit => {
                if let Some(party) = it.party() {
                    self.dialog = Some(Dialog::Schedule(Box::new(Schedule {
                        name: party.name.clone(),
                        description: party.description.clone().unwrap_or_default(),
                        when: local_input(&party.scheduled_for),
                        public: party.is_public,
                        max: party.max_members.to_string(),
                        edit: Some((party.room_id.clone(), party.scheduled_for.clone())),
                        ..Schedule::default()
                    })));
                }
            }
            Msg::AskCancel => self.dialog = Some(Dialog::ConfirmCancel),
            Msg::Cancel => {
                self.dialog = None;
                it.busy = true;
                cx.send("DELETE", &api(&it.room), None::<&Nothing>, |answer| page(Msg::Cancelled(answer)));
            }
            Msg::Cancelled(answer) => {
                if answer.ok() {
                    cx.store(FLASH, "cancelled");
                    cx.go("/rmhtube");
                } else {
                    it.busy = false;
                    self.toast(cx, "error", t.s("error-generic", "Could not save the party. Try again.").into());
                }
            }
            Msg::Report => self.dialog = Some(Dialog::Report(Box::default())),
            Msg::Reporting(msg) => {
                let Some(Dialog::Report(form)) = &mut self.dialog else { return };
                let said = form.update(msg, cx, &it.room, |msg| page(Msg::Reporting(msg)));
                if let Some(said) = said {
                    // Sent: the dialog closes. Refused: it stays as it was filled in.
                    if said.reports {
                        self.dialog = None;
                    }
                    self.next += 1;
                    let toast = said.toast(self.next);
                    let time = if toast.kind == "error" { 6000.0 } else { 4000.0 };
                    self.toasts.push(toast);
                    cx.later(time, super::Msg::Dismiss(self.next));
                }
            }
        }
    }
}

/// `UserAvatar` and `OptimizedImage`: the member's picture through the optimiser, the default one where there is none
/// or it does not load (`data-fallback`).
fn avatar(person: &Going) -> Html {
    let name = person.name.as_deref().unwrap_or("");
    let src = person.image.as_deref().filter(|src| !src.is_empty()).unwrap_or(DEFAULT_AVATAR);
    let own = src.starts_with('/');
    let through = |width: u32| {
        let coded: String = src
            .bytes()
            .map(|b| match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => char::from(b).to_string(),
                b' ' => "+".into(),
                _ => format!("%{b:02X}"),
            })
            .collect();
        format!("/api/image-proxy?url={coded}&w={width}&q=75")
    };
    let set =
        (!own).then(|| [160, 320, 480, 640, 800, 1024, 1280, 1600].map(|w| format!("{} {w}w", through(w))).join(", "));
    let side = if own { "24" } else { "48" };
    html! {
        img src=(if own { src.to_owned() } else { through(48) }) srcset=[set] sizes=[(!own).then_some("24px")]
            alt=(name) width=(side) height=(side) data-slot="avatar" data-fallback=(DEFAULT_AVATAR)
            class={ "rounded-full shrink-0 object-cover " (if own { "" } else { "bg-site-bg-subtle " }) }
            style="width:24px;height:24px";
    }
}

fn waiting() -> Html {
    let t = use_t("watch-parties");
    html! {
        div data-key="waiting" aria-busy="true" {
            p class="sr-only" role="status" { (t.s("loading-party", "Loading party")) }
            div aria-hidden="true" {
                div class="mb-1 flex h-8 items-center" { (skeleton("h-6 w-56 max-w-full")) }
                div class="mb-4 flex flex-wrap items-center gap-x-3 gap-y-1" {
                    div class="flex h-5 items-center" { (skeleton("h-3.5 w-32")) }
                }
                div class="flex h-6 items-center" { (skeleton("h-4 w-48")) }
                div class="mb-4 flex h-5 items-center" { (skeleton("h-3.5 w-24")) }
            }
        }
    }
}

fn missing(moderated: bool) -> Html {
    let t = use_t("watch-parties");
    let closed = use_t("tube-room-reports");
    html! {
        div data-key="missing" class="py-8" {
            @if moderated {
                h1 class="mb-2 text-xl font-semibold" { (closed.s("room-closed-moderator", "This room was closed by a moderator")) }
                p class="mb-4 text-sm text-app-text-muted" { (closed.s("room-closed-moderator-body", "It is no longer listed and cannot be joined.")) }
            } @else {
                h1 class="mb-2 text-xl font-semibold" { (t.s("not-found-title", "Party not found")) }
                p class="mb-4 text-sm text-app-text-muted" { (t.s("not-found-body", "The link may be wrong, or the party was removed.")) }
            }
            a href="/rmhtube" class="text-sm underline" { (t.s("back-landing-v2", "Back to RMH Tube")) }
        }
    }
}

fn article(app: &Stage, it: &Page, party: &Detail) -> Html {
    let t = use_t("watch-parties");
    let start = parse(&party.scheduled_for);
    let joinable = !party.closed && can_join(start, app.clock);
    let (value, unit) = relative_start(start, app.clock);
    let going = t.s("going", "Going");
    let join = t.s("join-room", "Join room");
    let going_button = |variant: &str| {
        html! {
            button type="button" data-slot="button" class=(button_class(variant, "")) aria-pressed=(party.viewer_going.to_string())
                disabled[it.busy] data-do=(does(Msg::Going(!party.viewer_going))) {
                @if party.viewer_going { (icon("check", "")) }
                (going)
            }
        }
    };
    html! {
        article data-key="party" class="arrive" {
            h1 dir="auto" class="mb-1 text-2xl font-semibold" { (party.name) }
            div class="mb-4 flex flex-wrap items-center gap-x-3 gap-y-1" {
                p class="text-sm text-app-text-muted" {
                    (t.with("hosted-by", "Hosted by {{name}}", &[("name", &party.host.name.as_deref().unwrap_or(""))]))
                }
                @if !party.viewer_is_host { (super::panels::subscribe(app, &party.host)) }
            }
            p class="text-base text-app-text" {
                time datetime=(party.scheduled_for) { (party_time(&party.scheduled_for, language())) }
            }
            p class="mb-4 text-sm text-app-text-muted" {
                (if party.closed { t.s("closed-note", "This party is closed.").to_owned() }
                    else { relative(value, unit, language()) })
            }
            @if let Some(description) = party.description.as_deref().filter(|d| !d.is_empty()) {
                p dir="auto" class="mb-4 whitespace-pre-wrap text-sm text-app-text" { (description) }
            }
            div class="mb-6 flex items-center gap-3 border-y border-app-border py-3" {
                (icon("users", "h-4 w-4 text-app-text-muted"))
                span class="text-sm" { (t.count("going-count", "{{count}} going", "{{count}} going", party.going_count)) }
                ul class="flex -space-x-1" aria-label=(t.s("going-avatars", "Some of the people going")) {
                    @for person in &party.first_going {
                        li data-key=(person.id) { (avatar(person)) }
                    }
                }
            }
            @if !party.closed {
                div class="flex flex-wrap gap-2" {
                    @if joinable {
                        button type="button" data-slot="button" class=(button_class("primary", "")) data-do=(does(Msg::Join)) { (join) }
                        (going_button("default"))
                    } @else {
                        (going_button("primary"))
                        button type="button" data-slot="button" class=(button_class("default", "")) disabled
                            title=(t.s("join-opens", "Opens 15 minutes before the start")) { (join) }
                    }
                    a data-slot="button" class=(button_class("default", "")) href={ (api(&it.room)) "/ics" } download {
                        (icon("calendar-plus", ""))
                        (t.s("add-calendar", "Add to calendar"))
                    }
                    button type="button" data-slot="button" class=(button_class("default", "")) data-do=(does(Msg::Copy)) {
                        (icon("link-2", ""))
                        (t.s("copy-link", "Copy link"))
                    }
                    @if !party.viewer_is_host {
                        button type="button" data-slot="button" class=(button_class("ghost", "")) data-do=(does(Msg::Report)) {
                            (icon("flag", ""))
                            (use_t("tube-room-reports").s("report-room", "Report this room"))
                        }
                    }
                }
            }
            @if party.viewer_is_host && !party.closed {
                div class="mt-6 flex flex-wrap gap-2 border-t border-app-border pt-4" {
                    button type="button" data-slot="button" class=(button_class("default", "")) data-do=(does(Msg::Edit)) {
                        (t.s("edit", "Edit"))
                    }
                    button type="button" data-slot="button" class=(button_class("danger", "")) disabled[it.busy]
                        data-do=(does(Msg::AskCancel)) {
                        (t.s("cancel-party", "Cancel party"))
                    }
                }
            }
        }
    }
}

pub fn view(app: &Stage, it: &Page) -> Html {
    let t = use_t("watch-parties");
    html! {
        div class="app-page" {
            div class="border-b border-app-border" { (header(t.s("back-v2", "RMH Tube"), "/rmhtube", Status::Idle)) }
            div class="flex-1 p-4 md:p-8" {
                div class="mx-auto max-w-2xl" {
                    @match &it.party {
                        Loaded::Waiting => (waiting()),
                        Loaded::Failed => (missing(it.moderated)),
                        Loaded::Ready(party) => (article(app, it, party)),
                    }
                }
            }
        }
    }
}

pub fn confirm_cancel() -> Html {
    let t = use_t("watch-parties");
    dialog(
        "max-w-sm",
        "cancel-title",
        html! {
            div class="flex flex-col gap-2 pr-11 text-left" {
                h2 id="cancel-title" class="t-heading flex items-center gap-2" {
                    (icon("triangle-alert", "h-5 w-5 shrink-0 text-site-danger"))
                    (t.s("cancel-title", "Cancel this party?"))
                }
                p class="text-sm text-site-text-muted" { (t.s("cancel-confirm", "Everyone going is told, and the room closes.")) }
            }
            div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4" {
                button type="button" data-slot="button" class=(button_class("default", "")) data-do=(act(&super::Msg::Close)) {
                    (t.s("keep-party", "Keep it"))
                }
                button type="button" data-slot="button" class=(button_class("danger", "")) data-do=(does(Msg::Cancel)) {
                    (t.s("cancel-party", "Cancel party"))
                }
            }
        },
    )
}
