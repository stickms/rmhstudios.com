//! How the community works: AutoMod (`ModAutomod.tsx`), flairs, rules, posting rules (`ModSettings.tsx`), onboarding
//! and related communities.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Here, answer, said, submit, switch};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::pages::Answers;
use crate::ui::button::{Size, Variant};

/// What `extras` holds at `key`, or nothing.
fn extra<T: serde::de::DeserializeOwned + Default>(here: &Here, key: &str) -> T {
    here.ctx.extras.get(key).and_then(|value| T::deserialize(value).ok()).unwrap_or_default()
}

/// A delete button that is only its picture.
fn trash(act: &'static str, label: &str) -> AnyView {
    let label = label.to_owned();
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            class=Variant::Ghost.class(Size::IconSm)
            data-act=act
            aria-label=label.clone()
            title=label
        >
            {icon(Icon::Trash2, "h-4 w-4")}
        </button>
    }
    .into_any()
}

/* ── AutoMod ─────────────────────────────────────────────────────────────── */

const AUTOMOD_MAX: usize = 25;
const KINDS: [&str; 6] = ["text", "image", "gif", "poll", "link", "quote"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Conditions {
    account_age_lt_days: Option<usize>,
    keywords: Option<Vec<String>>,
    link_domains: Option<Vec<String>>,
    post_kinds: Option<Vec<String>>,
    no_avatar: Option<bool>,
}

#[derive(Deserialize)]
struct AutoRule {
    id: String,
    name: String,
    enabled: bool,
    action: String,
    #[serde(default)]
    conditions: Conditions,
}

#[derive(Deserialize, Default)]
struct AutoRules {
    rules: Vec<AutoRule>,
}

fn kind_label(kind: &str) -> &'static str {
    let t = use_t("f-communities-plus");
    match kind {
        "text" => t.s("kind-text", "Text"),
        "image" => t.s("kind-image", "Image"),
        "gif" => t.s("kind-gif", "GIF"),
        "poll" => t.s("kind-poll", "Poll"),
        "link" => t.s("kind-link", "Link"),
        _ => t.s("kind-quote", "Quote"),
    }
}

fn described(c: &Conditions) -> String {
    let t = use_t("f-communities-plus");
    let mut parts: Vec<String> = Vec::new();
    if let Some(days) = c.account_age_lt_days.filter(|n| *n > 0) {
        let words = t.count("automod-d-age", "account younger than {{n}} day", "account younger than {{n}} days", days);
        parts.push(words.replace("{{n}}", &days.to_string()));
    }
    if let Some(words) = &c.keywords {
        parts.push(t.with("automod-d-keywords", "contains {{list}}", &[("list", &words.join(", "))]).into_owned());
    }
    if let Some(domains) = &c.link_domains {
        parts.push(t.with("automod-d-domains", "links to {{list}}", &[("list", &domains.join(", "))]).into_owned());
    }
    if let Some(kinds) = &c.post_kinds {
        let list = kinds.iter().map(|k| kind_label(k)).collect::<Vec<_>>().join(", ");
        parts.push(t.with("automod-d-kinds", "post kind {{list}}", &[("list", &list)]).into_owned());
    }
    if c.no_avatar == Some(true) {
        parts.push(t.s("automod-d-avatar", "no profile picture").to_owned());
    }
    parts.join(" + ")
}

fn auto_rule(rule: AutoRule) -> AnyView {
    let t = use_t("f-communities-plus");
    let action = match rule.action.as_str() {
        "remove" => t.s("automod-action-remove", "Remove"),
        "hold" => t.s("automod-action-hold", "Hold for review"),
        _ => t.s("automod-action-flag", "Flag"),
    };
    let what = described(&rule.conditions);
    let enable = t.with("automod-enable", "Enable rule {{name}}", &[("name", &rule.name)]).into_owned();
    view! {
        <li class="md-row md-row--rule" data-id=rule.id>
            <button
                type="button"
                role="switch"
                aria-checked=rule.enabled.to_string()
                aria-label=enable
                data-slot="switch"
                data-switch="rule"
                class=crate::ui::history::switch_class(rule.enabled)
            >
                <span aria-hidden="true" class=crate::ui::history::thumb_class(rule.enabled)></span>
            </button>
            <div>
                <p>
                    <strong dir="auto">{rule.name}</strong>
                    " "
                    <span class="t-meta">"· " {action}</span>
                </p>
                <p class="t-meta">{what}</p>
            </div>
            {trash("rule-delete", t.s("automod-delete", "Delete rule"))}
        </li>
    }
    .into_any()
}

pub(super) fn automod(_here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("f-communities-plus");
    let rules = answer::<AutoRules>(answers, 0).unwrap_or_default().rules;
    let count = rules.len();
    let heading = t
        .count("automod-new", "New rule ({{count}} of {{max}})", "New rule ({{count}} of {{max}})", count)
        .replace("{{max}}", &AUTOMOD_MAX.to_string());
    let kinds = KINDS
        .into_iter()
        .map(|value| {
            view! {
                <label class="md-check">
                    <input type="checkbox" name="kind" value=value />
                    {kind_label(value)}
                </label>
            }
        })
        .collect_view();
    let rows = rules.into_iter().map(auto_rule).collect_view();
    let name = t.s("automod-name-ph", "Rule name");
    view! {
        {said(
            t.s(
                "automod-intro",
                "Rules run on every new post and comment from non-mods. A rule matches when all of its conditions do. If several match, the strictest action wins.",
            ),
        )}
        <div data-live="rules"><ul class="md-rows">{rows}</ul></div>
        <form
            class="md-form"
            data-form="automod"
            data-max=AUTOMOD_MAX
            data-fail=t.s("automod-save-error", "Couldn't save the rule")
        >
            <h3 class="t-heading" data-live="count" data-count=count>{heading}</h3>
            <input data-slot="input" class="md-field" name="name" maxlength="60" required="" dir="auto" placeholder=name aria-label=name />
            <div class="md-two">
                <label class="md-label">
                    {t.s("automod-action", "Then")}
                    <select data-slot="select" class="md-field" name="action">
                        <option value="flag">{t.s("automod-action-flag-full", "Flag it for review (stays visible)")}</option>
                        <option value="hold" selected="">
                            {t.s("automod-action-hold-full", "Hold it for review (hidden until approved)")}
                        </option>
                        <option value="remove">{t.s("automod-action-remove-full", "Remove it")}</option>
                    </select>
                </label>
                <label class="md-label">
                    {t.s("automod-applies", "Applies to")}
                    <select data-slot="select" class="md-field" name="applies">
                        <option value="both">{t.s("automod-applies-both", "Posts and comments")}</option>
                        <option value="posts">{t.s("automod-applies-posts", "Posts only")}</option>
                        <option value="comments">{t.s("automod-applies-comments", "Comments only")}</option>
                    </select>
                </label>
            </div>
            <p class="t-label">{t.s("automod-when", "When all of these match")}</p>
            <label class="md-label">
                {t.s("automod-age", "Account is younger than (days)")}
                <input data-slot="input" class="md-field" type="number" min="1" max="3650" name="age" />
            </label>
            <label class="md-label">
                {t.s("automod-keywords", "Contains any keyword (comma or line separated)")}
                <textarea data-slot="textarea" class="md-field" rows="2" name="keywords" dir="auto"></textarea>
            </label>
            <label class="md-label">
                {t.s("automod-domains", "Links to any of these domains")}
                <textarea data-slot="textarea" class="md-field" rows="2" name="domains" dir="ltr"></textarea>
            </label>
            <fieldset class="md-checks">
                <legend class="t-meta">{t.s("automod-kinds", "Post is one of these kinds")}</legend>
                {kinds}
            </fieldset>
            {switch("avatar", false, t.s("automod-no-avatar", "Author has no profile picture"), None)}
            <div class="md-acts">{submit(Variant::Default, t.s("automod-add", "Add rule"), true)}</div>
        </form>
    }
    .into_any()
}

/* ── Flairs ──────────────────────────────────────────────────────────────── */

const FLAIR_MAX: usize = 20;

#[derive(Deserialize)]
struct Flair {
    id: String,
    name: String,
    color: String,
}

const CHIP: &str =
    "inline-flex max-w-full items-center rounded-full border px-2 py-0.5 text-rem-70 font-semibold leading-none ";

/// `FLAIR_CHIP_CLASSES` of `lib/communities/plus.ts`.
fn chip_colour(color: &str) -> &'static str {
    match color {
        "success" => "bg-site-success/15 text-site-success border-site-success/30",
        "warning" => "bg-site-warning/15 text-site-warning border-site-warning/30",
        "danger" => "bg-site-danger/15 text-site-danger border-site-danger/30",
        "neutral" => "bg-site-surface text-site-text-muted border-site-border",
        _ => "bg-site-bg-subtle text-site-accent border-site-accent/30",
    }
}

fn chip(name: &str, color: &str) -> AnyView {
    let name = name.to_owned();
    view! { <span class=[CHIP, chip_colour(color)].concat()><span class="truncate">{name}</span></span> }.into_any()
}

pub(super) fn flairs(here: &Here) -> AnyView {
    let t = use_t("f-communities-plus");
    let flairs: Vec<Flair> = extra(here, "flairs");
    let count = flairs.len();
    let rows = flairs
        .into_iter()
        .map(|flair| {
            let delete = t.with("flair-delete", "Delete flair {{name}}", &[("name", &flair.name)]).into_owned();
            view! {
                <li class="md-row md-row--acts" data-id=flair.id>
                    {chip(&flair.name, &flair.color)}
                    {trash("flair-delete", &delete)}
                </li>
            }
        })
        .collect_view();
    let colours = [
        ("accent", t.s("flair-color-accent", "Accent")),
        ("success", t.s("flair-color-success", "Green")),
        ("warning", t.s("flair-color-warning", "Amber")),
        ("danger", t.s("flair-color-danger", "Red")),
        ("neutral", t.s("flair-color-neutral", "Neutral")),
    ]
    .into_iter()
    .map(|(value, label)| {
        view! {
            <label class="md-colour">
                <input type="radio" name="color" value=value checked=value == "accent" aria-label=label />
                <span class=[CHIP, chip_colour(value)].concat()>
                    <span class="truncate" data-sample=label>{label}</span>
                </span>
            </label>
        }
    })
    .collect_view();
    let counted = t
        .count("flair-count", "{{count}} of {{max}} flairs", "{{count}} of {{max}} flairs", count)
        .replace("{{max}}", &FLAIR_MAX.to_string());
    let name = t.s("flair-name-ph", "Flair name");
    view! {
        {said(
            t.s(
                "flair-intro",
                "Flairs label posts (Guide, Bug, Art). Members pick one when posting and can filter the feed by flair.",
            ),
        )}
        <div data-live="flairs" data-fail=t.s("flair-delete-error", "Couldn't delete the flair")>
            <ul class="md-rows">{rows}</ul>
        </div>
        <form class="md-form" data-form="flair" data-fail=t.s("flair-save-error", "Couldn't save the flair")>
            <input data-slot="input" class="md-field" name="name" maxlength="24" required="" dir="auto" placeholder=name aria-label=name />
            <div class="md-colours" role="radiogroup" aria-label=t.s("flair-color", "Flair colour")>{colours}</div>
            <div class="md-acts">
                <span class="t-meta" data-live="count">{counted}</span>
                {submit(Variant::Default, t.s("flair-add", "Add flair"), true)}
            </div>
        </form>
    }
    .into_any()
}

/* ── Rules ───────────────────────────────────────────────────────────────── */

const RULES_MAX: usize = 15;

#[derive(Deserialize)]
struct CommunityRule {
    id: String,
    title: String,
    description: Option<String>,
}

fn move_button(act: &'static str, picture: Icon, label: &str, off: bool) -> AnyView {
    let label = label.to_owned();
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            class=Variant::Ghost.class(Size::IconSm)
            data-act=act
            aria-label=label.clone()
            title=label
            disabled=off
        >
            {icon(picture, "h-4 w-4")}
        </button>
    }
    .into_any()
}

/// A rule being edited. The browser numbers the rows again after a move.
fn rule_row(id: &str, at: usize, count: usize, title: &str, description: &str) -> AnyView {
    let ui = use_t("c-ui");
    let up = ui.with("move-up", "Move up{{name}}", &[("name", &"")]).into_owned();
    let down = ui.with("move-down", "Move down{{name}}", &[("name", &"")]).into_owned();
    let t = use_t("community-rules");
    let n = at + 1;
    let title_name = t.with("title-label", "Title of rule {{n}}", &[("n", &n)]).into_owned();
    let about_name = t.with("description-label", "Description of rule {{n}}", &[("n", &n)]).into_owned();
    let delete = t.with("delete", "Delete rule {{n}}", &[("n", &n)]).into_owned();
    view! {
        <li class="md-row md-edit" data-rule=id.to_owned()>
            <span class="md-edit__grip" data-grip="" aria-hidden="true">{icon(Icon::GripVertical, "h-4 w-4")}</span>
            <span class="md-edit__n t-meta" data-n="">{n}</span>
            <div>
                <input
                    data-slot="input"
                    class="md-field"
                    data-title=""
                    dir="auto"
                    maxlength="60"
                    value=title.to_owned()
                    placeholder=t.s("title-ph", "Rule title")
                    aria-label=title_name
                />
                <textarea
                    data-slot="textarea"
                    class="md-field"
                    data-about=""
                    dir="auto"
                    rows="2"
                    maxlength="500"
                    placeholder=t.s("description-ph", "Description (optional)")
                    aria-label=about_name
                    inner_html=crate::calc::html::esc(description)
                ></textarea>
            </div>
            <div class="md-edit__acts">
                {move_button("up", Icon::ChevronUp, &up, at == 0)}
                {move_button("down", Icon::ChevronDown, &down, n >= count)}
                {trash("rule-remove", &delete)}
            </div>
        </li>
    }
    .into_any()
}

pub(super) fn rules(here: &Here) -> AnyView {
    let t = use_t("community-rules");
    let rules: Vec<CommunityRule> = extra(here, "rules");
    let agree: bool = extra(here, "rulesRequireAgreement");
    let count = rules.len();
    let rows = rules
        .iter()
        .enumerate()
        .map(|(at, rule)| rule_row(&rule.id, at, count, &rule.title, rule.description.as_deref().unwrap_or_default()))
        .collect_view();
    let counted = t
        .count("count", "{{count}} of {{max}} rules", "{{count}} of {{max}} rules", count)
        .replace("{{max}}", &RULES_MAX.to_string());
    view! {
        {said(
            t.s(
                "intro",
                "Rules are shown in the sidebar and to people who join. Members can report a post for breaking one.",
            ),
        )}
        <div
            data-rules=""
            data-max=RULES_MAX
            data-title-label=t.s("title-label", "Title of rule {{n}}")
            data-about-label=t.s("description-label", "Description of rule {{n}}")
            data-delete-label=t.s("delete", "Delete rule {{n}}")
            data-counted=t.s("count_other", "{{count}} of {{max}} rules")
            data-saved=t.s("saved", "Rules saved")
            data-fail=t.s("save-error", "Couldn't save the rules")
        >
            {switch("agreement", agree, t.s("require-agreement", "Require agreement on join"), None)}
            <p class="t-meta" data-empty="" hidden=count > 0>{t.s("empty", "No rules yet. Add the first one below.")}</p>
            <ol class="md-rows" data-list="">{rows}</ol>
            <template data-new="">{rule_row("", 0, 1, "", "")}</template>
            <div class="md-acts">
                <span class="t-meta" data-rule-count="">{counted}</span>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="rule-add"
                    disabled={count >= RULES_MAX}
                >
                    {t.s("add", "Add rule")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Sm)
                    data-act="rules-save"
                    disabled=""
                >
                    {t.s("save", "Save rules")}
                </button>
            </div>
        </div>
    }
    .into_any()
}

/* ── Posting rules ───────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default)]
struct Verification {
    level: String,
    value: i64,
}

pub(super) fn settings(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("f-communities-plus");
    let log = use_t("community-modlog");
    let alt = use_t("community-alt-text");
    let verification: Verification = extra(here, "verification");
    let level = if verification.level.is_empty() { "none".to_owned() } else { verification.level };
    let value = verification.value.max(1);
    let flair: bool = extra(here, "flairRequired");
    let public: bool = extra(here, "publicModLog");
    let described: bool = extra(here, "requireImageAlt");
    let threshold: i64 = extra(here, "starThreshold");
    let levels = [
        ("none", t.s("verif-none", "Any member")),
        ("email", t.s("verif-email", "Members with a verified email")),
        ("account_age", t.s("verif-account-age", "Accounts older than N days")),
        ("member_age", t.s("verif-member-age", "Members for at least N minutes")),
    ]
    .into_iter()
    .map(|(v, label)| view! { <option value=v selected=v == level>{label}</option> })
    .collect_view();
    let days = level == "account_age";
    let dated = days || level == "member_age";
    let owner = here.ctx.role.as_deref() == Some("ADMIN");
    let ownership = owner.then(|| super::schedule::handover(here, answers));
    view! {
        <form
            class="md-form"
            data-form="settings"
            data-saved=t.s("settings-saved", "Settings saved")
            data-fail=t.s("settings-error", "Couldn't save the settings")
        >
            <label class="md-label">
                <strong>{t.s("verif-title", "Who can post and comment")}</strong>
                <select data-slot="select" class="md-field" name="level">{levels}</select>
            </label>
            <label class="md-label" data-value="" hidden=!dated>
                <span data-days="" hidden=!days>{t.s("verif-days", "Days (1 to 365)")}</span>
                <span data-minutes="" hidden=days>{t.s("verif-minutes", "Minutes (1 to 43200)")}</span>
                <input
                    data-slot="input"
                    class="md-field"
                    type="number"
                    name="value"
                    min="1"
                    max=if days { "365" } else { "43200" }
                    value=value
                />
            </label>
            <p class="t-meta">
                {t
                    .s(
                        "verif-note",
                        "Mods and admins are always exempt. Members who do not meet the requirement see why in the composer.",
                    )}
            </p>
            {switch(
                "flairRequired",
                flair,
                t.s("flair-required-title", "Require a flair on every post"),
                Some(t.s("flair-required-note", "Define at least one flair first.")),
            )}
            {switch(
                "publicModLog",
                public,
                log.s("public-switch-title", "Public moderation log"),
                Some(
                    log
                        .s(
                            "public-switch-note",
                            "Members can see removals and approvals with their rule and reason. Moderators and members are never named.",
                        ),
                ),
            )}
            {switch(
                "requireImageAlt",
                described,
                alt.s("setting-title", "Images need a description"),
                Some(
                    alt
                        .s(
                            "setting-note",
                            "A post with an image and no description is refused, moderators included. Posts made earlier are not changed.",
                        ),
                ),
            )}
            <label class="md-label">
                <strong>{t.s("star-title", "Hall of fame threshold (⭐ reactions)")}</strong>
                <input data-slot="input" class="md-field" type="number" name="threshold" min="1" max="100" value=threshold />
            </label>
            <div class="md-acts">{submit(Variant::Default, t.s("settings-save", "Save settings"), false)}</div>
        </form>
        {ownership}
    }
    .into_any()
}

/* ── Onboarding ──────────────────────────────────────────────────────────── */

const QUESTIONS_MAX: usize = 5;
const OPTIONS_MAX: usize = 6;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Choice {
    label: String,
    role_tag: Option<String>,
    flair_ids: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Question {
    prompt: String,
    options: Vec<Choice>,
}

#[derive(Deserialize, Default)]
struct Questions {
    questions: Vec<Question>,
}

fn choice(choice: &Choice, at: usize, removable: bool, flairs: &[Flair]) -> AnyView {
    let t = use_t("f-communities-plus");
    let n = at + 1;
    let follows = (!flairs.is_empty()).then(|| {
        let chips = flairs
            .iter()
            .map(|flair| {
                let on = choice.flair_ids.contains(&flair.id);
                view! {
                    <button
                        type="button"
                        class="md-follow"
                        data-act="follow"
                        data-flair=flair.id.clone()
                        aria-pressed=on.to_string()
                    >
                        {self::chip(&flair.name, &flair.color)}
                    </button>
                }
            })
            .collect_view();
        view! {
            <div class="md-inline">
                <span class="t-meta">{t.s("onb-follow", "Follows flairs:")}</span>
                {chips}
            </div>
        }
    });
    view! {
        <div class="md-choice" data-option="">
            <div class="md-inline">
                <input
                    data-slot="input"
                    class="md-field"
                    data-label=""
                    dir="auto"
                    maxlength="40"
                    value=choice.label.clone()
                    placeholder=t.s("onb-option-ph", "Answer option")
                    aria-label=t.with("onb-option-label", "Option {{n}}", &[("n", &n)]).into_owned()
                />
                <input
                    data-slot="input"
                    class="md-field"
                    data-role=""
                    dir="auto"
                    maxlength="24"
                    value=choice.role_tag.clone().unwrap_or_default()
                    placeholder=t.s("onb-role-ph", "Role label (optional)")
                    aria-label=t.s("onb-role-label", "Role label")
                />
                <span data-removable="" hidden=!removable>
                    {trash("option-remove", t.s("onb-remove-option", "Remove option"))}
                </span>
            </div>
            {follows}
        </div>
    }
    .into_any()
}

fn question(q: &Question, at: usize, flairs: &[Flair]) -> AnyView {
    let t = use_t("f-communities-plus");
    let n = at + 1;
    let removable = q.options.len() > 2;
    let options = q.options.iter().enumerate().map(|(k, o)| choice(o, k, removable, flairs)).collect_view();
    view! {
        <fieldset class="md-question" data-question="">
            <div class="md-inline">
                <input
                    data-slot="input"
                    class="md-field"
                    data-prompt=""
                    dir="auto"
                    maxlength="140"
                    value=q.prompt.clone()
                    placeholder=t.s("onb-question-ph", "Which games do you play?")
                    aria-label=t.with("onb-question-label", "Question {{n}}", &[("n", &n)]).into_owned()
                />
                {trash("question-remove", t.s("onb-remove-question", "Remove question"))}
            </div>
            <div data-options="">{options}</div>
            <div>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="option-add"
                    disabled={q.options.len() >= OPTIONS_MAX}
                >
                    {icon(Icon::Plus, "h-4 w-4")}
                    {t.s("onb-add-option", "Add option")}
                </button>
            </div>
        </fieldset>
    }
    .into_any()
}

pub(super) fn onboarding(here: &Here, answers: &Answers) -> AnyView {
    let t = use_t("f-communities-plus");
    let flairs: Vec<Flair> = extra(here, "flairs");
    let questions = answer::<Questions>(answers, 0).unwrap_or_default().questions;
    let count = questions.len();
    let ready =
        questions.iter().all(|q| !q.prompt.trim().is_empty() && q.options.iter().all(|o| !o.label.trim().is_empty()));
    let blank = Question { prompt: String::new(), options: vec![Choice::default(), Choice::default()] };
    let rows = questions.iter().enumerate().map(|(at, q)| question(q, at, &flairs)).collect_view();
    view! {
        {said(
            t.s(
                "onb-intro",
                "New members see these right after joining. An option can give the member a role label (shown on their entry in Top contributors; labels never carry permissions) and make them follow flairs, so their feed leads with those posts. Saving replaces earlier questions and answers.",
            ),
        )}
        <div
            data-onboarding=""
            data-max=QUESTIONS_MAX
            data-max-options=OPTIONS_MAX
            data-question-label=t.s("onb-question-label", "Question {{n}}")
            data-option-label=t.s("onb-option-label", "Option {{n}}")
            data-saved=t.s("onb-saved", "Questions saved")
            data-fail=t.s("onb-save-error", "Couldn't save the questions")
        >
            <div data-list="">{rows}</div>
            <template data-new="">{question(&blank, 0, &flairs)}</template>
            <template data-new-option="">{choice(&Choice::default(), 0, true, &flairs)}</template>
            <div class="md-acts">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="question-add"
                    disabled={count >= QUESTIONS_MAX}
                >
                    {icon(Icon::Plus, "h-4 w-4")}
                    {t.s("onb-add-question", "Add question")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Sm)
                    data-act="onboarding-save"
                    disabled=!ready
                >
                    {t.s("onb-save", "Save questions")}
                </button>
            </div>
        </div>
    }
    .into_any()
}

/* ── Related communities ─────────────────────────────────────────────────── */

const SISTERS_MAX: usize = 5;

#[derive(Deserialize)]
struct Sister {
    slug: String,
}

pub(super) fn related(here: &Here) -> AnyView {
    let t = use_t("f-communities-plus");
    let sisters: Vec<Sister> = extra(here, "sisters");
    let fields = (0..SISTERS_MAX.max(sisters.len()))
        .map(|at| {
            let value = sisters.get(at).map(|s| s.slug.clone()).unwrap_or_default();
            view! {
                <input
                    data-slot="input"
                    class="md-field"
                    name="slug"
                    dir="ltr"
                    maxlength="64"
                    value=value
                    placeholder=t.s("sisters-ph", "community-name")
                    aria-label=t.with("sisters-label", "Related community {{n}}", &[("n", &(at + 1))]).into_owned()
                />
            }
        })
        .collect_view();
    view! {
        <form
            class="md-form"
            data-form="sisters"
            data-saved=t.s("sisters-saved", "Related communities saved")
            data-fail=t.s("sisters-error", "Couldn't save the links")
        >
            {said(
                t.s(
                    "sisters-intro",
                    "Enter the short name from a community address (the part after /c/). Links go one way; if the other community links back, both show a Mutual mark. Private communities cannot be linked.",
                ),
            )}
            {fields}
            <div class="md-acts">{submit(Variant::Default, t.s("sisters-save", "Save related communities"), false)}</div>
        </form>
    }
    .into_any()
}
