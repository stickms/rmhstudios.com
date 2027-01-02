//! A list page as a document (`paper/PlaceSheet.tsx`): the placard, the sheets in the order the wall hangs them, the
//! way back with Previous and Next, and what only the document has.

use leptos::prelude::*;

use super::{kit, words};

/// One sheet of the list (`SiloRecord` with its target).
#[derive(Default)]
pub struct Face {
    pub href: String,
    pub title: String,
    /// The small label ("Paper"); empty for a door of the lobby.
    pub kind: String,
    pub meta: String,
    pub note: String,
    /// A choice in force (a sort, a filter).
    pub current: bool,
    /// `choice`, `leaf` or `place`.
    pub role: &'static str,
}

/// A way to a neighbour: its address and title.
pub type Way = (String, String);

pub enum State {
    Ready(Vec<Face>),
    Loading,
    /// The sentence of a place that did not load; the sheet asks again.
    Failed(String),
    Empty(String),
}

pub struct Place {
    pub title: String,
    /// The placard's kind word; a list called what it is leaves it out.
    pub kind: String,
    /// The label of the list in the margin column.
    pub label: String,
    /// The typed line under the title.
    pub line: String,
    pub state: State,
    pub back: Vec<Way>,
    pub prev: Option<Way>,
    pub next: Option<Way>,
}

fn face(sheet: Face) -> impl IntoView {
    view! {
        <li class="pp-home-sheet" data-role=sheet.role data-current=sheet.current.then_some("")>
            <a class="pp-home-face" href=sheet.href aria-current=sheet.current.then_some("true")>
                <bdi dir="auto" class="pp-home-title">{sheet.title}</bdi>
                <span class="pp-home-typed">
                    <span class="pp-home-kind">{sheet.kind}</span>
                    {(!sheet.meta.is_empty()).then(|| view! { <bdi dir="auto" class="pp-home-meta">{sheet.meta}</bdi> })}
                    {(!sheet.note.is_empty()).then(|| view! { <bdi dir="auto" class="pp-home-note">{sheet.note}</bdi> })}
                </span>
            </a>
        </li>
    }
}

fn pager_row(way: Way, word: &'static str) -> impl IntoView {
    view! {
        <li class="pp-home-sheet">
            <a class="pp-home-face" href=way.0>
                <span class="pp-home-typed"><span class="pp-home-kind">{word}</span></span>
                <bdi dir="auto" class="pp-home-title">{way.1}</bdi>
            </a>
        </li>
    }
}

pub fn place(place: Place, extra: impl IntoView + 'static) -> AnyView {
    let t = words();
    let Place { title, kind, label, line, state, back, prev, next } = place;
    let list = match state {
        State::Ready(sheets) => view! {
            <ul class="pp-rows pp-home-list" aria-label=label.clone()>{sheets.into_iter().map(face).collect_view()}</ul>
        }
        .into_any(),
        State::Loading => view! { {kit::loading(4, None)} }.into_any(),
        State::Failed(sentence) => view! { {kit::failed(&sentence)} }.into_any(),
        State::Empty(sentence) => kit::empty(sentence, None),
    };
    let way = (!back.is_empty() || prev.is_some() || next.is_some()).then(|| {
        view! {
            <nav class="pp-part pp-home-sec pp-place-way" aria-label=t.s("pp-pl-way", "Neighbouring places")>
                <div class="pp-part-body">
                    <ul class="pp-rows pp-home-list">
                        {back
                            .into_iter()
                            .take(3)
                            .map(|(href, title)| view! {
                                <li class="pp-home-sheet">
                                    <a class="pp-home-face" href=href><bdi dir="auto" class="pp-home-title">{title}</bdi></a>
                                </li>
                            })
                            .collect_view()}
                        {prev.map(|way| pager_row(way, t.s("pp-previous", "Previous")))}
                        {next.map(|way| pager_row(way, t.s("pp-next", "Next")))}
                    </ul>
                </div>
            </nav>
        }
    });
    view! {
        <div class="pp-body pp-place">
            {kit::record(kit::Record {
                kind: if kind.is_empty() { title.clone() } else { kind },
                title,
                typed: (!line.is_empty()).then(|| line.into_any()),
                ..kit::Record::default()
            })}
            {kit::part(&label, "", false, list)}
            {way}
            {extra}
        </div>
    }
    .into_any()
}
