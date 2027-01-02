//! `/design`: standalone statement of the design language (`components/design/DesignPage.tsx`).
//! `browser/design.rs` runs the scroll reveal when motion is allowed.

use leptos::prelude::*;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("site");
    let principles = [
        (Icon::Circle, t.s("spatial-principle-focus-title", "Content is the interface.")),
        (Icon::Grid2X2, t.s("spatial-principle-system-title", "One system, everywhere.")),
        (Icon::Move3D, t.s("spatial-principle-motion-title", "Depth without noise.")),
    ];
    let principles = principles
        .into_iter()
        .enumerate()
        .map(|(index, (glyph, title))| {
            let style = format!("--spatial-delay: {}ms", index * 90);
            view! {
                <article data-spatial-reveal="true" style=style>
                    <div>{icon(glyph, "")}</div>
                    <h3>{title}</h3>
                </article>
            }
        })
        .collect_view();

    drawn(view! {
        <div class="spatial-design-page">
            <a
                class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-4 focus:z-(--z-skip) focus:rounded-site-sm focus:bg-site-accent focus:px-4 focus:py-2 focus:text-sm focus:font-semibold focus:text-site-accent-fg"
                href="#spatial-design-main"
            >
                {t.s("skip-to-content", "Skip to content")}
            </a>

            <header class="surface-chrome spatial-design-nav">
                <a href="/" class="spatial-design-nav__brand">
                    {icon(Icon::ChevronLeft, "")}
                    <span>{t.s("rmh-studios", "RMH Studios")}</span>
                </a>
                <a href="/settings/appearance" class="spatial-design-nav__action">
                    {t.s("make-it-yours", "Make it yours")}
                    {icon(Icon::ArrowRight, "")}
                </a>
            </header>

            <main id="spatial-design-main">
                <section class="spatial-design-hero">
                    <div aria-hidden="true" class="spatial-design-hero__art">
                        <span />
                    </div>
                    <div class="spatial-design-hero__copy">
                        <h1>{t.s("spatial-minimalism", "Spatial minimalism.")}</h1>
                        <p class="spatial-design-hero__lede">
                            {t.s("spatial-design-lede", "Space, proportion, and motion—nothing without a reason.")}
                        </p>
                    </div>
                </section>

                <section class="spatial-design-statement" aria-labelledby="design-statement">
                    <h2 id="design-statement" data-spatial-reveal="true">
                        {t
                            .s(
                                "design-statement",
                                "Simple does not mean empty. It means every remaining detail carries more weight.",
                            )}
                    </h2>
                </section>

                <section class="spatial-design-principles" aria-labelledby="design-principles">
                    <div class="spatial-design-section-head">
                        <h2 id="design-principles">{t.s("three-rules", "One language. Every surface.")}</h2>
                    </div>

                    <div class="spatial-design-principles__grid">{principles}</div>
                </section>

                <section class="spatial-design-cta site-inverse" data-spatial-reveal="true">
                    <h2>{t.s("design-cta", "Quiet by default. Yours by choice.")}</h2>
                    <a href="/settings/appearance">
                        {t.s("open-appearance", "Appearance")}
                        {icon(Icon::ArrowRight, "")}
                    </a>
                </section>
            </main>

            <footer class="spatial-design-footer">
                <span>{t.s("rmh-studios", "RMH Studios")}</span>
            </footer>
        </div>
    })
}
