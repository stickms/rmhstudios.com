//! /museum: the site's eras, newest first (`components/delight/MuseumPage.tsx`). React fetches them in the browser;
//! here they are in the page.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::layout::PageLayout;
use crate::ui::EmptyState;

#[derive(Deserialize)]
struct Museum {
    eras: Vec<Era>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Era {
    era_date: String,
    title: String,
    body: String,
    image_url: Option<String>,
}

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/museum".to_owned()]
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Museum { eras } = answers.found(0)?;
    let t = use_t("f-delight");
    let list = if eras.is_empty() {
        view! { <EmptyState title=t.s("museum-empty", "The museum is still being curated") /> }.into_any()
    } else {
        let eras = eras
            .into_iter()
            .map(|era| {
                let when = Moment::read(&[&era.era_date, "T00:00:00Z"].concat()).map(|at| at.day(Day::Month));
                let shot = t.with("museum-shot", "Screenshot: {{title}}", &[("title", &era.title)]).into_owned();
                view! {
                    <li class="rule-row space-y-3 py-3">
                        <time class="site-section-label" datetime=era.era_date>
                            {when}
                        </time>
                        <h2 class="text-lg font-semibold text-site-text">{era.title}</h2>
                        {era
                            .image_url
                            .filter(|url| !url.is_empty())
                            .map(|url| view! { <img src=url alt=shot loading="lazy" decoding="async" class="w-full rounded-site" style="aspect-ratio:auto 16/9" /> })}
                        <p class="whitespace-pre-line text-sm leading-relaxed text-site-text-muted">{era.body}</p>
                    </li>
                }
            })
            .collect_view();
        view! { <ol class="max-w-2xl border-s border-site-border ps-4">{eras}</ol> }.into_any()
    };
    drawn(view! {
        <PageLayout title=t.s("museum-title", "Site museum")>
            <div class="pt-4 pb-12">{list}</div>
        </PageLayout>
    })
}
