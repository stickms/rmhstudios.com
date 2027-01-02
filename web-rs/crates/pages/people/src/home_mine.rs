//! What Home has for a member alone: "Pick up where you left off" (`components/feed/ResumeRail.tsx`), drawn with the page
//! since it stands above the posts, and the question of the day (`components/posts-plus/QotdCard.tsx`), a part the
//! browser asks for once it is idle and puts some way down the feed.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Size, Variant};

/// Hick's law: the few most recent, not a shelf of them.
const ROWS: usize = 3;

#[derive(Deserialize, Default)]
pub struct Unfinished {
    cards: Vec<Card>,
}

#[derive(Deserialize)]
struct Card {
    kind: String,
    title: String,
    /// Leads into what was left, not to the section it is in.
    href: String,
    #[serde(default)]
    progress: Option<f64>,
    state: Vec<Stopped>,
}

/// One fact about where the reader stopped, for each language to say in its own way.
#[derive(Deserialize)]
struct Stopped {
    at: String,
    value: f64,
}

/// Nothing when nothing is unfinished. `browser/home/mine.rs` hides it when asked to; `lib/prepaint/margin-lists.ts`
/// keeps it hidden from the first frame after that.
pub fn resume(found: Unfinished) -> Option<AnyView> {
    if found.cards.is_empty() {
        return None;
    }
    let t = use_t("feed");
    let rows = found.cards.into_iter().take(ROWS).map(row).collect_view();
    let hide = t.s("resume-hide", "Hide this section");
    let view = view! {
        <section
            class="spine-item home-resume"
            data-dot="false"
            data-home-resume=""
            data-hidden=t.s("resume-hidden", "Hidden on this device")
            data-undo=t.s("undo", "Undo")
            aria-labelledby="resume-title"
        >
            <div class="flex items-center justify-between gap-2 pb-1">
                <h2 id="resume-title" class="t-label">
                    {t.s("resume-title", "Pick up where you left off")}
                </h2>
                <span role="presentation" class="relative inline-flex">
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="ghost"
                        data-size="icon-sm"
                        data-act="resume-hide"
                        class=Variant::Ghost.class(Size::IconSm)
                        aria-label=hide
                    >
                        {icon(Icon::X, "")}
                    </button>
                </span>
            </div>
            <ul aria-label=t.s("resume-rail-label", "Unfinished games, books and drafts")>{rows}</ul>
        </section>
    };
    Some(view.into_any())
}

fn row(card: Card) -> impl IntoView {
    let t = use_t("feed");
    let mark = match card.kind.as_str() {
        "game" => Icon::Gamepad2,
        "watch" => Icon::CirclePlay,
        "draft" => Icon::FileText,
        "deck" => Icon::Layers,
        "book" => Icon::BookOpen,
        _ => Icon::History,
    };
    let detail = card.state.iter().filter_map(|state| said(t, state)).collect::<Vec<_>>().join(" · ");
    let path = card.href.split(['?', '#']).next().unwrap_or_default();
    let href = [&localized(path), &card.href[path.len()..]].concat();
    let title = if card.kind == "book" {
        use_t("reading-sync")
            .with("resume-continue", "Continue reading {{title}}", &[("title", &card.title)])
            .into_owned()
    } else {
        card.title
    };
    let done = card.progress.map(|part| {
        let part = part.clamp(0.0, 1.0);
        view! {
            <span
                class="block h-1 w-16 shrink-0 overflow-hidden rounded-site-sm bg-site-bg-subtle"
                role="progressbar"
                aria-valuemin="0"
                aria-valuemax="100"
                aria-valuenow=((part * 100.0).round() as u8).to_string()
                aria-label=t.s("resume-progress", "Progress")
            >
                <span
                    aria-hidden="true"
                    class="block h-full w-full origin-left bg-site-text rtl:origin-right"
                    style=format!("transform:scaleX({part:.3})")
                ></span>
            </span>
        }
    });
    view! {
        <li class="border-b border-site-border last:border-b-0">
            <a href=href class="flex min-w-0 items-center gap-3 py-2.5">
                {icon(mark, "size-4 shrink-0 text-site-text-muted")}
                <span class="flex min-w-0 flex-1 flex-col gap-1">
                    <span class="t-body truncate font-medium text-site-text" dir="auto">
                        {title}
                    </span>
                    {(!detail.is_empty()).then(|| view! { <span class="t-meta truncate">{detail}</span> })}
                </span>
                {done}
            </a>
        </li>
    }
}

fn said(t: T, Stopped { at, value }: &Stopped) -> Option<String> {
    let value = *value;
    let count = value.max(0.0) as usize;
    let text = match at.as_str() {
        "level" => t.with("resume-level", "Level {{value}}", &[("value", &value)]),
        "day" => t.with("resume-day", "Day {{value}}", &[("value", &value)]),
        "wave" => t.with("resume-wave", "Wave {{value}}", &[("value", &value)]),
        "percent" => t.with("resume-percent", "{{value}}% read", &[("value", &value)]),
        "score" => t.count("resume-score", "{{count}} point", "{{count}} points", count),
        "due" => t.count("resume-due", "{{count}} card due", "{{count}} cards due", count),
        "words" => t.count("resume-words", "{{count}} word", "{{count}} words", count),
        "timeLeft" => {
            let minutes = (value / 60.0).round().max(1.0) as usize;
            t.count("resume-time-left", "{{count}}m left", "{{count}}m left", minutes)
        }
        "scheduled" => {
            let when = Moment::from_ms(value as i64).day(Day::Short);
            t.with("resume-scheduled", "Scheduled {{when}}", &[("when", &when)])
        }
        _ => return None,
    };
    Some(text.into_owned())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    day_key: String,
    text: String,
    answer_count: usize,
    my_answers: u64,
}

pub fn question_asks(_: &Address) -> Vec<String> {
    vec!["/api/qotd/today".to_owned()]
}

/// The whole card leads to the question's page, where an answer is a reply; hiding it for the day is all else it does.
pub fn question(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Today { day_key, text, answer_count, my_answers } = answers.found(0)?;
    let t = use_t("f-posts-plus");
    let answered = my_answers > 0;
    let act = if answered {
        t.s("qotd-see-replies", "See the replies")
    } else if answer_count > 0 {
        t.s("qotd-answer", "Answer")
    } else {
        t.s("qotd-be-first", "Be the first to answer")
    };
    let mut facts = if answer_count > 0 {
        t.count("qotd-answer-count", "{{n}} answer", "{{n}} answers", answer_count)
            .replace("{{n}}", &answer_count.to_string())
    } else {
        t.s("qotd-no-answers", "No answers yet").to_owned()
    };
    if answered {
        facts.push_str(" · ");
        facts.push_str(t.s("qotd-answered", "You answered today"));
    }
    let hide = t.s("qotd-dismiss", "Hide today's question");
    drawn(view! {
        <article class="spine-item lq-qotd" data-dot="false" data-qotd=day_key>
            <a href=localized("/qotd") class="lq-qotd__pool">
                <span class="lq-qotd__kicker">{t.s("qotd-card-label", "Question of the day")}</span>
                <h3 class="lq-qotd__q" dir="auto">
                    {text}
                </h3>
                <span class="lq-qotd__row">
                    <span class="lq-release__cta">{act}</span>
                    <span class="lq-qotd__facts">{facts}</span>
                </span>
            </a>
            <div class="lq-qotd__hide">
                <button type="button" data-slot="feed-action" data-act="qotd-hide" title=hide class="feed-action">
                    {icon(Icon::X, "feed-action__icon")}
                    <span class="sr-only">{hide}</span>
                </button>
            </div>
        </article>
    })
}
