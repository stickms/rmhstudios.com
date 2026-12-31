//! /rmh-research/sources (`SourcesPage.tsx`): the open indexes and their state today, and everything on these sheets
//! that someone else made. A time of day is written in UTC here and in the reader's own by `browser/research`.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::i18n::T;
use crate::pages::{Answers, Drawn, drawn};

#[derive(Deserialize)]
struct State {
    level: String,
    #[serde(rename = "levelUntil")]
    level_until: Option<String>,
    sources: Vec<Status>,
}

#[derive(Deserialize)]
struct Status {
    id: String,
    state: String,
    until: Option<String>,
}

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/research/sources".to_owned()]
}

/// The id, what it gives (key and English), its licence and its terms (`scholar/sources.ts`).
const INDEXES: [(&str, &str, &str, &str, &str); 9] = [
    (
        "openalex",
        "rr-gives-openalex",
        "Papers, researchers, fields, citation counts and open copies.",
        "cc0",
        "https://help.openalex.org/access/pricing",
    ),
    (
        "crossref",
        "rr-gives-crossref-notices",
        "DOI records for papers, books and datasets, with the retraction and correction notices Retraction Watch records.",
        "facts",
        "https://www.crossref.org/documentation/retrieve-metadata/rest-api/rest-api-metadata-license-information/",
    ),
    (
        "pubmed",
        "rr-gives-pubmed",
        "Biomedical papers and abstracts.",
        "nlm",
        "https://www.ncbi.nlm.nih.gov/home/about/policies/",
    ),
    (
        "europepmc",
        "rr-gives-europepmc",
        "Life-science papers and preprints.",
        "ebi",
        "https://www.ebi.ac.uk/about/terms-of-use/",
    ),
    (
        "arxiv",
        "rr-gives-arxiv",
        "Preprints in physics, mathematics, computing and more.",
        "cc0",
        "https://info.arxiv.org/help/api/tou.html",
    ),
    (
        "datacite",
        "rr-gives-datacite",
        "Datasets and software.",
        "cc0",
        "https://support.datacite.org/docs/datacite-data-file-use-policy",
    ),
    (
        "opencitations",
        "rr-gives-opencitations",
        "Citation counts for papers OpenAlex lacks.",
        "cc0",
        "https://opencitations.net/about",
    ),
    ("ror", "rr-gives-ror", "Institution records.", "cc0", "https://ror.org/"),
    (
        "wikidata",
        "rr-gives-wikidata",
        "Facts about researchers.",
        "cc0",
        "https://www.wikidata.org/wiki/Wikidata:Licensing",
    ),
];

fn licence(t: T, id: &str) -> &'static str {
    match id {
        "cc0" => t.s("rr-lic-cc0", "CC0"),
        "nlm" => t.s("rr-lic-nlm", "NLM terms"),
        "ebi" => t.s("rr-lic-ebi", "EMBL-EBI terms"),
        _ => t.s("rr-lic-facts", "Open metadata"),
    }
}

/// "Resting until 14:00", the time rewritten in the browser.
fn resting_until(t: T, iso: Option<&str>) -> impl IntoView + use<> {
    let iso = iso.unwrap_or_default().to_owned();
    let clock = iso.get(11..16).map(|hm| [hm, " UTC"].concat()).unwrap_or_default();
    let said = t.with("rr-sources-resting", "Resting until {{time}}", &[("time", &"\u{e000}")]).into_owned();
    let (before, after) = said.split_once('\u{e000}').unwrap_or((&said, ""));
    let (before, after) = (before.to_owned(), after.to_owned());
    view! { <span>{before}<span data-rr-time=iso>{clock}</span>{after}</span> }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let state: State = answers.found(0)?;
    let today_word = t.s("rr-sources-today", "Today");
    let today = (state.level != "normal").then(|| {
        let level = match state.level.as_str() {
            "frugal" => t.s("rr-level-frugal", "Under half left. OpenAlex search rests until tomorrow."),
            "reserve" => {
                t.s("rr-level-reserve", "Under a quarter left. Citing papers load on request and r-index runs wait.")
            }
            _ => t.s("rr-level-resting", "Used up for today. Lists show their last copy or the ten most cited."),
        };
        let resting = (state.level == "resting").then(|| {
            view! {
                <p>
                    {kit::stamp(true, t.s("pp-sources-resting-stamp", "Resting"))}
                    " "
                    {state.level_until.as_deref().map(|until| resting_until(t, Some(until)))}
                </p>
            }
        });
        kit::part(today_word, "today", false, view! { <p>{level}</p>{resting} })
    });
    let rows: Vec<Vec<AnyView>> = INDEXES
        .iter()
        .map(|(id, key, gives, lic, terms)| {
            let home = kit::SOURCES.iter().find(|s| s.0 == *id).map_or("", |s| s.2);
            let host = terms.split('/').nth(2).unwrap_or_default();
            let status = state.sources.iter().find(|s| s.id == *id);
            let now = match status {
                Some(s) if s.state == "resting" => resting_until(t, s.until.as_deref()).into_any(),
                _ => view! { <span>{t.s("rr-sources-ok", "Answering")}</span> }.into_any(),
            };
            vec![
                view! { <a class="pp-act" href=home target="_blank" rel="noopener">{kit::source_name(id).to_owned()}</a> }
                    .into_any(),
                t.s(key, gives).into_any(),
                licence(t, lic).into_any(),
                view! { <a class="pp-act" href=*terms target="_blank" rel="noopener">{host}</a> }.into_any(),
                now,
            ]
        })
        .collect();
    let columns = [
        t.s("pp-sources-col-source", "Source"),
        t.s("rr-sources-gives", "Gives"),
        t.s("rr-sources-licence", "Licence"),
        t.s("rr-sources-terms", "Terms"),
        today_word,
    ];
    let caption = t.s(
        "pp-sources-caption",
        "The open indexes behind the site: what each gives, its licence, its terms and whether it is answering today.",
    );
    let ofl = t.s("rr-cr-ofl", "SIL Open Font License 1.1");
    let faces = FACES
        .iter()
        .map(|(family, authors, version, source)| {
            let role = match *family {
                "Literata" => t.s("pp-face-literata", "Sets every word."),
                "IBM Plex Mono" => t.s("pp-face-plex-mono", "Sets identifiers, counts, dates and labels."),
                _ => t.s("pp-face-naskh", "Sets Arabic text."),
            };
            view! {
                <li>
                    <div>
                        <p class="pp-paper-title">
                            <a href=*source target="_blank" rel="noopener"><bdi>{*family}</bdi></a>
                        </p>
                        <p>{role}</p>
                        <p class="pp-paper-authors">
                            <bdi>{*authors}</bdi>", "<bdi>{*version}</bdi>". "
                            <a
                                class="pp-act"
                                href="https://openfontlicense.org/open-font-license-official-text/"
                                target="_blank"
                                rel="noopener"
                            >
                                {ofl}
                            </a>
                        </p>
                    </div>
                </li>
            }
        })
        .collect_view();
    let code = [
        (
            "pdf.js",
            "https://github.com/mozilla/pdf.js",
            t.s(
                "rr-cr-pdfjs",
                "Mozilla. It draws the pages in the reader, and the reader\u{2019}s text layer follows its rules. Apache License 2.0.",
            ),
        ),
        (
            "three.js",
            "https://github.com/mrdoob/three.js",
            t.s("pp-cr-three-home", "The three.js authors. It draws the Home page. MIT License."),
        ),
    ];
    let code = code
        .into_iter()
        .map(|(name, source, line)| {
            view! {
                <li>
                    <div>
                        <p class="pp-paper-title"><a href=source target="_blank" rel="noopener">{name}</a></p>
                        <p>{line}</p>
                    </div>
                </li>
            }
        })
        .collect_view();
    let page = kit::body(view! {
        {kit::record(kit::Record {
            kind: t.s("pp-about-kind", "About").to_owned(),
            title: t.s("pp-sources-title", "Sources and credits").to_owned(),
            lines: vec![
                t.s("pp-sources-line", "Every paper, researcher and count here comes from open indexes. Each is named beside its data.")
                    .into_any(),
            ],
            actions: Some(kit::act("#credits".to_owned(), t.s("pp-sources-to-credits", "Faces, code and pictures"), false)),
            ..kit::Record::default()
        })}
        {today}
        {kit::part(
            t.s("rr-foot-sources", "Sources"),
            "sources",
            true,
            view! { <div class="pp-sources-table">{kit::table(caption, &columns, &[], rows)}</div> },
        )}
        {kit::part(
            t.s("pp-sources-notices", "Notices"),
            "notices",
            false,
            view! { <div class="pp-prose">{kit::required_credits(true, true)}</div> },
        )}
        {kit::part(
            t.s("pp-sources-unused", "Not used"),
            "not-used",
            false,
            view! {
                <p>
                    {t.s(
                        "pp-sources-unused-text",
                        "This site does not use Unpaywall, Semantic Scholar, the ORCID API, CORE or NASA ADS, and it never scrapes Google Scholar. Their terms, or their need for an account, rule them out.",
                    )}
                </p>
                <p>
                    {t.s(
                        "pp-sources-copies",
                        "A free copy is fetched, kept and served here only under CC BY, CC BY-SA, CC BY-ND, CC0 or public domain.",
                    )}
                </p>
            },
        )}
        {kit::part(t.s("rr-cr-faces", "Faces"), "credits", false, view! { <ul class="pp-rows">{faces}</ul> })}
        {kit::part(t.s("rr-cr-code", "Code"), "code", false, view! { <ul class="pp-rows">{code}</ul> })}
        {kit::part(
            t.s("pp-sources-pictures", "Pictures"),
            "pictures",
            false,
            view! {
                <ul class="pp-rows">
                    <li>
                        <div>
                            <p class="pp-paper-title">{t.s("rr-cr-blots", "Inkblots 1 to 10")}</p>
                            <p>
                                {t.s(
                                    "pp-cr-blots-text",
                                    "Hermann Rorschach, Psychodiagnostik, 1921. Public domain, from Wikimedia Commons. Turned to grey, levels set and toned, and cut to a square.",
                                )}
                            </p>
                        </div>
                    </li>
                    <li>
                        <div>
                            <p class="pp-paper-title">{t.s("rr-cr-portraits", "Portraits")}</p>
                            <p>
                                {t.s(
                                    "rr-cr-portraits-text",
                                    "From Wikimedia Commons, each credited with its author and licence beside it on the Psychology page.",
                                )}
                            </p>
                            {kit::act("/rmh-research/psychology".to_owned(), t.s("rr-nav-psychology", "Psychology"), false)}
                        </div>
                    </li>
                </ul>
            },
        )}
        {kit::part(
            t.s("pp-sources-drawn", "Drawn here"),
            "drawn",
            false,
            view! {
                <p>
                    {t.s(
                        "pp-sources-drawn-home",
                        "The Home page, its concrete, light and paper, and everything printed on the sheets are drawn by this site\u{2019}s own code.",
                    )}
                </p>
            },
        )}
    });
    drawn(frame(Sheet::new("sources"), page))
}

/// Family, authors, version, source (`credits-data.ts`; none reserves a name).
const FACES: [(&str, &str, &str, &str); 3] = [
    (
        "Literata",
        "The Literata Project Authors",
        "@fontsource-variable/literata 5.3.0",
        "https://github.com/googlefonts/literata",
    ),
    ("IBM Plex Mono", "IBM Corp.", "@fontsource/ibm-plex-mono 5.3.0", "https://github.com/IBM/plex"),
    (
        "Noto Naskh Arabic",
        "The Noto Project Authors",
        "@fontsource-variable/noto-naskh-arabic 5.3.1, Arabic subset",
        "https://github.com/notofonts/arabic",
    ),
];
