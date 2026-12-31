//! /admin/reading (`AdminReadingPage.tsx`, `AdminGlossary.tsx`, `AdminStories.tsx`): the lore glossary as a printed
//! one, with the next term set at its head, and the news stories as running orders. Which term is being edited, what is
//! searched and whose suggestions are shown all stand in the address.

use leptos::prelude::*;
use serde::Deserialize;

use super::desk::{self, Act, Frame};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
struct Terms {
    terms: Vec<Term>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Term {
    id: String,
    term: String,
    aliases: Vec<String>,
    definition: String,
    link_url: Option<String>,
}

#[derive(Deserialize)]
struct Stories {
    stories: Vec<Story>,
}

#[derive(Deserialize)]
struct Story {
    id: String,
    slug: String,
    title: String,
    summary: String,
    articles: Vec<Article>,
}

#[derive(Deserialize)]
struct Article {
    slug: String,
    title: String,
    #[serde(default)]
    date: String,
}

#[derive(Deserialize)]
struct Found {
    articles: Vec<Article>,
}

#[derive(Deserialize)]
struct Suggested {
    suggestions: Vec<Suggestion>,
}

#[derive(Deserialize)]
struct Suggestion {
    slug: String,
    title: String,
    reason: String,
    #[serde(default)]
    overlap: Vec<String>,
}

fn stories_tab(address: &Address) -> bool {
    address.query("tab") == Some("stories")
}

fn asked(address: &Address, name: &str) -> Option<String> {
    address.query(name).map(|v| v.chars().take(100).collect::<String>()).filter(|v| !v.is_empty())
}

/// The list, then what one story has asked for: a title search, or suggestions.
pub(crate) fn member_asks(address: &Address) -> Vec<String> {
    if !stories_tab(address) {
        return desk::asks(["/api/admin/reading/glossary".to_owned()]);
    }
    let mut of = vec!["/api/admin/reading/stories".to_owned()];
    if let Some(q) = asked(address, "q").filter(|q| q.trim().chars().count() >= 2) {
        of.push(href("/api/admin/reading/stories", &[("q", Some(q.trim()))]));
    } else if let Some(id) = asked(address, "suggest") {
        of.push(["/api/admin/reading/stories/", &segment(&id), "/suggest"].concat());
    }
    desk::asks(of)
}

pub(crate) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-reading");
    let stories = stories_tab(address);
    let tabs = desk::tabs(
        t.s("admin-reading-tabs", "Reading tools sections"),
        "/admin/reading",
        "tab",
        if stories { "stories" } else { "glossary" },
        vec![
            ("glossary", t.s("admin-tab-glossary", "Glossary").to_owned(), None),
            ("stories", t.s("admin-tab-stories", "News stories").to_owned(), None),
        ],
    );
    let body = if stories { story_list(address, answers) } else { glossary(address, answers) };
    let frame = Frame::of("/admin/reading").title(t.s("admin-reading", "Reading tools"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn glossary(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-reading");
    let Some(of) = answers.found::<Terms>(1) else { return desk::trouble() };
    let editing = address.query("edit").and_then(|id| of.terms.iter().find(|term| term.id == id));
    let back = localized("/admin/reading");
    let (method, to, heading) = match editing {
        Some(term) => {
            ("PATCH", ["/api/admin/reading/glossary/", &segment(&term.id)].concat(), t.s("glossary-edit", "Edit term"))
        }
        None => ("POST", "/api/admin/reading/glossary".to_owned(), t.s("glossary-add", "Add a term")),
    };
    let value = |pick: fn(&Term) -> String| editing.map(pick).unwrap_or_default();
    let definition = value(|x| x.definition.clone());
    let then = editing.is_some().then(|| ["go:", &back].concat());
    let cancel = editing
        .is_some()
        .then(|| view! { <a class="dk-btn dk-btn--quiet" href=back.clone()>{t.s("cancel", "Cancel")}</a> });
    let form = view! {
        <form class="dk-form" data-send=method data-to=to data-then=then data-said=t.s("glossary-saved", "Glossary term saved.")>
            <h2>{heading}</h2>
            <div class="dk-form__row">
                <label class="dk-field">
                    <span>{t.s("glossary-term-label", "Term")}</span>
                    <input class="pb-title" name="term" required minlength="2" maxlength="80" dir="auto" value=value(|x| x.term.clone()) />
                </label>
                <label class="dk-field">
                    <span>{t.s("glossary-aliases-label", "Aliases (comma separated)")}</span>
                    <input name="aliases" data-as="csv" data-empty="" dir="auto" value=value(|x| x.aliases.join(", ")) />
                </label>
            </div>
            <label class="dk-field">
                <span>{t.s("glossary-definition-label", "Short definition")}</span>
                <textarea name="definition" required maxlength="600" rows="3" dir="auto" prop:value=definition.clone()>{definition.clone()}</textarea>
            </label>
            <label class="dk-field">
                <span>{t.s("glossary-link-label", "Link (optional, https:// or a site path)")}</span>
                <input name="linkUrl" maxlength="300" data-null="" value=value(|x| x.link_url.clone().unwrap_or_default()) />
            </label>
            <span class="dk-rows__do">
                <button type="submit" class="dk-btn dk-btn--primary">{t.s("save", "Save")}</button>
                {cancel}
            </span>
        </form>
    };
    let list = if of.terms.is_empty() {
        view! {
            <div class="pb-blank">
                <p class="pb-shout">{t.s("glossary-empty", "No glossary terms yet")}</p>
                <p class="dk-note">{t.s("glossary-empty-hint", "Add a term and its first mention in any news, blog or library text will link to it.")}</p>
            </div>
        }
        .into_any()
    } else {
        let rows = of
            .terms
            .into_iter()
            .map(|term| {
                let edit = localized(&href("/admin/reading", &[("edit", Some(&term.id))]));
                let delete = Act::new(
                    t.s("glossary-delete", "Delete term"),
                    "DELETE",
                    ["/api/admin/reading/glossary/", &segment(&term.id)].concat(),
                )
                .ask(
                    t.s("glossary-delete-title", "Delete this term?"),
                    t.with("glossary-delete-desc", "“{{term}}” will stop linking everywhere.", &[("term", &term.term)]),
                )
                .danger()
                .done("")
                .view();
                let aliases = (!term.aliases.is_empty())
                    .then(|| view! { <p class="dk-note" dir="auto">{term.aliases.join(", ")}</p> });
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <p class="pb-head" dir="auto">{term.term}</p>
                            {aliases}
                            <p dir="auto">{term.definition}</p>
                        </div>
                        <span class="dk-rows__do">
                            <a class="dk-btn" href=edit>{t.s("glossary-edit", "Edit term")}</a>
                            {delete}
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    view! { {form} {list} }.into_any()
}

fn link_act(label: &'static str, story: &str, slug: &str, off: bool) -> AnyView {
    Act::post(label, ["/api/admin/reading/stories/", &segment(story), "/articles"].concat())
        .body(serde_json::json!({ "slug": slug }))
        .off(off)
        .done("")
        .view()
}

fn story_list(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-reading");
    let Some(of) = answers.found::<Stories>(1) else { return desk::trouble() };
    let form = view! {
        <form class="dk-form" data-send="POST" data-to="/api/admin/reading/stories" data-said="">
            <h2>{t.s("story-new", "New story")}</h2>
            <label class="dk-field">
                <span>{t.s("story-title-label", "Title")}</span>
                <input class="pb-title" name="title" required minlength="2" maxlength="160" dir="auto" />
            </label>
            <label class="dk-field">
                <span>{t.s("story-summary-label", "Summary (optional)")}</span>
                <input name="summary" data-empty="" maxlength="600" dir="auto" />
            </label>
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("story-create", "Create story")}</button>
        </form>
    };
    if of.stories.is_empty() {
        let blank = view! {
            <div class="pb-blank">
                <p class="pb-shout">{t.s("stories-empty", "No stories yet")}</p>
                <p class="dk-note">{t.s("stories-empty-hint", "Create one, then link the related news articles to it.")}</p>
            </div>
        };
        return view! { {form} {blank} }.into_any();
    }
    let searched = asked(address, "story");
    let query = asked(address, "q").unwrap_or_default();
    let suggesting = asked(address, "suggest");
    let cards = of
        .stories
        .into_iter()
        .map(|story| {
            let api = ["/api/admin/reading/stories/", &segment(&story.id)].concat();
            let delete = Act::new(t.s("story-delete", "Delete story"), "DELETE", api.clone())
                .ask(
                    t.s("story-delete-title", "Delete this story?"),
                    t.with(
                        "story-delete-desc",
                        "“{{title}}” and its timeline page will be removed. The articles stay.",
                        &[("title", &story.title)],
                    ),
                )
                .danger()
                .done("")
                .view();
            let linked: Vec<&str> = story.articles.iter().map(|a| a.slug.as_str()).collect();
            let found = (searched.as_deref() == Some(&story.id) && query.trim().chars().count() >= 2)
                .then(|| answers.found::<Found>(2))
                .flatten()
                .map(|found| {
                    let rows = found
                        .articles
                        .into_iter()
                        .map(|a| {
                            let added = linked.contains(&a.slug.as_str());
                            let label = if added { t.s("story-added", "Added") } else { t.s("story-add", "Add") };
                            view! { <li><div class="dk-rows__what"><p dir="auto">{a.title}</p></div>{link_act(label, &story.id, &a.slug, added)}</li> }
                        })
                        .collect_view();
                    view! { <ul class="dk-rows">{rows}</ul> }
                });
            let open = suggesting.as_deref() == Some(&story.id) && query.is_empty();
            let suggestions = open.then(|| match answers.found::<Suggested>(2) {
                None => desk::trouble(),
                Some(of) if of.suggestions.is_empty() => {
                    let said = if story.articles.is_empty() {
                        t.s("story-suggest-needs-article", "Link at least one article first; suggestions are based on its tags.")
                    } else {
                        t.s("story-suggest-none", "No related unlinked articles found.")
                    };
                    view! { <p class="dk-note">{said}</p> }.into_any()
                }
                Some(of) => {
                    let rows = of
                        .suggestions
                        .into_iter()
                        .map(|s| {
                            let why = if s.reason == "tags" {
                                t.with("suggest-tags", "Shared tags: {{tags}}", &[("tags", &s.overlap.join(", "))]).into_owned()
                            } else {
                                t.s("suggest-similar", "Similar content").to_owned()
                            };
                            view! {
                                <li>
                                    <div class="dk-rows__what"><p dir="auto">{s.title}</p><p class="dk-note">{why}</p></div>
                                    {link_act(t.s("story-add", "Add"), &story.id, &s.slug, false)}
                                </li>
                            }
                        })
                        .collect_view();
                    view! { <ul class="dk-rows">{rows}</ul> }.into_any()
                }
            });
            let articles = if story.articles.is_empty() {
                view! { <p class="dk-note">{t.s("story-no-articles", "No articles linked yet.")}</p> }.into_any()
            } else {
                let rows = story
                    .articles
                    .iter()
                    .map(|a| {
                        let said = t.with("story-unlink", "Remove {{title}} from the story", &[("title", &a.title)]).into_owned();
                        let unlink = Act::new(said.clone(), "DELETE", [&api, "/articles?slug=", &segment(&a.slug)].concat())
                            .done("")
                            .view();

                        view! {
                            <li>
                                <time class="pb-day" datetime=a.date.clone()>{a.date.clone()}</time>
                                <div class="dk-rows__what"><p dir="auto">{a.title.clone()}</p></div>
                                <span class="pb-named" title=said>{unlink}</span>
                            </li>
                        }
                    })
                    .collect_view();
                view! { <ol class="dk-rows">{rows}</ol> }.into_any()
            };
            let find_id = ["st-q-", &story.id].concat();
            let value = if searched.as_deref() == Some(&story.id) { query.clone() } else { String::new() };
            let suggest_to = localized(&href("/admin/reading", &[("tab", Some("stories")), ("suggest", (!open).then_some(story.id.as_str()))]));
            view! {
                <section class="pb-story" aria-label=story.title.clone()>
                    <header class="dk-head">
                        <div>
                            <h2 dir="auto">{story.title.clone()}</h2>
                            {(!story.summary.is_empty()).then(|| view! { <p class="dk-note" dir="auto">{story.summary.clone()}</p> })}
                            <a href=localized(&["/news/stories/", &segment(&story.slug)].concat())>{t.s("story-view", "View timeline")}</a>
                        </div>
                        <div class="dk-actions">{delete}</div>
                    </header>
                    {articles}
                    <form class="dk-filters" method="get" action=localized("/admin/reading") role="search">
                        <input type="hidden" name="tab" value="stories" />
                        <input type="hidden" name="story" value=story.id.clone() />
                        <label class="dk-field" for=find_id.clone()>
                            <span>{t.s("story-find", "Find an article to add")}</span>
                            <input id=find_id.clone() type="search" name="q" minlength="2" maxlength="100" value=value placeholder=t.s("story-find-ph", "Search news titles…") />
                        </label>
                        <button type="submit" class="dk-btn">{use_t("admin").s("desk-apply", "Show")}</button>
                    </form>
                    {found}
                    <a class="dk-btn dk-btn--quiet pb-suggest" href=suggest_to aria-expanded=if open { "true" } else { "false" }>
                        {t.s("story-suggest", "Suggest related articles")}
                    </a>
                    {suggestions}
                </section>
            }
        })
        .collect_view();
    view! { {form} {cards} }.into_any()
}
