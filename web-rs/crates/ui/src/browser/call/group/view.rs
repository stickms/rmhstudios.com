//! What a group call draws (`components/groupcall/*`): the ring (a dialog), the bar with its roster, and the invite
//! picker.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::Status;
use crate::avatar;
use crate::browser::call::Person;
use crate::browser::call::view::{GHOST_ROUND, button, button_class};
use crate::browser::dom::{self, Listener, esc, on};
use crate::browser::motion;
use crate::browser::stay::OVER;
use crate::browser::{api, lazy};
use crate::calc::call::clock;
use crate::calc::group_call::{MAX_PARTICIPANTS, Participant, Phase, Room};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{DANGER_SM, DEFAULT, DEFAULT_SM};

const LINGER: Duration = Duration::from_millis(4000);

const LEAVE: &str = button_class!(
    "",
    "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle pointer-coarse:h-11 has-[>svg]:px-3 h-9 w-9 rounded-full p-0"
);
const DECLINE: &str = button_class!(
    "",
    "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle has-[>svg]:px-3 h-14 w-14 rounded-full p-0"
);
const ACCEPT: &str = button_class!(
    "",
    "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle has-[>svg]:px-3 h-14 w-14 rounded-full p-0"
);

struct Bar {
    root: Element,
    open: Rc<Cell<bool>>,
    _clicks: Listener,
    tick: Option<IntervalHandle>,
    linger: Option<TimeoutHandle>,
}

impl Drop for Bar {
    fn drop(&mut self) {
        if let Some(tick) = self.tick.take() {
            tick.clear();
        }
        if let Some(linger) = self.linger.take() {
            linger.clear();
        }
        self.root.remove();
    }
}

#[derive(Default)]
struct View {
    bar: Option<Bar>,
    /// The ringing dialog, once its part has come.
    ring: Option<Dialog>,
    ringing: bool,
    picker: Option<Dialog>,
}

thread_local!(static VIEW: RefCell<View> = RefCell::default());

pub fn draw(room: &Room, from: Option<&Person>, started: Option<f64>, denied: bool, legs: &HashMap<String, Status>) {
    let ringing = room.phase == Phase::Incoming;
    if ringing != VIEW.with_borrow(|v| v.ringing) {
        let old = VIEW.with_borrow_mut(|v| {
            v.ringing = ringing;
            v.ring.take()
        });
        // Closing moves focus, so outside the borrow.
        if let Some(dialog) = old {
            shut(dialog);
        }
        if ringing {
            leptos::task::spawn_local(ring(room.clone(), from.cloned()));
        }
    } else if ringing
        && let Some(dialog) = VIEW.with_borrow(|v| v.ring.clone())
        && let Some(list) = dom::find::<Element>(dialog.content(), "[data-roster]")
    {
        list.set_inner_html(&rows(room, from, legs));
    }
    if (room.phase != Phase::Active || room.people.len() >= MAX_PARTICIPANTS)
        && let Some(picker) = VIEW.with_borrow_mut(|v| v.picker.take())
    {
        shut(picker);
    }
    if matches!(room.phase, Phase::Idle | Phase::Incoming) {
        let old = VIEW.with_borrow_mut(|v| v.bar.take());
        drop(old);
        return;
    }
    if VIEW.with_borrow(|v| v.bar.is_none()) {
        let bar = build();
        VIEW.with_borrow_mut(|v| v.bar = bar);
    }
    update(room, started, denied, legs);
}

fn origin_label(origin: &str) -> &'static str {
    let t = use_t("c-groupcall");
    match origin {
        "community" => t.s("origin-community", "Community voice room"),
        "party" => t.s("origin-party", "Party voice room"),
        "profile" => t.s("origin-profile", "Space voice room"),
        _ => t.s("title", "Group call"),
    }
}

fn ended_label(reason: &str, origin: &str) -> &'static str {
    let t = use_t("c-groupcall");
    match reason {
        "host-ended" => t.s("ended-host-ended", "The host ended the call"),
        "left" => t.s("ended-left", "You left the call"),
        "empty" => t.s("ended-empty", "Everyone left"),
        "declined" => t.s("ended-declined", "Everyone declined"),
        "unanswered" => t.s("ended-unanswered", "No answer"),
        "failed" => t.s("ended-failed", "Couldn't connect"),
        "full" => t.s("ended-full", "That call is full"),
        "gone" => t.s("ended-gone", "That call has ended"),
        "busy" if origin == "adhoc" => t.s("ended-busy-them", "They're on another call"),
        "busy" => t.s("ended-busy", "You're already on a call"),
        "not-member" => t.s("ended-not-member", "You're not a member of this space"),
        "blocked" | "privacy" if matches!(origin, "community" | "party" | "profile") => {
            t.s("ended-cannot-join", "You can't join this voice room")
        }
        "blocked" | "privacy" => t.s("ended-blocked", "Can't call this person"),
        _ => t.s("ended", "Call ended"),
    }
}

fn status_word(person: &Participant, leg: Option<&Status>) -> Option<&'static str> {
    let t = use_t("c-groupcall");
    match leg {
        _ if person.joined_at.is_none() => Some(t.s("ringing", "Ringing…")),
        Some(Status::Failed) => Some(t.s("peer-failed", "Can't connect")),
        Some(Status::Reconnecting) => Some(t.s("reconnecting", "Reconnecting…")),
        _ => None,
    }
}

fn face(person: &Participant, size: u32) -> String {
    [
        r#"<span class="relative inline-flex shrink-0 rounded-full ring-2 transition ring-transparent" data-face=""#,
        &esc(&person.user_id),
        "\">",
        &avatar::html(person.image.as_deref(), "", size, ""),
        "</span>",
    ]
    .concat()
}

fn trouble(person: &Participant, leg: Option<&Status>) -> Option<(Icon, &'static str)> {
    match leg {
        _ if person.joined_at.is_none() => None,
        Some(Status::Failed) => Some((Icon::SignalZero, "text-site-danger")),
        Some(Status::Reconnecting) => Some((Icon::SignalLow, "text-site-warning")),
        _ => None,
    }
}

fn name_of<'a>(person: &'a Participant, me: &str) -> &'a str {
    if person.user_id == me { use_t("c-groupcall").s("you", "You") } else { &person.name }
}

/// The list layout's rows; `skip` is the caller, whom the ring already names.
fn rows(room: &Room, skip: Option<&Person>, legs: &HashMap<String, Status>) -> String {
    let t = use_t("c-groupcall");
    let mut out = String::new();
    for person in room.roster() {
        if skip.is_some_and(|s| s.id == person.user_id) || room.phase == Phase::Incoming && person.user_id == room.me {
            continue;
        }
        let leg = legs.get(&person.user_id);
        let ringing = if person.joined_at.is_none() { " opacity-70" } else { "" };
        out += r#"<li class="flex items-center gap-2.5 border-b border-site-border py-1.5"#;
        out += ringing;
        out += "\">";
        out += &face(person, 32);
        out += r#"<span class="flex min-w-0 flex-1 items-center gap-1.5"><bdi class="truncate text-sm font-medium text-site-text">"#;
        out += &esc(name_of(person, &room.me));
        out += "</bdi>";
        if person.host {
            out += &markup(Icon::Crown, "h-3.5 w-3.5 shrink-0 text-site-text-muted");
            out += &sr(t.s("host", "Host"));
        }
        out += r#"</span><span class="flex shrink-0 items-center gap-1.5 text-xs">"#;
        if person.muted {
            out += &markup(Icon::MicOff, "h-3.5 w-3.5 text-site-text-muted");
            out += &sr(t.s("muted", "muted"));
        }
        if let Some((icon, tone)) = trouble(person, leg) {
            out += &markup(icon, "h-3.5 w-3.5");
            out += &[r#"<span class=""#, tone, "\">", &esc(status_word(person, leg).unwrap_or_default()), "</span>"]
                .concat();
        } else if let Some(word) = status_word(person, leg) {
            out += &markup(Icon::PhoneOutgoing, "h-3.5 w-3.5 text-site-text-muted");
            out += &[r#"<span class="text-site-text-muted">"#, &esc(word), "</span>"].concat();
        }
        out += "</span></li>";
    }
    out
}

fn sr(word: &str) -> String {
    [r#"<span class="sr-only">"#, &esc(word), "</span>"].concat()
}

/// The overlapping faces of the bar.
fn strip(room: &Room, legs: &HashMap<String, Status>) -> String {
    let t = use_t("c-groupcall");
    let all = room.roster();
    let mut out = String::new();
    for person in all.iter().take(4) {
        let leg = legs.get(&person.user_id);
        let ringing = person.joined_at.is_none();
        out += if ringing {
            r#"<li class="relative -ms-2 first:ms-0 opacity-70">"#
        } else {
            r#"<li class="relative -ms-2 first:ms-0">"#
        };
        out += &face(person, 26);
        let badge = trouble(person, leg).or_else(|| {
            let icon = if ringing { Some(Icon::PhoneOutgoing) } else { person.muted.then_some(Icon::MicOff) };
            icon.map(|icon| (icon, "text-site-text-muted"))
        });
        if let Some((icon, tone)) = badge {
            out += r#"<span class="absolute -bottom-0.5 -end-0.5 inline-flex rounded-full p-0.5">"#;
            out += &markup(icon, &["h-2.5 w-2.5 ", tone].concat());
            out += "</span>";
        }
        let mut said = name_of(person, &room.me).to_owned();
        for word in [status_word(person, leg), person.muted.then(|| t.s("muted", "muted"))].into_iter().flatten() {
            said += " — ";
            said += word;
        }
        out += &sr(&said);
        out += "</li>";
    }
    if all.len() > 4 {
        out += &[
            r#"<li class="-ms-2 inline-flex size-6.5 items-center justify-center rounded-full bg-site-bg-subtle text-xs text-site-text-muted">+"#,
            &(all.len() - 4).to_string(),
            "</li>",
        ]
        .concat();
    }
    out
}

fn build() -> Option<Bar> {
    let root = dom::append(
        &[
            r#"<div class="call-banner pointer-events-none fixed inset-x-0 top-3 z-call flex justify-center px-2" style="padding-top: max(0.5rem, var(--safe-top, 0px));" "#,
            OVER,
            r#"><div class="pointer-events-auto w-full max-w-lg"><p class="sr-only" aria-live="polite"></p><div class="surface-chrome flex items-center gap-2 rounded-site px-2.5 py-2"><ul class="flex items-center shrink-0"></ul><div class="min-w-0 flex-1"><p class="truncate text-sm font-medium text-site-text"></p><p class="flex items-center gap-1.5 truncate text-xs text-site-text-muted"><span></span></p></div></div></div></div>"#,
        ]
        .concat(),
    )?;
    let open = Rc::new(Cell::new(false));
    let shown = open.clone();
    let clicks = on(&root, "click", move |event| match dom::act(&event).as_deref() {
        Some("mute") => super::toggle_mute(),
        Some("leave") => super::leave(),
        Some("end") => super::end_for_everyone(),
        Some("people") => {
            shown.set(!shown.get());
            super::draw();
        }
        Some("invite") => leptos::task::spawn_local(pick()),
        _ => {}
    });
    Some(Bar { root, open, _clicks: clicks, tick: None, linger: None })
}

/// Writes only what changed where it matters: the live line, and the buttons that hold focus.
fn set_text(within: &Element, selector: &str, text: &str) {
    if let Some(element) = dom::find::<Element>(within, selector)
        && element.text_content().as_deref() != Some(text)
    {
        element.set_text_content(Some(text));
    }
}

fn update(room: &Room, started: Option<f64>, denied: bool, legs: &HashMap<String, Status>) {
    let Some((root, open)) = VIEW.with_borrow(|v| v.bar.as_ref().map(|b| (b.root.clone(), b.open.clone()))) else {
        return;
    };
    let t = use_t("c-groupcall");
    let (status, said) = match room.phase {
        Phase::Joining => (t.s("joining", "Joining…").to_owned(), t.s("joining", "Joining…")),
        Phase::Ended => {
            let label = ended_label(&room.reason, &room.origin);
            (label.to_owned(), label)
        }
        _ => (elapsed(started), t.s("in-call", "You're in the call")),
    };
    set_text(&root, "p[aria-live]", said);
    set_text(&root, "p.font-medium", origin_label(&room.origin));
    set_text(&root, "p.text-xs > span", &status);
    let active = room.phase == Phase::Active;
    if let Some(timer) = dom::find::<Element>(&root, "p.text-xs > span") {
        dom::set_attr(&timer, "class", active.then_some("tabular-nums"));
        dom::set_attr(&timer, "role", active.then_some("timer"));
        dom::set_attr(&timer, "aria-label", active.then(|| t.s("call-duration", "Call duration")));
    }
    if let Some(line) = dom::find::<Element>(&root, "p.text-xs") {
        let ringing = active.then(|| room.ringing()).filter(|n| *n > 0);
        let old = dom::find::<Element>(&line, "[data-ringing]");
        match (ringing, old) {
            (Some(n), old) => {
                let count = t.count("ringing-count", "{{count}} still ringing", "{{count}} still ringing", n);
                if old.is_none() {
                    let _ = line.insert_adjacent_html("beforeend", r#"<span class="truncate" data-ringing></span>"#);
                }
                set_text(&line, "[data-ringing]", &["· ", &count].concat());
            }
            (None, Some(old)) => old.remove(),
            _ => {}
        }
    }
    if let Some(faces) = dom::find::<Element>(&root, "ul") {
        faces.set_inner_html(&strip(room, legs));
    }
    let Some(card) = dom::find::<Element>(&root, ".surface-chrome") else { return };
    let live = room.phase != Phase::Ended;
    let mute = dom::find::<Element>(&card, "[data-act=mute]");
    if live && mute.is_none() {
        let buttons = [
            button("ghost", "icon", GHOST_ROUND, "mute", "", r#" aria-pressed="false""#, ""),
            button("danger", "default", LEAVE, "leave", t.s("leave", "Leave"), "", &markup(Icon::PhoneOff, "h-4 w-4")),
        ]
        .concat();
        let _ = card.insert_adjacent_html("beforeend", &buttons);
    } else if !live {
        for selector in ["[data-act=mute]", "[data-act=people]", "[data-act=leave]"] {
            if let Some(gone) = dom::find::<Element>(&card, selector) {
                gone.remove();
            }
        }
    }
    let pressed = if room.muted { "true" } else { "false" };
    if let Some(mute) = dom::find::<Element>(&card, "[data-act=mute]")
        && (mute.get_attribute("aria-pressed").as_deref() != Some(pressed)
            || mute.get_attribute("aria-label") == Some(String::new()))
    {
        let _ = mute.set_attribute("aria-pressed", pressed);
        let _ =
            mute.set_attribute("aria-label", if room.muted { t.s("unmute", "Unmute") } else { t.s("mute", "Mute") });
        if let Some(holder) = mute.first_element_child() {
            holder.set_inner_html(&markup(if room.muted { Icon::MicOff } else { Icon::Mic }, "h-4 w-4"));
        }
    }
    if active {
        if dom::find::<Element>(&card, "[data-act=people]").is_none()
            && let Some(leave) = dom::find::<Element>(&card, "[data-act=leave]")
        {
            let html =
                button("default", "sm", &[DEFAULT_SM, " gap-1 rounded-full px-2.5"].concat(), "people", "", "", "");
            let _ = leave.insert_adjacent_html("beforebegin", &html);
        }
        if let Some(people) = dom::find::<Element>(&card, "[data-act=people]") {
            let count = t.count("participants", "{{count}} person", "{{count}} people", room.joined());
            // Named by what it shows.
            let _ = people.remove_attribute("aria-label");
            let _ = people.set_attribute("aria-expanded", if open.get() { "true" } else { "false" });
            if let Some(holder) = people.first_element_child() {
                let chevron = if open.get() { Icon::ChevronUp } else { Icon::ChevronDown };
                holder.set_inner_html(
                    &[r#"<span class="text-xs tabular-nums">"#, &esc(&count), "</span>", &markup(chevron, "h-4 w-4")]
                        .concat(),
                );
            }
        }
    }
    panel(room, &root, active && open.get(), legs);
    let old = dom::find::<Element>(&root, "[data-denied]");
    match (denied, old, root.first_element_child()) {
        (true, None, Some(column)) => {
            let text = esc(t.s("mic-denied", "Microphone access was blocked. Allow it in your browser to join calls."));
            let html = [
                r#"<p class="surface-overlay mt-2 rounded-site px-3 py-2 text-xs text-site-text-muted" data-denied>"#,
                &text,
                "</p>",
            ]
            .concat();
            let _ = column.insert_adjacent_html("beforeend", &html);
        }
        (false, Some(old), _) => old.remove(),
        _ => {}
    }
    timers(room.phase, started);
    super::meter::talking().iter().for_each(|user| speaking(user, true));
}

/// The ring round a face, and the word for those who cannot see it, changed in place: it flips a few times a second.
pub fn speaking(user: &str, on: bool) {
    let Some(root) = VIEW.with_borrow(|v| v.bar.as_ref().map(|b| b.root.clone())) else { return };
    let still = motion::motion_still() || motion::media("(prefers-reduced-motion: reduce)");
    for face in dom::all::<Element>(&root, "[data-face]") {
        if face.get_attribute("data-face").as_deref() != Some(user) {
            continue;
        }
        let _ = face.class_list().toggle_with_force("ring-site-accent", on);
        let _ = face.class_list().toggle_with_force("ring-transparent", !on);
        dom::set_style(&face, "transform", (on && !still).then_some("scale(1.06)"));
        let Some(row) = face.parent_element() else { continue };
        // In the strip the faces overlap, and whoever talks comes to the front.
        let strip = row.class_list().contains("relative");
        if strip {
            let _ = row.class_list().toggle_with_force("z-10", on);
        }
        let old = dom::find::<Element>(&row, "[data-speaking]");
        let holder = if strip { Some(row) } else { face.next_element_sibling() };
        match (on, old, holder) {
            (true, None, Some(holder)) => {
                let word = use_t("c-groupcall").s("speaking", "Speaking");
                let dash = if strip { " — " } else { "" };
                let html = [r#"<span class="sr-only" data-speaking>"#, dash, &esc(word), "</span>"].concat();
                let _ = holder.insert_adjacent_html("beforeend", &html);
            }
            (false, Some(old), _) => old.remove(),
            _ => {}
        }
    }
}

fn panel(room: &Room, root: &Element, shown: bool, legs: &HashMap<String, Status>) {
    let old = dom::find::<Element>(root, "[data-panel]");
    if !shown {
        if let Some(old) = old {
            old.remove();
        }
        return;
    }
    let t = use_t("c-groupcall");
    if old.is_none()
        && let Some(card) = dom::find::<Element>(root, ".surface-chrome")
    {
        let html = r#"<div class="surface-overlay mt-2 rounded-site p-2" data-panel><ul class="flex flex-col" data-roster></ul><div class="mt-2 flex flex-wrap items-center justify-end gap-2"></div></div>"#;
        let _ = card.insert_adjacent_html("afterend", html);
    }
    if let Some(list) = dom::find::<Element>(root, "[data-roster]") {
        list.set_inner_html(&rows(room, None, legs));
    }
    let Some(actions) = dom::find::<Element>(root, "[data-roster] + div") else { return };
    let mut wanted = String::new();
    if room.people.len() < MAX_PARTICIPANTS {
        let label = [markup(Icon::UserPlus, "h-4 w-4"), esc(t.s("invite", "Invite"))].concat();
        wanted += &raw_button("default", DEFAULT_SM, "invite", &label);
    }
    if room.host == room.me {
        wanted += &raw_button("danger", DANGER_SM, "end", &esc(t.s("end-for-everyone", "End for everyone")));
    }
    // Only when they change, so a focused button stays.
    if actions.get_attribute("data-kind") != Some(wanted.len().to_string()) {
        let _ = actions.set_attribute("data-kind", &wanted.len().to_string());
        actions.set_inner_html(&wanted);
    }
}

/// `ui::button::html` with markup, not words, inside.
fn raw_button(variant: &str, class: &str, act: &str, inner: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant,
        r#"" data-size="sm" class=""#,
        class,
        r#"" data-act=""#,
        act,
        r#""><span data-slot="button-label" class="contents">"#,
        inner,
        "</span></button>",
    ]
    .concat()
}

fn elapsed(started: Option<f64>) -> String {
    let since = started.map_or(0.0, |at| (js_sys::Date::now() - at) / 1000.0);
    clock(since.max(0.0) as u32)
}

fn timers(phase: Phase, started: Option<f64>) {
    VIEW.with_borrow_mut(|view| {
        let Some(bar) = &mut view.bar else { return };
        if let Some(tick) = bar.tick.take() {
            tick.clear();
        }
        if phase == Phase::Active {
            let root = bar.root.clone();
            let tick = move || set_text(&root, "[role=timer]", &elapsed(started));
            bar.tick = set_interval_with_handle(tick, Duration::from_secs(1)).ok();
        }
        if phase == Phase::Ended {
            if bar.linger.is_none() {
                bar.linger = set_timeout_with_handle(super::dismiss, LINGER).ok();
            }
        } else if let Some(linger) = bar.linger.take() {
            linger.clear();
        }
    });
}

/// `Dialog::on` and `close`, called inside the dialogs' own part (fetched by now) so they stay out of the main file.
fn hear(dialog: &Dialog, event: &'static str, run: impl FnMut(&Element, web_sys::Event) + 'static) {
    let (dialog, run) = (dialog.clone(), Box::new(run));
    leptos::task::spawn_local(async move {
        let _ = lazy::dialog_on(dialog, event, run).await;
    });
}

fn shut(dialog: Dialog) {
    leptos::task::spawn_local(async move {
        let _ = lazy::dialog_close(dialog).await;
    });
}

async fn open_dialog(width: &'static str, focus_self: bool, body: String, dismissed: fn()) -> Option<Dialog> {
    let mut look = Look::new(width);
    look.scrim = "glass-scrim fixed inset-0 z-call";
    look.described = false;
    look.focus_self = focus_self;
    let dialog = lazy::dialog(look, body, Box::new(dismissed)).await.ok()??;
    let _ = dialog.content().class_list().add_1("z-call-dialog");
    Some(dialog)
}

async fn ring(room: Room, from: Option<Person>) {
    let t = use_t("c-groupcall");
    let caller = from.as_ref().and_then(|f| [&f.name, &f.handle].into_iter().flatten().find(|n| !n.is_empty()));
    let origin = origin_label(&room.origin);
    let title = caller.map_or_else(
        || origin.to_owned(),
        |name| t.with("incoming-from", "{{name}} is calling", &[("name", name)]).into_owned(),
    );
    let picture = from.as_ref().map_or_else(String::new, |f| avatar::html(f.image.as_deref(), "", 80, ""));
    let body = [
        r#"<p class="flex items-center justify-center gap-2 text-sm text-site-text-muted">"#,
        &markup(Icon::PhoneIncoming, "h-4 w-4"),
        &esc(t.s("incoming", "Incoming group call")),
        r#"</p><div class="mt-5 flex flex-col items-center gap-3 text-center">"#,
        &picture,
        r#"<h2 data-dialog-title class="text-lg font-semibold text-site-text">"#,
        &esc(&title),
        r#"</h2><p class="text-xs text-site-text-muted">"#,
        &esc(origin),
        r#"</p></div><div class="mt-5"><p class="text-xs font-medium text-site-text-muted">"#,
        &esc(t.s("incoming-roster", "Already in this call")),
        r#"</p><ul class="flex flex-col" data-roster>"#,
        &rows(&room, from.as_ref(), &HashMap::new()),
        r#"</ul></div><div class="mt-7 flex items-center justify-center gap-4">"#,
        &button(
            "danger",
            "default",
            DECLINE,
            "decline",
            t.s("decline", "Decline"),
            "",
            &markup(Icon::PhoneOff, "h-5 w-5"),
        ),
        &button("default", "default", ACCEPT, "accept", t.s("accept", "Accept"), "", &markup(Icon::Phone, "h-5 w-5")),
        r#"</div><p class="mt-4 text-center text-xs text-site-text-muted">"#,
        &esc(t.s("answer-hint", "Answering asks for microphone access.")),
        "</p>",
    ]
    .concat();
    let Some(dialog) = open_dialog(dialog::SM, true, body, super::decline).await else { return };
    // Answered or given up while the dialog's part was on its way.
    if !VIEW.with_borrow(|v| v.ringing) || super::id() != room.id {
        return shut(dialog);
    }
    let call = room.id.unwrap_or_default();
    hear(&dialog, "click", move |_, event| match dom::act(&event).as_deref() {
        Some("accept") => leptos::task::spawn_local(super::join(call.clone())),
        Some("decline") => super::decline(),
        _ => {}
    });
    VIEW.with_borrow_mut(|v| v.ring = Some(dialog));
}

pub fn invite_failed(full: bool) {
    let t = use_t("c-groupcall");
    toast::error(if full {
        t.count(
            "room-full",
            "This call is full — it holds up to {{max}} person.",
            "This call is full — it holds up to {{max}} people.",
            MAX_PARTICIPANTS,
        )
        .replace("{{max}}", "8")
    } else {
        t.s("invite-failed", "Couldn't invite anyone to this call.").to_owned()
    });
}

// ---- The invite picker -----------------------------------------------------------------------------------------------

#[derive(Default)]
struct Picker {
    found: Vec<Value>,
    picked: Vec<Value>,
    max: usize,
    /// Counts searches, so that a slow answer does not replace a later one.
    search: u32,
    loading: bool,
}

fn spinner(size: &str) -> String {
    let label = use_t("c-ui").s("loading", "Loading…");
    [
        r#"<span class="inline-block shrink-0 align-middle animate-spin motion-reduce:animate-none rounded-full border-2 border-current border-t-transparent opacity-80 text-site-accent" role="status" aria-label=""#,
        &esc(label),
        r#"" style="width:"#,
        size,
        "px;height:",
        size,
        r#"px"></span>"#,
    ]
    .concat()
}

fn person_name(person: &Value) -> String {
    let t = use_t("c-groupcall");
    let text = |key: &str| person[key].as_str().map(str::trim).filter(|s| !s.is_empty());
    match (text("name"), text("handle")) {
        (Some(name), _) => name.to_owned(),
        (None, Some(handle)) => ["@", handle].concat(),
        _ => text("username").unwrap_or_else(|| t.s("someone", "Someone")).to_owned(),
    }
}

fn show(dialog: &Dialog, picker: &Picker, query: &str) {
    let t = use_t("c-groupcall");
    let content = dialog.content();
    let chosen = |id: &Value| picker.picked.iter().any(|p| &p["id"] == id);
    let full = picker.picked.len() >= picker.max;
    if let Some(chips) = dom::find::<Element>(content, "[data-chips]") {
        let html: String = picker
            .picked
            .iter()
            .enumerate()
            .map(|(at, person)| {
                let name = person_name(person);
                [
                    r#"<li><button type="button" data-act="remove" data-at=""#,
                    &at.to_string(),
                    r#"" aria-label=""#,
                    &esc(&t.with("invite-remove", "Remove {{name}}", &[("name", &name)])),
                    r#"" class="flex items-center gap-1.5 rounded-full py-1 pl-1 pr-2 text-xs font-medium text-site-text transition-colors duration-150 hover:bg-site-surface-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-site-accent/50">"#,
                    &avatar::html(person["image"].as_str(), "", 18, ""),
                    r#"<span class="max-w-32 truncate">"#,
                    &esc(&name),
                    "</span>",
                    &markup(Icon::X, "h-3 w-3 text-site-text-muted"),
                    "</button></li>",
                ]
                .concat()
            })
            .collect();
        chips.set_inner_html(&html);
    }
    if let Some(trailing) = dom::find::<Element>(content, "[data-trailing]") {
        trailing.set_inner_html(&if picker.loading { spinner("16") } else { String::new() });
    }
    if let Some(list) = dom::find::<Element>(content, "[data-found]") {
        let mut html = String::new();
        for (at, person) in picker.found.iter().enumerate() {
            let on = chosen(&person["id"]);
            html += r#"<li><button type="button" data-act="toggle" data-at=""#;
            html += &at.to_string();
            html += r#"" aria-pressed=""#;
            html += if on { "true\"" } else { "false\"" };
            html += if !on && full { " disabled" } else { "" };
            html += r#" class="row-hover flex w-full items-center gap-3 border-b border-site-border py-2 text-left transition-[background-color,border-color] duration-150 hover:bg-site-surface-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-site-accent/50 disabled:cursor-not-allowed disabled:opacity-45"#;
            html += if on { r#" border-site-accent">"# } else { "\">" };
            html += &avatar::html(person["image"].as_str(), "", 32, "shrink-0");
            html +=
                r#"<span class="min-w-0 flex-1"><span class="block truncate text-sm font-semibold text-site-text">"#;
            html += &esc(&person_name(person));
            html += "</span>";
            if let Some(handle) = person["handle"].as_str() {
                html += r#"<span class="block truncate text-xs text-site-text-muted"><bdi>@"#;
                html += &esc(handle);
                html += "</bdi></span>";
            }
            html += "</span>";
            if person["online"] == true {
                html += r#"<span class="shrink-0 text-xs font-medium text-site-success">"#;
                html += &esc(t.s("invite-online", "Online"));
                html += "</span>";
            }
            if on {
                html += &markup(Icon::Check, "h-4 w-4 shrink-0 text-site-accent");
            }
            html += "</button></li>";
        }
        if picker.found.is_empty() && picker.loading {
            html = [r#"<li class="flex justify-center py-8">"#, &spinner("20"), "</li>"].concat();
        } else if picker.found.is_empty() {
            let none = if query.is_empty() {
                t.s("invite-empty", "Nobody to invite yet")
            } else {
                t.s("invite-no-results", "Nobody matches that.")
            };
            html = [
                r#"<li data-slot="empty-state" class="flex flex-col items-start gap-2 py-8"><p class="t-body max-w-prose text-site-text-muted">"#,
                &esc(none),
                "</p></li>",
            ]
            .concat();
        }
        list.set_inner_html(&html);
    }
    let left = picker.max.saturating_sub(picker.picked.len());
    let said = if full {
        t.count(
            "invite-max",
            "You can invite up to {{count}} person at once",
            "You can invite up to {{count}} people at once",
            picker.max,
        )
    } else {
        t.count("invite-remaining", "{{count}} more can join", "{{count}} more can join", left)
    };
    set_text(content, "p[aria-live]", &said);
    if let Some(confirm) = dom::find::<Element>(content, "[data-act=confirm]") {
        dom::set_attr(&confirm, "disabled", picker.picked.is_empty().then_some(""));
    }
}

fn search(dialog: Dialog, picker: Rc<RefCell<Picker>>, query: String) {
    let turn = {
        let mut picker = picker.borrow_mut();
        picker.search += 1;
        picker.search
    };
    let wait = if query.is_empty() { 0 } else { 250 };
    picker.borrow_mut().loading = true;
    show(&dialog, &picker.borrow(), &query);
    set_timeout(
        move || {
            if picker.borrow().search != turn {
                return;
            }
            leptos::task::spawn_local(async move {
                let mut url = "/api/groupcalls/invitable".to_owned();
                if !query.is_empty() {
                    url += "?q=";
                    url += &String::from(js_sys::encode_uri_component(&query));
                }
                let found = api::get::<Value>(&url).await.unwrap_or_default();
                if picker.borrow().search == turn && dialog.is_open() {
                    let mut answered = picker.borrow_mut();
                    answered.found = found["users"].as_array().cloned().unwrap_or_default();
                    answered.loading = false;
                    drop(answered);
                    show(&dialog, &picker.borrow(), &query);
                }
            });
        },
        Duration::from_millis(wait),
    );
}

/// Arrows walk the rows, up from the first back to the field; Backspace in an empty field takes the last chip.
fn keys(content: &Element, event: &KeyboardEvent, picker: &RefCell<Picker>) -> bool {
    let Some(target) = event.target().map(JsCast::unchecked_into::<Element>) else { return false };
    let Some(field) = dom::find::<HtmlInputElement>(content, "input") else { return false };
    let row = |at: usize| {
        let found =
            dom::find::<HtmlElement>(content, &["[data-act=toggle][data-at=\"", &at.to_string(), "\"]"].concat());
        found.map(|row| drop(row.focus())).is_some()
    };
    let at = target.get_attribute("data-at").and_then(|at| at.parse::<usize>().ok());
    let in_field = target.tag_name() == "INPUT";
    let (handled, changed) = match event.key().as_str() {
        "ArrowDown" if in_field => (row(0), false),
        "ArrowDown" if at.is_some() => (row(at.unwrap_or(0) + 1) || true, false),
        "ArrowUp" if at == Some(0) => (field.focus().is_ok(), false),
        "ArrowUp" if at.is_some() => (row(at.unwrap_or(1) - 1), false),
        "Backspace" if in_field && field.value().is_empty() => {
            let gone = picker.borrow_mut().picked.pop().is_some();
            (gone, gone)
        }
        _ => (false, false),
    };
    if handled {
        event.prevent_default();
    }
    changed
}

async fn pick() {
    let t = use_t("c-groupcall");
    let max = super::with(|g| MAX_PARTICIPANTS.saturating_sub(g.room.people.len()));
    let search_word = esc(t.s("invite-search", "Search people"));
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("invite-title", "Invite to the call")),
        r#"</h2></div><ul class="flex flex-wrap gap-1.5" data-chips></ul><div class="relative min-w-0" data-slot="search-field">"#,
        &markup(Icon::Search, "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted"),
        r#"<input type="search" class="h-10 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-11 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted" aria-label=""#,
        &esc(t.s("field-search-people", "Search people")),
        r#"" placeholder=""#,
        &search_word,
        r#""><span class="pointer-events-none absolute end-3 top-1/2 -translate-y-1/2 empty:hidden" data-trailing></span></div><div class="max-h-[min(50vh,20rem)] overflow-y-auto"><ul class="flex flex-col gap-1.5" data-found></ul></div><div class=""#,
        dialog::FOOTER,
        r#" sm:items-center sm:justify-between"><p class="text-xs text-site-text-muted" aria-live="polite"></p><div class="flex gap-2 sm:justify-end">"#,
        &button("default", "default", DEFAULT, "cancel", "", "", &esc(t.s("invite-cancel", "Cancel"))).replace(r#" aria-label="""#, ""),
        &button("default", "default", DEFAULT, "confirm", "", "", &esc(t.s("invite", "Invite"))).replace(r#" aria-label="""#, ""),
        "</div></div>",
    ]
    .concat();
    let Some(dialog) = open_dialog(dialog::SM_MD, false, body, || {}).await else { return };
    if super::phase() != Phase::Active {
        return shut(dialog);
    }
    let picker = Rc::new(RefCell::new(Picker { max, ..Picker::default() }));
    let value = |content: &Element| {
        dom::find::<HtmlInputElement>(content, "input").map_or_else(String::new, |i| i.value().trim().to_owned())
    };
    let (held, open) = (picker.clone(), dialog.clone());
    hear(&dialog, "click", move |content, event| {
        let Some(act) = dom::act(&event) else { return };
        let button = event.target().map(JsCast::unchecked_into::<Element>).and_then(|t| t.closest("[data-at]").ok()?);
        let at = button.and_then(|b| b.get_attribute("data-at")?.parse::<usize>().ok());
        match (act.as_str(), at) {
            ("cancel", _) => return shut(open.clone()),
            ("confirm", _) => {
                let ids = held.borrow().picked.iter().filter_map(|p| p["id"].as_str().map(str::to_owned)).collect();
                shut(open.clone());
                return super::invite(ids);
            }
            ("remove", Some(at)) => {
                let mut picker = held.borrow_mut();
                if at < picker.picked.len() {
                    picker.picked.remove(at);
                }
            }
            ("toggle", Some(at)) => {
                let mut picker = held.borrow_mut();
                let Some(person) = picker.found.get(at).cloned() else { return };
                let before = picker.picked.len();
                picker.picked.retain(|p| p["id"] != person["id"]);
                if picker.picked.len() == before && before < picker.max {
                    picker.picked.push(person);
                }
            }
            _ => return,
        }
        show(&open, &held.borrow(), &value(content));
        // The row was redrawn under the focus.
        if act == "toggle"
            && let Some(at) = at
            && let Some(row) =
                dom::find::<HtmlElement>(content, &["[data-act=toggle][data-at=\"", &at.to_string(), "\"]"].concat())
        {
            let _ = row.focus();
        }
    });
    let (held, open) = (picker.clone(), dialog.clone());
    hear(&dialog, "keydown", move |content, event| {
        if keys(content, &event.unchecked_into(), &held) {
            show(&open, &held.borrow(), "");
        }
    });
    let (held, open) = (picker.clone(), dialog.clone());
    hear(&dialog, "input", move |content, _| search(open.clone(), held.clone(), value(content)));
    search(dialog.clone(), picker, String::new());
    if let Some(field) = dom::find::<HtmlElement>(dialog.content(), "input") {
        let _ = field.focus();
    }
    VIEW.with_borrow_mut(|v| v.picker = Some(dialog));
}
