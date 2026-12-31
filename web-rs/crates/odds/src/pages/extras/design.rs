//! /design (`components/design/DesignPage.tsx`).

use leptos::prelude::*;
use site_ui::Address;
use site_ui::calc::html::esc;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::pages::{Answers, Drawn, drawn};

pub const TITLE: &str = "Spatial Minimalism | RMH Studios";
pub const DESCRIPTION: &str =
    "The design system behind RMH Studios: simple color, editorial hierarchy, purposeful motion.";

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("site");
    let skip = esc(t.s("skip-to-content", "Skip to content"));
    let studio = esc(t.s("rmh-studios", "RMH Studios"));
    let yours = esc(t.s("make-it-yours", "Make it yours"));
    let heading = esc(t.s("spatial-minimalism", "Spatial minimalism."));
    let lede = esc(t.s("spatial-design-lede", "Space, proportion, and motion—nothing without a reason."));
    let statement = esc(
        t.s("design-statement", "Simple does not mean empty. It means every remaining detail carries more weight.")
    );
    let rules = esc(t.s("three-rules", "One language. Every surface."));
    let cta = esc(t.s("design-cta", "Quiet by default. Yours by choice."));
    let appearance = esc(t.s("open-appearance", "Appearance"));
    let principles = [
        (Icon::Circle, t.s("spatial-principle-focus-title", "Content is the interface.")),
        (Icon::Grid2X2, t.s("spatial-principle-system-title", "One system, everywhere.")),
        (Icon::Move3D, t.s("spatial-principle-motion-title", "Depth without noise.")),
    ];
    let cards: String = principles
        .iter()
        .enumerate()
        .map(|(i, (icon, title))| {
            format!(
                r#"<article data-spatial-reveal="true" style="--spatial-delay:{}ms"><div>{}</div><h3>{}</h3></article>"#,
                i * 90,
                markup(*icon, ""),
                esc(title)
            )
        })
        .collect();
    let back = markup(Icon::ChevronLeft, "");
    let arrow = markup(Icon::ArrowRight, "");
    let body = format!(
        r##"<a class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-4 focus:z-(--z-skip) focus:rounded-site-sm focus:bg-site-accent focus:px-4 focus:py-2 focus:text-sm focus:font-semibold focus:text-site-accent-fg" href="#spatial-design-main">{skip}</a><header class="surface-chrome spatial-design-nav"><a href="/" class="spatial-design-nav__brand">{back}<span>{studio}</span></a><a href="/settings/appearance" class="spatial-design-nav__action">{yours}{arrow}</a></header><main id="spatial-design-main"><section class="spatial-design-hero"><div aria-hidden="true" class="spatial-design-hero__art"><span></span></div><div class="spatial-design-hero__copy"><h1>{heading}</h1><p class="spatial-design-hero__lede">{lede}</p></div></section><section class="spatial-design-statement" aria-labelledby="design-statement"><h2 id="design-statement" data-spatial-reveal="true">{statement}</h2></section><section class="spatial-design-principles" aria-labelledby="design-principles"><div class="spatial-design-section-head"><h2 id="design-principles">{rules}</h2></div><div class="spatial-design-principles__grid">{cards}</div></section><section class="spatial-design-cta site-inverse" data-spatial-reveal="true"><h2>{cta}</h2><a href="/settings/appearance">{appearance}{arrow}</a></section></main><footer class="spatial-design-footer"><span>{studio}</span></footer>"##
    );
    drawn(view! { <div class="spatial-design-page" data-odds-reveal="" inner_html=body></div> })
}
