//! The Safehouse (`app/routes/strategies/safehouse/*`). What a member may see is what `/api/doctrine/safehouse/*`
//! answers them; a visitor is asked nothing and shown the headings, as React is after its 401.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::i18n::use_t;
use site_ui::icons::Icon;
use site_ui::pages::{Answers, Drawn};

use super::calc::Reactions;
use super::shell::{self, date, ic};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Counts {
    fire: u32,
    based: u32,
    mid: u32,
    cringe: u32,
    trash: u32,
    tung: u32,
}

impl Counts {
    fn list(&self) -> Reactions {
        [self.fire, self.based, self.mid, self.cringe, self.trash, self.tung]
    }
}

#[derive(Deserialize)]
struct Feed {
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    title: String,
    body: String,
    min_tier: String,
    published_at: Option<String>,
    #[serde(default)]
    reactions: Counts,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Drop {
    id: String,
    codename: String,
    public_title: String,
    narrative: Option<String>,
    status: String,
    reactions: Option<Counts>,
}

pub fn feed_ask(_: &Address) -> Vec<String> {
    vec!["/api/doctrine/safehouse/content".into()]
}

pub fn drops_ask(_: &Address) -> Vec<String> {
    vec!["/api/doctrine/safehouse/disclosures".into()]
}

/// A member's answer. None hands the page to React when the app failed to give a member theirs.
fn answer<T: serde::de::DeserializeOwned>(answers: &Answers) -> Option<Option<T>> {
    match answers.0.get(1) {
        None => Some(None),
        Some(said) if said.status == 401 => Some(None),
        Some(_) => answers.found(1).map(Some),
    }
}

pub fn feed(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let data: Option<Feed> = answer(answers)?;
    let none = data.as_ref().is_some_and(|d| d.items.is_empty());
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center gap-2">
                {ic(Icon::Shield, 20, "", shell::ACCENT)}
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("safehouse-title", "The Safehouse")}</h1>
            </div>
            <p class="text-sm" style=shell::MUTED>
                {t.s("safehouse-subtitle", "Classified intelligence. Raw development. Unfiltered process.")}
            </p>
            {none
                .then(|| {
                    view! {
                        <div class="text-center py-16">
                            {ic(Icon::Shield, 32, "mx-auto mb-3 opacity-20", "")}
                            <p class="text-sm text-white/60">{t.s("no-intelligence", "No intelligence available at your clearance level.")}</p>
                            <p class="text-xs text-white/50 mt-1">{t.s("upgrade-tier", "Upgrade your tier to access classified content.")}</p>
                        </div>
                    }
                })}
            <div class="space-y-3">
                {data
                    .map(|d| d.items)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|item| {
                        let (label, color) = match item.kind.as_str() {
                            "DEV_LOG" => ("Dev Log", "#3B82F6"),
                            "BUILD" => ("Build", "#22C55E"),
                            "POSTMORTEM" => ("Postmortem", "#EF4444"),
                            "DECISION" => ("Decision", "#A855F7"),
                            "RAW_FOOTAGE" => ("Raw Footage", "#F59E0B"),
                            "FINANCIAL" => ("Financial", "#14B8A6"),
                            "VOTE" => ("Vote", "#F97316"),
                            _ => ("", "#6B7280"),
                        };
                        let label = if label.is_empty() { item.kind.clone() } else { label.to_owned() };
                        let tier = match item.min_tier.as_str() {
                            "INSIDER" => Some(("Asset".to_owned(), "#F59E0B")),
                            "OPERATOR" => Some(("Operator".to_owned(), "#EF4444")),
                            "PUBLIC" => None,
                            other => Some((other.to_owned(), "#6B7280")),
                        };
                        let counts = item.reactions.list();
                        view! {
                            <article
                                class="rounded-lg p-4 space-y-3 transition-colors hover:bg-white/[0.02]"
                                style="background:var(--doctrine-bg-secondary, #141416);border:1px solid rgba(255,255,255,0.06)"
                            >
                                <div class="flex items-center gap-2 flex-wrap">
                                    <span
                                        class="text-xs md:text-xs font-mono font-bold uppercase px-1.5 py-0.5 rounded"
                                        style=format!("color:{color};background-color:{color}15")
                                    >
                                        {label}
                                    </span>
                                    {tier
                                        .map(|(name, color)| {
                                            view! {
                                                <span
                                                    class="text-xs md:text-xs font-mono px-1.5 py-0.5 rounded"
                                                    style=format!("color:{color};background-color:{color}15")
                                                >
                                                    {name}
                                                </span>
                                            }
                                        })}
                                    {shell::divisive(counts)}
                                    {item
                                        .published_at
                                        .map(|at| view! { <span class="ms-auto text-xs md:text-xs text-white/50">{date(&at, false)}</span> })}
                                </div>
                                <h3 class="text-base font-semibold text-white/90">{item.title}</h3>
                                <p class="text-sm text-white/50 line-clamp-3">{item.body}</p>
                                {shell::reaction_bar(counts, "safehouseId", &item.id)}
                            </article>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    };
    let head = shell::hidden(
        "Safehouse",
        "Work in progress from RMH Strategies, shown to members by clearance level.",
        "/strategies/safehouse",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), Some("safehouse"), false, view))
}

pub fn drops(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let data: Vec<Drop> = answer(answers)?.unwrap_or_default();
    let view = view! {
        <div class="max-w-3xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div>
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("controlled-disclosures", "Controlled Disclosures")}</h1>
                <p class="text-sm mt-1" style=shell::MUTED>
                    {t.s("features-not-released", "Features are not released. They are disclosed.")}
                </p>
            </div>
            <div class="space-y-3">
                {data
                    .into_iter()
                    .map(|d| {
                        let classified = d.status == "CLASSIFIED";
                        let (edge, opacity) = if classified { ("0.03", "0.5") } else { ("0.06", "1") };
                        let tone = if classified { "#52525B" } else if d.status == "TEASED" { "#F59E0B" } else { "#22C55E" };
                        let glyph = match d.status.as_str() {
                            "CLASSIFIED" => Some((Icon::Lock, "text-white/20")),
                            "TEASED" => Some((Icon::EyeOff, "text-amber-400/60")),
                            "DISCLOSED" => Some((Icon::Eye, "text-green-400/60")),
                            _ => None,
                        };
                        let counts = d.reactions.as_ref().map(Counts::list);
                        let react = (d.status == "DISCLOSED").then_some(counts).flatten();
                        view! {
                            <article
                                class="rounded-lg p-4 space-y-2"
                                style=format!(
                                    "background:var(--doctrine-bg-secondary);border:1px solid rgba(255,255,255,{edge});opacity:{opacity}",
                                )
                            >
                                <div class="flex items-center gap-2">
                                    {glyph.map(|(glyph, class)| ic(glyph, 12, class, ""))}
                                    <span class="text-xs font-mono uppercase" style=format!("color:{tone}")>{d.status.clone()}</span>
                                    <span class="text-xs font-mono text-white/50">{d.codename}</span>
                                    {shell::divisive(counts.unwrap_or_default())}
                                </div>
                                <h3 class=if classified {
                                    "text-sm font-semibold text-white/20 blur-sm select-none"
                                } else {
                                    "text-sm font-semibold text-white/90"
                                }>{d.public_title}</h3>
                                {d
                                    .narrative
                                    .filter(|n| !n.is_empty())
                                    .map(|n| view! { <p class="text-xs text-white/60 line-clamp-2">{n}</p> })}
                                {react.map(|counts| shell::reaction_bar(counts, "disclosureId", &d.id))}
                            </article>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    };
    let head = shell::hidden(
        "Safehouse Drops",
        "Features shown to RMH Strategies members before they are announced to anyone else.",
        "/strategies/safehouse/drops",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}

fn recruit_form() -> impl IntoView {
    let t = use_t("c-doctrine");
    let card = "background:var(--doctrine-bg-secondary, #141416)";
    let title = |words: &'static str| {
        view! {
            <h3 class="text-sm font-semibold text-white/80 flex items-center gap-2">
                {ic(Icon::UserPlus, 16, "", "color:var(--doctrine-accent, #F97316)")}
                {words}
            </h3>
        }
    };
    let field = "text-base md:text-sm bg-white/5 border border-white/10 rounded-lg text-white/80 placeholder:text-white/50 focus:outline-none focus:border-white/20";
    let generate = t.s("generate-recruitment-code", "Generate Recruitment Code");
    view! {
        <div data-recruit="">
            <div class="space-y-3 p-4 rounded-lg" style=card data-form="">
                {title(t.s("recruit-an-asset", "Recruit an Asset"))}
                <textarea
                    aria-label=t.s("recruitment-message-label", "Recruitment message")
                    placeholder=t.s("recruitment-message-placeholder", "Write a personal recruitment message...")
                    class=format!("w-full h-28 md:h-24 p-3 resize-none {field}")
                    maxlength="500"
                    data-message=""
                ></textarea>
                <input
                    aria-label=t.s("target-skills-label", "Target skills")
                    placeholder=t.s("target-skills-placeholder", "Target skills (comma-separated): frontend, design, music")
                    class=format!("w-full p-3 md:p-2.5 min-h-11 {field}")
                    data-skills=""
                />
                <button
                    type="button"
                    disabled=""
                    data-generate=""
                    data-busy=t.s("generating", "Generating...")
                    data-idle=generate
                    class="w-full py-3 md:py-2 text-base md:text-sm font-medium rounded-lg transition disabled:opacity-40 min-h-11"
                    style="background:var(--doctrine-accent, #F97316);color:#000"
                >
                    {generate}
                </button>
            </div>
            <div class="space-y-3 p-4 rounded-lg" style=card data-made="" hidden="">
                {title(t.s("recruitment-link-generated", "Recruitment Link Generated"))}
                <div class="flex items-center gap-2">
                    <code class="flex-1 text-xs font-mono text-white/60 bg-white/5 p-2 rounded truncate" data-link=""></code>
                    <button
                        type="button"
                        data-copy=""
                        aria-label=t.s("copy-link", "Copy link")
                        data-copy-word=t.s("copy-link", "Copy link")
                        data-copied-word=t.s("link-copied", "Link copied")
                        class="rounded hover:bg-white/10 transition-colors size-11 shrink-0 flex items-center justify-center"
                    >
                        <span data-to-copy="" style="display:contents">{ic(Icon::Copy, 16, "text-white/60", "")}</span>
                        <span data-was-copied="" style="display:none">{ic(Icon::Check, 16, "text-green-400", "")}</span>
                    </button>
                </div>
                <button
                    type="button"
                    data-another=""
                    class="text-sm md:text-xs text-white/60 hover:text-white/90 transition-colors min-h-11 md:min-h-0 flex items-center"
                >
                    {t.s("generate-another", "Generate another")}
                </button>
            </div>
        </div>
    }
}

pub fn recruit(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("r-strategies");
    let steps = [
        t.s("recruit-step-1", "1. Generate a personalized invite link with a custom message"),
        t.s("recruit-step-2", "2. Share the link with your target recruit"),
        t.s("recruit-step-3", "3. When they join, you earn 50 XP per signup"),
        t.s("recruit-step-4", "4. If they convert to a paid tier, you earn 200 XP"),
        t.s("recruit-step-5", "5. Links expire after 30 days or max uses"),
    ];
    let view = view! {
        <div class="max-w-2xl mx-auto px-4 py-6 space-y-6 pb-20 md:pb-6">
            <div class="flex items-center gap-2">
                {ic(Icon::UserPlus, 20, "", shell::ACCENT)}
                <h1 class="text-xl font-bold" style=shell::HEADING>{t.s("asset-recruitment", "Asset Recruitment")}</h1>
            </div>
            <p class="text-base md:text-sm" style=shell::MUTED>
                {t.s("recruit-description", "You don't sign up for this. You're recruited. Generate personalized invite links for targets whose skills would strengthen the coalition.")}
            </p>
            {recruit_form()}
            <div class="rounded-lg p-4 space-y-2" style=shell::PANEL>
                <h3 class="text-sm md:text-xs font-mono uppercase tracking-wider text-white/60">
                    {t.s("how-recruitment-works", "How Recruitment Works")}
                </h3>
                <ul class="text-sm md:text-xs text-white/50 space-y-1.5 md:space-y-1">
                    {steps.map(|step| view! { <li>{step}</li> }).collect_view()}
                </ul>
            </div>
        </div>
    };
    let head = shell::hidden(
        "Safehouse Recruiting",
        "Invite people to RMH Strategies with a personal link, and earn XP when they join.",
        "/strategies/safehouse/recruit",
    );
    shell::page(head, shell::frame(shell::sahur_of(answers), None, false, view))
}
