//! /developer for a signed-out reader (`app/routes/_site/developer/index.tsx`). A member's page has their keys, which
//! React still draws.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::PageLayout;
use crate::link::Link;
use crate::ui::{EmptyState, Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Data {
    docs: String,
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    if use_user().is_some() {
        return None;
    }
    let Data { docs } = answers.found(0)?;
    let t = use_t("site");
    let ghost = Variant::Ghost.class(Size::Sm);
    let button = |href: String, new_tab: bool, content: AnyView| {
        view! {
            <a
                data-slot="button"
                data-variant="ghost"
                data-size="sm"
                class=ghost
                href=href
                target=new_tab.then_some("_blank")
                rel=new_tab.then_some("noreferrer")
            >
                {content}
            </a>
        }
    };
    let word = |glyph: Icon, word: &'static str| view! { {icon(glyph, "")} " " {word} }.into_any();
    let actions = view! {
        <div class="flex flex-wrap items-center gap-x-4 gap-y-2 min-[480px]:gap-x-6">
            {button("/developer/webhooks".to_owned(), false, word(Icon::Webhook, t.s("developer-webhooks", "Webhooks")))}
            {button(
                "/developer/explorer".to_owned(),
                false,
                word(Icon::FlaskConical, t.s("developer-explorer", "API explorer")),
            )}
            {button("/tools".to_owned(), false, word(Icon::Wrench, t.s("developer-toolbox", "Toolbox")))}
            {button(
                "/api/v1/openapi.json".to_owned(),
                false,
                word(Icon::Terminal, t.s("developer-openapi", "OpenAPI spec")),
            )}
            {button(
                docs,
                true,
                view! {
                    {word(Icon::BookOpen, t.s("developer-docs", "Docs"))}
                    {icon(Icon::ExternalLink, "")}
                    <span class="sr-only">{t.s("developer-opens-new-tab", "(opens in a new tab)")}</span>
                }
                    .into_any(),
            )}
        </div>
    };
    let ai = use_t("f-dev-ai");
    drawn(view! {
        <PageLayout title=t.s("developer-title", "Developer API") header_right=actions.into_any()>
            <div class="space-y-[var(--site-section-gap)] pt-4 pb-12">
                <p class="max-w-prose text-sm leading-relaxed text-site-text-muted">
                    {t.s("developer-plan", "The REST API is available to Pro subscribers and above.")}
                </p>
                <Link to="/developer/ai-practices" class="row-hover group flex items-start gap-3 py-5">
                    {icon(Icon::Sparkles, "mt-0.5 size-5 shrink-0 text-site-accent")}
                    <span>
                        <span class="block font-semibold text-site-text transition-colors group-hover:text-site-accent">
                            {ai.s("link-title", "Coding with AI")}
                        </span>
                        <span class="mt-1 block text-sm text-site-text-muted">
                            {ai
                                .s(
                                    "link-description",
                                    "How we use AI coding tools on this codebase: the working loop, repo rules, the commit gate, CI/CD and reviewing AI-written code.",
                                )}
                        </span>
                    </span>
                </Link>
                <EmptyState title=t.s("developer-sign-in", "Sign in to manage developer keys")>
                    <a href="/login?callbackURL=%2Fdeveloper">
                        <button
                            data-slot="button"
                            data-variant="default"
                            data-size="default"
                            class=Variant::Default.class(Size::Default)
                        >
                            <span data-slot="button-label" class="contents">
                                {use_t("common").s("sign-in", "Sign in")}
                            </span>
                        </button>
                    </a>
                </EmptyState>
            </div>
        </PageLayout>
    })
}
