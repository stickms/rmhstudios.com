//! The tab itself: the counter, the sound switch, the two forms, the two desks and the log.

use kit::{Html, act, html, use_t};

use super::parts::{self, Look, avatar, button_class, icon, icons};
use super::{App, Msg, Snapshot, books, words};
use crate::engine::debt::{
    Entry, GLYPHS, MAX_CLAIM_CHARS, MAX_QUESTION_CHARS, category_index, entry_value_cents, format_debt, iso,
    odometer_decimals, project_cents,
};

pub fn sound_toggle(muted: bool) -> Html {
    let t = use_t("c-kaikai-debt");
    let label = if muted { t.s("sound.unmute", "Turn sound on") } else { t.s("sound.mute", "Mute sound") };
    html! {
        button type="button" data-slot="button" data-variant="default" data-size="sm" class=(button_class(Look::Default, false))
            data-do=(act(&Msg::Sound)) aria-label=(label) aria-pressed=(if muted { "false" } else { "true" }) title=(label) {
            (icon(if muted { icons::VOLUME_X } else { icons::VOLUME2 }, ""))
            span class="sr-only" { (label) }
        }
    }
}

/// The odometer, the score under it and the three totals. The fast parts are painted by `browser`, which finds them by
/// their ids; here they are drawn as the server's clock had them.
pub fn hero(app: &App, snap: &Snapshot) -> Html {
    let t = use_t("c-kaikai-debt");
    let initial = project_cents(snap.basis_cents, snap.as_of_ms);
    let (line, spoken) = words::counter(snap.basis_cents, initial, snap.as_of_ms);
    let (whole, micro) = words::odometer(snap.basis_cents, snap.as_of_ms);
    let data = kit::json::write(&[snap.basis_cents, initial]).unwrap_or_default();
    let count = snap.entry_count as i64;
    let member = snap.member_entry_count as i64;
    html! {
        section data-key="hero" class="px-4 py-3" {
            div id="kd-counter" data-values=(data) class="relative flex flex-col items-center gap-3 py-6 text-center" {
                p class="site-kicker flex items-center gap-2 text-site-text-muted" {
                    (icon(icons::RECEIPT, "size-4"))
                    (t.s("counter.kicker", "Kaikai currently owes"))
                }
                p class="kd-odometer font-display text-[clamp(2.1rem,9vw,4.75rem)] leading-none font-bold text-site-text" aria-live="off" {
                    span id="kd-dollars" { (whole) }
                    span id="kd-micro" class="kd-odometer__micro align-super" aria-hidden="true" {
                        @if odometer_decimals(initial) > 0 { (micro) }
                    }
                }
                p class="text-center text-sm text-pretty text-site-text-muted" {
                    (icon(icons::TRENDING_UP, "mr-1.5 inline size-4 align-[-0.2em] text-site-accent"))
                    span id="kd-velocity" { (line) }
                }
                p class="sr-only" id="kd-spoken" { (spoken) }
            }
            div class="flex flex-col items-center gap-1 border-t border-site-border pt-4" {
                p class="site-kicker text-site-text-muted" { (t.s("credit.heroKicker", "His credit score")) }
                (books::dial("kd-dial-hero", &app.credit_inputs(), snap.as_of_ms, 1.0, false, false))
                p class="max-w-prose text-center text-xs text-pretty text-site-text-muted" {
                    (t.s("credit.heroNote", "Recomputed from the books against the clock, and about as steady as his finances. Everyone watching sees the same number at the same instant."))
                }
            }
            dl class="grid grid-cols-1 gap-2 border-t border-site-border pt-4 pb-2 sm:grid-cols-3 sm:gap-3" {
                (stat(icons::SCROLL_TEXT, t.s("stats.itemised", "Itemised on the books"), &format_debt(snap.principal_cents),
                    &t.with("stats.itemisedDetail", if count == 1 { "{{count}} line recovered" } else { "{{count}} lines recovered" }, &[("count", &count)])))
                (stat(icons::RECEIPT, t.s("stats.members", "Added by members"), &format_debt(snap.member_principal_cents),
                    &t.with("stats.membersDetail", if member == 1 { "{{count}} line" } else { "{{count}} lines" }, &[("count", &member)])))
                (stat(icons::USERS, t.s("stats.creditors", "Creditors"), &(snap.contributor_count as i64).to_string(),
                    t.s("stats.creditorsDetail", "people he owes")))
            }
        }
    }
}

fn stat(glyph: &'static str, label: &str, value: &str, detail: &str) -> Html {
    html! {
        div class="flex flex-col gap-1" {
            dt class="flex items-center gap-1.5 text-xs text-site-text-muted" { (icon(glyph, "size-3.5")) (label) }
            dd class="font-display text-lg font-semibold text-site-text tabular-nums" { (value) }
            p class="text-xs text-site-text-muted" { (detail) }
        }
    }
}

const SIGN_IN: &str = "/login?callbackURL=%2Fkaikaidebtcounter";

fn sign_in(label: &str) -> Html {
    html! {
        a href=(SIGN_IN) data-slot="button" data-variant="default" data-size="sm" class=(button_class(Look::Default, false)) {
            (icon(icons::LOG_IN, "")) (label)
        }
    }
}

pub fn add_form(app: &App, snap: &Snapshot) -> Html {
    let t = use_t("c-kaikai-debt");
    let title = t.s("add.title", "Put something on his tab");
    if !app.signed_in {
        return html! {
            div data-key="add" class="rule-section flex flex-col items-start gap-3" {
                h2 class="font-display text-lg font-semibold text-site-text" { (title) }
                p class="text-sm text-site-text-muted" {
                    (t.s("add.signInPrompt", "Anyone can add to Kaikai’s debt — but every line says who added it, so you’ll need to sign in first."))
                }
                (sign_in(t.s("add.signIn", "Sign in to add debt")))
            }
        };
    }
    let disabled = !snap.ai_enabled;
    let used = app.claim.encode_utf16().count();
    html! {
        form data-key="add" data-submit=(act(&Msg::Add)) class="rule-section flex flex-col gap-3" {
            div {
                h2 class="font-display text-lg font-semibold text-site-text" { (title) }
                p class="mt-1 text-sm text-site-text-muted" {
                    (t.s("add.helpUncapped", "Describe what he owes you. The appraiser sets the price — a coffee or a car, there’s no ceiling — and it starts earning interest immediately."))
                }
            }
            textarea data-slot="textarea" dir="auto" rows="3" maxlength=(MAX_CLAIM_CHARS) disabled[app.submitting || disabled]
                class="flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50"
                placeholder=(t.s("add.placeholder", "He said he’d Venmo me for the pizza in March. He did not."))
                aria-label=(t.s("add.label", "What does Kaikai owe you?"))
                data-input=(act(&Msg::Claim("$value".into()))) data-value=(app.claim) {}
            div class="flex items-center justify-between gap-3" {
                span class="text-xs text-site-text-muted" aria-hidden="true" { (used) "/" (MAX_CLAIM_CHARS) }
                (parts::submit(app.submitting, app.claim.trim().is_empty() || disabled, None, html! {
                    (icon(if app.submitting { icons::SPARKLES } else { icons::RECEIPT }, ""))
                    (if app.submitting { t.s("add.appraising", "Appraising…") } else { t.s("add.submit", "Add to the debt") })
                }))
            }
        }
    }
}

pub fn ask_panel(app: &App, snap: &Snapshot) -> Html {
    let t = use_t("c-kaikai-debt");
    let heading = html! {
        h2 class="flex items-center gap-2 font-display text-lg font-semibold text-site-text" {
            (icon(icons::ASK, "size-5 text-site-accent"))
            (t.s("ask.title", "Ask about the debt"))
        }
    };
    if !app.signed_in {
        return html! {
            div data-key="ask" class="rule-section flex flex-col items-start gap-3" {
                (heading)
                p class="text-sm text-site-text-muted" {
                    (t.s("ask.signInPrompt", "The counter and the whole log are public. Asking questions runs a model, so that part needs an account."))
                }
                (sign_in(t.s("ask.signIn", "Sign in to ask")))
            }
        };
    }
    let ask = &app.ask;
    let disabled = !snap.ai_enabled;
    let label = t.s("ask.submit", "Ask");
    html! {
        div data-key="ask" class="rule-section flex flex-col gap-3" {
            (heading)
            form data-submit=(act(&Msg::Ask)) class="flex gap-2" {
                input data-slot="input" maxlength=(MAX_QUESTION_CHARS) disabled[ask.busy || disabled] value=(ask.question)
                    class="flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50"
                    placeholder=(t.s("ask.placeholder", "What’s the stupidest thing he owes for?"))
                    aria-label=(t.s("ask.label", "Ask a question about Kaikai’s debt"))
                    data-input=(act(&Msg::Question("$value".into()))) data-controlled="";
                (parts::submit(ask.busy, ask.question.trim().is_empty() || disabled, Some(label), icon(icons::SEND, "")))
            }
            @if !ask.answer.is_empty() || ask.error.is_some() || ask.busy {
                div class="surface-field rounded-site-sm p-4 text-sm leading-relaxed" aria-live="polite" {
                    @if let Some(error) = &ask.error { p class="text-site-danger" { (error) } }
                    @else if !ask.answer.is_empty() { p class="text-site-text whitespace-pre-wrap" { (ask.answer) } }
                    @else { p class="text-site-text-muted" { (t.s("ask.thinking", "Consulting the ledger…")) } }
                }
            }
        }
    }
}

pub fn desks() -> Html {
    let t = use_t("c-kaikai-debt");
    html! {
        section data-key="desks" class="rule-section flex flex-col gap-3" aria-labelledby="kd-desks-title" {
            div class="flex flex-col gap-1" {
                h2 id="kd-desks-title" class="font-display text-lg font-semibold text-site-text" { (t.s("desks.title", "Who issues it, who settles it")) }
                p class="text-sm text-site-text-muted" {
                    (t.s("desks.ledeCapital", "The tab is public, but the paper behind it is not self-issued. Two RMH Capital desks stand between a line in the log and the number at the top of this page."))
                }
            }
            div class="grid grid-cols-1 gap-3 sm:grid-cols-2" {
                (desk(icons::LANDMARK, t.s("desks.issuer.role", "Investment Banking"),
                    html! { a href="/rmh-capital/businesses#investment-banking" class="text-site-accent underline-offset-4 hover:underline" { (t.s("desks.issuer.name", "RMH Capital — Debt Capital Markets")) } },
                    t.s("desks.issuer.body", "Structures and issues every instrument written against this balance. Each line on the tab below is originated here, priced at the appraiser’s mark, and placed on the books the moment it clears.")))
                (desk(icons::SHIELD_CHECK, t.s("desks.settlement.roleTreasury", "Treasury Management"),
                    html! { (t.s("desks.settlement.nameCapital", "RMH Capital — Counterparty Treasury & Risk Management")) },
                    t.s("desks.settlement.body", "Books the repayments and carries the counterparty risk on a borrower whose balance has only ever gone one way. Anything Kaikai pays down settles through this team; so far it has had nothing to settle.")))
            }
            p class="surface-field rounded-site-sm p-3 text-xs text-site-text-muted" {
                (t.s("desks.workout", "Neither desk works this out alone. Debt Capital Markets and Counterparty Treasury run the workout jointly — one marks the paper, the other marks the man behind it, and no restructuring clears without both. Kaikai has not been offered one."))
            }
        }
    }
}

fn desk(glyph: &'static str, role: &str, name: Html, body: &str) -> Html {
    html! {
        article class="flex flex-col gap-1.5 border-b border-site-border px-4 py-4" {
            p class="flex items-center gap-1.5 text-xs text-site-text-muted" { (icon(glyph, "size-3.5 shrink-0")) (role) }
            h3 class="font-display text-sm font-semibold text-balance text-site-text" { (name) }
            p class="text-xs text-site-text-muted" { (body) }
        }
    }
}

pub fn subtotal(cents: f64, count: f64) -> Html {
    let t = use_t("c-kaikai-debt");
    let count = count as i64;
    let english = if count == 1 {
        "{{amount}} itemised across {{count}} line"
    } else {
        "{{amount}} itemised across {{count}} lines"
    };
    html! {
        span class="text-sm text-site-text-muted tabular-nums" {
            (t.with("log.subtotal", english, &[("amount", &format_debt(cents)), ("count", &count)]))
        }
    }
}

fn relative(ms: f64, now: f64) -> String {
    let t = use_t("c-kaikai-debt");
    let seconds = ((now - ms) / 1000.0).floor().max(0.0) as i64;
    let say = |key, english, count: i64| t.with(key, english, &[("count", &count)]).into_owned();
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
    if seconds < 60 {
        t.s("log.justNow", "just now").to_owned()
    } else if minutes < 60 {
        say("log.minutesAgo", "{{count}}m ago", minutes)
    } else if hours < 24 {
        say("log.hoursAgo", "{{count}}h ago", hours)
    } else if days < 365 {
        say("log.daysAgo", "{{count}}d ago", days)
    } else {
        say("log.yearsAgo", "{{count}}y ago", days / 365)
    }
}

fn line(app: &App, entry: &Entry) -> Html {
    let t = use_t("c-kaikai-debt");
    let member = entry.source == "member";
    let person = if member { &entry.added_by } else { &entry.creditor };
    let worth = entry_value_cents(entry.amount_cents, entry.created_at_ms, app.log_now);
    let class = if app.fresh.contains(&entry.id) {
        "flex items-start gap-3 border-b border-site-border py-4 kd-flash"
    } else if !app.baseline.contains(&entry.id) {
        "flex items-start gap-3 border-b border-site-border py-4 arrive"
    } else {
        "flex items-start gap-3 border-b border-site-border py-4"
    };
    html! {
        li data-key=(entry.id) class=(class) {
            span class="text-xl leading-none" aria-hidden="true" { (GLYPHS[category_index(&entry.category)]) }
            div class="min-w-0 flex-1" {
                div class="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1" {
                    p class="min-w-0 font-medium text-site-text" { (entry.item) }
                    p class="shrink-0 font-display font-semibold text-site-text tabular-nums" { (format_debt(entry.amount_cents)) }
                }
                p class="mt-1 text-sm text-site-text-muted" { (entry.note) }
                div class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-site-text-muted" {
                    @if let Some(person) = person {
                        @let name = match &person.handle {
                            Some(handle) if !handle.is_empty() => ["@", handle].concat(),
                            _ => person.name.clone().unwrap_or_else(|| t.s("log.someone", "someone").to_owned()),
                        };
                        span class="flex items-center gap-1.5" {
                            (avatar(person.image.as_deref(), 16, ""))
                            @if member { (t.with("log.addedBy", "added by {{name}}", &[("name", &name)])) }
                            @else { (t.with("log.owedTo", "owed to {{name}}", &[("name", &name)])) }
                        }
                    }
                    @if entry.source == "ledger" {
                        span class="flex items-center gap-1.5" {
                            (icon(icons::BOT, "size-3.5"))
                            (t.s("log.fromArchive", "recovered from the archive"))
                        }
                    }
                    time datetime=(iso(entry.created_at_ms)) { (relative(entry.created_at_ms, app.log_now)) }
                    @if worth > entry.amount_cents * 1.01 {
                        span class="text-site-accent tabular-nums" {
                            (t.with("log.nowWorth", "now {{amount}} with interest", &[("amount", &format_debt(worth))]))
                        }
                    }
                }
            }
        }
    }
}

pub fn log(app: &App) -> Html {
    let t = use_t("c-kaikai-debt");
    let rows: Vec<&Entry> = app.all_rows().collect();
    if rows.is_empty() {
        return html! {
            div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8" {
                p class="t-heading text-site-text" { (t.s("log.emptyTitle", "The books are clean")) }
                p class="t-body max-w-prose text-site-text-muted" { (t.s("log.emptyBody", "Nothing itemised yet. Be the first to put something on his tab.")) }
            }
        };
    }
    let state = &app.log;
    let retry = |label: &str| {
        html! {
            button type="button" data-slot="button" data-variant="default" data-size="sm" class=(button_class(Look::Default, false)) data-do=(act(&Msg::More)) { (label) }
        }
    };
    html! {
        div class="flex flex-col gap-3" {
            ul class="flex flex-col gap-2" {
                @for entry in &rows { (line(app, entry)) }
            }
            div class="relative flex flex-col items-center gap-2 py-6 text-center" {
                @if state.cursor.is_some() {
                    // Seen 600 px before the kit's own 600: React asks 1200 px early.
                    div data-key={ "seen-" (state.entries.len()) } data-seen=(act(&Msg::More)) aria-hidden="true"
                        class="pointer-events-none absolute bottom-full left-0 h-[600px] w-px" {}
                }
                @if state.loading {
                    p class="flex items-center gap-2 text-sm text-site-text-muted" {
                        span class="inline-block shrink-0 align-middle animate-spin motion-reduce:animate-none rounded-full border-2 border-current border-t-transparent opacity-80 size-4 text-site-accent" role="status" aria-label=(use_t("c-ui").s("loading", "Loading…")) {}
                        (t.s("log.digging", "Digging further into his history…"))
                    }
                }
                @if !state.loading && state.error {
                    p class="text-sm text-site-danger" { (t.s("log.loadFailed", "Could not read any further back.")) }
                    (retry(t.s("log.retry", "Try again")))
                }
                @if !state.loading && !state.error && state.stalled {
                    div class="flex flex-col items-center gap-2" {
                        p class="max-w-sm text-sm text-site-text-muted" {
                            (t.s("log.frontierWriting", "You’ve outrun the archive. More of his history is being written right now — it’ll appear in a moment."))
                        }
                        (retry(t.s("log.digDeeper", "Dig deeper")))
                    }
                }
            }
        }
    }
}
