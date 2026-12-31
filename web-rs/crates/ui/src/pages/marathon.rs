//! /marathon and /marathon/:shareId (`components/marathon/`): a watch list and the days it takes. The pace stands at
//! size, over a strip of days.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use super::lights_out::button;
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::marathon::{Item, MAX_ITEMS, editor, intro, schedule};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{PRIMARY, Size, Variant};
use crate::viewer::use_user;

const FIELD: &str = "flex h-11 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text";

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    title: String,
    deadline: String,
    items: Vec<Item>,
    share_id: String,
}

#[derive(Deserialize)]
struct Lists {
    lists: Vec<Saved>,
}

#[derive(Deserialize)]
struct Shared {
    list: SharedList,
}

#[derive(Deserialize)]
struct SharedList {
    title: String,
    deadline: String,
    items: Vec<Item>,
}

pub(super) fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/marathon-lists".to_owned()]
}

/// The server's day, in UTC. The browser draws the schedule again when the reader's is another.
fn today() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as i64)
}

fn planner(saved: &[Saved]) -> impl IntoView + use<> {
    let t = use_t("f-tools");
    let first = saved.first();
    let items = first.map(|l| l.items.as_slice()).unwrap_or_default();
    let title = first.map(|l| l.title.clone()).unwrap_or_default();
    let deadline = first.map(|l| l.deadline.clone()).unwrap_or_default();
    let option = |id: &str, name: &str| [r#"<option value=""#, &esc(id), "\">", &esc(name), "</option>"].concat();
    let options = if saved.is_empty() {
        option("", t.s("marathon-unsaved", "Unsaved list"))
    } else {
        saved.iter().map(|l| option(&l.id, &l.title)).collect()
    };
    let label = |mark: Icon, words: &str| [markup(mark, ""), esc(words)].concat();
    let new = button(
        Variant::Default,
        Size::Default,
        r#"data-act="new""#,
        &label(Icon::Plus, t.s("marathon-new", "New list")),
    );
    let delete = button(
        Variant::Ghost,
        Size::Default,
        &[
            r#"data-act="delete" aria-label=""#,
            &esc(t.s("marathon-delete", "Delete list")),
            if first.is_some() { "\"" } else { "\" hidden" },
        ]
        .concat(),
        &markup(Icon::Trash2, ""),
    );
    let add =
        button(Variant::Default, Size::Default, r#"data-act="add""#, &label(Icon::Plus, t.s("marathon-add", "Add")));
    let save = button(
        Variant::Primary,
        Size::Default,
        if items.is_empty() || deadline.is_empty() { r#"data-act="save" disabled"# } else { r#"data-act="save""# },
        &label(Icon::Save, t.s("marathon-save", "Save list")),
    );
    let share = button(
        Variant::Default,
        Size::Default,
        if first.is_some() { r#"data-act="share""# } else { r#"data-act="share" hidden"# },
        &label(Icon::Link2, t.s("marathon-share", "Copy share link")),
    );
    let item_title = t.s("marathon-item-title", "Title (film, episode, season)");
    let plan = schedule(items, &deadline, today());
    let rows = editor(items);
    let lists = serde_json::to_string(saved).unwrap_or_default();
    view! {
        <div class="mr-stage" data-planner=lists>
            <div class="mr-edit">
                <div class="mr-pick">
                    <select data-slot="select" name="list" class=FIELD
                        aria-label=t.s("marathon-pick", "Choose a list") inner_html=options></select>
                    <div class="contents" inner_html=[new, delete].concat()></div>
                </div>
                <div class="mr-two">
                    <label class="mr-field">
                        <span>{t.s("marathon-title", "List name")}</span>
                        <input data-slot="input" name="title" maxlength="120" class=FIELD value=title />
                    </label>
                    <label class="mr-field">
                        <span>{t.s("marathon-deadline", "Finish by")}</span>
                        <input data-slot="input" name="deadline" type="date" class=FIELD value=deadline />
                    </label>
                </div>
                <ol class="mr-items" inner_html=rows></ol>
                <div class="mr-add" hidden=(items.len() >= MAX_ITEMS).then_some("")>
                    <input data-slot="input" name="item" maxlength="100" class=FIELD placeholder=item_title
                        aria-label=item_title />
                    <input data-slot="input" name="minutes" type="number" min="1" max="2000" value="120" class=FIELD
                        aria-label=t.s("marathon-item-minutes", "Runtime in minutes") />
                    <div class="contents" inner_html=add></div>
                </div>
                <div class="mr-actions" inner_html=[save, share].concat()></div>
            </div>
            <div class="mr-out" inner_html=plan></div>
        </div>
    }
}

fn frame(title: String, back: bool, body: AnyView) -> impl IntoView {
    let t = use_t("f-tools");
    view! {
        <div data-slot="site-main-column" class="mr-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="mr-head">
                {back
                    .then(|| view! {
                        <a class="mr-back" href=crate::link::localized("/marathon")>
                            <span aria-hidden="true">"\u{2190} "</span>
                            {t.s("marathon-back", "My lists")}
                        </a>
                    })}
                <h1 class="mr-title" dir="auto" style=crate::layout::poster(&title)>{title.clone()}</h1>
            </header>
            {body}
        </div>
    }
}

pub(super) fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-tools");
    let body = if use_user().is_none() {
        view! {
            <div class="mr-empty">
                <p>{t.s("marathon-signin", "Sign in to build and share a watch list.")}</p>
                <a data-slot="button" data-variant="primary" class=format!("{PRIMARY} h-11 px-5")
                    href="/login?callbackURL=%2Fmarathon">
                    {use_t("common").s("sign-in", "Sign in")}
                </a>
            </div>
        }
        .into_any()
    } else {
        planner(&answers.found::<Lists>(0)?.lists).into_any()
    };
    let head = Head {
        title: "Marathon planner | RMH Studios".into(),
        description: "Build and share a watch list of films, episodes and seasons.".into(),
        path: "/marathon".into(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(frame(t.s("marathon-heading", "Marathon planner").to_owned(), false, body)).map(|p| p.with_head(head))
}

pub(super) fn shared_asks(address: &Address) -> Vec<String> {
    vec![["/api/marathon-lists/shared/", &segment(address.param("shareId"))].concat()]
}

pub(super) fn shared(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-tools");
    let head = Head {
        title: "Shared marathon | RMH Studios".into(),
        path: ["/marathon/", &segment(address.param("shareId"))].concat(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    let heading = t.s("marathon-heading", "Marathon planner");
    let Said::Found(Shared { list }) = answers.said::<Shared>(0)? else {
        let words = t.s("marathon-missing", "This marathon link is not valid.");
        let body = view! { <div class="mr-empty"><p>{words}</p></div> }.into_any();
        return drawn(frame(heading.to_owned(), true, body)).map(|p| p.with_head(head).with_status(404));
    };
    let line = intro(list.items.len(), &list.deadline);
    let plan = schedule(&list.items, &list.deadline, today());
    let data = serde_json::to_string(&list.items).unwrap_or_default();
    let body = view! {
        <div class="mr-shared" data-shared=data data-deadline=list.deadline.clone()>
            <p class="mr-intro">{line}</p>
            <div class="mr-out" inner_html=plan></div>
        </div>
    }
    .into_any();
    drawn(frame(list.title, true, body)).map(|p| p.with_head(head))
}
