//! The banner (`components/call/CallOverlay.tsx`): a ring with Accept, Decline and a menu, and otherwise a bar that
//! leaves the page usable. It is on `<body>`, above the frame of `stay`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use super::Person;
use crate::avatar;
use crate::browser::dom::{self, Listener, esc, on};
use crate::browser::menu;
use crate::browser::motion::motion_still;
use crate::browser::stay::OVER;
use crate::calc::call::{Call, Phase, Reason, clock};
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialogs::Confirm;
use crate::islands::menu::ROW;
use crate::islands::toast;

/// How long the ended card stays.
const LINGER: Duration = Duration::from_millis(4000);

/// `buttonVariants` as the overlay's buttons merge it.
macro_rules! button {
    ($border:literal, $rest:literal) => {
        concat!(
            "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border ",
            $border,
            "text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] ",
            "disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none ",
            "[&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger ",
            $rest
        )
    };
}
pub(super) use button as button_class;
pub const GHOST_ROUND: &str =
    button!("border-transparent ", "text-site-text hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 rounded-full");
pub const DANGER_ROUND: &str = button!(
    "",
    "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle pointer-coarse:h-11 has-[>svg]:px-3 h-9 w-9 rounded-full p-0"
);
pub const DEFAULT_ROUND: &str = button!(
    "",
    "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle pointer-coarse:h-11 has-[>svg]:px-3 h-9 w-9 rounded-full p-0"
);

const NAME: &str = "truncate text-sm font-medium text-site-text";
const LINE: &str = "flex items-center gap-1.5 truncate text-xs text-site-text-muted";

pub fn button(variant: &str, size: &str, class: &str, act: &str, label: &str, attrs: &str, icon: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant,
        r#"" data-size=""#,
        size,
        r#"" class=""#,
        class,
        r#"" data-act=""#,
        act,
        r#"" aria-label=""#,
        &esc(label),
        "\"",
        attrs,
        r#"><span data-slot="button-label" class="contents">"#,
        icon,
        "</span></button>",
    ]
    .concat()
}

struct Menu {
    panel: Element,
    open: menu::Open,
    _clicks: Listener,
}

struct View {
    root: Element,
    ringing: bool,
    _clicks: Listener,
    menu: Option<Menu>,
    tick: Option<IntervalHandle>,
    linger: Option<TimeoutHandle>,
}

impl Drop for View {
    fn drop(&mut self) {
        close_menu(self.menu.take());
        if let Some(tick) = self.tick.take() {
            tick.clear();
        }
        if let Some(linger) = self.linger.take() {
            linger.clear();
        }
        self.root.remove();
    }
}

thread_local!(static VIEW: RefCell<Option<View>> = RefCell::default());

fn close_menu(menu: Option<Menu>) {
    let Some(menu) = menu else { return };
    dom::set_attr(&menu.panel, "data-state", Some("closed"));
    // Focus goes back to the button.
    drop(menu.open);
    let panel = menu.panel;
    if motion_still() {
        panel.remove();
    } else {
        set_timeout(move || panel.remove(), Duration::from_millis(160));
    }
}

fn name(peer: &Person) -> String {
    let own = [&peer.name, &peer.handle].into_iter().flatten().find(|n| !n.is_empty());
    own.cloned().unwrap_or_else(|| use_t("feed").s("someone", "Someone").to_owned())
}

pub fn draw(call: &Call, peer: &Person, denied: bool) {
    // What is replaced is dropped outside the borrow: dropping moves focus, which may come back here.
    let old = VIEW.with_borrow_mut(|view| {
        let gone =
            call.phase == Phase::Idle || view.as_ref().is_some_and(|v| v.ringing != (call.phase == Phase::Incoming));
        gone.then(|| view.take()).flatten()
    });
    drop(old);
    if call.phase == Phase::Idle {
        return;
    }
    if VIEW.with_borrow(Option::is_none) {
        let view = build(call.phase == Phase::Incoming, peer);
        VIEW.set(view);
    }
    if call.phase != Phase::Incoming {
        update(call, denied);
    }
}

fn build(ringing: bool, peer: &Person) -> Option<View> {
    let t = use_t("feed");
    let name = name(peer);
    let picture = peer.image.as_deref();
    let class = if ringing {
        "call-banner pointer-events-none fixed inset-x-0 top-3 z-call flex justify-center p-2"
    } else {
        "call-banner fixed inset-x-0 top-3 z-call flex justify-center p-2"
    };
    let card = if ringing {
        let more = t.s("call-more-options", "Mute or block this caller");
        [
            r#"<div class="surface-overlay pointer-events-auto flex w-full max-w-md items-center gap-3 rounded-site px-3 py-2" role="alert">"#,
            &avatar::html(picture, "", 40, "shrink-0"),
            r#"<div class="min-w-0 flex-1"><p class=""#,
            NAME,
            "\">",
            &esc(&name),
            r#"</p><p class=""#,
            LINE,
            "\">",
            &markup(Icon::PhoneIncoming, "h-3 w-3 shrink-0"),
            &esc(t.s("call-incoming", "Incoming voice call")),
            "</p></div>",
            &button(
                "ghost",
                "icon",
                GHOST_ROUND,
                "more",
                more,
                r#" aria-haspopup="menu" aria-expanded="false""#,
                &markup(Icon::MoreHorizontal, "h-4 w-4"),
            ),
            &button(
                "danger",
                "default",
                DANGER_ROUND,
                "decline",
                t.s("call-decline", "Decline"),
                "",
                &markup(Icon::PhoneOff, "h-4 w-4"),
            ),
            &button(
                "default",
                "default",
                DEFAULT_ROUND,
                "accept",
                t.s("call-accept", "Accept"),
                "",
                &markup(Icon::Phone, "h-4 w-4"),
            ),
            "</div>",
        ]
        .concat()
    } else {
        [
            r#"<div class="surface-overlay flex w-full max-w-md items-center gap-3 rounded-site px-3 py-2" role="status" aria-live="polite">"#,
            &avatar::html(picture, &name, 36, "shrink-0"),
            r#"<div class="min-w-0 flex-1"><p class=""#,
            NAME,
            "\">",
            &esc(&name),
            r#"</p><p class=""#,
            LINE,
            r#""><span></span></p></div></div>"#,
        ]
        .concat()
    };
    let root = dom::append(
        &[
            r#"<div class=""#,
            class,
            r#"" style="padding-top: max(0.5rem, var(--safe-top, 0px));" "#,
            OVER,
            ">",
            &card,
            "</div>",
        ]
        .concat(),
    )?;
    let clicks = on(&root, "click", |event| match dom::act(&event).as_deref() {
        Some("accept") => leptos::task::spawn_local(super::accept()),
        Some("decline") => super::decline(),
        Some("mute") => super::toggle_mute(),
        Some("hangup") => super::hang_up(),
        Some("more") => toggle_menu(),
        _ => {}
    });
    Some(View { root, ringing, _clicks: clicks, menu: None, tick: None, linger: None })
}

fn status(call: &Call) -> String {
    let t = use_t("feed");
    match call.phase {
        Phase::Outgoing if call.id.is_some() => t.s("call-ringing", "Ringing…"),
        Phase::Outgoing => t.s("call-dialing", "Calling…"),
        Phase::Connecting => t.s("call-connecting", "Connecting…"),
        Phase::Ended => match call.reason {
            Some(Reason::Declined) => t.s("call-ended-declined", "Call declined"),
            Some(Reason::Missed) => t.s("call-ended-missed", "No answer"),
            Some(Reason::Busy) => t.s("call-ended-busy", "They’re on another call"),
            Some(Reason::Offline) => t.s("call-ended-offline", "They’re not available"),
            // The same words: a block must not be told from a privacy setting.
            Some(Reason::Blocked | Reason::Privacy) => t.s("call-ended-unavailable", "Can’t call this person"),
            Some(Reason::Failed) => t.s("call-ended-failed", "Couldn’t connect"),
            Some(Reason::Cancelled) => t.s("call-ended-cancelled", "Call cancelled"),
            _ => t.s("call-ended", "Call ended"),
        },
        _ => {
            let since = call.connected_at.map_or(0.0, |at| (js_sys::Date::now() - at) / 1000.0);
            return clock(since.round().max(0.0) as u32);
        }
    }
    .to_owned()
}

/// Writes only what changed, so a screen reader hears only that and focus stays where it is.
fn update(call: &Call, denied: bool) {
    let Some(root) = VIEW.with_borrow(|v| v.as_ref().map(|v| v.root.clone())) else { return };
    let t = use_t("feed");
    let Some(card) = dom::find::<Element>(&root, "[role=status]") else { return };
    let Some(line) = dom::find::<Element>(&card, "p + p") else { return };
    let Some(said) = dom::find::<Element>(&line, "span") else { return };
    let text = status(call);
    if said.text_content().as_deref() != Some(&text) {
        said.set_text_content(Some(&text));
    }
    dom::set_attr(&said, "class", (call.phase == Phase::Connected).then_some("tabular-nums"));
    let their_mute = call.peer_muted && call.phase == Phase::Connected;
    match (their_mute, dom::find::<Element>(&line, "[data-peer-muted]")) {
        (true, None) => {
            let _ = line.insert_adjacent_html(
                "beforeend",
                &[
                    r#"<span class="inline-flex items-center gap-1" data-peer-muted>"#,
                    &markup(Icon::MicOff, "h-3 w-3"),
                    &esc(t.s("call-peer-muted", "muted")),
                    "</span>",
                ]
                .concat(),
            );
        }
        (false, Some(mark)) => mark.remove(),
        _ => {}
    }
    let can_mute = matches!(call.phase, Phase::Connecting | Phase::Connected);
    let mute = dom::find::<HtmlElement>(&card, "[data-act=mute]");
    let label = if call.muted { t.s("call-unmute", "Unmute") } else { t.s("call-mute", "Mute") };
    let icon = markup(if call.muted { Icon::MicOff } else { Icon::Mic }, "h-4 w-4");
    let pressed = if call.muted { "true" } else { "false" };
    match mute {
        Some(mute) if can_mute => {
            if mute.get_attribute("aria-pressed").as_deref() != Some(pressed) {
                let _ = mute.set_attribute("aria-pressed", pressed);
                let _ = mute.set_attribute("aria-label", label);
                if let Some(holder) = mute.first_element_child() {
                    holder.set_inner_html(&icon);
                }
            }
        }
        Some(mute) => mute.remove(),
        None if can_mute => {
            let attrs = [r#" aria-pressed=""#, pressed, "\""].concat();
            let html = button("ghost", "icon", GHOST_ROUND, "mute", label, &attrs, &icon);
            // Before the hang-up button.
            match dom::find::<Element>(&card, "[data-act=hangup]") {
                Some(hangup) => drop(hangup.insert_adjacent_html("beforebegin", &html)),
                None => drop(card.insert_adjacent_html("beforeend", &html)),
            }
        }
        None => {}
    }
    match (call.phase != Phase::Ended, dom::find::<Element>(&card, "[data-act=hangup]")) {
        (true, None) => {
            let _ = card.insert_adjacent_html(
                "beforeend",
                &button(
                    "danger",
                    "default",
                    DANGER_ROUND,
                    "hangup",
                    t.s("call-hang-up", "Hang up"),
                    "",
                    &markup(Icon::PhoneOff, "h-4 w-4"),
                ),
            );
        }
        (false, Some(hangup)) => hangup.remove(),
        _ => {}
    }
    match (denied, dom::find::<Element>(&root, "[data-denied]")) {
        (true, None) => {
            let _ = root.insert_adjacent_html(
                "beforeend",
                &[
                    r#"<p class="surface-overlay absolute top-full mt-2 rounded-site px-3 py-2 text-xs text-site-text-muted" data-denied>"#,
                    &esc(t.s("call-mic-denied", "Microphone access was blocked. Allow it in your browser to take calls.")),
                    "</p>",
                ]
                .concat(),
            );
        }
        (false, Some(said)) => said.remove(),
        _ => {}
    }
    timers(call);
}

fn timers(call: &Call) {
    VIEW.with_borrow_mut(|view| {
        let Some(view) = view else { return };
        if call.phase == Phase::Connected {
            if view.tick.is_none() {
                let call = call.clone();
                let tick = move || {
                    let said = VIEW.with_borrow(|v| v.as_ref()?.root.query_selector("p + p > span").ok()?);
                    if let Some(said) = said {
                        said.set_text_content(Some(&status(&call)));
                    }
                };
                view.tick = set_interval_with_handle(tick, Duration::from_secs(1)).ok();
            }
        } else if let Some(tick) = view.tick.take() {
            tick.clear();
        }
        if call.phase == Phase::Ended {
            if view.linger.is_none() {
                view.linger = set_timeout_with_handle(super::dismiss, LINGER).ok();
            }
        } else if let Some(linger) = view.linger.take() {
            linger.clear();
        }
    });
}

const DURATIONS: [&str; 4] = ["1h", "8h", "24h", "1w"];

fn duration_label(duration: &str) -> &'static str {
    let t = use_t("feed");
    match duration {
        "1h" => t.s("call-duration-1h", "1 hour"),
        "8h" => t.s("call-duration-8h", "8 hours"),
        "24h" => t.s("call-duration-24h", "24 hours"),
        _ => t.s("call-duration-1w", "1 week"),
    }
}

fn row(act: &str, tone: &str, ink: &str, icon: &str, label: &str) -> String {
    [
        r#"<button data-menu-item="" data-slot="menu-item" data-tone=""#,
        tone,
        r#"" role="menuitem" class=""#,
        ROW,
        ink,
        r#"" type="button" data-act=""#,
        act,
        "\">",
        icon,
        r#"<span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">"#,
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

fn toggle_menu() {
    let Some(open) = VIEW.with_borrow_mut(|v| v.as_mut().map(|v| v.menu.take())) else { return };
    let trigger = VIEW.with_borrow(|v| v.as_ref().and_then(|v| dom::find::<Element>(&v.root, "[data-act=more]")));
    let Some(trigger) = trigger else { return };
    if open.is_some() {
        close_menu(open);
        let _ = trigger.set_attribute("aria-expanded", "false");
        return;
    }
    // Read now: the choice applies to whoever was ringing when the menu opened, even if they have hung up since.
    let (target, who) = super::with(|c| (c.peer.id.clone(), name(&c.peer)));
    let t = use_t("feed");
    let mut html = [
        r#"<div role="menu" aria-label=""#,
        &esc(t.s("call-more-options", "Mute or block this caller")),
        r#"" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="end" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 " style="top:0;left:0;visibility:hidden" "#,
        OVER,
        r#"><div class="px-3 pb-1 pt-2 text-xs font-semibold text-site-text-muted">"#,
        &esc(&t.with("call-mute-heading", "Mute calls from {{name}}", &[("name", &who)])),
        "</div>",
    ]
    .concat();
    for duration in DURATIONS {
        let label = t.with("call-mute-for", "For {{duration}}", &[("duration", &duration_label(duration))]);
        html += &row(duration, "default", " text-site-text", "", &label);
    }
    html += r#"<div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border"></div>"#;
    let ban = markup(Icon::Ban, "h-4 w-4 shrink-0 text-site-danger");
    let block = t.with("call-block", "Block {{name}}", &[("name", &who)]);
    html += &row("block", "danger", " text-site-danger", &ban, &block);
    html += "</div>";
    let Some(panel) = dom::append(&html) else { return };
    let chosen = on(&panel, "click", move |event| {
        let Some(act) = dom::act(&event) else { return };
        shut_menu();
        let (target, who) = (target.clone(), who.clone());
        leptos::task::spawn_local(async move {
            match DURATIONS.into_iter().find(|d| *d == act) {
                Some(duration) => restrict(target, who, Some(duration)).await,
                None => block_after_asking(target, who).await,
            }
        });
    });
    let options = menu::Options { side: Side::Bottom, align: Align::End, over: None, focus: true };
    let held = menu::open(panel.clone().unchecked_into(), trigger.clone(), options, Rc::new(shut_menu));
    let _ = trigger.set_attribute("aria-expanded", "true");
    VIEW.with_borrow_mut(|v| {
        if let Some(view) = v {
            view.menu = Some(Menu { panel, open: held, _clicks: chosen });
        }
    });
}

fn shut_menu() {
    // After the event that asked is over: this may drop the listener that heard it.
    set_timeout(
        || {
            let Some(Some(open)) = VIEW.with_borrow_mut(|v| v.as_mut().map(|v| v.menu.take())) else { return };
            let trigger =
                VIEW.with_borrow(|v| v.as_ref().and_then(|v| dom::find::<Element>(&v.root, "[data-act=more]")));
            close_menu(Some(open));
            if let Some(trigger) = trigger {
                let _ = trigger.set_attribute("aria-expanded", "false");
            }
        },
        Duration::ZERO,
    );
}

async fn restrict(target: String, who: String, mute: Option<&'static str>) {
    let saved = super::decline_and_restrict(target, mute).await;
    let t = use_t("feed");
    if !saved {
        toast::error(
            t.s("call-restrict-failed", "Declined, but that could not be saved. They may be able to call again."),
        );
    } else if let Some(duration) = mute {
        let vars: [(&str, &dyn std::fmt::Display); 2] = [("name", &who), ("duration", &duration_label(duration))];
        toast::success(t.with("call-muted-toast", "Muted {{name}} for {{duration}}", &vars));
    } else {
        toast::success(t.with("call-blocked-toast", "Blocked {{name}}", &[("name", &who)]));
    }
}

/// Blocking also ends follows both ways, so it asks. The ring goes on meanwhile.
async fn block_after_asking(target: String, who: String) {
    let t = use_t("feed");
    let question = Confirm {
        title: t.with("call-block-title", "Block {{name}}?", &[("name", &who)]).into_owned(),
        description: Some(
            t.s("call-block-desc", "They will not be able to call you, and you will both stop following each other.")
                .to_owned(),
        ),
        confirm_label: Some(t.s("call-block-confirm", "Block").to_owned()),
        danger: true,
        ..Confirm::default()
    };
    let Ok(asked) = crate::browser::lazy::confirm(question).await else { return };
    if asked.await {
        restrict(target, who, None).await;
    }
}
