//! /sohumbum (`components/sohumbum/SohumBumPage.tsx`); `browser/extras/bum.rs` counts down and keeps the storm.

use std::time::SystemTime;

use leptos::prelude::*;
use site_ui::Address;
use site_ui::calc::html::esc;
use site_ui::i18n::use_t;
use site_ui::icons::Icon;
use site_ui::pages::{Answers, Drawn, Head, drawn};

use super::sized;

pub const TITLE: &str = "Is Sohum Joshi A Bum Yet? | RMH Studios";
pub const DESCRIPTION: &str = "A standing review of the four terms Sohum Joshi set himself, and the time remaining to meet them. Countdown to January 1st, 2030.";

/// Midnight, January 1st 2030, US Eastern, and the day the pledge went on the record, in seconds.
const DEADLINE: i64 = 1_893_474_000;
const PLEDGE_MADE: i64 = 1_767_502_800;

/// Days, hours, minutes and seconds of what is left.
fn left(seconds: i64) -> [i64; 4] {
    let s = seconds.max(0);
    [s / 86_400, s % 86_400 / 3600, s % 3600 / 60, s % 60]
}

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("r-sohumbum");
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let nav: String = [
        ("employment", t.s("nav-employment", "Employment")),
        ("rizz", t.s("nav-rizz", "Rizz")),
        ("dependents", t.s("nav-dependents", "Dependents")),
        ("assets", t.s("nav-assets", "Assets")),
    ]
    .iter()
    .map(|(id, label)| format!(r##"<a href="#{id}" class="sohumbum-nav__link">{}</a>"##, esc(label)))
    .collect();
    let labels = [
        t.s("unit-days", "Days"),
        t.s("unit-hours", "Hours"),
        t.s("unit-minutes", "Minutes"),
        t.s("unit-seconds", "Seconds"),
    ];
    let boxes: String = left(DEADLINE - now)
        .iter()
        .zip(labels)
        .map(|(value, label)| {
            format!(
                r#"<div class="sohumbum-box"><span class="sohumbum-box__value">{value:02}</span><p class="sohumbum-box__label">{}</p></div>"#,
                esc(label)
            )
        })
        .collect();
    let terms: String = [
        ("employment", t.s("term-1-claim", "He will get a job."), t.s("term-1-status", "No progress"), t.s("term-1-note", "His résumé was last revised in 2021. It lists Microsoft Word twice — once under Skills and once under Software — and closes on the line \"detail-orientated\". Four applications have been submitted since the pledge, three of them to the same posting, which has since been filled by somebody else. He describes his present situation as \"between opportunities\", a construction that requires a prior opportunity.")),
        ("rizz", t.s("term-2-claim", "He will get a girl."), t.s("term-2-status", "Unverified"), t.s("term-2-note", "The subject reports an ongoing situation. The situation has been ongoing for nineteen months and has not, at time of review, involved a second party. His longest recorded conversation with a woman he is not related to ran four minutes, took place at a Chipotle, and concerned the chicken. He maintains that she started it. She did. She was taking his order.")),
        ("dependents", t.s("term-3-claim", "He will not have three baby mamas and be failing to pay child support."), t.s("term-3-status", "Disputed"), t.s("term-3-note", "The subject puts this figure at zero and has volunteered it, unprompted, on two separate occasions as evidence of good character. This page notes that it is the least impressive way anybody has ever cleared a bar. It further notes that a man cannot fail to pay child support on an annual income of zero dollars — the money has to exist before it can go unpaid. Meeting a requirement by having no means to breach it is not compliance. It is a rounding error.")),
        ("assets", t.s("term-4-claim", "He will not live at home. He will own a house."), t.s("term-4-status", "No progress"), t.s("term-4-note", "He continues to reside in the finished basement of a house he does not own, under a lease he has described in writing as \"implied\". His down-payment fund stands at $312.00, down from $340.00 after a Steam sale he has declined to discuss. He has, however, viewed forty-one listings in neighbourhoods he could not afford in either of two lifetimes, and has twice used the phrase \"when I close\".")),
    ]
    .iter()
    .map(|(id, claim, status, note)| {
        format!(
            r#"<li id="{id}" class="sohumbum-pledge__item"><span class="sohumbum-pledge__claim">{}</span><span class="sohumbum-pledge__status">{}</span><span class="sohumbum-pledge__note">{}</span></li>"#,
            esc(claim),
            esc(status),
            esc(note)
        )
    })
    .collect();
    let figures: String = [
        (t.s("fig-applications", "Applications submitted since the pledge"), "4"),
        (t.s("fig-duplicates", "Of those, sent to the same posting"), "3"),
        (t.s("fig-interviews", "Interviews granted"), "0"),
        (t.s("fig-unread", "Unread recruiter emails"), "1,284"),
        (t.s("fig-commute", "Commute, bed to desk"), "1.4 m"),
        (t.s("fig-rent", "Rent paid, lifetime"), "$0.00"),
        (t.s("fig-fund", "Down-payment fund"), "$312.00"),
        (t.s("fig-claimed", "Dependents claimed"), "0"),
        (t.s("fig-supported", "Dependents supported"), "0"),
        (t.s("fig-hours", "Hours logged in games on this website, same period"), "2,190"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (label, value))| {
        let subject = if i == 0 { r#" class="sohumbum-standings__subject""# } else { "" };
        format!("<li{subject}>{} — <span>{value}</span></li>", esc(label))
    })
    .collect();
    let deadline = if now >= DEADLINE {
        t.s("deadline-passed", "The countdown has reached zero. The pledge was made in front of witnesses and the terms were his own. The results are below.")
    } else {
        t.s("deadline", "When this countdown reaches zero on January 1st, 2030, Sohum Joshi will have met all four terms of his pledge or he will not have. He set the terms. He set the date. Nobody asked him to.")
    };
    let elapsed = t.count(
        "elapsed",
        "Days elapsed since the pledge: {{count}}. Terms met: none.",
        "Days elapsed since the pledge: {{count}}. Terms met: none.",
        usize::try_from((now - PLEDGE_MADE) / 86_400).unwrap_or(0),
    );
    let body = format!(
        r##"<div class="sohumbum-flash" aria-hidden="true"></div><canvas class="sohumbum-lightning" aria-hidden="true"></canvas><nav class="sohumbum-nav" aria-label="{nav_label}"><div class="sohumbum-nav__inner">{nav}<button type="button" class="sohumbum-nav__sound" data-on="false" aria-pressed="false" data-sound-on="{sound_on}" data-sound-off="{sound_off}" aria-label="{sound_on}">{off}</button><template data-on-icon="">{on}</template><template data-off-icon="">{off}</template></div></nav><main class="sohumbum-main"><h1 class="sohumbum-title">{title}</h1><div class="sohumbum-countdown" role="timer" aria-label="{count_label}" data-until="{DEADLINE}" data-passed="{passed}">{boxes}</div><div class="sohumbum-body"><p>{deadline}</p><p>{quote}</p><h2>{terms_heading}</h2><ol class="sohumbum-pledge">{terms}</ol><h2>{figures_heading}</h2><ol class="sohumbum-standings">{figures}</ol><p>{elapsed}</p><h2>{bio_heading}</h2><p>{bio1}</p><p>{bio2}</p><p>{bio3} <a href="/u/superflameaura">{profile}</a> {and} <a href="/arcade?sub=leaderboard">{standings}</a> {bio4}</p><p>{bio5}</p></div></main><footer class="sohumbum-footer"><div class="sohumbum-footer__inner"><p>{colophon}</p></div></footer>"##,
        nav_label = esc(t.s("nav-label", "Sections")),
        sound_on = esc(t.s("sound-on", "Unmute thunder")),
        sound_off = esc(t.s("sound-off", "Mute thunder")),
        on = sized(Icon::Volume2, 18),
        off = sized(Icon::VolumeX, 18),
        title = esc(t.s("title", "Is Sohum Joshi A Bum Yet?")),
        count_label = esc(t.s("countdown-label", "Time remaining until January 1st, 2030")),
        deadline = esc(deadline),
        passed = esc(t.s("deadline-passed", "The countdown has reached zero. The pledge was made in front of witnesses and the terms were his own. The results are below.")),
        quote = esc(t.s("pledge-quote", "\"By January 1st 2030 I'll have a job, I'll have a girl, I won't have three baby mamas out here failing to pay child support, and I won't be living at home — I'll own a house. Write it down.\"")),
        terms_heading = esc(t.s("terms-heading", "The Four Terms")),
        figures_heading = esc(t.s("figures-heading", "The Numbers")),
        elapsed = esc(&elapsed),
        bio_heading = esc(t.s("bio-heading", "Who Is Sohum Joshi?")),
        bio1 = esc(t.s("bio-1", "Sohum Joshi is a man of enormous stated ambition and no observable output. He is twenty-something, unemployed first by circumstance and then by preference, and holds firm opinions on markets he has never participated in, relationships he has never had, and property he has never owned. He speaks about his future in the present tense. He has never once been early.")),
        bio2 = esc(t.s("bio-2", "He is not a bad person. He is a bum. Those are two different findings and this page is only qualified to make the second one. The terms above are his, verbatim, and the deadline is his too — this page simply keeps time.")),
        bio3 = esc(t.s("bio-3", "A full account of his activity here — the posts, the placements, the two thousand one hundred and ninety hours — is public and open to review.")),
        profile = esc(t.s("bio-profile-link", "His profile")),
        and = esc(t.s("bio-and", "and")),
        standings = esc(t.s("bio-leaderboard-link", "the standings")),
        bio4 = esc(t.s("bio-4", "update continuously and have never once updated in his favour.")),
        bio5 = esc(t.s("bio-5", "This review runs until January 1st, 2030. It can be ended early. He knows how.")),
        colophon = esc(t.s("colophon", "Reviewed quarterly. Figures are self-reported except where corroborated by the subject's own posting history. The subject has been informed of the address of this page and retains an unconditional right of reply, which he has exercised once, by logging off. This review closes on January 1st, 2030, or on the day all four terms are met, whichever comes first.")),
    );
    let head = Head {
        title: TITLE.into(),
        description: DESCRIPTION.into(),
        path: address.path.to_string(),
        hidden: true,
        ..Head::default()
    };
    Some(drawn(view! { <div class="sohumbum" data-odds-bum="" inner_html=body></div> })?.with_head(head))
}
