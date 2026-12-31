//! /admin/email (`email.tsx`, `EmailComposer.tsx`, `AudienceEditor.tsx`, `EmailDesigner.tsx`, `CampaignHistory.tsx`):
//! a composing table. The message is written on one side and the letter as it arrives stands on the other; what was
//! sent is stacked under them. `browser/admin_email.rs` counts, renders and sends.

use leptos::prelude::*;
use serde::Deserialize;

use super::desk::{self, Frame, Tone};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::pages::{Answers, Drawn};

#[derive(Deserialize, Default)]
struct Campaigns {
    campaigns: Vec<Campaign>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Campaign {
    id: String,
    subject: String,
    category: String,
    status: String,
    total: u64,
    sent: u64,
    failed: u64,
    skipped: u64,
    duplicates: u64,
    throttled: u64,
    ignore_frequency_cap: bool,
    created_at: String,
    author: Option<String>,
    can_resume: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Models {
    deepseek: bool,
    #[serde(rename = "deepseek-reasoning")]
    reasoning: bool,
    kimi: bool,
}

pub(crate) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/email/campaigns".to_owned(), "/api/admin/email/ai/design".to_owned()])
}

/// `BULK_MIN_GAP_HOURS` of `lib/email/frequency.ts`.
const HOURS: &str = "48";

fn category_name(id: &str) -> &'static str {
    let t = use_t("admin");
    match id {
        "product" => t.s("email-category-product", "Product news"),
        "service" => t.s("email-category-service", "Required notice"),
        _ => t.s("email-category-announcements", "Announcement"),
    }
}

fn radio(name: &'static str, value: &'static str, label: &'static str, on: bool, off: bool) -> impl IntoView {
    view! {
        <label class="pb-choice">
            <input type="radio" name=name value=value checked=on disabled=off />
            <span>{label}</span>
        </label>
    }
}

fn history(of: Option<Campaigns>) -> AnyView {
    let t = use_t("admin");
    let Some(of) = of else { return desk::trouble() };
    if of.campaigns.is_empty() {
        return desk::empty(t.s("email-history-empty", "No emails sent yet."));
    }
    let rows = of
        .campaigns
        .into_iter()
        .map(|c| {
            let (word, tone) = match c.status.as_str() {
                "sending" => (t.s("email-status-sending", "Sending"), Tone::Warn),
                "failed" => (t.s("email-status-failed", "Failed"), Tone::Bad),
                _ => (t.s("email-status-sent", "Sent"), Tone::Good),
            };
            let counts = t
                .with(
                    "email-history-counts",
                    "{{sent}} of {{total}} sent · {{failed}} failed · {{skipped}} skipped",
                    &[
                        ("sent", &c.sent.to_string()),
                        ("total", &c.total.to_string()),
                        ("failed", &c.failed.to_string()),
                        ("skipped", &c.skipped.to_string()),
                    ],
                )
                .into_owned();
            let skips = (c.duplicates > 0 || c.throttled > 0).then(|| {
                t.with(
                    "email-history-skips",
                    "Skipped: {{duplicates}} already had it · {{throttled}} emailed too recently",
                    &[("duplicates", &c.duplicates.to_string()), ("throttled", &c.throttled.to_string())],
                )
                .into_owned()
            });
            // The composer above must outlive a resume, so this is the script's own button and not an `Act`.
            let resume = c.can_resume.then(|| {
                view! {
                    <button
                        type="button"
                        class="dk-btn"
                        data-resume=segment(&c.id)
                        data-done=t.s("email-resumed", "Sending resumed")
                        data-failed=t.s("email-resume-failed", "Could not resume")
                    >
                        {t.s("email-resume", "Resume")}
                    </button>
                }
            });
            view! {
                <li data-sending={(c.status == "sending").then_some("")}>
                    <div class="dk-rows__what">
                        <p class="dk-line">{desk::badge(word, tone)}{desk::badge(category_name(&c.category), Tone::Plain)}</p>
                        <p class="pb-head" dir="auto">{c.subject}</p>
                        {c.ignore_frequency_cap.then(|| view! { <p class="dk-note">{t.s("email-history-override", "Sent past the frequency cap")}</p> })}
                        {skips.map(|s| view! { <p class="dk-note">{s}</p> })}
                        <p class="dk-note">{counts}</p>
                        <p class="dk-note">{desk::when(&c.created_at)} {c.author.map(|a| format!(" · {a}"))}</p>
                    </div>
                    {resume}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="dk-rows">{rows}</ul> }.into_any()
}

pub(crate) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let feed = use_t("feed");
    let models: Models = answers.found(2).unwrap_or_default();
    let subject = t.s("email-subject", "Subject");
    let body = t.s("email-body", "Message");
    let any = t.s("email-filter-any", "Any");
    let chips = [
        ("improve", feed.s("action-improve", "Improve")),
        ("fix", feed.s("action-fix-grammar", "Fix grammar")),
        ("shorten", feed.s("action-shorten", "Shorten")),
        ("expand", feed.s("action-expand", "Expand")),
        ("casual", feed.s("action-casual", "Casual")),
        ("formal", feed.s("action-formal", "Formal")),
    ]
    .map(
        |(action, label)| view! { <button type="button" class="dk-btn" data-rewrite=action disabled>{label}</button> },
    );
    let message = view! {
        <section class="dk-form">
            <h2>{t.s("email-message", "Message")}</h2>
            <div class="pb-with">
                <input class="pb-title" data-mail="subject" maxlength="200" dir="auto" placeholder=subject aria-label=subject />
                <button type="button" class="dk-btn" data-ai="email-subject" title=t.s("email-ai-subject", "Write the subject with AI") aria-label=t.s("email-ai-subject", "Write the subject with AI")>
                    {icon(Icon::Sparkles, "size-4")}
                </button>
            </div>
            <textarea class="pb-write" data-mail="body" rows="10" maxlength="20000" dir="auto" placeholder=body aria-label=body></textarea>
            <p class="dk-rows__do">{chips}</p>
            <p class="dk-note" data-rewrite-note="" data-selection=t.s("email-ai-selection", "The rewrites apply to the highlighted text.")>
                {t.s("email-ai-hint", "Highlight part of the message to rewrite only that part.")}
            </p>
            <ul class="pb-pictures" data-pictures=""></ul>
            <p class="dk-rows__do">
                <button type="button" class="dk-btn" data-ai="email-body">{icon(Icon::Sparkles, "size-4")} {t.s("email-ai-body", "Write the message with AI")}</button>
                <label class="dk-btn pb-file">
                    {icon(Icon::ImagePlus, "size-4")}
                    {t.s("email-image-upload", "Add a picture")}
                    <input type="file" class="sr-only" accept="image/png,image/jpeg,image/gif,image/webp" multiple data-mail-files="" aria-label=t.s("field-email-images", "Choose pictures") />
                </label>
                <button type="button" class="dk-btn" data-ai-image="">{t.s("email-ai-picture", "Make a picture with AI")}</button>
                <span class="dk-note" data-picture-count="">{t.with("email-image-count", "{{n}} of {{max}} pictures", &[("n", &"0"), ("max", &"4")])}</span>
            </p>
            <p class="dk-note">
                {t.with("email-body-help", "Plain text. A blank line starts a new paragraph and links are detected. {{name}} is replaced with the reader’s name.", &[("name", &"{{name}}")])}
            </p>
        </section>
    };
    let help = |key: &'static str, said: &'static str, on: bool| view! { <p class="dk-note" data-category-help=key hidden=!on>{said}</p> };
    let kind = view! {
        <fieldset class="dk-form pb-set">
            <legend>{t.s("email-type", "Type")}</legend>
            <div class="pb-choices">
                {radio("category", "announcements", category_name("announcements"), true, false)}
                {radio("category", "product", category_name("product"), false, false)}
                {radio("category", "service", category_name("service"), false, false)}
            </div>
            {help("announcements", t.s("email-category-announcements-desc", "Site news. On by default; people who turned announcement emails off are left out. Nobody gets more than one announcement or product email every 48 hours, or the same message twice."), true)}
            {help("product", t.s("email-category-product-desc", "New games, apps and features. Only people who turned product news on get it. Nobody gets more than one announcement or product email every 48 hours, or the same message twice."), false)}
            {help("service", t.s("email-category-service-desc", "Sent to everyone in the audience, whatever their email settings, with no unsubscribe link. Only for notices people must receive: a security breach, a change to the terms, an outage affecting their account. Still never sent to the same person twice."), false)}
        </fieldset>
    };
    let model =
        |value: &'static str, label: &'static str, have: bool, on: bool| radio("model", value, label, on, !have);
    let first_kimi = !models.deepseek && models.kimi;
    let design = view! {
        <fieldset class="dk-form pb-set" data-design="">
            <legend>{t.s("email-design", "Design")}</legend>
            <p class="dk-note">
                {t.s("email-design-desc", "Let DeepSeek or Kimi lay the email out with the RMH Studios brand: the logo, the Steel colours and type, and the house voice. It chooses the layout; the site draws it, so every design works in every inbox.")}
            </p>
            <div class="pb-choices">
                {model("deepseek", "DeepSeek Flash", models.deepseek, !first_kimi)}
                {model("deepseek-reasoning", "DeepSeek Reasoning", models.reasoning, false)}
                {model("kimi", "Kimi", models.kimi, first_kimi)}
            </div>
            <p class="dk-note" data-model-hint="" hidden>
                {t.s("email-design-reasoning-hint", "Reasoning plans the layout before it writes it: more detail, and it can take a minute or two.")}
            </p>
            <input data-direction="" maxlength="300" dir="auto" placeholder=t.s("email-design-direction", "Direction (optional), for example: dark and calm, or make it feel like a launch") aria-label=t.s("email-design-direction-label", "Art direction") />
            <p class="dk-rows__do">
                <button type="button" class="dk-btn" data-design-run="" data-again=t.s("email-design-again", "Design again") disabled>
                    {t.s("email-design-run", "Design with AI")}
                </button>
                <button type="button" class="dk-btn dk-btn--quiet" data-design-plain="" hidden>{t.s("email-design-plain", "Use the plain layout")}</button>
                <span class="dk-note" data-design-none="" hidden=models.deepseek || models.kimi>{t.s("email-design-unavailable", "This designer is not configured.")}</span>
            </p>
            <p class="dk-note" data-design-said="" hidden data-active=t.s("email-design-active", "This email will be sent with the design. Check it in the preview.") data-stale=t.s("email-design-stale", "The message changed after it was designed. The design still has the old words: design again, or use the plain layout.")></p>
        </fieldset>
    };
    let filter = |name: &'static str, label: &'static str, kind: &'static str, place: &'static str| {
        view! {
            <label class="dk-field">
                <span>{label}</span>
                <input type=kind data-filter=name maxlength="100" min="0" placeholder=place />
            </label>
        }
    };
    let choose = |name: &'static str, label: &'static str, options: [(&'static str, &'static str); 2]| {
        view! {
            <label class="dk-field">
                <span>{label}</span>
                <select data-filter=name>
                    <option value="">{any}</option>
                    {options.map(|(value, said)| view! { <option value=value>{said}</option> })}
                </select>
            </label>
        }
    };
    let yes_no = [("yes", t.s("email-filter-yes", "Yes")), ("no", t.s("email-filter-no", "No"))];
    let search = t.s("email-manual-search", "Search by name, handle or email");
    let audience = view! {
        <fieldset class="dk-form pb-set">
            <legend>{t.s("email-audience", "Audience")}</legend>
            <div class="pb-choices">
                {radio("mode", "all", t.s("email-audience-all", "All users"), true, false)}
                {radio("mode", "filter", t.s("email-audience-filter", "Filter"), false, false)}
                {radio("mode", "manual", t.s("email-audience-manual", "Choose people"), false, false)}
            </div>
            <p class="dk-note" data-mode="all">
                {t.s("email-audience-all-desc", "Every account with an email address. Bots, banned accounts and people who opted out of this type of email are left out.")}
            </p>
            <div data-mode="filter" hidden>
                <div class="dk-form__row">
                    {filter("search", t.s("email-filter-search", "Name, handle or email contains"), "search", "")}
                    {filter("emailDomain", t.s("email-filter-domain", "Email domain"), "text", "example.com")}
                    {filter("joinedAfter", t.s("email-filter-joined-after", "Joined on or after"), "date", "")}
                    {filter("joinedBefore", t.s("email-filter-joined-before", "Joined on or before"), "date", "")}
                    {filter("activeWithinDays", t.s("email-filter-active", "Active in the last (days)"), "number", "")}
                    {filter("inactiveForDays", t.s("email-filter-inactive", "Not seen for at least (days)"), "number", "")}
                    {choose("membership", t.s("email-filter-membership", "Membership"), [("members", t.s("email-filter-members", "Members")), ("non-members", t.s("email-filter-non-members", "Not members"))])}
                    {choose("role", t.s("email-filter-role", "Role"), [("admins", t.s("email-filter-admins", "Admins")), ("non-admins", t.s("email-filter-non-admins", "Not admins"))])}
                    {choose("verifiedBadge", t.s("email-filter-verified-badge", "Verified badge"), yes_no)}
                    {choose("emailVerified", t.s("email-filter-email-verified", "Email address confirmed"), yes_no)}
                    {filter("minFollowers", t.s("email-filter-min-followers", "At least this many followers"), "number", "")}
                    {filter("minPosts", t.s("email-filter-min-posts", "At least this many posts"), "number", "")}
                </div>
                <label class="dk-check">
                    <input type="checkbox" data-filter="includeBanned" />
                    <span>{t.s("email-filter-include-banned", "Include banned accounts")}</span>
                </label>
                <button type="button" class="dk-btn dk-btn--quiet" data-filter-clear="">{t.s("email-filter-clear", "Clear filters")}</button>
            </div>
            <div data-mode="manual" hidden>
                <input type="search" data-people="" placeholder=search aria-label=search autocomplete="off" />
                <ul class="dk-rows" data-results="" data-add=t.s("email-manual-add", "Add") data-added=t.s("email-manual-added", "Added")></ul>
                <p class="pb-label" data-chosen-count="" data-said=t.s("email-manual-selected", "{{count}} selected")></p>
                <ul class="dk-rows" data-chosen="" data-remove=t.s("email-manual-remove", "Remove")></ul>
            </div>
        </fieldset>
    };
    let desktop = t.s("email-preview-desktop", "Desktop");
    let preview = view! {
        <section class="dk-form pb-proof">
            <div class="dk-head">
                <h2>{t.s("email-preview", "Preview")}</h2>
                <div class="pb-choices" role="radiogroup" aria-label=t.s("email-preview-width", "Preview width")>
                    {radio("width", "desktop", desktop, true, false)}
                    {radio("width", "phone", t.s("email-preview-phone", "Phone"), false, false)}
                </div>
            </div>
            <p class="dk-note" data-rendered-subject="" data-said=t.s("email-preview-subject", "Subject: {{subject}}")></p>
            <p class="dk-note" data-rendered-none="">{t.s("email-preview-empty", "Write a subject and a message to see the email.")}</p>
            <iframe class="pb-frame" data-frame="" sandbox="" title=t.s("email-preview-frame", "Email preview") hidden></iframe>
        </section>
    };
    let send = view! {
        <section class="dk-form pb-send" aria-live="polite">
            <p data-count="">{t.s("email-preview-counting", "Counting who will receive this…")}</p>
            <label class="dk-check" data-override="" hidden>
                <input type="checkbox" data-cap="" />
                <span>{t.with("email-override-cap", "Also send to people emailed in the last {{hours}} hours", &[("hours", &HOURS)])}</span>
            </label>
            <ul class="dk-rows" data-sample=""></ul>
            <p class="dk-rows__do">
                <button type="button" class="dk-btn" data-test="" disabled>{t.s("email-send-test", "Send test to me")}</button>
                <button type="button" class="dk-btn dk-btn--primary" data-send-mail="" disabled>{t.s("email-send", "Send")}</button>
            </p>
        </section>
    };
    let words = view! {
        <span
            hidden
            data-mail-words=""
            data-hours=HOURS
            data-none=t.s("email-preview-none", "Choose at least one person.")
            data-counting=t.s("email-preview-counting", "Counting who will receive this…")
            data-count-one=t.s("email-preview-count_one", "{{count}} person will receive this.")
            data-count=t.s("email-preview-count_other", "{{count}} people will receive this.")
            data-opted-out=t.s("email-preview-opted-out_other", "{{count}} more match but opted out of this type of email.")
            data-duplicates=t.s("email-preview-duplicates_other", "{{count}} already received this message.")
            data-throttled=t.with("email-preview-throttled", "{{count}} had an email in the last {{hours}} hours and are left out.", &[("hours", &HOURS), ("count", &"{{count}}")]).into_owned()
            data-includes=t.with("email-preview-override", "Includes people who had an email in the last {{hours}} hours.", &[("hours", &HOURS)]).into_owned()
            data-confirm-title-one=t.s("email-confirm-title_one", "Send to {{count}} person?")
            data-confirm-title=t.s("email-confirm-title_other", "Send to {{count}} people?")
            data-confirm-service=t.s("email-confirm-service", "This is a required notice: it goes to everyone in the audience, including people who turned email off. It cannot be recalled once sent.")
            data-confirm-override=t.with("email-confirm-override", "This goes to people who had an email in the last {{hours}} hours too. An email cannot be recalled once sent.", &[("hours", &HOURS)]).into_owned()
            data-confirm=t.s("email-confirm-desc", "An email cannot be recalled once sent.")
            data-send=t.s("email-send", "Send")
            data-test-sent=t.s("email-test-sent", "Test sent to {{to}}")
            data-test-failed=t.s("email-test-failed", "The test could not be sent")
            data-send-failed=t.s("email-send-failed", "The email could not be sent")
            data-already=t.s("email-already-sending", "This message was just sent. Nothing new was sent.")
            data-queued-one=t.s("email-queued_one", "Sending to {{count}} person")
            data-queued=t.s("email-queued_other", "Sending to {{count}} people")
            data-design-failed=t.s("email-design-failed", "The design could not be made")
            data-upload-failed=t.s("email-image-upload-failed", "Upload failed")
            data-picture-said=t.s("email-image-count_other", "{{n}} of {{max}} pictures")
            data-picture-remove=t.s("email-image-remove", "Remove picture")
            data-rewrite-failed=feed.s("could-not-rewrite", "Could not rewrite")
            data-generate-failed=feed.s("ai-generate-failed", "Failed to generate")
        ></span>
    };
    let sent = desk::section(
        t.s("email-history", "Sent emails"),
        view! { <div data-history="">{history(answers.found(1))}</div> },
    );
    let frame = Frame::of("/admin/email").title(t.s("email-title", "Email"));
    let body = view! {
        <div class="pb-editor" data-mail-desk="">
            <div class="pb-editor__write">{message} {kind} {design} {audience} {send}</div>
            {preview}
            {words}
        </div>
        {sent}
    };
    desk::page(address, answers, frame, body)
}
