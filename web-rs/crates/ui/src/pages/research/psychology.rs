//! /rmh-research/psychology (`PsychologyPage.tsx`): the research behind how the site behaves, as a report.

use leptos::prelude::*;

use super::psychology_data::{CREDIT_CHANGES, Finding, GROUPS, PEOPLE, Person};
use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::pages::{Answers, Drawn, drawn};

/// The first letter of the first and the last word that starts with a capital.
fn initials(name: &str) -> String {
    let capital = |c: char| c.is_ascii_uppercase() || ('À'..='Ž').contains(&c);
    let words: Vec<&str> =
        name.split(|c: char| c.is_whitespace() || c == '&').filter(|w| w.chars().next().is_some_and(capital)).collect();
    let first = |w: Option<&&str>| w.and_then(|w| w.chars().next());
    first(words.first()).into_iter().chain(first(words.last())).collect::<String>().to_uppercase()
}

fn portrait(person: &'static Person) -> impl IntoView {
    let picture = match &person.portrait {
        Some(p) => view! {
            <img
                src=["/images/psychology/", person.id, ".webp"].concat()
                alt=""
                width=p.width
                height=p.height
                loading="lazy"
                decoding="async"
            />
        }
        .into_any(),
        None => view! { <span aria-hidden="true" class="pp-psy-init">{initials(person.name)}</span> }.into_any(),
    };
    view! { <span class="pp-psy-pic">{picture}</span> }
}

fn finding(t: T, own: T, item: &'static Finding, n: String) -> impl IntoView {
    let people: Vec<&'static Person> =
        item.people.iter().filter_map(|id| PEOPLE.iter().find(|p| p.id == *id)).collect();
    let names = people.iter().map(|p| [p.name, ", ", p.years].concat()).collect::<Vec<_>>().join(" · ");
    let link = item.link.map(|(to, key, english)| {
        view! { <div class="pp-actline">{kit::act(to.to_owned(), t.s(key, english), false)}</div> }
    });
    let credits = people
        .iter()
        .filter_map(|p| p.portrait.as_ref().map(|photo| (p.name, photo)))
        .map(|(name, photo)| {
            let by = own
                .with("pp-psy-photo-by", "{{name}}, photo by {{author}}", &[("name", &name), ("author", &photo.author)])
                .into_owned();
            view! {
                <span>{by}", "<a href=photo.source rel="noopener noreferrer" target="_blank">{photo.license}</a></span>
            }
        })
        .collect_view();
    view! {
        <li>
            <span class="pp-row-n">{n}</span>
            <div>
                <div class="pp-psy-row" id=["psy-", item.id].concat()>
                    <div class="pp-psy-pics">{people.iter().map(|p| portrait(p)).collect_view()}</div>
                    <div class="pp-psy-text">
                        <h3 class="pp-psy-title">{t.s(item.title.0, item.title.1)}</h3>
                        <p class="pp-psy-people">{names}</p>
                        <p class="pp-psy-finding">{t.s(item.body.0, item.body.1)}</p>
                        <p class="pp-psy-where">{t.s(item.place.0, item.place.1)}</p>
                        {link}
                        <p class="pp-psy-credit">{credits}</p>
                    </div>
                </div>
            </div>
        </li>
    }
}

/// "01", in the reader's digits.
fn pad(n: usize) -> String {
    let figure = kit::fig(n as i64);
    if n < 10 { [kit::fig(0), figure].concat() } else { figure }
}

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("psychology");
    let own = words();
    let blots = own.s("rr-cr-blots", "Inkblots 1 to 10");
    let credits = t.s("credits-title", "Image credits");
    let contents_word = own.s("pp-contents", "Contents");
    let contents = GROUPS
        .iter()
        .map(|g| (g.id, t.s(g.title.0, g.title.1)))
        .chain([("psy-blots", blots), ("psy-credits", credits)])
        .enumerate()
        .map(|(i, (id, label))| {
            view! {
                <li>
                    <span class="pp-row-n">{kit::fig(i as i64 + 1)}</span>
                    <div>{kit::act(["#", id].concat(), label, false)}</div>
                </li>
            }
        })
        .collect_view();
    let groups = GROUPS
        .iter()
        .map(|g| {
            let rows = g.items.iter().enumerate().map(|(i, item)| finding(t, own, item, pad(i + 1))).collect_view();
            kit::part(
                t.s(g.title.0, g.title.1),
                g.id,
                true,
                view! {
                    <p class="pp-psy-intro">{t.s(g.intro.0, g.intro.1)}</p>
                    <ol class="pp-rows pp-rows--numbered">{rows}</ol>
                },
            )
        })
        .collect_view();
    let plates = (1..=10)
        .map(|n| {
            let src = format!("/images/rmh-research/blots/plate-{n}.webp");
            view! { <li><img src=src alt="" width="300" height="300" loading="lazy" decoding="async" /></li> }
        })
        .collect_view();
    let page = kit::body(view! {
        {kit::record(kit::Record {
            kind: own.s("pp-report-kind", "Report").to_owned(),
            title: t.s("title", "Psychology").to_owned(),
            lines: vec![
                t.s("subtitle", "The research behind how this site behaves, and the people who did it.").into_any(),
                t.s(
                        "intro",
                        "A lot of how RMH Studios works comes from a century of psychology research. This page names each idea, the people behind it, what it says, and exactly where you meet it here. It also lists the techniques we have chosen not to use, because the same research can be turned against the people it describes.",
                    )
                    .into_any(),
            ],
            actions: Some(kit::act("#contents".to_owned(), contents_word, false)),
            ..kit::Record::default()
        })}
        {kit::part(contents_word, "contents", true, view! { <ol class="pp-rows pp-rows--numbered">{contents}</ol> })}
        {groups}
        {kit::part(
            blots,
            "psy-blots",
            true,
            view! {
                <figure class="pp-psy-blots">
                    <ul class="pp-psy-blot-row">{plates}</ul>
                    <figcaption>
                        {own.s(
                            "pp-cr-blots-text",
                            "Hermann Rorschach, Psychodiagnostik, 1921. Public domain, from Wikimedia Commons. Turned to grey, levels set and toned, and cut to a square.",
                        )}
                    </figcaption>
                </figure>
            },
        )}
        {kit::part(
            credits,
            "psy-credits",
            false,
            view! {
                <p>
                    {t.s(
                        "credits-intro",
                        "Portraits are from Wikimedia Commons. Where no freely licensed photograph exists, the page shows initials instead.",
                    )}
                    " "
                    {CREDIT_CHANGES}
                </p>
            },
        )}
    });
    drawn(frame(Sheet::new("psychology"), page))
}
