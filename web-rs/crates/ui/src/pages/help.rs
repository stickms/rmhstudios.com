//! /help (`HelpPage.tsx`, `ConciergePanel.tsx`): a front desk. A bell as large as the desk calls the guide to the
//! question field, the questions people ask hang as keys on a rack, and the talk is the desk's ledger.
//! `browser/help.rs` asks.

use leptos::prelude::*;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};

pub(super) fn page(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("site");
    let feedback = use_t("feedback-inbox").s("dialog-title", "Send feedback");
    // Each call names its key, which is how the extractor finds the words.
    let keys = [
        t.s("concierge-suggest-new", "What's new this week?"),
        t.s("concierge-suggest-3friends", "Find me a game for 3 friends"),
        t.s("concierge-suggest-coins", "How do coins work?"),
        t.s("concierge-suggest-theme", "Where do I change my theme?"),
    ];
    drawn(view! {
        <div
            data-slot="site-main-column"
            class="hp-page w-full min-w-0 pb-dock"
            data-signin=t.s("concierge-signin", "Sign in to ask the concierge.")
            data-failed=t.s("concierge-error", "Couldn't reach the guide. Try again.")
            data-slow=t.s("concierge-slow", "Slow down a moment and try again.")
        >
            <span hidden data-shell-margin="off" data-shell-wide="" data-shell-globe="off"></span>
            <header data-slot="page-header" class="hp-head">
                <a class="hp-back" href=localized("/sections") aria-label=t.s("help-back", "Back")>
                    {icon(Icon::ArrowLeft, "size-5 rtl:-scale-x-100")}
                </a>
                <h1 class="hp-title">{t.s("help-title", "Help")}</h1>
                <button
                    type="button"
                    class=format!("{} hp-feedback", Variant::Ghost.class(Size::IconSm))
                    data-slot="button"
                    data-variant="ghost"
                    data-feedback
                    aria-haspopup="dialog"
                    aria-label=feedback
                    title=feedback
                >
                    {icon(Icon::MessageSquareWarning, "")}
                </button>
            </header>
            <div class="hp-front">
                <div class="hp-side">
                    <button type="button" class="hp-bell" data-bell aria-controls="hp-field">
                        <svg viewBox="0 0 200 140" aria-hidden="true" focusable="false">
                            <circle class="hp-bell__knob" cx="100" cy="18" r="11"/>
                            <path class="hp-bell__dome" d="M22 104C22 58 56 30 100 30s78 28 78 74z"/>
                            <path class="hp-bell__shine" d="M46 92c3-24 18-40 40-46"/>
                            <rect class="hp-bell__base" x="6" y="108" width="188" height="20" rx="10"/>
                        </svg>
                        <span>{t.s("concierge-title", "Ask the RMH concierge")}</span>
                    </button>
                    <ul class="hp-rack" aria-label=t.s("concierge-suggestions", "Suggested questions")>
                        {keys
                            .into_iter()
                            .map(|words| {
                                view! {
                                    <li>
                                        <button type="button" class="hp-key" data-ask>
                                            <span>{words}</span>
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </div>
                <div class="hp-desk">
                    <div class="hp-ledger" role="log" aria-live="polite" data-ledger></div>
                    <p class="hp-wait" data-wait hidden>
                        <span class="hp-dots" aria-hidden="true">
                            <i></i>
                            <i></i>
                            <i></i>
                        </span>
                        {t.s("concierge-thinking", "Thinking…")}
                    </p>
                    <form class="hp-counter" data-form>
                        <textarea
                            id="hp-field"
                            data-slot="textarea"
                            rows="1"
                            maxlength="500"
                            dir="auto"
                            placeholder=t.s("concierge-placeholder", "Ask about RMH Studios…")
                            aria-label=t.s("concierge-input-label", "Your question for the concierge")
                        ></textarea>
                        <button
                            type="submit"
                            data-slot="button"
                            data-variant="primary"
                            class=Variant::Primary.class(Size::IconSm)
                            aria-label=t.s("concierge-send", "Send")
                            disabled
                        >
                            {icon(Icon::Send, "size-5 rtl:-scale-x-100")}
                        </button>
                    </form>
                </div>
            </div>
        </div>
    })
}
