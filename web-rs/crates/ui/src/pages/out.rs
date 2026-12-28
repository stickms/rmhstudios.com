//! /out, the stop before a link to a domain that is denied or new here (`components/safety/OutPage.tsx`).
//! `browser/out.rs` asks how risky it is and takes "Go back".

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::Address;
use crate::calc::link_risk::normalize_host;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::PageLayout;
use crate::ui::{Size, Variant};

const MOST: usize = 2048;

fn host_of(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| normalize_host(url.host_str()?))?
}

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    let url = address.query("url").unwrap_or_default();
    let url = url.char_indices().nth(MOST).map_or(url, |(end, _)| &url[..end]).to_owned();
    let t = use_t("f-safety");
    let title = t.s("out-title", "Leaving RMH Studios");
    let body = match host_of(&url) {
        None => view! { <p class="text-site-text-muted">{t.s("out-invalid", "That is not a web link we can open.")}</p> }
            .into_any(),
        Some(host) => view! {
            <div class="flex flex-col gap-4 py-5">
                <div class="flex items-center gap-2 text-site-text">
                    {icon(Icon::ShieldAlert, "h-5 w-5 shrink-0 text-site-accent")}
                    <h2 class="text-lg font-semibold">
                        {t.s("out-new", "You are about to visit a site that is new here")}
                    </h2>
                </div>
                <p class="text-sm text-site-text-muted">
                    {t
                        .with(
                            "out-new-body",
                            "{{host}} has only recently started appearing on RMH Studios, so we have not seen much of it yet.",
                            &[("host", &host)],
                        )}
                </p>
                <div>
                    <p class="mb-2 text-xs font-semibold text-site-text-muted">
                        {t.s("out-destination", "Full destination")}
                    </p>
                    <p class="surface-field break-all rounded-site p-4 font-mono text-sm text-site-text">
                        {url.clone()}
                    </p>
                </div>
                <div class="flex flex-wrap justify-end gap-2">
                    <button
                        data-slot="button"
                        data-variant="ghost"
                        data-size="default"
                        class=Variant::Ghost.class(Size::Default)
                    >
                        <span data-slot="button-label" class="contents">
                            {t.s("out-back", "Go back")}
                        </span>
                    </button>
                    <a
                        href=url
                        rel="noopener noreferrer nofollow"
                        data-slot="button"
                        data-variant="default"
                        data-size="default"
                        class=Variant::Default.class(Size::Default)
                    >
                        {t.s("out-continue", "Continue to site")}
                        {icon(Icon::ExternalLink, "")}
                    </a>
                </div>
            </div>
        }
        .into_any(),
    };
    let page = drawn(view! {
        <PageLayout title=title back_to="/">
            <div class="mx-auto flex max-w-2xl flex-col gap-4 pt-2 pb-12">{body}</div>
        </PageLayout>
    })?;
    Some(
        page.with_head(Head {
            title: "Leaving RMH Studios | RMH Studios".to_owned(),
            // React's `noindexHead` names no canonical address, and leaves the site's own description.
            description:
                "A social-first home for original games, creative tools, music, learning, and the people making them."
                    .to_owned(),
            path: "/out".to_owned(),
            hidden: true,
            no_canonical: true,
            ..Head::default()
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::host_of;

    #[test]
    fn only_a_web_link_has_a_host() {
        assert_eq!(host_of("https://WWW.Example.org/a?b").as_deref(), Some("example.org"));
        assert_eq!(host_of("http://[::1]:8080/").as_deref(), Some("[::1]"));
        for bad in ["javascript:alert(1)", "ftp://a.com", "example.org", "", "https://localhost"] {
            assert_eq!(host_of(bad), None, "{bad}");
        }
    }
}
