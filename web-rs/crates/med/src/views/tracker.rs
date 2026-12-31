//! `/med/tracker` (`ui/tracker/TrackerPage.tsx`): the member's private tracker. Signed out it asks for nothing. Nothing
//! is optimistic: every change waits for the server, reads the tracker again, and only then closes its form.

pub(crate) mod data;
mod import;
pub(crate) mod net;
mod row;
pub(crate) mod rules;
pub(crate) mod sections;
pub(crate) mod widgets;

pub(crate) use import::{FileOrPaste, Input, Words};

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use site_ui::address::Address;
use site_ui::dates::Moment;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use self::data::{Application, Chances, Cycle, Held, Tracker, tracker_path};
use self::row::ApplicationRow;
use self::widgets::{Changed, Loading, School, SchoolSearch, Select};
use crate::app::use_med;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::ui::{MedEmpty, MedSignedOut, PageHead, labels};
use crate::web;

pub const READY: bool = true;

/// `?cycle=` (`parseTrackerSearch`).
fn cycle_param(value: Option<&str>) -> Option<i32> {
    let value = value?.trim();
    let four = value.len() == 4 && value.bytes().all(|b| b.is_ascii_digit());
    four.then(|| value.parse().ok()).flatten().filter(|y| (2000..=2100).contains(y))
}

pub fn asks(_: &Address) -> Vec<String> {
    Vec::new()
}

pub fn member_asks(address: &Address) -> Vec<String> {
    vec![tracker_path(cycle_param(address.query("cycle")))]
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    Some(site_ui::pages::Head {
        title: "My tracker | RMH Med Schools".to_owned(),
        description: "Your private medical school application tracker: schools, dates and optional anonymous sharing."
            .to_owned(),
        path: "/med/tracker".to_owned(),
        hidden: true,
        ..Default::default()
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Adding {
    None,
    Cycle,
    School,
    Import,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    SignedOut,
    Failed,
    Loading,
    Ready,
}

/// The cycles the tracker will create: the server's window, without those it has.
fn candidates(have: &[i32]) -> Vec<i32> {
    rules::cycle_choices(web::now()).into_iter().filter(|y| !have.contains(y)).collect()
}

async fn put_cycle(held: Held, body: Value) -> Result<(), net::Refused> {
    net::write("PUT", "/api/medschools/me/tracker/cycle", Some(body)).await?;
    held.refresh().await;
    Ok(())
}

/// Whether the account is too new to share: None until the session says.
fn account_too_new() -> RwSignal<bool> {
    #[derive(Deserialize)]
    struct Session {
        user: SessionUser,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SessionUser {
        created_at: Option<String>,
    }
    let too_new = RwSignal::new(false);
    let signed_in = use_med().signed_in();
    Effect::new(move || {
        if !signed_in {
            return;
        }
        web::spawn(async move {
            let session = web::get::<Option<Session>>("/api/auth/get-session").await;
            let created = session.ok().flatten().and_then(|s| Moment::read(&s.user.created_at?));
            if let Some(created) = created {
                let _ = too_new.try_set(!rules::account_old_enough(created.ms(), web::now()));
            }
        });
    });
    too_new
}

#[component]
pub fn TrackerPage() -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let signed_in = med.signed_in();
    let wanted = Memo::new(move |_| cycle_param(med.param("cycle").as_deref()));
    let path = Memo::new(move |_| signed_in.then(|| tracker_path(wanted.get())));
    let query = use_query::<Tracker>(move || path.get());
    // The estimate is asked once the tracker has applications; its failure leaves no line.
    let chances_path = Memo::new(move |_| {
        let data = query.data.get();
        let cycle = data.as_ref().and_then(|d| d.cycle.as_ref()).filter(|c| !c.applications.is_empty())?;
        signed_in.then(|| format!("/api/medschools/me/chances?cycle={}", cycle.cycle_year))
    });
    let chances = use_query::<Chances>(move || chances_path.get());
    let changed = Changed(RwSignal::new(0));
    let held = Held { query, chances, path, changed };
    provide_context(changed);
    provide_context(held);
    let adding = RwSignal::new(Adding::None);
    let too_new = account_too_new();

    let state = Memo::new(move |_| {
        let status = |e: &Option<web::Failure>| e.as_ref().map(|e| e.status);
        let failed = query.error.with(status);
        if !signed_in || failed == Some(401) || chances.error.with(status) == Some(401) {
            State::SignedOut
        } else if failed.is_some() {
            State::Failed
        } else if query.data.with(Option::is_none) {
            State::Loading
        } else {
            State::Ready
        }
    });

    view! {
        <PageHead title=t.s("tracker-title", "My tracker") />
        {move || match state.get() {
            State::SignedOut => view! {
                <MedSignedOut
                    title=t.s("tracker-signed-out-title", "Sign in to track your cycle")
                    description=t
                        .s(
                            "tracker-signed-out-body",
                            "Your tracker is private to your account. Sign in to keep your schools and dates.",
                        )
                />
            }
                .into_any(),
            State::Failed => view! {
                <MedEmpty
                    title=t.s("tracker-load-failed", "Could not load your tracker.")
                    on_retry=Callback::new(move |()| query.refetch())
                />
            }
                .into_any(),
            State::Loading => view! { <Loading /> }.into_any(),
            State::Ready => view! {
                <div class="medapp-swap" class:medapp-stale=move || {
                    query.stale.get()
                }>{body(held, adding, too_new)}</div>
            }
                .into_any(),
        }}
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Body {
    Import,
    NoCycle,
    Cycle,
}

fn body(held: Held, adding: RwSignal<Adding>, too_new: RwSignal<bool>) -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let query = held.query;
    let cycle = Memo::new(move |before: Option<&Option<Cycle>>| {
        query.data.get().map(|d| d.cycle.clone()).or_else(|| before.cloned()).flatten()
    });
    let cycles = Memo::new(move |_| query.data.get().map(|d| d.cycles.clone()).unwrap_or_default());
    let kind = Memo::new(move |_| {
        if adding.get() == Adding::Import {
            Body::Import
        } else if cycle.with(Option::is_none) {
            Body::NoCycle
        } else {
            Body::Cycle
        }
    });
    let show = move |year: i32| med.set_query(&[("cycle", Some(year.to_string().as_str()))], false);
    // Create a cycle, while that is what is being added.
    let add_cycle = move |class: &'static str| {
        let open = Memo::new(move |_| adding.get() == Adding::Cycle);
        move || {
            open.get().then(|| {
                view! {
                    <AddCycle
                        class=class
                        years=candidates(&cycles.get_untracked())
                        on_done=Callback::new(move |year: Option<i32>| {
                            adding.set(Adding::None);
                            if let Some(year) = year {
                                show(year);
                            }
                        })
                    />
                }
            })
        }
    };

    move || match kind.get() {
        Body::Import => view! {
            <import::TrackerImport
                cycle_year=cycle
                    .with_untracked(|c| c.as_ref().map(|c| c.cycle_year))
                    .unwrap_or_else(|| rules::current_cycle(web::now()))
                on_close=Callback::new(move |()| adding.set(Adding::None))
                on_saved=Callback::new(move |year| {
                    adding.set(Adding::None);
                    show(year);
                })
            />
        }
        .into_any(),
        Body::NoCycle => {
            let action = view! {
                {move || {
                    (adding.get() != Adding::Cycle)
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="medapp-btn medapp-btn--primary"
                                    data-variant="primary"
                                    on:click=move |_| adding.set(Adding::Cycle)
                                >
                                    {t.s("tracker-cycle-add", "Add cycle")}
                                </button>
                                <button
                                    type="button"
                                    class="medapp-btn medapp-btn--tertiary"
                                    on:click=move |_| adding.set(Adding::Import)
                                >
                                    {t.s("import-open", "Import from a file")}
                                </button>
                            }
                        })
                }}
                {add_cycle("w-full text-start")}
            }
            .into_any();
            view! {
                <MedEmpty
                    title=t.s("tracker-no-cycle-title", "No cycle yet")
                    description=t
                        .s("tracker-no-cycle-body", "Add a cycle to start tracking schools and dates. Only you can see it.")
                    action=action
                />
            }
            .into_any()
        }
        Body::Cycle => cycle_view(held, adding, too_new, cycle, cycles, show, add_cycle("medapp-subrule")).into_any(),
    }
}

fn cycle_view(
    held: Held,
    adding: RwSignal<Adding>,
    too_new: RwSignal<bool>,
    cycle: Memo<Option<Cycle>>,
    cycles: Memo<Vec<i32>>,
    show: impl Fn(i32) + Send + Sync + Copy + 'static,
    add_cycle: impl IntoView + 'static,
) -> impl IntoView {
    let t = use_t("medschools");
    let year = Memo::new(move |_| cycle.with(|c| c.as_ref().map_or(0, |c| c.cycle_year)));
    let home = Memo::new(move |_| cycle.with(|c| c.as_ref().and_then(|c| c.home_state.clone()).unwrap_or_default()));
    let sharing = Memo::new(move |_| cycle.with(|c| c.as_ref().is_some_and(|c| c.share_anonymously)));
    let apps = Memo::new(move |_| cycle.with(|c| c.as_ref().map(|c| c.applications.clone()).unwrap_or_default()));
    let ids = Memo::new(move |_| apps.with(|a| a.iter().map(|a| a.id.clone()).collect::<Vec<_>>()));
    let any = Memo::new(move |_| !ids.with(Vec::is_empty));
    // The overlap reads the current cycle's schools, so it is offered on that cycle only.
    let current = Memo::new(move |_| any.get() && year.get() == rules::current_cycle(web::now()));
    let cycle_word = t.s("tracker-cycle-label", "Cycle");
    let home_word = t.s("tracker-home-state", "Home state");
    let states: Vec<(String, String)> =
        std::iter::once((String::new(), t.s("tracker-home-state-none", "Not set").into()))
            .chain(rules::HOME_STATES.split_whitespace().map(|c| (c.to_owned(), c.to_owned())))
            .collect();
    let set_home = Callback::new(move |code: String| {
        let body = json!({
            "cycleYear": year.get_untracked(),
            "homeState": (!code.is_empty()).then_some(code),
            "shareAnonymously": sharing.get_untracked(),
        });
        web::spawn(async move {
            if let Err(refused) = put_cycle(held, body).await {
                widgets::refused(&refused);
            }
        });
    });

    view! {
        <div class="medapp-sections">
            <section class="medapp-section medapp-section--panel" aria-labelledby="med-cycle-heading">
                <h2 id="med-cycle-heading" class="medapp-h2">
                    {t.s("tracker-cycle-heading", "This cycle")}
                </h2>
                <div class="medapp-fields">
                    <label class="medapp-fieldset">
                        <span class="medapp-label">{cycle_word}</span>
                        <span class="medapp-inline">
                            <Select
                                label=cycle_word
                                value=Signal::derive(move || year.get().to_string())
                                options=Signal::derive(move || {
                                    cycles.with(|c| {
                                        c.iter().map(|y| (y.to_string(), rules::cycle_label(*y))).collect::<Vec<_>>()
                                    })
                                })
                                on_change=Callback::new(move |v: String| {
                                    if let Ok(year) = v.parse() {
                                        show(year);
                                    }
                                })
                            />
                            {move || {
                                (!candidates(&cycles.get()).is_empty())
                                    .then(|| {
                                        view! {
                                            <button
                                                type="button"
                                                class="medapp-btn"
                                                disabled=move || adding.get() == Adding::Cycle
                                                on:click=move |_| adding.set(Adding::Cycle)
                                            >
                                                {icon(Icon::Plus, "size-4")}
                                                {t.s("tracker-cycle-add", "Add cycle")}
                                            </button>
                                        }
                                    })
                            }}
                        </span>
                    </label>
                    <div class="medapp-fieldset">
                        <label class="medapp-fieldset">
                            <span class="medapp-label">{home_word}</span>
                            <Select label=home_word value=home options=states on_change=set_home />
                        </label>
                        <p class="medapp-meta">
                            {t
                                .s(
                                    "tracker-home-state-note",
                                    "Home state is used only for your own view. Never shared.",
                                )}
                        </p>
                    </div>
                </div>
                {add_cycle}
                <SharingRow cycle=cycle too_new=too_new />
            </section>

            <section class="medapp-section" aria-labelledby="med-schools-heading">
                <div class="medapp-head flex-wrap">
                    <h2 id="med-schools-heading" class="medapp-h2">
                        {t.s("tracker-schools-heading", "Schools")}
                    </h2>
                    <div class="medapp-actions">
                        <button
                            type="button"
                            class="medapp-btn medapp-btn--tertiary"
                            on:click=move |_| adding.set(Adding::Import)
                        >
                            {t.s("import-open", "Import from a file")}
                        </button>
                        <button
                            type="button"
                            class="medapp-btn medapp-btn--primary"
                            data-variant="primary"
                            on:click=move |_| adding.set(Adding::School)
                        >
                            {icon(Icon::Plus, "size-4")}
                            {t.s("tracker-add-school", "Add school")}
                        </button>
                    </div>
                </div>

                {
                    let open = Memo::new(move |_| adding.get() == Adding::School);
                    move || {
                        open.get()
                            .then(|| {
                                view! {
                                    <AddSchool
                                        cycle_year=year
                                        on_done=Callback::new(move |()| adding.set(Adding::None))
                                    />
                                }
                            })
                    }
                }

                <div>
                    {move || {
                        if !any.get() {
                            return view! {
                                <MedEmpty
                                    title=t.s("tracker-no-schools-title", "No schools yet")
                                    description=t
                                        .s(
                                            "tracker-no-schools-body",
                                            "Add the schools you applied to, then a date for each step as it happens.",
                                        )
                                />
                            }
                                .into_any();
                        }
                        view! {
                            <div class="medapp-panel">
                                <ul class="medapp-rows">
                                    <For each=move || ids.get() key=|id| id.clone() let:id>
                                        {application(apps, id, year, sharing)}
                                    </For>
                                </ul>
                            </div>
                        }
                            .into_any()
                    }}
                </div>
            </section>
            {move || apps.with(|apps| row::timeline(apps))}
            {move || {
                current
                    .get()
                    .then(|| {
                        view! {
                            <div class="medapp-panel">
                                <sections::RollingSection />
                                <sections::OverlapSection />
                            </div>
                        }
                    })
            }}
        </div>
    }
}

/// One row, following its application as the tracker is read again.
fn application(
    apps: Memo<Vec<Application>>,
    id: String,
    year: Memo<i32>,
    sharing: Memo<bool>,
) -> Option<impl IntoView + use<>> {
    let find = move |apps: &Vec<Application>| apps.iter().find(|a| a.id == id).cloned();
    let first = apps.with_untracked(&find)?;
    let app = Memo::new(move |before: Option<&Application>| {
        apps.with(&find).or_else(|| before.cloned()).unwrap_or_else(|| first.clone())
    });
    Some(view! { <ApplicationRow app=app cycle_year=year.get_untracked() sharing=sharing /> })
}

/// Create a cycle: the year (the current one to start with), sharing off.
#[component]
fn AddCycle(
    class: &'static str,
    years: Vec<i32>,
    /// The year that was made, or None.
    on_done: Callback<Option<i32>>,
) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let current = rules::current_cycle(web::now());
    let first = if years.contains(&current) { current } else { years.first().copied().unwrap_or(current) };
    let year = RwSignal::new(first);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let label = t.s("tracker-cycle-new-label", "Cycle to add");
    let options: Vec<(String, String)> = years.iter().map(|y| (y.to_string(), rules::cycle_label(*y))).collect();
    view! {
        <form
            class=format!("medapp-form {class}")
            on:submit=move |e| {
                e.prevent_default();
                busy.set(true);
                error.set(None);
                let made = year.get_untracked();
                web::spawn(async move {
                    match put_cycle(held, json!({ "cycleYear": made, "shareAnonymously": false })).await {
                        Ok(()) => {
                            on_done.try_run(Some(made));
                        }
                        Err(refused) => {
                            let _ = error.try_set(Some(refused.text()));
                            let _ = busy.try_set(false);
                        }
                    }
                });
            }
        >
            <label class="medapp-fieldset">
                <span class="medapp-label">{label}</span>
                <Select
                    label=label
                    value=Signal::derive(move || year.get().to_string())
                    options=options
                    disabled=busy
                    on_change=Callback::new(move |v: String| {
                        if let Ok(y) = v.parse() {
                            year.set(y);
                        }
                    })
                />
            </label>
            <div class="medapp-actions">
                <button
                    type="submit"
                    class="medapp-btn"
                    aria-busy=move || busy.get().then_some("true")
                    disabled=move || busy.get()
                >
                    {t.s("tracker-cycle-create", "Create cycle")}
                </button>
                <button
                    type="button"
                    class="medapp-btn medapp-btn--tertiary"
                    disabled=move || busy.get()
                    on:click=move |_| on_done.run(None)
                >
                    {t.s("tracker-cancel", "Cancel")}
                </button>
            </div>
            {move || error.get().map(|e| view! { <p class="medapp-meta basis-full" role="alert">{e}</p> })}
        </form>
    }
}

/// Add a school to the cycle: search, pick, choose the program, add.
#[component]
fn AddSchool(cycle_year: Memo<i32>, on_done: Callback<()>) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let picked = RwSignal::new(None::<School>);
    let program = RwSignal::new("REG".to_owned());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let submit = move || {
        let Some(school) = picked.get_untracked() else { return };
        busy.set(true);
        error.set(None);
        let body = json!({ "cycleYear": cycle_year.get_untracked(), "schoolSlug": school.slug, "program": program.get_untracked() });
        web::spawn(async move {
            match net::write("POST", "/api/medschools/me/tracker/applications", Some(body)).await {
                Ok(()) => {
                    held.refresh().await;
                    on_done.try_run(());
                }
                Err(refused) => {
                    let _ = error.try_set(Some(refused.text()));
                    let _ = busy.try_set(false);
                }
            }
        });
    };
    let chosen = move |school: School| {
        let label = t.s("program-select-label", "Program");
        let options: Vec<(String, String)> = ["REG", "PHD"]
            .into_iter()
            .map(|p| (p.to_owned(), labels::program(p, Some(&school.degree)).to_owned()))
            .collect();
        let meta = t
            .with(
                "index-school-meta",
                "{{degree}} · {{city}}, {{state}}",
                &[("degree", &school.degree), ("city", &school.city), ("state", &school.state)],
            )
            .into_owned();
        view! {
            <div class="medapp-stack">
                <div>
                    <p class="medapp-name">{school.name}</p>
                    <p class="medapp-meta">{meta}</p>
                </div>
                <div class="medapp-form mt-2">
                    <label class="medapp-fieldset">
                        <span class="medapp-label">{label}</span>
                        <Select
                            label=label
                            value=program
                            options=options
                            disabled=busy
                            on_change=Callback::new(move |v| program.set(v))
                        />
                    </label>
                    <div class="medapp-actions">
                        <button
                            type="button"
                            class="medapp-btn medapp-btn--primary"
                            data-variant="primary"
                            aria-busy=move || busy.get().then_some("true")
                            disabled=move || busy.get()
                            on:click=move |_| submit()
                        >
                            {t.s("tracker-add-confirm", "Add")}
                        </button>
                        <button
                            type="button"
                            class="medapp-btn medapp-btn--tertiary"
                            disabled=move || busy.get()
                            on:click=move |_| picked.set(None)
                        >
                            {t.s("tracker-add-change", "Change school")}
                        </button>
                    </div>
                </div>
            </div>
        }
    };
    let search = t.s("tracker-add-search", "Search schools to add");
    view! {
        <div class="medapp-panel medapp-panel--padded">
            {move || match picked.get() {
                Some(school) => chosen(school).into_any(),
                None => view! {
                    <SchoolSearch
                        label=search
                        placeholder=search
                        max=8
                        list_class="medapp-list mt-2"
                        on_cancel=Callback::new(move |()| on_done.run(()))
                        on_pick=Callback::new(move |s| {
                            picked.set(Some(s));
                            program.set("REG".to_owned());
                            error.set(None);
                        })
                    />
                }
                    .into_any(),
            }}
            {move || error.get().map(|e| view! { <p class="medapp-meta mt-3" role="alert">{e}</p> })}
        </div>
    }
}

/// The anonymous sharing switch. It shows what the server says: a press waits for the answer.
#[component]
fn SharingRow(cycle: Memo<Option<Cycle>>, too_new: RwSignal<bool>) -> impl IntoView {
    let held = expect_context::<Held>();
    let t = use_t("medschools");
    let busy = RwSignal::new(false);
    let refused_new = RwSignal::new(false);
    let refused_unavailable = RwSignal::new(false);
    let checked = Memo::new(move |_| cycle.with(|c| c.as_ref().is_some_and(|c| c.share_anonymously)));
    let unavailable =
        Memo::new(move |_| held.query.data.get().is_some_and(|d| !d.sharing_available) || refused_unavailable.get());
    // Turning sharing OFF is never blocked.
    let young = Memo::new(move |_| !checked.get() && (too_new.get() || refused_new.get()));
    let toggle = move |_| {
        let Some(c) = cycle.get_untracked() else { return };
        let mut body = Map::new();
        body.insert("cycleYear".into(), c.cycle_year.into());
        body.insert("shareAnonymously".into(), (!c.share_anonymously).into());
        if let Some(home) = c.home_state {
            body.insert("homeState".into(), home.into());
        }
        busy.set(true);
        web::spawn(async move {
            if let Err(refused) = put_cycle(held, Value::Object(body)).await {
                match refused.code.as_deref() {
                    Some("MEDSCHOOLS_ACCOUNT_TOO_NEW") => {
                        let _ = refused_new.try_set(true);
                    }
                    Some("MEDSCHOOLS_SHARING_UNAVAILABLE") => {
                        let _ = refused_unavailable.try_set(true);
                    }
                    _ => widgets::refused(&refused),
                }
            }
            let _ = busy.try_set(false);
        });
    };
    view! {
        <div class="medapp-subrule">
            <div class="flex items-center justify-between gap-4">
                <p id="med-share-label" class="medapp-text font-medium">
                    {t.s("share-label", "Share my milestones anonymously")}
                </p>
                <button
                    type="button"
                    role="switch"
                    class="medapp-switch"
                    data-slot="med-switch"
                    aria-checked=move || checked.get().to_string()
                    aria-labelledby="med-share-label"
                    aria-describedby="med-share-summary med-share-note med-share-wait"
                    disabled=move || busy.get() || unavailable.get() || young.get()
                    on:click=toggle
                ></button>
            </div>
            <p id="med-share-summary" class="medapp-meta mt-1 max-w-prose">
                {t
                    .s(
                        "share-summary",
                        "When on, each decision or update you add counts once, anonymously, in the public figures. Your submission and completion dates and your home state are never shared.",
                    )}
            </p>
            {move || {
                unavailable
                    .get()
                    .then(|| {
                        view! {
                            <p class="medapp-meta mt-2" role="status">
                                {t.s("share-unavailable", "Sharing is unavailable right now.")}
                            </p>
                        }
                    })
            }}
            {move || {
                (young.get() && !unavailable.get())
                    .then(|| {
                        view! {
                            <p class="medapp-meta mt-2" role="status">
                                {t
                                    .with(
                                        "share-too-new",
                                        "Sharing needs an account at least {{days}} days old. You can turn it on once yours is.",
                                        &[("days", &rules::SHARE_DAYS)],
                                    )
                                    .into_owned()}
                            </p>
                        }
                    })
            }}
            // The full wording is the privacy disclosure: all of it stays on the page, behind one summary line.
            <details class="medapp-more mt-1">
                <summary>{t.s("share-how", "How sharing works")}</summary>
                <div class="medapp-more__body max-w-prose">
                    <p id="med-share-note" class="medapp-meta">
                        {t
                            .s(
                                "share-explanation",
                                "When this is on, each milestone you add (secondary, interview invite, waitlist, rejection, acceptance, withdrawn, hold) is shared as one anonymous event: the school, the program, the type and the day. The public pages never link it to you. Your submission and completion dates and your home state are never shared, and a public figure appears only when at least 3 people reported the same thing on the same day. Public figures update once a day. Turn it off, or delete the milestone, and the event is removed at once; the public totals follow at the next daily update.",
                            )}
                    </p>
                    <p id="med-share-wait" class="medapp-meta">
                        {t
                            .s(
                                "share-wait-note-secondary",
                                "When sharing is on, the time between your complete date (or, without one, the date you submitted the secondary) and an invite also feeds an estimate shown for this school once at least 20 members contribute. Only the estimate is shown, never a date or a row.",
                            )}
                    </p>
                    <p class="medapp-meta">
                        {t
                            .s(
                                "share-turnaround-note",
                                "Your secondary received and submitted dates are never shared as events. When sharing is on, the days between them also feed a turnaround figure for the school, shown once at least 20 members contribute. Only that figure is shown, never a date or a row.",
                            )}
                    </p>
                </div>
            </details>
        </div>
    }
}
