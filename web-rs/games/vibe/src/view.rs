//! The screens, in the markup and classes of the React page, so that its sheets serve both.

use kit::{T, act, use_t};
use maud::{Html, html};

use crate::app::{App, Knob, MODELS, Missing, Msg, Page};
use crate::icons;

fn icon(path: &'static str, size: u32) -> Html {
    html! {
        svg width=(size) height=(size) viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { (Html::from_already_escaped_const(path)) }
    }
}

fn close(label: &str, msg: &Msg) -> Html {
    html! {
        button.vibe-panel__close type="button" aria-label=(label) data-do=(act(msg)) { (icon(icons::X, 16)) }
    }
}

fn back(t: T) -> Html {
    html! { a."vibe-rise-3"."vibe-toolbar__cta" href="/create" { (t.s("back-to-pages", "Back to pages")) } }
}

/// Where an administrator has React's page, which has the moderation dialog.
fn moderate(app: &App, removed: bool) -> Html {
    let t = use_t("c-moderation");
    let (Some(slug), Some(true)) = (&app.slug, app.page.as_ref().map(|page| page.is_admin)) else {
        return html! {};
    };
    html! {
        a."vibe-toolbar__icon" href=(["/v/", slug, "?react=1"].concat())
            aria-label=(if removed { t.s("moderate-button-restore", "Moderate: restore") } else { t.s("moderate-button", "Moderate") }) {
            (icon(icons::SHIELD_ALERT, 16))
        }
    }
}

fn message(title: &str, hint: Option<&str>, more: Html) -> Html {
    html! {
        div.vibe-screen."fixed inset-0 z-50 flex flex-col items-center justify-center gap-4 px-6 text-center" {
            p."vibe-rise text-2xl font-bold tracking-tight" { (title) }
            @if let Some(hint) = hint { p."vibe-rise-2 vibe-hint max-w-md" { (hint) } }
            (more)
        }
    }
}

fn waiting(title: &str, lines: &[&str], more: Html) -> Html {
    html! {
        div.vibe-screen."fixed inset-0 z-50 flex flex-col items-center justify-center gap-6 px-6 py-12 text-center" {
            div.vibe-spinner aria-hidden="true" {}
            div role="status" {
                p."vibe-rise text-lg font-semibold tracking-tight" { (title) }
                @for line in lines { p."vibe-rise-2 vibe-hint mt-2 max-w-md" { (line) } }
            }
            (more)
        }
    }
}

pub fn screen(app: &App) -> Html {
    let t = use_t("pages");
    if app.slug.is_none() {
        return new_page(app, t);
    }
    if app.missing == Missing::Yes {
        let more =
            html! { a."vibe-rise-3"."vibe-toolbar__cta" href="/create" { (t.s("make-your-own", "Make your own")) } };
        return message(t.s("not-found-title", "Vibe not found"), None, more);
    }
    let Some(page) = &app.page else { return waiting("", &[], html! {}) };
    match page.status.as_str() {
        "generating" => {
            let with = t.with(
                "building-with-title",
                "\"{{title}}\" is coming together. This page updates on its own — you can safely wait here.",
                &[("title", &page.title)],
            );
            let mut lines = vec![if page.title.is_empty() {
                t.s("building-no-title", "This page updates on its own when it's ready — you can safely wait here.")
            } else {
                &with
            }];
            if app.slow {
                lines.push(t.s("building-slow", "Still working — a detailed build can take a couple of minutes."));
            }
            waiting(t.s("building-vibe", "Building your vibe…"), &lines, html! {})
        }
        "error" => message(
            t.s("generation-failed-title", "Couldn't finish this vibe"),
            Some(t.s("generation-failed-hint", "Generation didn't complete. Give it another go.")),
            back(t),
        ),
        "removed" => message(
            t.s("vibe-removed-title", "This vibe was removed by site moderation"),
            Some(t.s(
                "vibe-removed-hint",
                "It broke the site rules. If it is yours, the notice in your notifications says why.",
            )),
            html! { (back(t)) (moderate(app, true)) },
        ),
        _ => viewer(app, page, t),
    }
}

/// The box `js/host.ts` puts its frames in. Its markup never changes, so the frames are left alone.
fn frames(title: &str) -> Html {
    html! { div."vibe-frame" data-key="frames" id="vibe-frames" data-title=(title) {} }
}

fn viewer(app: &App, page: &Page, t: T) -> Html {
    let frame_title =
        if page.widget { t.s("vibe-widget-frame-title", "Vibe widget") } else { t.s("vibe-frame-title", "Vibe page") };
    let older = app.viewing_older();
    let edit = page.can_edit;
    html! {
        div.(if page.widget { "fixed inset-0 bg-black vibe-widget-stage" } else { "fixed inset-0 bg-black" }) {
            @if page.widget { div."vibe-widget-frame" data-key="widget" { (frames(frame_title)) } }
            @else { (frames(frame_title)) }

            div."vibe-toolbar fixed right-[calc(0.75rem+var(--safe-right))] top-[calc(0.75rem+var(--safe-top))] z-40" data-key="toolbar" {
                a."vibe-toolbar__icon" href="/create" aria-label=(t.s("back-to-pages", "Back to pages")) { (icon(icons::ARROW_LEFT, 17)) }
                button."vibe-toolbar__icon" type="button" data-do=(act(&Msg::Share)) aria-label=(t.s("copy-share-link", "Copy share link")) {
                    (if app.copied { icon(icons::CHECK, 17) } else { icon(icons::SHARE_2, 16) })
                }
                @if app.signed_in {
                    button."vibe-toolbar__icon" data-key="post" type="button" data-do=(act(&Msg::Post)) aria-label=(t.s("post-vibe", "Post to the feed")) { (icon(icons::SEND, 16)) }
                }
                button."vibe-toolbar__icon" type="button" data-do=(act(&Msg::History)) aria-label=(t.s("version-history", "Version history"))
                    aria-pressed=(app.history) { (icon(icons::HISTORY, 17)) }
                button."vibe-toolbar__icon" type="button" data-do=(act(&Msg::Pick)) aria-pressed=(app.picking)
                    aria-label=(if app.picking { t.s("select-cancel", "Stop selecting") } else { t.s("select-element", "Select an element") }) {
                    (icon(icons::MOUSE_POINTER_CLICK, 17))
                }
                @if !app.knobs.is_empty() {
                    button."vibe-toolbar__icon" data-key="tweak" type="button" data-do=(act(&Msg::Tweaks)) aria-label=(t.s("tweak-title", "Tweak"))
                        aria-pressed=(app.tweaks) { (icon(icons::SLIDERS_HORIZONTAL, 17)) }
                }
                @if app.errors {
                    button."vibe-toolbar__icon" data-key="fix" type="button" data-do=(act(&Msg::Fix)) disabled[app.busy] aria-label=(t.s("fix-it", "Fix it")) { (icon(icons::WRENCH, 16)) }
                }
                button."vibe-toolbar__cta" type="button" data-do=(act(&Msg::Panel)) aria-expanded=(app.panel) {
                    (icon(if edit { icons::PENCIL } else { icons::GIT_FORK }, 15))
                    (if edit { t.s("customize", "Customize") } else { t.s("remix", "Remix") })
                }
                (moderate(app, false))
            }

            @if !page.owner.is_empty() || !page.parent_slug.is_empty() {
                div."vibe-hint fixed bottom-[calc(0.75rem+var(--safe-bottom))] left-[calc(0.75rem+var(--safe-left))] z-30 flex flex-col gap-0.5 text-xs" data-key="credit" {
                    @if !page.owner.is_empty() { span { (t.with("by-owner", "by {{name}}", &[("name", &page.owner)])) } }
                    @if !page.parent_slug.is_empty() {
                        a.underline href=(["/v/", &page.parent_slug].concat()) {
                            (t.with("remixed-from", "Remixed from {{title}}", &[("title", if page.parent_title.is_empty() { &page.parent_slug } else { &page.parent_title })]))
                        }
                    }
                }
            }

            p."vibe-hint fixed bottom-3 left-1/2 z-50 -translate-x-1/2 text-sm" data-key="note" role="status" { (app.note) }

            @if app.tweaks && !app.knobs.is_empty() { (tweaks(app, edit && !older)) }

            @if older {
                div."vibe-version-banner fixed left-1/2 top-[calc(0.75rem+var(--safe-top))] z-40 -translate-x-1/2" data-key="older" {
                    span { (t.s("viewing-earlier-version", "Viewing an earlier version")) }
                    button."vibe-version-banner__btn" type="button" data-do=(act(&Msg::Latest)) {
                        (icon(icons::ROTATE_CCW, 13)) (t.s("back-to-latest", "Back to latest"))
                    }
                }
            }

            (history(app, older, t))
            (panel(app, edit, t))
            @if let Some(content) = &app.post { (post(app, content, t)) }
        }
    }
}

fn knob(one: &Knob) -> Html {
    let id = ["tweak-", &one.key].concat();
    let change = |value: &str| act(&Msg::Tweak(one.key.clone(), value.into()));
    html! {
        div."flex items-center justify-between gap-3 border-b border-site-border py-2 last:border-b-0" data-key=(one.key) {
            label."t-body min-w-0 flex-1 truncate" for=(id) { (one.label) }
            @match one.kind.as_str() {
                "color" => input."h-9 w-12 cursor-pointer rounded-site border border-site-border bg-site-surface p-1"
                    id=(id) type="color" value=(one.value) data-input=(change("$value"));,
                "range" => span."flex items-center gap-2" {
                    input."w-32" id=(id) type="range" min=(one.min) max=(one.max) step=(one.step) value=(one.value) data-input=(change("$value"));
                    span."t-meta w-12 text-right" { (one.shown) }
                },
                "toggle" => input."size-5" id=(id) type="checkbox" role="switch" checked[one.value == "true"]
                    data-change=(change(if one.value == "true" { "false" } else { "true" }));,
                _ => select."h-9 rounded-site border border-site-border bg-site-surface px-2 text-sm font-medium text-site-text"
                    id=(id) data-change=(change("$value")) {
                    @for option in &one.options { option value=(option) selected[*option == one.value] { (option) } }
                },
            }
        }
    }
}

fn tweaks(app: &App, may_save: bool) -> Html {
    let t = use_t("pages");
    html! {
        div."surface-overlay fixed bottom-[calc(0.75rem+var(--safe-bottom))] right-[calc(0.75rem+var(--safe-right))] z-40 w-[min(320px,calc(100vw-1.5rem))] p-3"
            data-key="tweaks" role="dialog" aria-label=(t.s("tweak-title", "Tweak")) {
            div."mb-1 flex items-center justify-between gap-3" {
                p.t-label { (t.s("tweak-title", "Tweak")) }
                (close(t.s("close", "Close"), &Msg::Tweaks))
            }
            div { @for one in &app.knobs { (knob(one)) } }
            @if may_save {
                button."mt-3 inline-flex h-9 w-full items-center justify-center gap-2 rounded-site bg-site-accent text-sm font-medium text-site-accent-fg disabled:opacity-50"
                    type="button" data-do=(act(&Msg::Save)) disabled[app.saving] { (t.s("tweak-save", "Save")) }
            }
        }
    }
}

fn history(app: &App, older: bool, t: T) -> Html {
    let latest = app.versions.as_ref().and_then(|list| list.last()).map(|v| v.id.as_str());
    html! {
        div.(if app.history {
                "vibe-history-dock fixed right-0 top-0 z-40 h-full pt-[var(--safe-top)] pb-[var(--safe-bottom)] pr-[var(--safe-right)] transition-transform duration-site-slow ease-out translate-x-0"
            } else {
                "vibe-history-dock fixed right-0 top-0 z-40 h-full pt-[var(--safe-top)] pb-[var(--safe-bottom)] pr-[var(--safe-right)] transition-transform duration-site-slow ease-out pointer-events-none translate-x-full"
            }) data-key="history" inert[!app.history] {
            div."vibe-history flex h-full flex-col" {
                div."mb-3 flex items-center justify-between gap-3" {
                    p."vibe-panel__title" { (t.s("version-history", "Version history")) }
                    (close(t.s("close-history", "Close history"), &Msg::History))
                }
                div."vibe-history__list flex-1 overflow-y-auto" {
                    @if app.loading_versions {
                        div."vibe-history__empty" role="status" { span."inline-block animate-spin" { (icon(icons::LOADER_CIRCLE, 18)) } }
                    } @else if app.versions.as_ref().is_some_and(Vec::is_empty) {
                        p."vibe-history__empty" { (t.s("no-history", "No history yet.")) }
                    } @else {
                        @for v in app.versions.iter().flatten().rev() {
                            @let on = app.active.as_deref().or(latest) == Some(v.id.as_str());
                            button.(if on { "vibe-history__item vibe-history__item--active" } else { "vibe-history__item" }) type="button"
                                data-key=(v.id) data-do=(act(&Msg::Version(v.id.clone()))) disabled[app.busy] {
                                div."vibe-history__item-head" {
                                    span."vibe-history__ver" {
                                        "v" (v.number)
                                        @if latest == Some(v.id.as_str()) { span."vibe-history__badge" { (t.s("latest-badge", "latest")) } }
                                    }
                                    time."vibe-history__time" { (v.at) }
                                }
                                p."vibe-history__prompt" { (v.line) }
                            }
                        }
                    }
                }
                @if older {
                    p."vibe-history__hint" { (t.s("history-branch-hint", "Hit Customize to branch a new version from the one you're viewing.")) }
                }
            }
        }
    }
}

fn models(app: &App) -> Html {
    let t = use_t("c-rmhvibe");
    let label = MODELS.iter().find(|m| m.0 == app.model).map_or("", |m| m.1);
    let name = t.s("generation-model", "Generation model");
    html! {
        div."vibe-model-select" {
            button."vibe-model-select__button hit-slop" type="button" aria-haspopup="listbox" aria-expanded=(app.models)
                aria-label=(name) disabled[app.busy] data-do=(act(&Msg::Models)) {
                span."vibe-model-select__current" { (label) }
                (icon(icons::CHEVRON_DOWN, 15))
            }
            @if app.models {
                div."vibe-model-select__menu surface-overlay" data-key="menu" role="listbox" aria-label=(name) {
                    @for provider in ["Kimi", "DeepSeek"] {
                        div."vibe-model-select__group" {
                            div."vibe-model-select__group-label" { (provider) }
                            @for (key, label, hint, _) in MODELS.iter().filter(|m| m.3 == provider) {
                                button.(if *key == app.model { "vibe-model-select__option is-active" } else { "vibe-model-select__option" })
                                    type="button" role="option" aria-selected=(*key == app.model) data-do=(act(&Msg::Model((*key).into()))) {
                                    span."vibe-model-select__option-label" { (label) }
                                    span."vibe-model-select__option-hint" { (hint) }
                                    @if *key == app.model { (icon(icons::CHECK, 14)) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn thinking(app: &App, size: &str) -> Html {
    html! {
        @if !app.build.thinking.is_empty() {
            div.(["vibe-think ", size].concat()) data-key="think" data-stick aria-live="polite" { div { (app.build.thinking) } }
        }
    }
}

/// `VibeProgress`: the title, the packages and the files filling in.
fn progress(app: &App, size: &str) -> Html {
    let build = &app.build;
    html! {
        div.(["vibe-progress ", size].concat()) data-key="progress" {
            div."vibe-progress__head" {
                span."vibe-progress__label" { (if build.files.is_empty() { "Planning the build" } else { "Writing code" }) }
                @if !build.title.is_empty() { span."vibe-progress__title" { (build.title) } }
            }
            @if !build.deps.is_empty() {
                div."vibe-progress__deps" { @for dep in &build.deps { span."vibe-progress__dep" { (dep) } } }
            }
            @if !build.files.is_empty() {
                div."vibe-progress__files" data-stick {
                    div {
                        @for file in &build.files {
                            div.(if file.done { "vibe-progress__file is-done" } else { "vibe-progress__file is-writing" }) data-key=(file.name) {
                                span."vibe-progress__file-icon" aria-hidden="true" {
                                    @if file.done { (icon(icons::CHECK, 13)) } @else { span."inline-block animate-spin" { (icon(icons::LOADER_CIRCLE, 13)) } }
                                }
                                (icon(icons::FILE_CODE_CORNER, 13))
                                span."vibe-progress__file-name" { (file.name) }
                                @if !file.size.is_empty() { span."vibe-progress__file-size" { (file.size) } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// `LiveBuildPanel`: progress, and the code as it streams.
fn live(app: &App, class: &str) -> Html {
    let t = use_t("pages");
    let build = &app.build;
    let tab = |code: bool, label: &str| {
        html! {
            button.(if app.code_tab == code { "rounded-site bg-site-surface px-3 py-1 text-sm font-medium text-site-text underline" } else { "rounded-site px-3 py-1 text-sm text-site-text-muted" })
                type="button" role="tab" aria-selected=(app.code_tab == code) tabindex=(if app.code_tab == code { "0" } else { "-1" })
                data-do=(act(&Msg::Tab(code))) { (label) }
        }
    };
    html! {
        div.(["vibe-build ", class].concat()) data-key="build" {
            div."flex gap-1" role="tablist" aria-label=(t.s("live-tabs-label", "Build details")) {
                (tab(false, t.s("live-tab-progress", "Progress")))
                (tab(true, t.s("live-tab-code", "Code")))
            }
            div."vibe-build__pane" role="tabpanel" {
                @if !app.code_tab {
                    @if build.started { (progress(app, "vibe-progress--sm")) } @else { (thinking(app, "vibe-think--sm")) }
                } @else if build.files.is_empty() {
                    p."vibe-build__empty" { (t.s("live-no-files", "No files yet.")) }
                } @else {
                    div."vibe-build__files" {
                        @for file in &build.files {
                            button."vibe-build__file" type="button" data-key=(file.name) aria-pressed=(file.name == build.selected)
                                data-do=(act(&Msg::File(file.name.clone()))) { (file.name) }
                        }
                    }
                    div."vibe-build__code" data-key=(build.selected) data-stick { pre { code { (build.source) } } }
                }
            }
        }
    }
}

fn panel(app: &App, edit: bool, t: T) -> Html {
    let send = t.s("apply-customization", "Apply customization");
    html! {
        div.(if app.panel {
                "vibe-panel-dock fixed inset-x-0 bottom-0 z-40 transition-transform duration-site-slow ease-out translate-y-0"
            } else {
                "vibe-panel-dock fixed inset-x-0 bottom-0 z-40 transition-transform duration-site-slow ease-out pointer-events-none translate-y-full"
            }) data-key="panel" inert[!app.panel] {
            div."vibe-panel mx-auto" {
                div."mb-2 flex items-center justify-between gap-3" {
                    p."vibe-panel__title" {
                        (if edit { t.s("customize-this-page", "Customize this page") } else { t.s("remix-this-page", "Remix this page") })
                    }
                    div."flex items-center gap-2" { (models(app)) (close(t.s("close", "Close"), &Msg::Panel)) }
                }
                @if app.busy { (live(app, "mb-3")) }
                @if let Some(picked) = &app.picked {
                    div."vibe-panel__hint mb-2 flex items-center gap-2" data-key="picked" {
                        span."min-w-0 flex-1 truncate" {
                            @if picked.text.is_empty() { (t.with("editing-element", "Editing: {{tag}}", &[("tag", &picked.tag)])) }
                            @else { (t.with("editing-element-text", "Editing: {{tag}} '{{text}}'", &[("tag", &picked.tag), ("text", &picked.text)])) }
                        }
                        (close(t.s("remove-selection", "Remove selection"), &Msg::Unselect))
                    }
                }
                div."flex items-end gap-2" data-key="ask" {
                    textarea."min-h-11 flex-1 rounded-site border border-site-border bg-site-surface px-3 py-2 text-sm text-site-text" id="vibe-prompt" rows="2"
                        aria-label=(t.s("field-prompt", "Describe the change")) placeholder=(t.s("customize-placeholder", "Make it darker, add a pricing section, more neon…"))
                        data-input=(act(&Msg::Prompt("$value".into()))) data-keys="Enter" data-onkey=(act(&Msg::Submit)) data-value=(app.prompt) disabled[app.busy] { (app.prompt) }
                    button."vibe-panel__submit" type="button" data-do=(act(&Msg::Submit)) disabled[app.busy || app.prompt.trim().is_empty()] aria-label=(send) {
                        @if app.busy { span."inline-block animate-spin" { (icon(icons::LOADER_CIRCLE, 18)) } } @else { (icon(icons::CORNER_DOWN_LEFT, 18)) }
                    }
                }
                @if app.busy { p."vibe-panel__hint mt-2" data-key="busy" role="status" { (t.s("reimagining", "Reimagining your page…")) } }
                @if !app.error.is_empty() { p."vibe-panel__error mt-2" data-key="error" role="alert" { (app.error) } }
            }
        }
    }
}

/// A post with the vibe attached, pinned to the version on screen.
fn post(app: &App, content: &str, t: T) -> Html {
    let label = t.s("post-vibe", "Post to the feed");
    html! {
        div."fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4" data-key="post-dialog" {
            div."surface-overlay w-[min(480px,100%)] p-4" role="dialog" aria-modal="true" aria-label=(label) {
                div."mb-2 flex items-center justify-between gap-3" {
                    p."vibe-panel__title" { (label) }
                    (close(t.s("close", "Close"), &Msg::Unpost))
                }
                textarea."w-full rounded-site border border-site-border bg-site-surface p-3 text-sm text-site-text" rows="4" aria-label=(label)
                    data-input=(act(&Msg::PostText("$value".into()))) data-value=(content) { (content) }
                p."vibe-panel__error mt-1" role="alert" { (app.note) }
                button."mt-2 inline-flex h-11 w-full items-center justify-center rounded-site bg-site-accent text-sm font-medium text-site-accent-fg disabled:opacity-50"
                    type="button" data-do=(act(&Msg::Publish)) disabled[app.posting] { (label) }
            }
        }
    }
}

fn new_page(app: &App, t: T) -> Html {
    if let Some(why) = &app.failed {
        return message(t.s("couldnt-create-that-vibe", "Couldn't create that vibe"), Some(why), back(t));
    }
    let build = &app.build;
    if let Some(preview) = &app.preview {
        let status = if !build.writing.is_empty() {
            t.count(
                "live-status-writing",
                "Writing {{file}} · {{done}} of {{total}} file",
                "Writing {{file}} · {{done}} of {{total}} files",
                preview.total.into(),
            )
            .replace("{{file}}", &build.writing)
            .replace("{{done}}", &preview.done.to_string())
            .replace("{{total}}", &preview.total.to_string())
        } else if build.started {
            t.s("live-status-finishing", "Finishing up").into()
        } else {
            t.s("thinking-it-through", "Thinking it through.").into()
        };
        let label = if app.sheet {
            t.s("live-sheet-collapse", "Hide build details")
        } else {
            t.s("live-sheet-expand", "Show build details")
        };
        // Both places are written and the sheet shows one: under 900px the sheet, over it the side.
        return html! {
            div."vibe-live" {
                div."vibe-live__stage" {
                    (frames(t.s("vibe-frame-title", "Vibe page")))
                    div."vibe-live__sheet min-[900px]:hidden" data-key="sheet" {
                        button."vibe-live__sheet-bar" type="button" aria-expanded=(app.sheet) aria-label=(label) data-do=(act(&Msg::Sheet)) {
                            span."flex-1 truncate" aria-hidden="true" { (status) }
                            (icon(if app.sheet { icons::CHEVRON_DOWN } else { icons::CHEVRON_UP }, 16))
                        }
                        p."sr-only" aria-live="polite" { (status) }
                        @if app.sheet { div."vibe-live__sheet-body" data-key="body" { (live(app, "")) } }
                    }
                }
                aside."vibe-live__side max-[899px]:hidden" { (live(app, "")) }
            }
        };
    }
    let line = if build.started {
        t.s("writing-the-code", "Writing the code.")
    } else if build.thinking.is_empty() {
        t.s("warming-up-the-model", "Warming up the model.")
    } else {
        t.s("thinking-it-through", "Thinking it through.")
    };
    let more = if build.started { progress(app, "") } else { thinking(app, "vibe-think--lg") };
    waiting(t.s("creating-your-vibe", "Creating your vibe…"), &[line], more)
}
