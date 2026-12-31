//! /adaptive-intelligence/contact (`pages/ContactPage.tsx`, `contact.css`): the request as five fields, a preview of
//! the message they write, and the direct addresses. `browser/adaptive.rs` keeps the preview and opens the mail app.

use leptos::prelude::*;

use super::data;
use super::frame::{ACCESS_EMAIL, CAREERS_EMAIL, frame};
use super::kit::{Band, Hero, SectionHead, ai_page, row_inner};
use crate::address::Address;
use crate::i18n::use_t;
use crate::pages::page::{Answers, Drawn, drawn};

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let data = data(answers)?;
    let t = use_t("c-rmhtech");
    // Each field: its name, label, `autocomplete`, rows of a text box (0 is a line) and whether it must be filled.
    let fields = [
        ("name", t.s("contact.f.name", "Name"), "name", 0, true),
        ("institution", t.s("contact.f.institution", "Institution or company"), "organization", 0, false),
        ("role", t.s("contact.f.role", "Role"), "organization-title", 0, false),
        ("data", t.s("contact.f.data", "The model you work with (type and rough size)"), "off", 2, false),
        ("use", t.s("contact.f.use", "What you would simulate first"), "off", 4, true),
    ];
    let subject = t.s("contact.subject", "Request access — Adaptive Intelligence");
    let inputs = fields
        .into_iter()
        .map(|(name, label, auto, rows, required)| {
            let field = if rows > 0 {
                view! { <textarea name=name rows=rows dir="auto" required=required></textarea> }.into_any()
            } else {
                view! { <input name=name type="text" dir="auto" autocomplete=auto required=required /> }.into_any()
            };
            view! {
                <label class="ct-field">
                    <span class="ct-field-label">{label}</span>
                    {field}
                </label>
            }
        })
        .collect_view();
    let direct = |mail: String, title: &'static str, address: &'static str| {
        view! {
            <li data-rise="">
                <a class="ai-row" href=mail>
                    {row_inner(title, view! { <span dir="ltr">{address}</span> })}
                </a>
            </li>
        }
    };
    let page = view! {
        <Band ground="paper" width="wide" class="ct-open" labelled_by="ai-h1">
            <Hero
                title=t.s("contact.hero.title", "Request access")
                turn=t.s("contact.hero.turn", "to the Emulator.")
                lede=t.s(
                    "contact.hero.line",
                    "Early access to the Emulator is open to labs and companies that run spiking-network or compartmental simulations. Tell us what you would simulate first.",
                )
            />
        </Band>
        <Band ground="paper" width="wide" class="ct-band" tight=true>
            <div class="ai-tiles ct-grid">
                <section class="ai-tile ct-slip" data-span="7" aria-labelledby="form-h" data-rise="">
                    <h2 class="ct-h2" id="form-h">
                        {t.s("contact.form.title", "Your request")}
                    </h2>
                    <form class="ct-form" data-mail=ACCESS_EMAIL data-subject=subject>
                        {inputs}
                        <p class="ct-small">
                            {t.s(
                                "contact.form.note",
                                "Sending opens your mail app with the message written out. Nothing is sent from this page.",
                            )}
                        </p>
                        <button type="submit" class="ct-submit ai-btn">
                            {t.s("contact.form.submit", "Write the email")}
                        </button>
                        <template data-done="">
                            <p class="ct-done" role="status">
                                {t.s(
                                    "contact.form.done",
                                    "Your mail app should have opened with the message ready. If it did not, write to us directly at",
                                )}
                                " "
                                <a class="ct-link" href=format!("mailto:{ACCESS_EMAIL}")>
                                    {ACCESS_EMAIL}
                                </a>
                                "."
                            </p>
                        </template>
                    </form>
                </section>
                <aside class="ai-tile ct-env" data-span="5" data-tone="stage" data-rise="" aria-labelledby="ct-env-h">
                    <div class="ct-envelope">
                        <p id="ct-env-h" class="ct-env-label">
                            {t.s("contact.env.label", "Preview of the message")}
                        </p>
                        <div class="ct-env-head">
                            <p class="ct-env-to" dir="ltr">
                                {ACCESS_EMAIL}
                            </p>
                            <template data-stamp="">
                                <span class="ct-stamp">{t.s("contact.env.stamp", "Sent to your mail app")}</span>
                            </template>
                        </div>
                        <div class="ct-window" aria-live="off">
                            <p class="ct-win-subject">{subject}</p>
                            <p class="ct-win-line ct-win-empty">
                                {t.s("contact.env.empty", "The message appears here as you write.")}
                            </p>
                        </div>
                    </div>
                </aside>
            </div>
        </Band>
        <Band ground="screen" width="base" class="ct-direct" labelled_by="direct-h">
            <SectionHead id="direct-h" title=t.s("contact.direct.title", "Or write directly") />
            <ul class="ai-rows">
                {direct(
                    format!("mailto:{ACCESS_EMAIL}"),
                    t.s("contact.direct.access", "Access and partnerships"),
                    ACCESS_EMAIL,
                )}
                {direct(
                    format!("mailto:{CAREERS_EMAIL}?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence"),
                    t.s("contact.direct.careers", "Careers"),
                    CAREERS_EMAIL,
                )}
                {direct(
                    format!("mailto:{ACCESS_EMAIL}?subject=Adaptive%20Intelligence%20correction"),
                    t.s("contact.direct.safety", "Claims and corrections"),
                    ACCESS_EMAIL,
                )}
            </ul>
        </Band>
    };
    drawn(frame(&data, "contact", ai_page("contact", "ct", page)))
}
