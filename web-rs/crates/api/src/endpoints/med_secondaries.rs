//! A school's secondary prompts (`secondaries.server.ts`, `engine/secondaries/view.ts`) and, for a member, the
//! prompts of their own list or tracker grouped by theme (`secondaries-overlap.server.ts`). A list is reached only
//! with the id of its owner, so another's is no different from none.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};

use http::Method;
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use super::med;
use super::med_detail::summary_key;
use super::med_member::READS;
use super::med_public;
use crate::db::Args;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::reply::Reply;

const SLOWLY: Cached = Cached::public(300).shared(900).stale(3600);
/// `SOURCE_PRIORITY`.
const SOURCES: [&str; 3] = ["SCHOOL", "ADMIT", "SDN"];
const PROGRAMS: [&str; 2] = ["REG", "PHD"];
/// `LIMITS.itemsPerList`.
const ITEMS: i64 = med::ITEMS_PER_LIST as i64;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/medschools/schools/$slug/secondaries", secondaries)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(SLOWLY),
        endpoint(Method::GET, "/api/medschools/me/secondaries/overlap", overlap).limit(READS),
    ]
}

struct Observation {
    cycle: i32,
    source: String,
    limit: Option<Limit>,
    optional: bool,
    source_ref: Option<String>,
    checked: At,
}

struct Prompt {
    id: String,
    program: String,
    text: String,
    /// Where the text stands among those read with it, as `localeCompare` sorts them.
    rank: i64,
    themes: Vec<Option<String>>,
    observations: Vec<Observation>,
}

#[derive(Serialize, Clone)]
struct Limit {
    kind: String,
    value: i32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PromptView {
    id: String,
    text: String,
    limit: Option<Limit>,
    optional: bool,
    themes: Vec<String>,
    status: Option<&'static str>,
    previous_text: Option<String>,
    cycles: Vec<i32>,
    sources: Vec<String>,
    last_checked_at: At,
    #[serde(skip)]
    theme: usize,
    #[serde(skip)]
    rank: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    program: &'static str,
    state: &'static str,
    shown_cycle: i32,
    compared_with: Option<i32>,
    prompts: Vec<PromptView>,
}

/// The stored prompts of these schools with their sightings, by school, and the sources read this cycle.
struct Stored {
    prompts: HashMap<String, Vec<Prompt>>,
    read: HashMap<String, HashSet<String>>,
}

impl Stored {
    async fn of(ctx: &Ctx, schools: &[String], cycle: i64) -> Result<Stored, Fail> {
        let mut out = Stored { prompts: HashMap::new(), read: HashMap::new() };
        if schools.is_empty() {
            return Ok(out);
        }
        let prompt_sql = r#"select id, "schoolId", program::text, text, coalesce(themes, '{}'),
                dense_rank() over (order by text collate "en-x-icu")
            from med_secondary_prompt where "schoolId" = any($1)"#;
        let prompts = ctx.db.all("medSecondaryPrompt.ofSchools", prompt_sql, &[&schools]).await?;
        let ids: Vec<String> = prompts.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
        let mut observations: HashMap<String, Vec<Observation>> = HashMap::new();
        if !ids.is_empty() {
            let sql = r#"select "promptId", "cycleYear", source::text, "limitKind"::text, "limitValue", optional,
                    "sourceRef", "lastCheckedAt"
                from med_secondary_observation where "promptId" = any($1)"#;
            for row in ctx.db.all("medSecondaryObservation.ofPrompts", sql, &[&ids]).await? {
                let kind: Option<String> = row.try_get(3)?;
                let value: Option<i32> = row.try_get(4)?;
                observations.entry(row.try_get(0)?).or_default().push(Observation {
                    cycle: row.try_get(1)?,
                    source: row.try_get(2)?,
                    limit: kind.zip(value.filter(|v| *v != 0)).map(|(kind, value)| Limit { kind, value }),
                    optional: row.try_get(5)?,
                    source_ref: row.try_get(6)?,
                    checked: row.try_get(7)?,
                });
            }
        }
        // A new cycle's pages begin on the 1st of June.
        let start = At::parse(&format!("{}-06-01", cycle - 1)).ok_or_else(|| Fail::broke("no start"))?;
        let sql = r#"select "schoolId", source::text from med_secondary_check
            where "schoolId" = any($1) and status = 'OK' and "checkedAt" >= $2"#;
        for row in ctx.db.all("medSecondaryCheck.ok", sql, &[&schools, &start]).await? {
            out.read.entry(row.try_get(0)?).or_default().insert(row.try_get(1)?);
        }
        for row in &prompts {
            let id: String = row.try_get(0)?;
            out.prompts.entry(row.try_get(1)?).or_default().push(Prompt {
                observations: observations.remove(&id).unwrap_or_default(),
                id,
                program: row.try_get(2)?,
                text: row.try_get(3)?,
                themes: row.try_get(4)?,
                rank: row.try_get(5)?,
            });
        }
        Ok(out)
    }

    /// `buildSchoolView`: REG, then PHD, each where the school has any.
    fn view(&self, themes: &[String], school: &str, cycle: i64) -> Vec<Group> {
        let prompts = self.prompts.get(school).map(Vec::as_slice).unwrap_or_default();
        let none = HashSet::new();
        let read = self.read.get(school).unwrap_or(&none);
        PROGRAMS.iter().filter_map(|program| group(prompts, program, cycle, read, themes)).collect()
    }
}

fn cycles_of(p: &Prompt, current: i64) -> Vec<i32> {
    let cycles: BTreeSet<i32> =
        p.observations.iter().map(|o| o.cycle).filter(|c| i64::from(*c) <= current).collect();
    cycles.into_iter().collect()
}

fn seen_in(p: &Prompt, cycle: i64) -> bool {
    p.observations.iter().any(|o| i64::from(o.cycle) == cycle)
}

fn priority(source: &str) -> usize {
    SOURCES.iter().position(|known| *known == source).unwrap_or(SOURCES.len())
}

fn view_of(
    p: &Prompt,
    shown: i64,
    current: i64,
    themes: &[String],
    status: Option<&'static str>,
    previous_text: Option<String>,
) -> PromptView {
    let mut seen: Vec<&Observation> = p.observations.iter().filter(|o| i64::from(o.cycle) == shown).collect();
    seen.sort_by_key(|o| priority(&o.source));
    let mut sources: Vec<String> = Vec::new();
    for o in &seen {
        if !sources.contains(&o.source) {
            sources.push(o.source.clone());
        }
    }
    let mut own: Vec<String> =
        themes.iter().filter(|id| p.themes.iter().any(|t| t.as_ref() == Some(id))).cloned().collect();
    if own.is_empty() {
        own.push("other".to_owned());
    }
    PromptView {
        id: p.id.clone(),
        text: p.text.clone(),
        limit: seen.iter().find_map(|o| o.limit.clone()),
        optional: seen.iter().any(|o| o.optional),
        theme: themes.iter().position(|id| *id == own[0]).unwrap_or(themes.len()),
        themes: own,
        status,
        previous_text,
        cycles: cycles_of(p, current),
        sources,
        last_checked_at: At(seen.iter().fold(0, |newest, o| newest.max(o.checked.0))),
        rank: p.rank,
    }
}

fn order(a: &PromptView, b: &PromptView) -> Ordering {
    a.theme.cmp(&b.theme).then(a.rank.cmp(&b.rank)).then_with(|| js::compare_ids(&a.id, &b.id))
}

fn sorted(mut views: Vec<PromptView>) -> Vec<PromptView> {
    views.sort_by(order);
    views
}

/// A forum thread: a sighting there says a prompt exists, never that a page still lists it.
fn forum(source_ref: Option<&str>) -> bool {
    let rest = source_ref.and_then(|r| r.strip_prefix("https://"));
    rest.and_then(|r| r.split_once('/'))
        .is_some_and(|(host, path)| !host.is_empty() && path.starts_with("threads/"))
}

/// `buildProgram`.
fn group(
    all: &[Prompt],
    program: &'static str,
    current: i64,
    read: &HashSet<String>,
    themes: &[String],
) -> Option<Group> {
    let prompts: Vec<&Prompt> =
        all.iter().filter(|p| p.program == program && !cycles_of(p, current).is_empty()).collect();
    if prompts.is_empty() {
        return None;
    }
    let now: Vec<&Prompt> = prompts.iter().copied().filter(|p| seen_in(p, current)).collect();
    if now.is_empty() {
        let newest = prompts.iter().flat_map(|p| cycles_of(p, current)).max()?;
        let shown = prompts.iter().filter(|p| seen_in(p, newest.into()));
        let views = shown.map(|p| view_of(p, newest.into(), current, themes, Some("last-cycle"), None)).collect();
        return Some(Group {
            program,
            state: "not-yet",
            shown_cycle: newest,
            compared_with: None,
            prompts: sorted(views),
        });
    }
    let shown_cycle = med_public::cycle_arg(current).ok()?;
    let previous = current - 1;
    let before: Vec<&Prompt> = prompts.iter().copied().filter(|p| seen_in(p, previous)).collect();
    let current_group = |compared_with, prompts| {
        Some(Group { program, state: "current", shown_cycle, compared_with, prompts })
    };
    if before.is_empty() {
        let views = now.iter().map(|p| view_of(p, current, current, themes, None, None)).collect();
        return current_group(None, sorted(views));
    }
    // Only a source that was read this cycle, on a page of its own, says that a prompt is gone.
    let comparable: HashSet<&str> = now
        .iter()
        .flat_map(|p| &p.observations)
        .filter(|o| i64::from(o.cycle) == current && !forum(o.source_ref.as_deref()) && read.contains(&o.source))
        .map(|o| o.source.as_str())
        .collect();
    let mut views = Vec::new();
    let mut unmatched = Vec::new();
    for p in &now {
        if seen_in(p, previous) {
            views.push(view_of(p, current, current, themes, Some("same"), None));
        } else {
            unmatched.push(*p);
        }
    }
    let previous_only: Vec<&Prompt> = before
        .iter()
        .copied()
        .filter(|p| {
            !seen_in(p, current)
                && p.observations
                    .iter()
                    .any(|o| i64::from(o.cycle) == previous && comparable.contains(o.source.as_str()))
        })
        .collect();
    let older_for = reworded(&previous_only, &unmatched);
    for p in &unmatched {
        let older = older_for.get(p.id.as_str()).map(|older| older.text.clone());
        let status = if older.is_some() { "reworded" } else { "new" };
        views.push(view_of(p, current, current, themes, Some(status), older));
    }
    let matched: HashSet<&str> = older_for.values().map(|p| p.id.as_str()).collect();
    let gone = previous_only
        .iter()
        .filter(|p| !matched.contains(p.id.as_str()))
        .map(|p| view_of(p, previous, current, themes, Some("gone"), None))
        .collect();
    let mut views = sorted(views);
    views.extend(sorted(gone));
    current_group(Some(med_public::cycle_arg(previous).ok()?), views)
}

// `similarity.ts`.

const STOP_WORDS: &str = "a an the and or but nor of to in on at for with by from as into onto over than then so if not \
    no any all some such is are was were be been being am do does did done have has had having it its this that these \
    those you your yours yourself we our ours us they their them he she i me my mine what which who whom whose when \
    where why how would could should will can may might must shall about also there here please very more most much \
    many other another each one two three four five";

fn stem(word: &str) -> String {
    let long = |most| js::len(word) > most;
    let cut = |n: usize| &word[..word.len() - n];
    let w = if long(5) && word.ends_with("ly") {
        cut(2)
    } else if long(5) && word.ends_with("ing") {
        cut(3)
    } else if long(4) && (word.ends_with("ed") || word.ends_with("es")) {
        cut(2)
    } else if long(3) && word.ends_with('s') && !word.ends_with("ss") {
        cut(1)
    } else {
        word
    };
    // "faced" and "face" both end as "fac".
    if js::len(w) > 3 && w.ends_with('e') { w[..w.len() - 1].to_owned() } else { w.to_owned() }
}

fn content_words(text: &str) -> Vec<String> {
    let text: String = text.nfkc().collect::<String>().to_lowercase();
    let text: String = text.chars().filter(|c| !matches!(c, '\'' | '’')).collect();
    let stop: HashSet<&str> = STOP_WORDS.split_whitespace().collect();
    text.split(|c| !(js::is_letter(c) || js::is_number(c)))
        .filter(|w| !w.is_empty() && !stop.contains(w))
        .map(stem)
        .collect()
}

/// The words of a text and its neighbouring pairs; none for a text of fewer than three.
fn features(text: &str) -> Option<HashSet<String>> {
    let words = content_words(text);
    if words.len() < 3 {
        return None;
    }
    let mut out: HashSet<String> = words.windows(2).map(|pair| format!("{} {}", pair[0], pair[1])).collect();
    out.extend(words);
    Some(out)
}

/// `matchPrompts`: one old for one new, the closest first, none under a half. By the new one's id.
fn reworded<'a>(older: &[&'a Prompt], newer: &[&'a Prompt]) -> HashMap<&'a str, &'a Prompt> {
    let old: Vec<(&Prompt, HashSet<String>)> =
        older.iter().filter_map(|p| features(&p.text).map(|f| (*p, f))).collect();
    let mut pairs: Vec<(f64, &Prompt, &Prompt)> = Vec::new();
    for n in newer {
        let Some(new) = features(&n.text) else { continue };
        for (o, words) in &old {
            let shared = words.intersection(&new).count();
            let score = (2 * shared) as f64 / (words.len() + new.len()) as f64;
            if score >= 0.5 {
                pairs.push((score, n, o));
            }
        }
    }
    pairs.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| js::compare_ids(&a.1.id, &b.1.id))
            .then_with(|| js::compare_ids(&a.2.id, &b.2.id))
    });
    let mut used = HashSet::new();
    let mut out: HashMap<&str, &Prompt> = HashMap::new();
    for (_, new, old) in pairs {
        if !out.contains_key(new.id.as_str()) && used.insert(old.id.as_str()) {
            out.insert(&new.id, old);
        }
    }
    out
}

// The school's tab.

struct SecondariesQuery(&'static str);

impl Input for SecondariesQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(SecondariesQuery(given.query.one_of("program", &["ALL", "REG", "PHD"])?.unwrap_or("ALL")))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    source: &'static str,
    url: Option<String>,
    checked_at: At,
    status: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Policy {
    program: String,
    rolling: bool,
    evidence: String,
    url: String,
    checked_on: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Turnaround {
    program: String,
    members: i32,
    p25_days: i32,
    median_days: i32,
    p75_days: i32,
    as_of: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Secondaries {
    cycle_year: i64,
    groups: Vec<Group>,
    sources: Vec<Source>,
    admissions: Vec<Policy>,
    turnaround: Vec<Turnaround>,
}

/// `SAFE_PART`.
fn safe(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// One line for each source that has been read, with the page it was read on where one is known.
async fn sources(ctx: &Ctx, school: &str, prompts: &[Prompt]) -> Result<Vec<Source>, Fail> {
    let check_sql = r#"select source::text, "checkedAt", status::text from med_secondary_check where "schoolId" = $1"#;
    let alias_sql = r#"select source::text, "sourceKey" from med_school_alias
        where "schoolId" = $1 and source in ('ADMIT', 'SDN')"#;
    let own: Args<'_> = &[&school];
    let (checks, aliases) = tokio::try_join!(
        ctx.db.all("medSecondaryCheck.ofSchool", check_sql, own),
        ctx.db.all("medSchoolAlias.forSecondaries", alias_sql, own),
    )?;
    let (mut admit, mut sdn) = (None, None);
    for row in &aliases {
        let source: &str = row.try_get(0)?;
        let key: &str = row.try_get(1)?;
        if source == "ADMIT" && admit.is_none() && safe(key) {
            admit = Some(format!("https://med.admit.org/secondary-essays/{key}"));
        } else if source == "SDN"
            && sdn.is_none()
            && let Some((code, slug)) = summary_key(key).filter(|(code, slug)| safe(code) && safe(slug))
        {
            sdn = Some(format!(
                "https://www.studentdoctor.net/schools-database/medical-school/essay-questions/{code}/{slug}"
            ));
        }
    }
    let observed: Vec<&Observation> = prompts.iter().flat_map(|p| &p.observations).collect();
    let mut out = Vec::new();
    for source in SOURCES {
        let mut check = None;
        for row in &checks {
            if row.try_get::<_, &str>(0)? == source {
                check = Some((row.try_get::<_, At>(1)?, row.try_get::<_, String>(2)?));
                break;
            }
        }
        let seen: Vec<&&Observation> = observed.iter().filter(|o| o.source == source).collect();
        if check.is_none() && seen.is_empty() {
            continue;
        }
        let url = match source {
            "ADMIT" => admit.clone(),
            "SDN" => sdn.clone(),
            _ => {
                // The school's own page, as the newest sighting names it.
                let mut own: Vec<&&Observation> =
                    seen.iter().copied().filter(|o| o.source_ref.as_ref().is_some_and(|r| !r.is_empty())).collect();
                own.sort_by(|a, b| b.cycle.cmp(&a.cycle).then(b.checked.cmp(&a.checked)));
                own.first().and_then(|o| o.source_ref.clone())
            }
        };
        let newest = seen.iter().fold(0, |newest, o| newest.max(o.checked.0));
        let (checked_at, status) = check.unwrap_or_else(|| (At(newest), "OK".to_owned()));
        out.push(Source { source, url, checked_at, status });
    }
    Ok(out)
}

async fn secondaries(ctx: Ctx, SecondariesQuery(program): SecondariesQuery) -> Result<Reply, Fail> {
    let Some(found) = med_public::find_school(&ctx).await? else { return med_public::not_found() };
    let id = found.id;
    // The secondary cycle, which turns on the 1st of June, whatever cycle the interviews are at.
    let cycle = med::current_cycle(At::now());
    let wanted = med_public::programs_of(Some(program));
    let stored = Stored::of(&ctx, std::slice::from_ref(&id), cycle).await?;
    let mine = stored.prompts.get(&id).map(Vec::as_slice).unwrap_or_default();
    let sources = sources(&ctx, &id, mine).await?;
    let policy_sql = r#"select program::text, rolling, evidence, url, to_char("checkedOn", 'YYYY-MM-DD')
        from med_school_admissions_policy where "schoolId" = $1"#;
    let turnaround_sql = r#"select program::text, members, "p25Days", "medianDays", "p75Days",
            to_char("asOf", 'YYYY-MM-DD')
        from med_secondary_turnaround where "schoolId" = $1"#;
    let by_id: Args<'_> = &[&id];
    let (policy_rows, turnaround_rows) = tokio::try_join!(
        ctx.db.all("medSchoolAdmissionsPolicy.ofSchool", policy_sql, by_id),
        ctx.db.all("medSecondaryTurnaround.ofSchool", turnaround_sql, by_id),
    )?;
    let mut admissions = Vec::new();
    for row in &policy_rows {
        let program: String = row.try_get(0)?;
        if wanted.contains(&program) {
            admissions.push(Policy {
                program,
                rolling: row.try_get(1)?,
                evidence: row.try_get(2)?,
                url: row.try_get(3)?,
                checked_on: row.try_get(4)?,
            });
        }
    }
    // REG first: false sorts before true.
    admissions.sort_by_key(|p| p.program != "REG");
    let mut turnaround = Vec::new();
    for row in &turnaround_rows {
        let program: String = row.try_get(0)?;
        if wanted.contains(&program) {
            turnaround.push(Turnaround {
                program,
                members: row.try_get(1)?,
                p25_days: row.try_get(2)?,
                median_days: row.try_get(3)?,
                p75_days: row.try_get(4)?,
                as_of: row.try_get(5)?,
            });
        }
    }
    turnaround.sort_by_key(|t| t.program != "REG");
    let mut groups = stored.view(&ctx.build.med.theme_ids, &id, cycle);
    groups.retain(|group| wanted.iter().any(|w| w == group.program));
    Reply::json(&Secondaries { cycle_year: cycle, groups, sources, admissions, turnaround })
}

// A member's overlap.

/// `overlapQuery`: the list of a list source, none of a tracker source.
pub(super) struct Own {
    pub source: &'static str,
    pub list: Option<String>,
}

impl Input for Own {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.only(&["source", "list"])?;
        let source = given.query.one_of("source", &["list", "tracker"])?.ok_or(Invalid::Query)?;
        let list = given.query.text("list", 1..=64)?.map(str::to_owned);
        if (source == "list") != list.is_some() {
            return Err(Invalid::Query);
        }
        Ok(Own { source, list })
    }
}

/// The id of the reader's own list, or nothing.
pub(super) async fn own_list(ctx: &Ctx, list: &str) -> Result<Option<String>, Fail> {
    // A text with a zero byte is no id; Postgres would refuse it.
    let sql = r#"select id from med_school_list where id = $1 and "userId" = $2 limit 1"#;
    let row = ctx.db.one("medSchoolList.own", sql, &[&list, &ctx.me()?.id]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    slug: String,
    school_name: String,
    program: &'static str,
    prompt_id: String,
    text: String,
    limit: Option<Limit>,
    optional: bool,
    basis: &'static str,
    #[serde(skip)]
    name_rank: i64,
    #[serde(skip)]
    text_rank: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Theme {
    theme: String,
    schools: usize,
    shortest_words: Option<i32>,
    longest_words: Option<i32>,
    entries: Vec<std::rc::Rc<Entry>>,
}

#[derive(Serialize)]
struct Named {
    slug: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overlap {
    cycle_year: i64,
    source: &'static str,
    groups: Vec<Theme>,
    without_prompts: Vec<Named>,
    school_count: usize,
}

/// (school, whether the combined program's prompts are wanted) of the list or tracker, in the order it is read.
async fn wanted(ctx: &Ctx, own: &Own, cycle: i64) -> Result<Option<Vec<(String, bool)>>, Fail> {
    let mut out = Vec::new();
    let rows = match &own.list {
        Some(list) => {
            let Some(list) = own_list(ctx, list).await? else { return Ok(None) };
            let sql = r#"select "schoolId", program::text from med_school_list_item where "listId" = $1 limit $2"#;
            ctx.db.all("medSchoolListItem.schools", sql, &[&list, &ITEMS]).await?
        }
        None => {
            let sql = r#"select a."schoolId", a.program::text from med_tracker_application a
                join med_tracker_cycle c on c.id = a."cycleId" where c."userId" = $1 and c."cycleYear" = $2"#;
            let cycle = med_public::cycle_arg(cycle)?;
            ctx.db.all("medTrackerApplication.schools", sql, &[&ctx.me()?.id, &cycle]).await?
        }
    };
    for row in &rows {
        out.push((row.try_get(0)?, row.try_get::<_, &str>(1)? == "PHD"));
    }
    Ok(Some(out))
}

/// A school of the list: its slug, name and place by name.
struct Known {
    slug: String,
    name: String,
    rank: i64,
}

async fn overlap(ctx: Ctx, own: Own) -> Result<Reply, Fail> {
    let cycle = med::current_cycle(At::now());
    let Some(wanted) = wanted(&ctx, &own, cycle).await? else { return med_public::not_found() };
    let ids: Vec<String> = wanted.iter().map(|w| w.0.clone()).collect::<HashSet<_>>().into_iter().collect();
    let mut known: HashMap<String, Known> = HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select id, slug, name, dense_rank() over (order by name collate "en-x-icu")
            from med_school where id = any($1) and active"#;
        for row in ctx.db.all("medSchool.named", sql, &[&ids]).await? {
            let school = Known { slug: row.try_get(1)?, name: row.try_get(2)?, rank: row.try_get(3)? };
            known.insert(row.try_get(0)?, school);
        }
    }
    let open: Vec<String> = known.keys().cloned().collect();
    let stored = Stored::of(&ctx, &open, cycle).await?;
    // The same school twice is one school.
    let mut schools: Vec<(&String, bool)> = Vec::new();
    for (school, phd) in &wanted {
        if !known.contains_key(school) {
            continue;
        }
        match schools.iter_mut().find(|(id, _)| *id == school) {
            Some((_, wants_phd)) => *wants_phd |= phd,
            None => schools.push((school, *phd)),
        }
    }
    let theme_ids = &ctx.build.med.theme_ids;
    let mut themes: Vec<(String, Vec<std::rc::Rc<Entry>>)> = Vec::new();
    let mut without_prompts = Vec::new();
    for (id, phd) in schools {
        let school = &known[id];
        let mut any = false;
        for group in stored.view(theme_ids, id, cycle) {
            if group.program == "PHD" && !phd {
                continue;
            }
            for p in group.prompts {
                // A school that stopped asking it is not asking it this cycle.
                if p.status == Some("gone") {
                    continue;
                }
                any = true;
                let entry = std::rc::Rc::new(Entry {
                    slug: school.slug.clone(),
                    school_name: school.name.clone(),
                    program: group.program,
                    prompt_id: p.id,
                    text: p.text,
                    limit: p.limit,
                    optional: p.optional,
                    basis: if group.state == "not-yet" { "last-cycle" } else { "current" },
                    name_rank: school.rank,
                    text_rank: p.rank,
                });
                for theme in p.themes {
                    match themes.iter_mut().find(|(known, _)| *known == theme) {
                        Some((_, list)) => list.push(entry.clone()),
                        None => themes.push((theme, vec![entry.clone()])),
                    }
                }
            }
        }
        if !any {
            without_prompts.push(Named { slug: school.slug.clone(), name: school.name.clone() });
        }
    }
    let mut groups: Vec<Theme> = themes
        .into_iter()
        .map(|(theme, mut entries)| {
            entries.sort_by_key(|e| (e.name_rank, e.program == "PHD", e.text_rank));
            let words: Vec<i32> = entries
                .iter()
                .filter_map(|e| e.limit.as_ref().filter(|l| l.kind == "WORDS").map(|l| l.value))
                .collect();
            Theme {
                theme,
                schools: entries.iter().map(|e| e.slug.as_str()).collect::<HashSet<_>>().len(),
                shortest_words: words.iter().copied().min(),
                longest_words: words.iter().copied().max(),
                entries,
            }
        })
        .collect();
    let place = |theme: &str| theme_ids.iter().position(|id| id == theme);
    groups.sort_by(|a, b| {
        (a.theme == "other")
            .cmp(&(b.theme == "other"))
            .then(b.schools.cmp(&a.schools))
            .then_with(|| place(&a.theme).cmp(&place(&b.theme)))
    });
    let school_count = known.len();
    Reply::json(&Overlap { cycle_year: cycle, source: own.source, groups, without_prompts, school_count })
}
