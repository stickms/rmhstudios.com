//! A member's first four tips (`components/feed/WelcomeModal.tsx`), after the language choice.

use std::cell::Cell;
use std::rc::Rc;

use super::{LANG_KEY, WELCOME_KEY, localized, seen};
use crate::browser::dom::{self, esc};
use crate::browser::storage;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::ui::button::{DEFAULT_SM, GHOST_SM, html};

pub fn start(member: bool) {
    thread_local!(static OPEN: Cell<bool> = const { Cell::new(false) });
    // Every opening starts at the first step.
    if !member || OPEN.get() || seen(WELCOME_KEY) || !seen(LANG_KEY) {
        return;
    }
    let t = use_t("feed");
    let steps = [
        Step {
            icon: Icon::Sparkles,
            title: t.s("welcome-title", "Welcome to RMH Studios"),
            body: t
                .s("welcome-body", "Games, apps, and a social feed — all in one place. Here are a few things to try."),
            to: None,
        },
        Step {
            icon: Icon::Gamepad2,
            title: t.s("play-title", "Play something"),
            body: t.s(
                "play-body-v2",
                "Jump into RMH Box party games, daily puzzles, or any of our original titles, right in your browser.",
            ),
            to: Some(("/games", t.s("play-cta", "Browse games"))),
        },
        Step {
            icon: Icon::Search,
            title: t.s("search-title", "Find your people"),
            body: t.s("search-body", "Search posts, builds, and people, then follow creators to fill your feed."),
            to: Some(("/explore", t.s("search-cta", "Open search"))),
        },
        Step {
            icon: Icon::UserCircle,
            title: t.s("profile-title", "Make it yours"),
            body: t.s("profile-body", "Set a display name, avatar, and bio so others can recognise you."),
            to: Some(("/profile", t.s("profile-cta", "Edit profile"))),
        },
    ];
    let body = [
        r#"<div class="mb-4 flex justify-center"><div data-part="icon" class="rounded-site border border-site-accent/30 bg-site-bg-subtle p-4"></div></div><h2 data-dialog-title class="t-heading text-center text-xl font-semibold text-site-text"></h2><p data-part="body" class="mx-auto mt-2 max-w-sm text-center text-sm text-site-text-muted"></p><div data-part="dots" class="mt-6 flex justify-center gap-2"><span></span><span></span><span></span><span></span></div><div class="mt-6 flex items-center justify-between gap-3">"#,
        &html("ghost", "sm", GHOST_SM, "dismiss", t.s("skip", "Skip")),
        r#"<div data-part="next" class="flex items-center gap-2">"#,
        &html("default", "sm", DEFAULT_SM, "next", ""),
        "</div></div>",
    ]
    .concat();
    let dismiss = || {
        OPEN.set(false);
        storage::write(WELCOME_KEY, "1");
    };
    let Some(dialog) = Dialog::open(Look::new(dialog::MD), &body, dismiss) else { return };
    OPEN.set(true);
    let labels = [t.s("next", "Next"), t.s("get-started", "Get started")];
    let step = Rc::new(Cell::new(0));
    show(&dialog, &steps[0], 0, labels);
    let open = dialog.clone();
    dialog.on("click", move |_, event| match dom::act(&event).as_deref() {
        Some("next") if step.get() + 1 < steps.len() => {
            step.set(step.get() + 1);
            show(&open, &steps[step.get()], step.get(), labels);
        }
        Some("next") => open.dismiss(),
        // The link takes them there.
        Some("go") => {
            open.close();
            dismiss();
        }
        _ => {}
    });
}

struct Step {
    icon: Icon,
    title: &'static str,
    body: &'static str,
    to: Option<(&'static str, &'static str)>,
}

/// Changes what differs between steps, so focus stays on the button pressed.
fn show(dialog: &Dialog, step: &Step, at: usize, [next, done]: [&str; 2]) {
    let content = dialog.content();
    let part = |selector| dom::find::<web_sys::Element>(content, selector);
    if let Some(icon) = part("[data-part=icon]") {
        icon.set_inner_html(&markup(step.icon, "h-7 w-7 text-site-accent"));
    }
    if let Some(title) = part("h2") {
        title.set_text_content(Some(step.title));
    }
    if let Some(body) = part("[data-part=body]") {
        body.set_text_content(Some(step.body));
    }
    if let Some(dots) = part("[data-part=dots]") {
        let dots = dots.children();
        for index in 0..dots.length() {
            if let Some(dot) = dots.item(index) {
                let width = if index as usize == at { "w-5 bg-site-accent" } else { "w-1.5 bg-site-border" };
                let class = ["h-1.5 rounded-full transition-[width,background-color] duration-site ", width].concat();
                let _ = dot.set_attribute("class", &class);
            }
        }
    }
    let Some(row) = part("[data-part=next]") else { return };
    if let Some(link) = dom::find::<web_sys::Element>(&row, "a") {
        link.remove();
    }
    if let Some((to, label)) = step.to {
        let link = [
            r#"<a data-act="go" href=""#,
            &esc(&localized(to)),
            "\">",
            &html("default", "sm", DEFAULT_SM, "go", label),
            "</a>",
        ]
        .concat();
        let _ = row.insert_adjacent_html("afterbegin", &link);
    }
    if let Some(label) = part("[data-act=next] > span") {
        label.set_text_content(Some(if at == 3 { done } else { next }));
    }
}
