//! /developer/explorer (`components/developer/explorer/`): every endpoint is a jack on the left; the one picked stands on
//! the bench, where its request is made up and sent, and a cord runs down to the answer. The server draws the list, the
//! bench of `?op=` and its code; picking another asks for its bench (`/api/rs/explorer`). `browser/developer_explorer.rs`
//! sends the request: same origin, `/api/v1/` only, no cookies, the key from memory (or this tab, if they ask).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, href};
use crate::calc::developer::{Given, Language, request, snippet};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::Link;
use crate::ui::{Size, Variant};

#[derive(Deserialize)]
struct Param {
    name: String,
    r#in: String,
    r#type: String,
    required: bool,
    description: String,
}

#[derive(Deserialize)]
struct Endpoint {
    op: String,
    method: String,
    path: String,
    summary: String,
    description: String,
    scope: Option<String>,
    params: Vec<Param>,
    /// What the body editor starts with. None for an endpoint that takes none.
    body: Option<String>,
}

#[derive(Deserialize)]
struct Group {
    group: String,
    docs: Option<String>,
    endpoints: Vec<Endpoint>,
}

#[derive(Deserialize)]
struct Facts {
    groups: Vec<Group>,
}

fn picked<'a>(facts: &'a Facts, address: &Address) -> Option<(&'a Group, &'a Endpoint)> {
    let op = address.query("op")?;
    facts.groups.iter().find_map(|g| g.endpoints.iter().find(|e| e.op == op).map(|e| (g, e)))
}

fn none_picked() -> impl IntoView {
    let t = use_t("dev-explorer");
    view! {
        <div class="sw-empty sw-empty--big">
            <div class="sw-cord sw-cord--loose" aria-hidden="true">
                <span class="sw-jack sw-jack--free"><i></i></span>
                <span class="sw-cord__run"></span>
                <span class="sw-jack sw-jack--free"><i></i></span>
            </div>
            <h2>{t.s("empty-title", "Choose an endpoint")}</h2>
            <p>{t.s("empty-description", "Pick one from the list to fill in its parameters and send a request.")}</p>
        </div>
    }
}

fn field(index: usize, p: &Param) -> impl IntoView + use<> {
    let t = use_t("dev-explorer");
    let id = format!("ex-p{index}");
    let label_id = [&id, "-label"].concat();
    let place = if p.r#in == "path" { t.s("param-path", "path") } else { t.s("param-query", "query") };
    let required = p.required || p.r#in == "path";
    let mut meta = [place, " · ", &p.r#type].concat();
    if required {
        meta = [meta.as_str(), " · ", t.s("param-required", "required")].concat();
    }
    let (name, location) = (p.name.clone(), p.r#in.clone());
    let control = if p.r#type == "boolean" {
        view! {
            <button
                type="button"
                role="switch"
                aria-checked="false"
                aria-labelledby=label_id.clone()
                data-slot="switch"
                data-param=name
                data-in=location
                data-required=required.then_some("")
                class=crate::ui::history::switch_class(false)
            >
                <span aria-hidden="true" class=crate::ui::history::thumb_class(false)></span>
            </button>
        }
        .into_any()
    } else {
        view! {
            <input
                id=id.clone()
                data-slot="input"
                class="sw-input"
                dir="ltr"
                aria-labelledby=label_id.clone()
                aria-required=required.then_some("true")
                inputmode=(p.r#type == "integer").then_some("numeric")
                autocomplete="off"
                spellcheck="false"
                data-param=name
                data-in=location
                data-required=required.then_some("")
            />
        }
        .into_any()
    };
    view! {
        <div class="sw-field">
            <div class="sw-row">
                <label id=label_id for=(p.r#type != "boolean").then_some(id)>
                    <code dir="ltr">{p.name.clone()}</code>
                </label>
                <span class="sw-line__meta">{meta}</span>
            </div>
            {control}
            {(!p.description.is_empty()).then(|| view! { <p class="sw-note">{p.description.clone()}</p> })}
        </div>
    }
}

/// The code of the request as it stands before anything is typed.
fn first_code(e: &Endpoint) -> Option<String> {
    let params: Vec<_> = e
        .params
        .iter()
        .map(|p| Given { name: &p.name, in_path: p.r#in == "path", required: p.required, value: "" })
        .collect();
    let made = request(&e.method, &e.path, &params, e.body.as_deref(), "")?;
    Some(snippet(&made, Language::Curl, false))
}

fn bench(group: &Group, e: &Endpoint) -> impl IntoView + use<> {
    let t = use_t("dev-explorer");
    let scope = match &e.scope {
        Some(scope) => t.with("detail-scope", "Scope: {{scope}}", &[("scope", scope)]).into_owned(),
        None => t.s("detail-no-scope", "No scope required.").to_owned(),
    };
    let docs = group.docs.clone().map(|url| {
        view! {
            " · "
            <a href=url target="_blank" rel="noreferrer">
                {t.s("detail-docs", "Read the docs")}
                {icon(Icon::ExternalLink, "ms-1 inline size-3")}
                <span class="sr-only">{t.s("detail-opens-new-tab", "(opens in a new tab)")}</span>
            </a>
        }
    });
    let fields = e.params.iter().enumerate().map(|(i, p)| field(i, p)).collect_view();
    let nothing = (e.params.is_empty() && e.body.is_none())
        .then(|| view! { <p class="sw-note">{t.s("form-none", "This endpoint takes no parameters.")}</p> });
    let body = e.body.clone().map(|example| {
        view! {
            <div class="sw-field">
                <label for="ex-body">{t.s("form-body", "JSON body")}</label>
                <textarea id="ex-body" data-slot="textarea" class="sw-input sw-mono" dir="ltr" rows="10" spellcheck="false" autocomplete="off" data-body="" inner_html=esc(&example)></textarea>
                <p id="ex-body-error" role="alert" class="sw-bad" data-body-error="" hidden=""></p>
            </div>
        }
    });
    let code = first_code(e);
    let tabs = [("curl", t.s("snippets-curl", "curl")), ("fetch", t.s("snippets-fetch", "JavaScript")), ("python", t.s("snippets-python", "Python"))]
        .into_iter()
        .enumerate()
        .map(|(i, (id, words))| {
            view! {
                <button type="button" role="tab" id=["explorer-snippet-tab-", id].concat() aria-selected=(i == 0).to_string() tabindex=if i == 0 { "0" } else { "-1" } data-lang=id aria-controls="explorer-snippet-panel" class="sw-tab">
                    {words}
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="sw-work" data-op=e.op.clone() data-method=e.method.clone() data-path=e.path.clone()>
            <header class="sw-work__head">
                <h2 tabindex="-1" dir="ltr">
                    <span class="sw-method">{e.method.clone()}</span>
                    " "
                    {e.path.clone()}
                </h2>
                <p class="sw-work__summary">{e.summary.clone()}</p>
                <p class="sw-note">{e.description.clone()}</p>
                <p class="sw-line__meta">{scope} {docs}</p>
            </header>
            <form class="sw-ask" data-ask-form="" novalidate="">
                {nothing}
                {fields}
                {body}
                <label class="sw-check" data-confirm-row="" hidden="">
                    <input type="checkbox" data-slot="checkbox" data-confirm="" />
                    <span>{t.s("send-confirm", "This changes real data")}</span>
                </label>
                <div class="sw-row">
                    <button type="submit" data-slot="button" data-variant="primary" data-size="default" class=Variant::Primary.class(Size::Default) disabled="">
                        {icon(Icon::Send, "")}
                        " "
                        {t.s("send", "Send request")}
                    </button>
                    <p class="sw-note" data-missing="" hidden=""></p>
                </div>
            </form>
            <section class="sw-answer" aria-labelledby="explorer-response-heading">
                <span class="sw-drop" aria-hidden="true"></span>
                <h2 id="explorer-response-heading">{t.s("response-heading", "Response")}</h2>
                <p role="status" aria-live="polite" dir="ltr" class="sw-status" data-status-line=""></p>
                <p class="sw-note" data-idle="">{t.s("response-idle", "Send the request to see the response here.")}</p>
                <div class="wait" data-slot="skeleton" style="height:6rem" data-sending="" hidden=""></div>
                <div class="sw-response" data-done="" hidden="">
                    <dl data-headers=""></dl>
                    <div class="sw-row sw-row--between">
                        <h3 class="sw-label">{t.s("response-body", "Body")}</h3>
                        <button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class=Variant::Ghost.class(Size::IconSm) data-do="copy-response" aria-label=t.s("response-copy", "Copy response") title=t.s("response-copy", "Copy response")>
                            {icon(Icon::Copy, "")}
                        </button>
                    </div>
                    <pre dir="ltr" tabindex="0" aria-label=t.s("response-body-label", "Response body") data-response=""></pre>
                </div>
            </section>
            <section class="sw-code" aria-labelledby="explorer-snippets-heading">
                <h2 id="explorer-snippets-heading">{t.s("snippets-heading", "Code")}</h2>
                <div class="sw-tabs" role="tablist" aria-label=t.s("snippets-languages", "Snippet language")>{tabs}</div>
                <div role="tabpanel" id="explorer-snippet-panel" aria-labelledby="explorer-snippet-tab-curl">
                    <div data-code-block="" hidden=code.is_none()>
                        <pre dir="ltr" tabindex="0" aria-label=t.s("snippets-code-label", "Code snippet") data-code="">{code.clone()}</pre>
                        <div class="sw-row sw-row--between">
                            <label class="sw-check">
                                <input type="checkbox" data-slot="checkbox" data-include="" disabled="" />
                                <span>{t.s("snippets-include-key", "Include my key")}</span>
                            </label>
                            <button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class=Variant::Ghost.class(Size::IconSm) data-do="copy-code" aria-label=t.s("snippets-copy", "Copy snippet") title=t.s("snippets-copy", "Copy snippet")>
                                {icon(Icon::Copy, "")}
                            </button>
                        </div>
                    </div>
                    <p class="sw-note" data-incomplete="" hidden=code.is_some()>
                        {t.s("snippets-incomplete", "Fill in the required parameters to see the code.")}
                    </p>
                </div>
            </section>
        </div>
    }
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let facts: Facts = answers.found(answers.0.len().checked_sub(1)?)?;
    let (group, endpoint) = picked(&facts, address)?;
    drawn(bench(group, endpoint))
}

fn list(facts: &Facts, chosen: Option<&str>) -> impl IntoView + use<> {
    let groups = facts
        .groups
        .iter()
        .map(|g| {
            let rows = g
                .endpoints
                .iter()
                .map(|e| {
                    let hay = [&e.method, " ", &e.path, " ", &e.summary, " ", e.scope.as_deref().unwrap_or_default()]
                        .concat()
                        .to_lowercase();
                    let current = chosen == Some(e.op.as_str());
                    view! {
                        <li data-hay=hay>
                            <a
                                href=href("/developer/explorer", &[("op", Some(&e.op))])
                                data-op=e.op.clone()
                                aria-current=current.then_some("true")
                            >
                                <span class="sw-ep__path" dir="ltr">
                                    <b>{e.method.clone()}</b>
                                    " "
                                    {e.path.clone()}
                                </span>
                                <span class="sw-ep__sum">{e.summary.clone()}</span>
                            </a>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <section data-group="" aria-label=g.group.clone()>
                    <h3>{g.group.clone()}</h3>
                    <ul>{rows}</ul>
                </section>
            }
        })
        .collect_view();
    view! { <div class="sw-eps__scroll" data-eps="">{groups}</div> }
}

fn key_panel() -> impl IntoView {
    let t = use_t("dev-explorer");
    view! {
        <section class="sw-key" aria-labelledby="ex-key-label">
            <label id="ex-key-label" for="ex-key">{t.s("key-label", "API key")}</label>
            <div class="sw-row sw-row--tight">
                <input id="ex-key" data-slot="input" class="sw-input sw-mono" dir="ltr" type="password" placeholder=t.s("key-placeholder", "Paste a key") autocomplete="off" spellcheck="false" data-key-input="" />
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    data-size="icon-sm"
                    class=Variant::Ghost.class(Size::IconSm)
                    data-do="show-key"
                    aria-pressed="false"
                    aria-label=t.s("key-show", "Show key")
                    data-show=t.s("key-show", "Show key")
                    data-hide=t.s("key-hide", "Hide key")
                >
                    <span data-eye="">{icon(Icon::Eye, "size-4")}</span>
                    <span data-eye-off="" hidden="">{icon(Icon::EyeOff, "size-4")}</span>
                </button>
            </div>
            <p class="sw-note" aria-live="polite">
                <span data-hint="none">{t.s("key-none", "Without a key the API answers 401, which is also worth seeing.")}</span>
                <span data-hint="test" hidden="">{t.s("key-test", "Test key: reads return sample data and writes change nothing.")}</span>
                <span data-hint="live" hidden="">{t.s("key-live", "Live key: requests act on your real account.")}</span>
                " "
                <Link to="/developer" class="sw-underline">{t.s("key-manage", "Manage keys and create a test key")}</Link>
            </p>
            <div class="sw-row">
                <button type="button" role="switch" aria-checked="false" aria-labelledby="ex-keep" data-slot="switch" data-keep="" class=crate::ui::history::switch_class(false)>
                    <span aria-hidden="true" class=crate::ui::history::thumb_class(false)></span>
                </button>
                <span id="ex-keep">{t.s("key-keep", "Keep for this tab")}</span>
            </div>
        </section>
    }
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let facts: Facts = answers.found(answers.0.len().checked_sub(1)?)?;
    let t = use_t("dev-explorer");
    let chosen = picked(&facts, address);
    let op = chosen.map(|(_, e)| e.op.as_str());
    let body = match chosen {
        Some((group, endpoint)) => bench(group, endpoint).into_any(),
        None => none_picked().into_any(),
    };
    drawn(view! {
        <div class="sw-page" data-dev="explorer">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="sw-head">
                <Link to="/developer" class="sw-back">
                    {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                    <span>{t.s("page-back", "Developer API")}</span>
                </Link>
                <h1>{t.s("page-title", "API explorer")}</h1>
                <p class="sw-lead">{t.s("page-test-keys", "Test keys return sample data and change nothing.")}</p>
            </header>
            <div class="sw-explorer">
                <nav class="sw-eps sw-board" aria-labelledby="ex-list-heading">
                    <h2 id="ex-list-heading" class="sr-only">{t.s("list-heading", "Endpoints")}</h2>
                    <input
                        type="search"
                        data-slot="input"
                        class="sw-input"
                        data-find=""
                        placeholder=t.s("list-filter-placeholder", "Filter by method, path, summary or scope")
                        aria-label=t.s("list-filter-label", "Filter endpoints")
                        autocomplete="off"
                        spellcheck="false"
                    />
                    <div class="sw-empty" data-none="" hidden="">
                        <h3>{t.s("list-empty-title", "No endpoints match")}</h3>
                        <p>{t.s("list-empty-description", "Try a shorter filter.")}</p>
                    </div>
                    {list(&facts, op)}
                </nav>
                <div class="sw-bench-col">
                    {key_panel()}
                    <div data-bench="">{body}</div>
                </div>
            </div>
        </div>
    })
}
