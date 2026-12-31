//! What a sheet is made of (`paper/Sheet.tsx`, `lists.tsx`, `controls.tsx`, `SourceCredits.tsx`, `AskField.tsx`): the
//! same classes, so `paper.css` sets it. The behaviour of each is in `browser/research/`, found by its `data-rr-*`.

use leptos::prelude::*;

use super::words;
use crate::calc::research::{author_href, figure, paper_href, reader_href};
use crate::i18n::{Locale, T};

/// The grid every sheet's content sits in.
pub fn body(children: impl IntoView + 'static) -> AnyView {
    view! { <div class="pp-body">{children}</div> }.into_any()
}

/// The placard: the kind over a rule, the sheet's one heading, up to two lines, the typed line, stamps and the acts.
#[derive(Default)]
pub struct Record {
    pub kind: String,
    pub title: String,
    pub lines: Vec<AnyView>,
    pub typed: Option<AnyView>,
    pub stamps: Option<AnyView>,
    pub actions: Option<AnyView>,
}

pub fn record(record: Record) -> impl IntoView {
    let Record { kind, title, lines, typed, stamps, actions } = record;
    // An index sheet is called what it is: the kind is not printed again over a title that says the same.
    let same = title.trim().to_lowercase() == kind.trim().to_lowercase();
    view! {
        <header class="pp-record">
            {(!same).then(|| view! { <p class="pp-kind">{kind}</p> })}
            <h1 class="pp-title">{title}</h1>
            {lines.into_iter().take(2).map(|line| view! { <p class="pp-line">{line}</p> }).collect_view()}
            {typed.map(|typed| view! { <p class="pp-line pp-line--typed">{typed}</p> })}
            {stamps.map(|stamps| view! { <div class="pp-stamps">{stamps}</div> })}
            {actions.map(|actions| view! { <div class="pp-actline">{actions}</div> })}
        </header>
    }
}

/// One row of the sheet: its name in the margin column.
pub fn part(label: &str, id: &str, wide: bool, children: impl IntoView + 'static) -> AnyView {
    let class = if wide { "pp-part pp-part--wide" } else { "pp-part" };
    let head = (!id.is_empty()).then(|| [id, "-h"].concat());
    view! {
        <section class=class id=(!id.is_empty()).then(|| id.to_owned()) aria-labelledby=head.clone()>
            <h2 class="pp-part-label" id=head.clone()>{label.to_owned()}</h2>
            <div class="pp-part-body">{children}</div>
        </section>
    }
    .into_any()
}

/// A word or two, underlined, that leads somewhere.
pub fn act(to: String, label: impl IntoView + 'static, primary: bool) -> AnyView {
    view! { <a class="pp-act" href=to data-primary=primary.then_some("")>{label}</a> }.into_any()
}

/// An act that opens another site in a new tab.
pub fn out(to: String, label: impl IntoView + 'static) -> AnyView {
    view! { <a class="pp-act" href=to target="_blank" rel="noopener noreferrer">{label}</a> }.into_any()
}

pub fn stamp(alert: bool, word: impl IntoView + 'static) -> AnyView {
    view! { <span class="pp-stamp" data-tone=if alert { "alert" } else { "note" }>{word}</span> }.into_any()
}

/// A block with a rule at its start, a stamp and a sentence or two.
pub fn notice(mark: Option<&'static str>, alert: bool, children: impl IntoView + 'static) -> AnyView {
    view! {
        <div class="pp-notice" data-tone=if alert { "stamp" } else { "ink" } role="note">
            {mark.map(|mark| view! { <div class="pp-notice-stamp">{stamp(alert, mark)}</div> })}
            {children}
        </div>
    }
    .into_any()
}

/// Copy `text`, saying so for two seconds. `what` names it for a screen reader.
pub fn copy(text: String, what: &str) -> impl IntoView + use<> {
    let t = words();
    let word = t.s("pp-copy", "Copy");
    let named = (!what.is_empty()).then(|| t.with("pp-copy-what", "Copy {{what}}", &[("what", &what)]).into_owned());
    view! {
        <span class="pp-copy">
            <button
                type="button"
                class="pp-act"
                data-rr-copy=text
                data-copied=t.s("pp-copied", "Copied")
                data-failed=t.s("pp-copy-failed", "Not copied. Select the text.")
                aria-label=named
            >
                {word}
            </button>
            <span class="pp-vh" role="status" aria-live="polite"></span>
        </span>
    }
}

/// A list of rows separated by a hair.
pub fn rows(label: Option<&str>, numbered: bool, rows: impl IntoView + 'static) -> AnyView {
    let class = if numbered { "pp-rows pp-rows--numbered" } else { "pp-rows" };
    view! { <ul class=class aria-label=label.map(str::to_owned)>{rows}</ul> }.into_any()
}

/// "Not loaded", one sentence, and "Try again", which loads the page anew.
pub fn failed(sentence: &str) -> impl IntoView + use<> {
    let t = words();
    let here = use_context::<crate::Address>().map(|a| a.whole()).unwrap_or_default();
    view! {
        <div class="pp-failed" role="alert">
            {stamp(true, t.s("pp-not-loaded", "Not loaded"))}
            <p>{sentence.to_owned()}</p>
            <a class="pp-act" href=here data-no-ahead="">{t.s("rr-retry", "Try again")}</a>
        </div>
    }
}

/// One sentence in italic and at most one act.
pub fn empty(sentence: impl IntoView + 'static, act: Option<AnyView>) -> AnyView {
    view! { <div class="pp-empty"><p>{sentence}</p>{act}</div> }.into_any()
}

/// Lines where the text will be, and the word "Loading".
pub fn loading(lines: usize, label: Option<&str>) -> impl IntoView + use<> {
    let t = words();
    let word = label.map_or_else(|| t.s("pp-loading", "Loading").to_owned(), str::to_owned);
    view! {
        <div class="pp-loading" aria-busy="true" role="status">
            <span class="pp-loading-word">{word}</span>
            {(0..lines.clamp(3, 6)).map(|_| view! { <span class="pp-loading-line" aria-hidden="true"></span> }).collect_view()}
        </div>
    }
}

/// "Previous", "Page 2 of 50", "Next".
pub fn pager(page: u32, pages: Option<u32>, previous: Option<String>, next: Option<String>) -> impl IntoView {
    let t = words();
    let place = match pages.filter(|p| *p > 0) {
        Some(pages) => t.with("pp-page-of", "Page {{page}} of {{pages}}", &[("page", &page), ("pages", &pages)]),
        None => t.with("pp-page", "Page {{page}}", &[("page", &page)]),
    };
    view! {
        <nav class="pp-pager" aria-label=t.s("pp-pager", "Pages")>
            {previous.map(|to| act(to, t.s("pp-previous", "Previous"), false))}
            <span class="pp-pager-place">{place.into_owned()}</span>
            {next.map(|to| act(to, t.s("pp-next", "Next"), false))}
        </nav>
    }
}

/// The names of OpenAlex's 26 fields, else the name the source sent (`labels.ts`).
pub fn field_name(t: T, id: i64, given: &str) -> String {
    let key = ["rr-field-", &id.to_string()].concat();
    let english = FIELDS.iter().find(|(f, _)| *f == id).map(|(_, name)| *name);
    english.map_or_else(|| given.to_owned(), |english| t.s(&key, english).to_owned())
}

pub fn domain_name(t: T, id: i64) -> &'static str {
    match id {
        1 => t.s("rr-domain-1", "Life Sciences"),
        2 => t.s("rr-domain-2", "Social Sciences"),
        3 => t.s("rr-domain-3", "Physical Sciences"),
        4 => t.s("rr-domain-4", "Health Sciences"),
        _ => "",
    }
}

/// The CSS domain key (`data-domain`).
pub fn domain_key(id: i64) -> Option<&'static str> {
    ["life", "social", "physical", "health"].get(usize::try_from(id - 1).ok()?).copied()
}

pub const FIELDS: [(i64, &str); 26] = [
    (11, "Agricultural and Biological Sciences"),
    (12, "Arts and Humanities"),
    (13, "Biochemistry, Genetics and Molecular Biology"),
    (14, "Business, Management and Accounting"),
    (15, "Chemical Engineering"),
    (16, "Chemistry"),
    (17, "Computer Science"),
    (18, "Decision Sciences"),
    (19, "Earth and Planetary Sciences"),
    (20, "Economics, Econometrics and Finance"),
    (21, "Energy"),
    (22, "Engineering"),
    (23, "Environmental Science"),
    (24, "Immunology and Microbiology"),
    (25, "Materials Science"),
    (26, "Mathematics"),
    (27, "Medicine"),
    (28, "Neuroscience"),
    (29, "Nursing"),
    (30, "Pharmacology, Toxicology and Pharmaceutics"),
    (31, "Physics and Astronomy"),
    (32, "Psychology"),
    (33, "Social Sciences"),
    (34, "Veterinary"),
    (35, "Dentistry"),
    (36, "Health Professions"),
];

/// The reader's digits.
pub fn fig(n: i64) -> String {
    figure(Locale::current().code, n)
}

/// What a paper's row shows. `id` is the source's address; `landing` where it goes without one.
#[derive(Default)]
pub struct PaperRow {
    pub id: String,
    pub landing: Option<String>,
    /// Where the title leads when the paper has no address of its own.
    pub to: Option<String>,
    pub title: String,
    pub authors: Vec<String>,
    pub more_authors: bool,
    pub line: String,
    /// A free copy the site's reader may open.
    pub readable: bool,
    /// Acts at the row's end besides "Read here" (Keep, Remove).
    pub extra: Option<AnyView>,
    /// The number in the margin.
    pub n: Option<String>,
}

pub fn paper_row(row: PaperRow) -> impl IntoView {
    let t = words();
    let to = paper_href(&row.id, row.landing.as_deref()).or(row.to);
    let read = row.readable.then(|| reader_href(&row.id)).flatten();
    let title = if row.title.trim().is_empty() { t.s("rr-untitled", "Untitled").to_owned() } else { row.title };
    let names: Vec<String> = row.authors.into_iter().filter(|a| !a.is_empty()).collect();
    let et_al = (row.more_authors || names.len() > 3).then(|| [" ", t.s("rr-et-al", "et al.")].concat());
    let shown = names.len().min(3);
    let title = view! { <bdi dir="auto">{title}</bdi> };
    let title = match to {
        Some(to) => view! { <a href=to>{title}</a> }.into_any(),
        None => title.into_any(),
    };
    view! {
        <li>
            {row.n.map(|n| view! { <span class="pp-row-n">{n}</span> })}
            <div class="pp-paper-row">
                <p class="pp-paper-title">{title}</p>
                {(shown > 0).then(|| view! {
                    <p class="pp-paper-authors">
                        {names
                            .into_iter()
                            .take(3)
                            .enumerate()
                            .map(|(i, name)| view! { <span>{(i > 0).then_some(", ")}<bdi dir="auto">{name}</bdi></span> })
                            .collect_view()}
                        {et_al}
                    </p>
                })}
                {(!row.line.is_empty()).then(|| view! { <p class="pp-row-typed">{row.line}</p> })}
                {(read.is_some() || row.extra.is_some()).then(|| view! {
                    <div class="pp-row-end">
                        {read.map(|to| act(to, t.s("rr-xrow-read", "Read here"), false))}
                        {row.extra}
                    </div>
                })}
            </div>
        </li>
    }
}

/// A researcher as a row.
pub fn person_row(
    id: &str,
    name: &str,
    institution: Option<String>,
    line: String,
    extra: Option<AnyView>,
) -> impl IntoView + use<> {
    view! {
        <li>
            <div class="pp-person-row">
                <p class="pp-paper-title"><a href=author_href(id)><bdi dir="auto">{name.to_owned()}</bdi></a></p>
                {institution.map(|i| view! { <p class="pp-person-inst"><bdi dir="auto">{i}</bdi></p> })}
                {(!line.is_empty()).then(|| view! { <p class="pp-row-typed">{line}</p> })}
                {extra}
            </div>
        </li>
    }
}

/// A `dl` of label and value. `copy` puts Copy on the value and sets it in the typed hand.
pub struct Fact {
    pub label: String,
    pub value: AnyView,
    pub copy: Option<String>,
    pub typed: bool,
}

pub fn facts(rows: Vec<Fact>) -> impl IntoView {
    view! {
        <dl class="pp-dl">
            {rows
                .into_iter()
                .map(|row| {
                    let typed = (row.typed || row.copy.is_some()).then_some("");
                    let value = match row.copy {
                        Some(text) => view! {
                            <span class="pp-dl-value"><span>{row.value}</span>{copy(text, &row.label)}</span>
                        }
                        .into_any(),
                        None => row.value,
                    };
                    view! { <div class="pp-dl-row"><dt>{row.label}</dt><dd data-typed=typed>{value}</dd></div> }
                })
                .collect_view()}
        </dl>
    }
}

/// A real table, its caption under it. Below 640px one of more than three columns is stacked by CSS from `data-label`.
/// `numeric` says which columns are numbers; the first column names its row.
pub fn table(caption: &str, columns: &[&str], numeric: &[bool], rows: Vec<Vec<AnyView>>) -> impl IntoView + use<> {
    let stack = (columns.len() > 3).then_some("");
    let labels: Vec<String> = columns.iter().map(|c| (*c).to_owned()).collect();
    let numeric = numeric.to_vec();
    let num = move |i: usize| numeric.get(i).copied().unwrap_or(false).then_some("");
    view! {
        <div class="pp-table-wrap">
            <table class="pp-table" data-stack=stack>
                <caption>{caption.to_owned()}</caption>
                <thead>
                    <tr>{labels.iter().enumerate().map(|(i, c)| view! { <th scope="col" data-num=num(i)>{c.clone()}</th> }).collect_view()}</tr>
                </thead>
                <tbody>
                    {rows
                        .into_iter()
                        .map(|row| view! {
                            <tr>
                                {row
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, cell)| {
                                        if i == 0 {
                                            view! { <th scope="row">{cell}</th> }.into_any()
                                        } else {
                                            view! { <td data-label=labels.get(i).cloned() data-num=num(i)>{cell}</td> }.into_any()
                                        }
                                    })
                                    .collect_view()}
                            </tr>
                        })
                        .collect_view()}
                </tbody>
            </table>
        </div>
    }
}

/// One series of bars: its name and `(label, value, link)`.
pub struct Series {
    pub name: String,
    pub values: Vec<(String, i64, Option<String>)>,
}

/// The one figure (`Bars`), `up` in columns or across in lines, with its table beside it in the page, which "As a
/// table" shows.
pub fn bars(
    up: bool,
    series: Vec<Series>,
    unit: &str,
    caption: &str,
    id: &str,
    label_heading: Option<&str>,
) -> impl IntoView + use<> {
    bars_scaled(false, up, series, unit, caption, id, label_heading)
}

/// [`bars`], with each series on a scale of its own when `each` (which the caption must say).
pub fn bars_scaled(
    each: bool,
    up: bool,
    series: Vec<Series>,
    unit: &str,
    caption: &str,
    id: &str,
    label_heading: Option<&str>,
) -> impl IntoView + use<> {
    let t = words();
    let mut labels: Vec<String> = Vec::new();
    for (label, _, _) in series.iter().flat_map(|s| &s.values) {
        if !labels.contains(label) {
            labels.push(label.clone());
        }
    }
    let top = series.iter().flat_map(|s| &s.values).map(|v| v.1).max().unwrap_or(0).max(0);
    let tops: Vec<i64> = series
        .iter()
        .map(|s| if each { s.values.iter().map(|v| v.1).max().unwrap_or(0) } else { top })
        .collect();
    let ratio = move |i: usize, v: i64| {
        let top = tops.get(i).copied().unwrap_or(0);
        if top > 0 { (v.max(0) as f64) / (top as f64) } else { 0.0 }
    };
    let value = |s: &Series, label: &str| s.values.iter().find(|v| v.0 == label).map(|v| (v.1, v.2.clone()));
    let legend = (series.len() > 1).then(|| {
        view! {
            <ul class="pp-bars-legend">
                {series
                    .iter()
                    .enumerate()
                    .map(|(i, s)| view! { <li><span class="pp-swatch" data-s=i % 2 aria-hidden="true"></span>{s.name.clone()}</li> })
                    .collect_view()}
            </ul>
        }
    });
    let figure = if up {
        let dense = labels.len() > 12;
        // The newest is always named, and every step before it (`tickSet` for a box not yet measured).
        let step = if dense { labels.len().div_ceil(6) } else { 1 };
        let last = labels.len().saturating_sub(1);
        view! {
            <div class=if dense { "pp-bars-dense-wrap pp-bars-dense" } else { "pp-bars-dense-wrap" }>
                <div class="pp-bars-up">
                    {labels
                        .iter()
                        .map(|label| {
                            let link = series.iter().filter_map(|s| value(s, label)).find_map(|v| v.1);
                            view! {
                                <div class="pp-bars-col">
                                    <div class="pp-bars-stack">
                                        {series
                                            .iter()
                                            .enumerate()
                                            .filter_map(|(i, s)| value(s, label).map(|(v, _)| (i, v)))
                                            .map(|(i, v)| view! {
                                                <span style="display:flex;flex-direction:column;align-items:center;justify-content:flex-end;block-size:100%;flex:1 1 0;min-inline-size:0">
                                                    <span class="pp-bars-col-n">{fig(v)}</span>
                                                    <span class="pp-bar" data-s=i % 2 style=format!("--v:{};inline-size:100%;max-inline-size:22px", ratio(i, v))></span>
                                                </span>
                                            })
                                            .collect_view()}
                                    </div>
                                    {link.map(|to| view! { <a href=to><span class="pp-vh">{label.clone()}</span></a> })}
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
                <div class="pp-bars-ticks" aria-hidden="true">
                    {labels
                        .iter()
                        .enumerate()
                        .map(|(i, label)| {
                            let tick = (last - i).is_multiple_of(step);
                            view! { <span data-tick=tick.then_some("")><bdi>{label.clone()}</bdi></span> }
                        })
                        .collect_view()}
                </div>
            </div>
        }
        .into_any()
    } else {
        view! {
            <ul class="pp-bars-across">
                {labels
                    .iter()
                    .map(|label| {
                        let link = series.iter().filter_map(|s| value(s, label)).find_map(|v| v.1);
                        let name = match link {
                            Some(to) => view! { <a href=to>{label.clone()}</a> }.into_any(),
                            None => label.clone().into_any(),
                        };
                        view! {
                            <li>
                                <span class="pp-bars-label">{name}</span>
                                <span class="pp-bars-track">
                                    {series
                                        .iter()
                                        .enumerate()
                                        .filter_map(|(i, s)| value(s, label).map(|(v, _)| (i, v)))
                                        .map(|(i, v)| view! {
                                            <span class="pp-bars-line">
                                                <span class="pp-bar" data-s=i % 2 style=format!("--v:{}", ratio(i, v))></span>
                                                <span class="pp-bars-n">{fig(v)}</span>
                                            </span>
                                        })
                                        .collect_view()}
                                </span>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };
    let mut columns: Vec<&str> = vec![label_heading.unwrap_or(unit)];
    columns.extend(series.iter().map(|s| s.name.as_str()));
    let numeric: Vec<bool> = columns.iter().enumerate().map(|(i, _)| i > 0).collect();
    let cells: Vec<Vec<AnyView>> = labels
        .iter()
        .map(|label| {
            let mut row = vec![label.clone().into_any()];
            row.extend(series.iter().map(|s| value(s, label).map_or_else(String::new, |v| fig(v.0)).into_any()));
            row
        })
        .collect();
    let twin = table(unit, &columns, &numeric, cells);
    let show = t.s("pp-as-table", "As a table");
    view! {
        <figure class="pp-bars">
            {legend}
            {figure}
            <figcaption class="pp-bars-caption">{caption.to_owned()}</figcaption>
            <div>
                <button
                    type="button"
                    class="pp-act"
                    aria-expanded="false"
                    aria-controls=id.to_owned()
                    data-rr-as-table=""
                    data-figure=t.s("pp-as-figure", "As a figure")
                >
                    {show}
                </button>
            </div>
            <div id=id.to_owned() class="pp-vh">{twin}</div>
        </figure>
    }
}

/// NCBI's notice and arXiv's sentence, each only when its source was used.
pub fn required_credits(ncbi: bool, arxiv: bool) -> impl IntoView + use<> {
    let t = words();
    view! {
        {ncbi.then(|| view! {
            <p>
                {t.s("rr-credit-ncbi", "PubMed records come from the U.S. National Library of Medicine.")}" "
                <span class="pp-credit-links">
                    <a href="https://www.ncbi.nlm.nih.gov/home/about/policies/#disclaimer" target="_blank" rel="noopener">
                        {t.s("rr-credit-ncbi-disclaimer", "NCBI disclaimer")}
                    </a>
                    <a href="https://www.ncbi.nlm.nih.gov/home/about/policies/#copyright" target="_blank" rel="noopener">
                        {t.s("rr-credit-ncbi-copyright", "Copyright")}
                    </a>
                </span>
            </p>
        })}
        {arxiv.then(|| view! {
            <p>{t.s("rr-credit-arxiv", "Thank you to arXiv for use of its open access interoperability.")}</p>
        })}
    }
}

/// The sources by id: name and home (`scholar/sources.ts`).
pub const SOURCES: [(&str, &str, &str); 9] = [
    ("openalex", "OpenAlex", "https://openalex.org"),
    ("crossref", "Crossref", "https://www.crossref.org"),
    ("pubmed", "PubMed", "https://pubmed.ncbi.nlm.nih.gov"),
    ("europepmc", "Europe PMC", "https://europepmc.org"),
    ("arxiv", "arXiv", "https://arxiv.org"),
    ("datacite", "DataCite", "https://datacite.org"),
    ("opencitations", "OpenCitations", "https://opencitations.net"),
    ("ror", "ROR", "https://ror.org"),
    ("wikidata", "Wikidata", "https://www.wikidata.org"),
];

pub fn source_name(id: &str) -> &str {
    SOURCES.iter().find(|(s, _, _)| *s == id).map_or(id, |(_, name, _)| name)
}

pub fn source_link(id: &str) -> impl IntoView + use<> {
    let home = SOURCES.iter().find(|(s, _, _)| *s == id).map_or("", |(_, _, home)| home);
    view! { <a class="pp-credit-name" href=home target="_blank" rel="noopener">{source_name(id).to_owned()}</a> }
}

/// A translated sentence with `\u{e000}` where each of `names` goes, in order.
pub fn linkify(sentence: &str, names: Vec<AnyView>) -> impl IntoView + use<> {
    let mut names = names.into_iter();
    sentence
        .split('\u{e000}')
        .enumerate()
        .map(|(i, text)| {
            let name = (i > 0).then(|| names.next()).flatten();
            view! { {name}{text.to_owned()} }
        })
        .collect_view()
}

/// The search field (`AskField`): a plain GET to the search, which the browser gives suggestions.
pub struct Ask {
    /// The line in the sheet's head; otherwise a field set in the sheet's own body.
    pub head: bool,
    pub value: String,
    pub label: Option<&'static str>,
    pub authors: bool,
    /// The other parameters kept on submit.
    pub keep: Vec<(&'static str, String)>,
}

impl Ask {
    pub fn head() -> Self {
        Ask { head: true, value: String::new(), label: None, authors: false, keep: Vec::new() }
    }

    pub fn page(value: String) -> Self {
        Ask { head: false, value, ..Ask::head() }
    }
}

pub fn ask(ask: Ask) -> impl IntoView {
    let t = words();
    let id = if ask.head { "rr-ask-head" } else { "rr-ask" };
    let name = ask.label.unwrap_or_else(|| t.s("rr-search-label", "Search papers and researchers"));
    let word = t.s("rr-nav-search", "Search");
    let list = [id, "-list"].concat();
    let field = [id, "-q"].concat();
    view! {
        <div class="pp-ask-wrap" data-ask="" data-rr-ask="" data-variant=if ask.head { "head" } else { "page" }>
            {ask.head.then(|| view! { <a class="pp-word pp-ask-open" href="/rmh-research/search">{word}</a> })}
            <form class="pp-ask" role="search" action="/rmh-research/search" method="get">
                {ask.keep.into_iter().map(|(n, v)| view! { <input type="hidden" name=n value=v /> }).collect_view()}
                {ask.authors.then(|| view! { <input type="hidden" name="kind" value="authors" /> })}
                <label class="pp-ask-label" for=field.clone()>{if ask.head { word } else { name }}</label>
                <span class="pp-ask-line">
                    <input
                        id=field
                        data-ask-input=""
                        class="pp-ask-input"
                        type="search"
                        name="q"
                        dir="auto"
                        value=ask.value
                        maxlength="300"
                        autocomplete="off"
                        spellcheck="false"
                        aria-label=ask.head.then_some(name)
                        role="combobox"
                        aria-expanded="false"
                        aria-controls=list.clone()
                        aria-autocomplete="list"
                    />
                    <ul
                        id=list
                        role="listbox"
                        class="pp-ask-list"
                        hidden
                        aria-label=t.s("rr-suggestions", "Suggestions")
                        data-person=t.s("rr-find-k-person", "Researcher")
                        data-paper=t.s("rr-kind-paper", "Paper")
                    ></ul>
                </span>
                <button type="submit" class=if ask.head { "pp-vh" } else { "pp-act pp-ask-go" } data-primary=(!ask.head).then_some("")>
                    {word}
                </button>
            </form>
        </div>
    }
}
