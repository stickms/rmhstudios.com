//! What Wikidata and ROR know of a researcher (`scholar/facts.server.ts`, `clients/wikidata.server.ts`,
//! `clients/ror.server.ts`). Kept 30 days, a week when empty, ten minutes when ROR could not be asked.

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::js;
use crate::research_net::{Kind, SourceError, address};
use crate::research_oa as oa;
use crate::research_sources::{Absent, Ask, Pool, source_fetch, source_json};

const DAY: u64 = 86_400_000;
const KEPT: usize = 12;

const WIKIDATA: Pool = Pool {
    name: "wikidata",
    source: "wikidata",
    gap: 1_000,
    limit: 2,
    lease_hold: 15_000,
    timeout: 10_000,
    site_wide: false,
};
const ROR: Pool =
    Pool { name: "ror", source: "ror", gap: 6_000, limit: 0, lease_hold: 0, timeout: 10_000, site_wide: false };

#[derive(Clone, Serialize, Deserialize)]
pub struct Award {
    label: String,
    year: Option<i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wikidata {
    qid: String,
    url: String,
    fields_of_work: Vec<String>,
    employers: Vec<String>,
    awards: Vec<Award>,
    educated_at: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Institution {
    ror: String,
    url: String,
    name: String,
    country: Option<String>,
    types: Vec<String>,
    website: Option<String>,
    established: Option<f64>,
}

#[derive(Serialize, Deserialize)]
pub struct Facts {
    wikidata: Option<Wikidata>,
    institutions: Vec<Institution>,
    /// An institution was left out because ROR did not answer.
    #[serde(skip)]
    partial: bool,
}

// ── Wikidata ──────────────────────────────────────────────────────────────

/// The query, or none when neither id is one that may be written into it.
fn query(orcid: Option<&str>, openalex: &str, lang: &str) -> Option<String> {
    let mut matches = Vec::new();
    if let Some(orcid) = orcid.filter(|o| is_orcid(o)) {
        matches.push(format!(r#"{{ ?item wdt:P496 "{}" . }}"#, orcid.to_ascii_uppercase()));
    }
    let digits = openalex.strip_prefix('A').filter(|d| (2..=12).contains(&d.len()));
    if digits.is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit())) {
        matches.push(format!(
            r#"{{ ?item wdt:P10283 ?oa . FILTER(?oa IN ("{openalex}", "{}")) }}"#,
            openalex.to_lowercase()
        ));
    }
    if matches.is_empty() {
        return None;
    }
    let languages = if lang == "en" { "en".to_owned() } else { format!("{lang},en") };
    Some(format!(
        r#"SELECT ?item ?prop ?value ?valueLabel ?year WHERE {{
  {}
  {{
    VALUES ?prop {{ wdt:P101 wdt:P108 wdt:P69 }}
    ?item ?prop ?value .
  }} UNION {{
    ?item p:P166 ?statement .
    ?statement ps:P166 ?value .
    OPTIONAL {{ ?statement pq:P585 ?date . }}
    BIND(wdt:P166 AS ?prop)
    BIND(YEAR(?date) AS ?year)
  }}
  SERVICE wikibase:label {{ bd:serviceParam wikibase:language "{languages}". }}
}}
LIMIT 400"#,
        matches.join(" UNION ")
    ))
}

fn is_orcid(text: &str) -> bool {
    text.len() == 19
        && text.bytes().enumerate().all(|(i, b)| match i {
            4 | 9 | 14 => b == b'-',
            18 => b.is_ascii_digit() || b == b'X',
            _ => b.is_ascii_digit(),
        })
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Cell {
    value: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Binding {
    item: Option<Cell>,
    person: Option<Cell>,
    prop: Option<Cell>,
    value_label: Option<Cell>,
    year: Option<Cell>,
}

/// What follows `before` at the end of an address, when it is `letter` and digits.
fn last_id<'a>(cell: &'a Option<Cell>, before: &str, letter: char) -> Option<&'a str> {
    let value = cell.as_ref()?.value.as_deref()?;
    let id = &value[value.rfind(before)? + before.len()..];
    let digits = id.strip_prefix(letter)?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// `factsFromBindings`. None when no item matched, or more than one did.
fn from_bindings(bindings: &[Binding]) -> Option<Wikidata> {
    let mut items: Vec<&str> = Vec::new();
    let mut facts = Wikidata {
        qid: String::new(),
        url: String::new(),
        fields_of_work: Vec::new(),
        employers: Vec::new(),
        awards: Vec::new(),
        educated_at: Vec::new(),
    };
    for b in bindings {
        let named = if b.item.as_ref().is_some_and(|c| c.value.is_some()) { &b.item } else { &b.person };
        let Some(qid) = last_id(named, "/entity/", 'Q') else { continue };
        if !items.contains(&qid) {
            items.push(qid);
        }
        let label = js::trim(b.value_label.as_ref().and_then(|c| c.value.as_deref()).unwrap_or_default());
        // A label the service could not resolve comes back as the bare Q-id or an address.
        let bare = label.strip_prefix('Q').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
        if label.is_empty() || bare || label.starts_with("http://") || label.starts_with("https://") {
            continue;
        }
        let add = |list: &mut Vec<String>| {
            if list.len() < KEPT && !list.iter().any(|l| l == label) {
                list.push(label.to_owned());
            }
        };
        match last_id(&b.prop, "/", 'P') {
            Some("P101") => add(&mut facts.fields_of_work),
            Some("P108") => add(&mut facts.employers),
            Some("P69") => add(&mut facts.educated_at),
            Some("P166") => {
                let year = b.year.as_ref().and_then(|c| c.value.as_deref()).map(js::number);
                let year = year.filter(|y| y.fract() == 0.0 && *y > 1000.0).map(|y| y as i64);
                if let Some(found) = facts.awards.iter_mut().find(|a| a.label == label) {
                    found.year = found.year.or(year);
                } else if facts.awards.len() < KEPT {
                    facts.awards.push(Award { label: label.to_owned(), year });
                }
            }
            _ => {}
        }
    }
    let [qid] = items[..] else { return None };
    facts.qid = qid.to_owned();
    facts.url = format!("https://www.wikidata.org/wiki/{qid}");
    facts.awards.sort_by_key(|a| -a.year.unwrap_or(0));
    Some(facts)
}

async fn wikidata(app: &App, orcid: Option<&str>, openalex: &str, lang: &str) -> Result<Option<Wikidata>, SourceError> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Results {
        bindings: Option<Vec<Binding>>,
    }
    #[derive(Deserialize)]
    struct Raw {
        results: Option<Results>,
    }
    let Some(query) = query(orcid, openalex, lang) else { return Ok(None) };
    let url = address("https://query.wikidata.org", "/sparql", &[], None).map_err(|e| e.of_source("wikidata"))?;
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("query", &query)
        .append_pair("format", "json")
        .finish();
    let Some((status, body)) = source_fetch(app, &url, &WIKIDATA, 2_000, 1, Ask::Form(&form)).await? else {
        return Ok(None);
    };
    let raw: Raw =
        serde_json::from_str(&body).map_err(|_| SourceError::new(Kind::Down, status, None).of_source("wikidata"))?;
    Ok(from_bindings(&raw.results.and_then(|r| r.bindings).unwrap_or_default()))
}

// ── ROR ───────────────────────────────────────────────────────────────────

#[derive(Default, Deserialize)]
#[serde(default)]
struct Link {
    #[serde(rename = "type")]
    kind: Option<String>,
    value: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Place {
    country_code: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Location {
    geonames_details: Option<Place>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Name {
    value: Option<String>,
    types: Option<Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Organization {
    id: Option<String>,
    established: Option<serde_json::Value>,
    types: Option<Vec<String>>,
    links: Option<Vec<Link>>,
    locations: Option<Vec<Location>>,
    names: Option<Vec<Name>>,
}

fn is_ror(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 9
        && b[0] == b'0'
        && b[1..7].iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && b[7..].iter().all(u8::is_ascii_digit)
}

/// `toFactsInstitution`.
fn institution(raw: Organization) -> Option<Institution> {
    let address = raw.id.as_deref()?;
    let address = address.strip_suffix('/').unwrap_or(address);
    let id = address.get(address.len().checked_sub(9)?..).filter(|id| is_ror(id))?.to_owned();
    let names = raw.names.unwrap_or_default();
    let named = |kind: &str| {
        let of = names.iter().find(|n| n.types.iter().flatten().any(|t| t == kind));
        of.and_then(|n| n.value.clone())
    };
    let name = named("ror_display").or_else(|| named("label")).filter(|n| !n.is_empty())?;
    let website =
        raw.links.iter().flatten().find(|l| l.kind.as_deref() == Some("website")).and_then(|l| l.value.clone());
    let web = |w: &String| {
        let lower = w.to_ascii_lowercase();
        lower.starts_with("http://") || lower.starts_with("https://")
    };
    Some(Institution {
        url: format!("https://ror.org/{id}"),
        ror: id,
        name,
        country: raw.locations.and_then(|l| l.into_iter().next()).and_then(|l| l.geonames_details?.country_code),
        types: raw.types.into_iter().flatten().filter(|t| !t.is_empty()).collect(),
        website: website.filter(web),
        established: raw.established.and_then(|e| e.as_f64()),
    })
}

/// One organisation, kept 30 days, and a day when ROR does not know it (`rr:ror:v1:`).
async fn organisation(app: &App, id: &str) -> Result<Option<Institution>, Fail> {
    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Kept {
        Absent(Absent),
        Is(Institution),
    }
    let id = js::trim(id).to_lowercase();
    if !is_ror(&id) {
        return Ok(None);
    }
    let ttl = |kept: &Kept| Duration::from_millis(if matches!(kept, Kept::Absent(_)) { DAY } else { 30 * DAY });
    let load = async || {
        let url = address("https://api.ror.org", &format!("/v2/organizations/{id}"), &[], None)
            .map_err(|e| e.of_source("ror"))?;
        let found: Option<Organization> = source_json(app, &url, &ROR, 0, 0).await?;
        Ok(found.and_then(institution).map_or(Kept::Absent(Absent { yes: true }), Kept::Is))
    };
    let kept: Arc<Kept> = app.cache.through(&format!("rr:ror:v1:{id}"), Keep::ms(30 * DAY), ttl, load).await?;
    Ok(match &*kept {
        Kept::Is(found) => Some(Institution {
            ror: found.ror.clone(),
            url: found.url.clone(),
            name: found.name.clone(),
            country: found.country.clone(),
            types: found.types.clone(),
            website: found.website.clone(),
            established: found.established,
        }),
        Kept::Absent(_) => None,
    })
}

// ── both ──────────────────────────────────────────────────────────────────

async fn or_missed(app: &App, id: Option<&String>) -> Result<(Option<Institution>, bool), Fail> {
    let Some(id) = id else { return Ok((None, false)) };
    match organisation(app, id).await {
        Ok(found) => Ok((found, false)),
        // A busy or failing ROR leaves that institution out: it never holds the panel up.
        Err(fail) if SourceError::of(&fail).is_some() => Ok((None, true)),
        Err(fail) => Err(fail),
    }
}

/// `researcherFacts`. None when OpenAlex has no such researcher, which is not kept.
pub async fn researcher_facts(app: &App, id: &str, lang: &str) -> Result<Option<Arc<Facts>>, Fail> {
    const ABSENT: &str = "no such researcher";
    let load = async || {
        let Some(found) = oa::get_researcher(app, id).await? else { return Err(Fail::broke(ABSENT)) };
        let mut rors: Vec<&String> = Vec::new();
        for ror in found.institutions.iter().filter_map(|i| i.ror.as_ref()) {
            if !rors.contains(&ror) && rors.len() < 2 {
                rors.push(ror);
            }
        }
        let (known, first, second) = tokio::join!(
            wikidata(app, found.orcid.as_deref(), &found.id, lang),
            or_missed(app, rors.first().copied()),
            or_missed(app, rors.get(1).copied()),
        );
        let (first, second) = (first?, second?);
        Ok(Facts {
            wikidata: known?,
            partial: first.1 || second.1,
            institutions: [first.0, second.0].into_iter().flatten().collect(),
        })
    };
    let ttl = |facts: &Facts| {
        let days = if facts.wikidata.is_none() && facts.institutions.is_empty() { 7 } else { 30 };
        Duration::from_millis(if facts.partial { 600_000 } else { days * DAY })
    };
    match app.cache.through(&format!("rr:facts:v1:{id}:{lang}"), Keep::ms(30 * DAY), ttl, load).await {
        Ok(found) => Ok(Some(found)),
        Err(Fail::Broke(broke)) if broke.why == ABSENT => Ok(None),
        Err(fail) => Err(fail),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_only_checked_ids_into_the_query() {
        assert!(query(Some("x\" }"), "A1\" }", "en").is_none());
        let both = query(Some("0000-0002-1825-0097"), "A12", "fr").unwrap();
        assert!(both.contains(r#"wdt:P496 "0000-0002-1825-0097""#) && both.contains(r#"("A12", "a12")"#));
        assert!(both.contains(r#"wikibase:language "fr,en""#));
    }

    #[test]
    fn reads_bindings_of_one_item_only() {
        let one = r#"[{"item":{"value":"http://www.wikidata.org/entity/Q1"},"prop":{"value":"x/P166"},
            "valueLabel":{"value":"Prize"},"year":{"value":"2001"}}]"#;
        let found = from_bindings(&serde_json::from_str::<Vec<Binding>>(one).unwrap()).unwrap();
        assert_eq!((found.qid.as_str(), found.awards[0].year), ("Q1", Some(2001)));
        let two = r#"[{"item":{"value":"/entity/Q1"}},{"item":{"value":"/entity/Q2"}}]"#;
        assert!(from_bindings(&serde_json::from_str::<Vec<Binding>>(two).unwrap()).is_none());
    }
}
