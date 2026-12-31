//! What a post of some kind carries besides its words, as it is first drawn. `browser/post_kinds.rs` fills it in.

use leptos::prelude::*;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::{Size, Variant};
use crate::viewer::use_user;

const VOTE: &str = "min-h-9 pointer-coarse:min-h-11 flex-1 rounded-site-sm border border-site-border px-3 py-1.5 text-sm font-semibold text-site-text transition-colors disabled:opacity-50 ";

/// `TakeMeter`, before anything is known of the votes.
pub fn take() -> AnyView {
    let t = use_t("f-feed-plus");
    let button = |vote: &'static str, hover: &'static str, words: &'static str| {
        view! {
            <button type="button" data-vote=vote class=[VOTE, hover].concat()>
                {words}
            </button>
        }
    };
    view! {
        <div data-kind="take" class="mt-2 min-h-28 py-3" role="group" aria-label=t.s("take-label", "Take meter")>
            <div class="mb-2 flex items-center gap-2 site-section-label">
                {icon(Icon::Scale, "h-3.5 w-3.5")}
                {t.s("take-heading", "Take")}
            </div>
            <div>
                <div class="flex gap-2">
                    {button(
                        "agree",
                        "hover:border-site-success hover:bg-site-success/10 hover:text-site-success",
                        t.s("take-agree", "Agree"),
                    )}
                    {button(
                        "disagree",
                        "hover:border-site-danger hover:bg-site-danger/10 hover:text-site-danger",
                        t.s("take-disagree", "Disagree"),
                    )}
                </div>
                <p class="mt-2 text-xs text-site-text-muted">
                    {t.s("take-hidden-hint", "Vote to see how everyone else voted.")}
                </p>
            </div>
        </div>
    }
    .into_any()
}

/// `RunnableEmbed` before Run: nothing is fetched until it is pressed (`browser/post_extras.rs`).
pub fn embed() -> AnyView {
    let t = use_t("f-creative");
    view! {
        <div data-extra="embed" class="mt-3 rounded-site">
            <div class="flex items-center justify-between gap-2 px-3 py-2">
                <span class="text-xs font-medium text-site-text-muted">{t.s("run-label", "Code snippet")}</span>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="ghost"
                    data-size="sm"
                    class=Variant::Ghost.class(Size::Sm)
                    data-embed-run
                    data-say-run=t.s("run-button", "Run")
                    data-say-loading=t.s("run-loading", "Loading…")
                    data-say-stop=t.s("run-stop", "Stop")
                    data-say-failed=t.s("run-failed", "Could not load the snippet.")
                    data-say-frame=t.s("run-frame", "Code snippet output")
                >
                    {icon(Icon::Play, "")}
                    <span>{t.s("run-button", "Run")}</span>
                </button>
            </div>
        </div>
    }
    .into_any()
}

/// `VibeEmbedPlaceholder`: the card's room until it nears the screen and its vibe is asked for.
pub fn vibe() -> AnyView {
    let t = use_t("c-rmhvibe");
    view! {
        <div
            data-extra="vibe"
            role="status"
            aria-label=t.s("vibe-embed-loading", "Loading the vibe")
            class="mt-3 flex flex-col gap-2"
        >
            <div aria-hidden="true" class="aspect-[16/10] w-full rounded-site border border-site-border bg-site-bg-subtle"></div>
            <div aria-hidden="true" class="h-11"></div>
        </div>
    }
    .into_any()
}

/// A trade card's place. A card this reader may not see leaves nothing.
pub fn trade() -> AnyView {
    view! { <div data-extra="trade"></div> }.into_any()
}

/// `PostPlusBadges`: the room for "Part k of N" and "Deletes in 3h".
pub fn plus(series: bool, expires: Option<&str>) -> AnyView {
    view! {
        <div class="flex flex-wrap items-center gap-2 mt-2">
            {series.then(|| view! { <div data-kind="series" class="h-6 w-40" aria-hidden="true"></div> })}
            {expires
                .map(|at| {
                    view! { <div data-kind="expiry" data-at=at.to_owned() class="h-6 w-28" aria-hidden="true"></div> }
                })}
        </div>
    }
    .into_any()
}

const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

/// `ContextNotes` before its notes are in: a member's own note can already be written.
pub fn notes() -> AnyView {
    let t = use_t("f-canvas");
    let label = t.s("notes-label", "Context notes");
    let form = use_user().is_some().then(|| {
        let draft = t.s("note-draft", "Propose a context note");
        view! {
            <form class="space-y-2">
                <textarea
                    data-slot="textarea"
                    dir="auto"
                    class=TEXTAREA
                    maxlength="500"
                    rows="3"
                    aria-label=draft
                    placeholder=draft
                ></textarea>
                <button
                    data-slot="button"
                    data-variant="default"
                    data-size="sm"
                    class=Variant::Default.class(Size::Sm)
                    disabled=true
                    type="submit"
                >
                    <span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]">
                        <span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]">
                            {t.s("note-propose", "Propose note")}
                        </span>
                        <span
                            class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit] invisible"
                            aria-hidden="true"
                        >
                            {icon(Icon::LoaderCircle, "")}
                        </span>
                    </span>
                </button>
            </form>
        }
    });
    view! {
        <section data-kind="notes" aria-label=label class="mt-2 min-h-16 space-y-3 py-4">
            <h3 class="flex items-center gap-2 text-sm font-semibold text-site-text">
                {icon(Icon::StickyNote, "size-4")}
                {label}
            </h3>
            {form}
        </section>
    }
    .into_any()
}
