//! The microsite's own not-found page (`site/StatusPage.tsx`): a spoiled ballot, with the address on the write-in line.

use leptos::prelude::*;

use super::chrome;
use crate::i18n::use_t;

/// An answer oval filled whole (`Oval` in `BallotOval.tsx`).
fn oval(id: &'static str) -> impl IntoView {
    let clip = format!("url(#{id})");
    view! {
        <svg class="bo-oval" viewBox="0 0 56 30" width="56" height="30" aria-hidden="true" focusable="false">
            <defs>
                <clipPath id=id>
                    <ellipse cx="32" cy="15" rx="22" ry="13" />
                </clipPath>
            </defs>
            <g clip-path=clip>
                <rect class="bo-oval__fill" x="8" y="0" width="48" height="30" style="transform:scaleY(1)" />
            </g>
            <ellipse class="bo-oval__ring" cx="32" cy="15" rx="22" ry="13" />
            <line class="bo-oval__tick" x1="0" x2="7" y1="15" y2="15" />
        </svg>
    }
}

pub fn body(path: &str, carried: Option<&str>) -> impl IntoView + use<> {
    let t = use_t("c-elections");
    let rest = path.strip_prefix("/elections").unwrap_or(path);
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let slug = if rest.chars().count() > 48 {
        format!("{}…", rest.chars().take(47).collect::<String>())
    } else {
        rest.into()
    };
    let ways = std::iter::once(None)
        .chain(chrome::SECTIONS.into_iter().map(Some))
        .map(|section| {
            let name = chrome::label(t, section.unwrap_or("overview"));
            view! { <li>{chrome::link(carried, section, "", "", name)}</li> }
        })
        .collect_view();
    view! {
        <section class="st" data-page="status" aria-labelledby="st-h">
            <div class="st-sheet">
                <p class="st-run">{t.s("site.nf.eyebrow", "Error 404 · Ballot spoiled")}</p>
                <h1 id="st-h">
                    <span class="st-code" aria-hidden="true">"404"</span>
                    {t.s("site.nf.title", "No such precinct.")}
                </h1>
                <div class="st-contest">
                    <p class="st-q" aria-hidden="true">{t.s("site.nf.q", "Shall this address be counted?")}</p>
                    <ul class="st-ovals" aria-hidden="true">
                        <li>
                            {oval("bo-yes")}
                            <b>{t.s("site.fx.read.yes.front", "Yes")}</b>
                        </li>
                        <li>
                            {oval("bo-no")}
                            <b>{t.s("measures.no", "No")}</b>
                        </li>
                    </ul>
                    <span class="st-stamp" aria-hidden="true">{t.s("site.nf.stamp", "Spoiled")}</span>
                </div>
                <p class="st-writein">
                    <span>{t.s("site.nf.writein", "Write-in")}</span>
                    <code>"/" {slug}</code>
                </p>
                <p class="st-body">
                    {t.s(
                        "site.nf.body",
                        "That address is not on any ballot we count. The pages below are; the live board is on the overview.",
                    )}
                </p>
            </div>
            <nav class="st-ways" aria-label=t.s("site.nf.ways", "Pages on this site")>
                <ul>{ways}</ul>
            </nav>
        </section>
    }
}
