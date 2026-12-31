//! One saved list and its schools (`ListSection.tsx`, `ListItemRow.tsx`), and the preferences under them
//! (`PrefsSection.tsx`).

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::i18n::use_t;
use site_ui::icons::Icon;
use site_ui::islands::menu::{MenuItem, MenuState};

use super::data::{Held, Item, LISTS_PATH, List, PREFS_PATH, Prefs};
use crate::engine::programs::{PROGRAM_KEYS, Programs};
use crate::ui::{SchoolCrest, labels};
use crate::views::tracker::net;
use crate::views::tracker::rules;
use crate::views::tracker::sections::{OverlapSection, RollingSection};
use crate::views::tracker::widgets::{self, Check, RowMenu, Select};
use crate::web;

/// `ids` with the one at `from` moved by `by`, or None at an end.
pub fn moved(mut ids: Vec<String>, from: usize, by: isize) -> Option<Vec<String>> {
    let to = from.checked_add_signed(by).filter(|to| *to < ids.len() && from < ids.len())?;
    ids.swap(from, to);
    Some(ids)
}

#[component]
pub fn ListSection(
    list: Memo<List>,
    #[prop(into)] can_up: Signal<bool>,
    #[prop(into)] can_down: Signal<bool>,
    /// One place up (-1) or down (1).
    #[prop(into)]
    on_move: Callback<isize>,
    #[prop(into)] on_import: Callback<()>,
    #[prop(into)] on_tracker_note: Callback<String>,
) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let menu = MenuState::new();
    let adding = RwSignal::new(false);
    let id = list.with_untracked(|l| l.id.clone());
    let path = StoredValue::new(format!("{LISTS_PATH}/{id}"));

    let ids = Memo::new(move |_| list.with(|l| l.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>()));
    let count = move || ids.with(Vec::len);
    let empty = Memo::new(move |_| ids.with(Vec::is_empty));

    let rename = move || {
        let current = list.with_untracked(|l| l.name.clone());
        web::spawn(async move {
            let name = super::ask_name(
                t.s("lists-rename-title", "Rename list"),
                current.clone(),
                t.s("lists-rename-confirm", "Rename"),
            )
            .await;
            if let Some(name) = name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty() && *n != current) {
                held.run("PATCH", &path.get_value(), Some(json!({ "name": name }))).await;
            }
        });
    };
    let delete = move || {
        let name = list.with_untracked(|l| l.name.clone());
        let title = t.with("lists-delete-title", "Delete {{name}}?", &[("name", &name)]).into_owned();
        let words = t.s("lists-delete-body", "The list and its notes are removed. Your tracker is not changed.");
        web::spawn(async move {
            let label = t.s("lists-delete", "Delete").to_owned();
            if web::confirm(title, Some(words.to_owned()), Some(label), true).await {
                held.run("DELETE", &path.get_value(), None).await;
            }
        });
    };
    let add_to_tracker = move || {
        adding.set(true);
        let at = format!("{}/add-to-tracker", path.get_value());
        web::spawn(async move {
            #[derive(serde::Deserialize)]
            struct Added {
                added: u32,
                skipped: u32,
            }
            match net::call::<Added>("POST", &at, Some(json!({})), net::WAIT).await {
                Ok(r) => {
                    let words = t.with(
                        "lists-added",
                        "{{added}} added to your tracker, {{skipped}} already there.",
                        &[("added", &r.added), ("skipped", &r.skipped)],
                    );
                    on_tracker_note.try_run(words.into_owned());
                    held.refresh().await;
                }
                Err(refused) => widgets::refused(&refused),
            }
            let _ = adding.try_set(false);
        });
    };
    let reorder = move |from: usize, by: isize| {
        let Some(order) = moved(ids.get_untracked(), from, by) else { return };
        let at = format!("{}/item-order", path.get_value());
        web::spawn(async move {
            if let Err(refused) = net::write("PUT", &at, Some(json!({ "ids": order }))).await {
                if refused.status != 409 {
                    widgets::refused(&refused);
                    return;
                }
                held.stale_order(&refused);
            }
            held.refresh().await;
        });
    };

    let name = move || list.with(|l| l.name.clone());
    let actions = t
        .with("lists-actions", "Actions for {{name}}", &[("name", &list.with_untracked(|l| l.name.clone()))])
        .into_owned();
    let pick = move |then: Callback<()>| {
        Callback::new(move |()| {
            menu.close();
            then.run(());
        })
    };
    let rename = Callback::new(move |()| rename());
    let delete = Callback::new(move |()| delete());
    let add = Callback::new(move |()| add_to_tracker());
    let up = Callback::new(move |()| on_move.run(-1));
    let down = Callback::new(move |()| on_move.run(1));
    view! {
        <section aria-label=name class="medapp-section medapp-section--panel">
            <div class="medapp-head">
                <div class="medapp-head__text">
                    <h2 class="medapp-h2">{name}</h2>
                    <span class="medapp-meta">
                        {move || t.count("lists-count", "{{count}} school", "{{count}} schools", count())}
                    </span>
                </div>
                <RowMenu
                    state=menu
                    label=actions
                    menu_label=t.s("lists-actions-menu", "List actions")
                    class="medapp-menu w-60"
                    busy=adding
                >
                    <MenuItem
                        icon=Icon::ListPlus.data()
                        disabled=count() == 0 || adding.get_untracked()
                        on_select=pick(add)
                    >
                        {t.s("lists-add-to-tracker", "Add this list to my tracker")}
                    </MenuItem>
                    <MenuItem
                        icon=Icon::FileUp.data()
                        disabled={count() >= rules::ITEMS_PER_LIST}
                        on_select=pick(on_import)
                    >
                        {t.s("lists-import-into", "Import into this list")}
                    </MenuItem>
                    <MenuItem icon=Icon::Pencil.data() on_select=pick(rename)>
                        {t.s("lists-rename", "Rename")}
                    </MenuItem>
                    <MenuItem icon=Icon::ChevronUp.data() disabled=!can_up.get_untracked() on_select=pick(up)>
                        {t.s("lists-move-up", "Move up")}
                    </MenuItem>
                    <MenuItem icon=Icon::ChevronDown.data() disabled=!can_down.get_untracked() on_select=pick(down)>
                        {t.s("lists-move-down", "Move down")}
                    </MenuItem>
                    <MenuItem icon=Icon::Trash2.data() danger=true on_select=pick(delete)>
                        {t.s("lists-delete", "Delete")}
                    </MenuItem>
                </RowMenu>
            </div>
            {move || {
                if empty.get() {
                    return view! {
                        <p class="medapp-meta">
                            {t.s("lists-empty", "No schools yet. Use the bookmark on a school to save it here.")}
                        </p>
                    }
                        .into_any();
                }
                view! {
                    <ul class="medapp-rows medapp-rows--ruled">
                        <For each=move || ids.get() key=|id| id.clone() let:id>
                            <li>{item_row(list, ids, id, path.get_value(), reorder)}</li>
                        </For>
                    </ul>
                    <div class="medapp-disclosures">
                        <RollingSection list=list.with_untracked(|l| l.id.clone()) />
                        <OverlapSection list=list.with_untracked(|l| l.id.clone()) />
                    </div>
                }
                    .into_any()
            }}
        </section>
    }
}

/// One school's row, following its item as the lists are read again.
fn item_row(
    list: Memo<List>,
    ids: Memo<Vec<String>>,
    id: String,
    list_path: String,
    reorder: impl Fn(usize, isize) + Send + Sync + Copy + 'static,
) -> Option<impl IntoView> {
    let own = StoredValue::new(id);
    let find = move |l: &List| l.items.iter().find(|i| own.with_value(|id| i.id == *id)).cloned();
    let first = list.with_untracked(find)?;
    let item = Memo::new(move |before: Option<&Item>| {
        list.with(find).or_else(|| before.cloned()).unwrap_or_else(|| first.clone())
    });
    let at = Memo::new(move |_| ids.with(|ids| own.with_value(|id| ids.iter().position(|i| i == id))));
    let path = format!("{list_path}/items/{}", own.get_value());
    Some(view! {
        <ListItemRow
            item=item
            path=path
            can_up=Signal::derive(move || at.get().is_some_and(|at| at > 0))
            can_down=Signal::derive(move || at.get().is_some_and(|at| at + 1 < ids.with(Vec::len)))
            on_move=Callback::new(move |by| {
                if let Some(at) = at.get_untracked() {
                    reorder(at, by);
                }
            })
        />
    })
}

#[component]
fn ListItemRow(
    item: Memo<Item>,
    path: String,
    can_up: Signal<bool>,
    can_down: Signal<bool>,
    on_move: Callback<isize>,
) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let note = RwSignal::new(String::new());
    let editing = RwSignal::new(false);
    let menu = MenuState::new();
    let busy = RwSignal::new(false);
    let path = StoredValue::new(path);
    let school = item.with_untracked(|i| i.school.clone());
    let short = StoredValue::new(school.short_name.clone());
    let field = NodeRef::<leptos::html::Textarea>::new();
    Effect::new(move || {
        if let Some(field) = field.get() {
            let _ = field.focus();
        }
    });

    let send = move |method: &'static str, body: Option<Value>| {
        busy.set(true);
        web::spawn(async move {
            held.run(method, &path.get_value(), body).await;
            let _ = busy.try_set(false);
        });
    };
    // Saved when the field loses focus.
    let commit = move || {
        if !editing.get_untracked() {
            return;
        }
        editing.set(false);
        let text = note.get_untracked();
        let next = (!text.trim().is_empty()).then_some(text);
        if next != item.with_untracked(|i| i.note.clone()) {
            send("PATCH", Some(json!({ "note": next })));
        }
    };
    let open_note = move || {
        note.set(item.with_untracked(|i| i.note.clone().unwrap_or_default()));
        editing.set(true);
    };

    let meta = move || {
        item.with(|i| {
            let program = match i.program.as_str() {
                "ANY" => t.s("program-either", "Either program"),
                p => labels::program(p, Some(&i.school.degree)),
            };
            t.with(
                "lists-item-meta",
                "{{degree}} · {{state}} · {{program}}",
                &[("degree", &i.school.degree), ("state", &i.school.state), ("program", &program)],
            )
            .into_owned()
        })
    };
    let name = if school.active {
        view! {
            <a href=format!("/med/{}", school.slug) class="medapp-name">
                {school.name.clone()}
            </a>
        }
        .into_any()
    } else {
        view! { <span class="medapp-name">{school.name.clone()}</span> }.into_any()
    };
    let actions = t.with("lists-item-actions", "Actions for {{name}}", &[("name", &school.short_name)]).into_owned();

    let shape = Memo::new(move |_| {
        // While a save is on its way the row shows what was typed.
        let shown =
            if busy.get() { Some(note.get_untracked().trim().to_owned()) } else { item.with(|i| i.note.clone()) };
        (editing.get(), shown.filter(|n| !n.is_empty()))
    });
    let below = move || match shape.get() {
        (true, _) => {
            let label = t.with("lists-item-note", "Note on {{name}}", &[("name", &short.get_value())]).into_owned();
            view! {
                <div class="medapp-stack medapp-item__indent mt-3">
                    <textarea
                        node_ref=field
                        class="medapp-field"
                        dir="auto"
                        aria-label=label
                        placeholder=t.s("lists-item-note-placeholder", "Add a note")
                        maxlength=rules::NOTE.to_string()
                        rows="3"
                        disabled=move || busy.get()
                        prop:value=move || note.get()
                        on:input=move |e| note.set(event_target_value(&e))
                        on:blur=move |_| commit()
                    >
                        {note.get_untracked()}
                    </textarea>
                    <div class="flex items-center justify-between gap-3">
                        <button type="button" class="medapp-btn medapp-btn--tertiary -ms-3" on:click=move |_| commit()>
                            {t.s("lists-item-note-done", "Done")}
                        </button>
                        <p class="medapp-meta">
                            {move || {
                                t.with(
                                        "lists-item-note-count",
                                        "{{n}} of {{max}}",
                                        &[("n", &note.with(|n| n.chars().count())), ("max", &rules::NOTE)],
                                    )
                                    .into_owned()
                            }}
                        </p>
                    </div>
                </div>
            }
            .into_any()
        }
        (false, Some(shown)) => view! {
            <button type="button" class="medapp-notebtn medapp-item__indent" on:click=move |_| open_note()>
                <span class="sr-only">{format!("{} ", t.s("lists-item-edit-note", "Edit note"))}</span>
                {shown}
            </button>
        }
        .into_any(),
        (false, None) => ().into_any(),
    };

    view! {
        <div class="medapp-item">
            <div class="medapp-item__head medapp-item__head--school">
                <SchoolCrest slug=school.slug.clone() name=school.name.clone() size=40 />
                <div class="medapp-item__title">
                    {name}
                    <p class="medapp-meta">{meta}</p>
                    {(!school.active)
                        .then(|| view! { <p class="medapp-meta">{t.s("lists-item-inactive", "No longer listed")}</p> })}
                </div>
                <div class="medapp-item__actions">
                    <RowMenu
                        state=menu
                        label=actions
                        menu_label=t.s("lists-item-actions-menu", "School actions")
                        disabled=busy
                    >
                        <MenuItem
                            icon=Icon::Pencil.data()
                            on_select=Callback::new(move |()| {
                                menu.close();
                                open_note();
                            })
                        >
                            {if item.with_untracked(|i| i.note.as_ref().is_some_and(|n| !n.is_empty())) {
                                t.s("lists-item-edit-note", "Edit note")
                            } else {
                                t.s("lists-item-note-placeholder", "Add a note")
                            }}
                        </MenuItem>
                        <MenuItem
                            icon=Icon::ChevronUp.data()
                            disabled=!can_up.get_untracked()
                            on_select=Callback::new(move |()| {
                                menu.close();
                                on_move.run(-1);
                            })
                        >
                            {t.s("lists-move-up", "Move up")}
                        </MenuItem>
                        <MenuItem
                            icon=Icon::ChevronDown.data()
                            disabled=!can_down.get_untracked()
                            on_select=Callback::new(move |()| {
                                menu.close();
                                on_move.run(1);
                            })
                        >
                            {t.s("lists-move-down", "Move down")}
                        </MenuItem>
                        <MenuItem
                            icon=Icon::Trash2.data()
                            danger=true
                            on_select=Callback::new(move |()| {
                                menu.close();
                                send("DELETE", None);
                            })
                        >
                            {t.s("lists-item-remove-menu", "Remove from list")}
                        </MenuItem>
                    </RowMenu>
                </div>
            </div>
            {below}
        </div>
    }
}

/// The order the chart and the table use.
const CATEGORIES: [&str; 5] = ["SECONDARY", "INTERVIEW", "WAITLIST", "REJECTION", "ACCEPTANCE"];

/// Press one category: canonical order, and the last one on cannot be turned off.
fn toggle_category(on: &[String], kind: &str) -> Vec<&'static str> {
    let is_on = |c: &str| on.iter().any(|o| o == c);
    let held: Vec<&str> = CATEGORIES.into_iter().filter(|c| is_on(c)).collect();
    if is_on(kind) && held.len() <= 1 {
        return held;
    }
    CATEGORIES.into_iter().filter(|c| is_on(c) != (*c == kind)).collect()
}

/// The stored set of programs; none stored is all four.
fn programs_of(prefs: &Prefs) -> Programs {
    let set = Programs::of(prefs.programs.iter().filter_map(|p| PROGRAM_KEYS.iter().position(|k| k == p)));
    if set == Programs::NONE { Programs::ALL } else { set }
}

/// The `PUT` body: the whole object each time. As React sends it, "Not set" falls back to the stored home state.
fn prefs_body(current: &Prefs, programs: Programs, home: Option<String>, categories: Vec<String>) -> Value {
    json!({
        "programs": programs.keys().map(|k| PROGRAM_KEYS[k]).collect::<Vec<_>>(),
        "homeState": home.or_else(|| current.home_state.clone()),
        "chartCategories": categories,
    })
}

#[component]
pub fn PrefsSection() -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let busy = RwSignal::new(false);
    let prefs = Memo::new(move |_| held.prefs.data.get().map(|p| (*p).clone()).unwrap_or_default());
    let programs = Memo::new(move |_| prefs.with(programs_of));
    let categories = Memo::new(move |_| {
        prefs.with(|p| {
            if p.chart_categories.is_empty() {
                CATEGORIES.map(str::to_owned).to_vec()
            } else {
                p.chart_categories.clone()
            }
        })
    });
    let save = move |body: Value| {
        busy.set(true);
        web::spawn(async move {
            match net::write("PUT", PREFS_PATH, Some(body)).await {
                Ok(()) => held.refresh().await,
                Err(refused) => widgets::refused(&refused),
            }
            let _ = busy.try_set(false);
        });
    };
    let states: Vec<(String, String)> =
        std::iter::once((String::new(), t.s("prefs-home-state-none", "Not set").into()))
            .chain(rules::HOME_STATES.split_whitespace().map(|c| (c.to_owned(), c.to_owned())))
            .collect();
    view! {
        <section
            id="preferences"
            aria-labelledby="medschools-prefs-heading"
            class="medapp-section medapp-section--panel scroll-mt-6"
        >
            <div class="medapp-head__text">
                <h2 id="medschools-prefs-heading" class="medapp-h2">
                    {t.s("prefs-heading", "Preferences")}
                </h2>
                <p class="medapp-meta">
                    {t.s("prefs-note", "These fill in a page's defaults only when its address does not say otherwise.")}
                </p>
            </div>

            <div class="medapp-group medapp-fieldset">
                <span class="medapp-label">{t.s("prefs-programs", "Programs")}</span>
                <div role="group" aria-label=t.s("program-set-label", "Programs") class="medapp-chips">
                    {(0..4)
                        .map(|key| {
                            let pressed = move || programs.get().has(key);
                            view! {
                                <button
                                    type="button"
                                    class="medapp-chip"
                                    aria-pressed=move || pressed().to_string()
                                    aria-disabled=move || {
                                        (pressed() && programs.get().keys().count() <= 1).then_some("true")
                                    }
                                    on:click=move |_| {
                                        prefs
                                            .with_untracked(|p| {
                                                let next = programs.get_untracked().toggle(key);
                                                save(
                                                    prefs_body(
                                                        p,
                                                        next,
                                                        p.home_state.clone(),
                                                        p.chart_categories.clone(),
                                                    ),
                                                );
                                            });
                                    }
                                >
                                    {labels::program_key(key)}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </div>

            <div class="medapp-group medapp-fieldset">
                <label class="medapp-label" for="medschools-pref-home">
                    {t.s("prefs-home-state", "Home state")}
                </label>
                <Select
                    id="medschools-pref-home"
                    container="w-full sm:max-w-60"
                    disabled=busy
                    value=Signal::derive(move || prefs.with(|p| p.home_state.clone().unwrap_or_default()))
                    options=states
                    on_change=Callback::new(move |v: String| {
                        let body = prefs
                            .with_untracked(|p| {
                                let home = (!v.is_empty()).then(|| v.clone());
                                prefs_body(p, programs.get_untracked(), home, p.chart_categories.clone())
                            });
                        save(body);
                    })
                />
            </div>

            // One checkbox per category; the last one on cannot be turned off.
            <div class="medapp-group medapp-fieldset">
                <span class="medapp-label" id="medschools-pref-categories">
                    {t.s("prefs-categories", "Chart categories")}
                </span>
                <div
                    role="group"
                    aria-label=t.s("category-toggles-label", "Show categories")
                    class="grid grid-cols-1 gap-x-6 sm:grid-cols-2"
                >
                    {CATEGORIES
                        .into_iter()
                        .map(|kind| {
                            let on = move || categories.with(|c| c.iter().any(|c| c == kind));
                            view! {
                                <label class="medapp-checkrow">
                                    <Check
                                        checked=Signal::derive(on)
                                        disabled=Signal::derive(move || {
                                            busy.get() || (on() && categories.with(Vec::len) <= 1)
                                        })
                                        on_change=Callback::new(move |_| {
                                            let mut next: Vec<String> = toggle_category(
                                                    &categories.get_untracked(),
                                                    kind,
                                                )
                                                .into_iter()
                                                .map(str::to_owned)
                                                .collect();
                                            if next.len() == CATEGORIES.len() {
                                                next.clear();
                                            }
                                            let body = prefs
                                                .with_untracked(|p| {
                                                    prefs_body(
                                                        p,
                                                        programs.get_untracked(),
                                                        p.home_state.clone(),
                                                        next,
                                                    )
                                                });
                                            save(body);
                                        })
                                    />
                                    {labels::event(kind)}
                                </label>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_and_order() {
        let on = ["SECONDARY".to_owned(), "ACCEPTANCE".to_owned()];
        assert_eq!(toggle_category(&on, "INTERVIEW"), ["SECONDARY", "INTERVIEW", "ACCEPTANCE"]);
        assert_eq!(toggle_category(&on[..1], "SECONDARY"), ["SECONDARY"]);
        let stored = Prefs { home_state: Some("NC".into()), ..Prefs::default() };
        assert_eq!(
            prefs_body(&stored, programs_of(&stored), None, Vec::new()),
            json!({"programs": ["md", "md-phd", "do", "do-phd"], "homeState": "NC", "chartCategories": []})
        );
        let ids = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(moved(ids.clone(), 1, -1), Some(vec!["b".to_owned(), "a".to_owned()]));
        assert_eq!(moved(ids, 1, 1), None);
    }
}
