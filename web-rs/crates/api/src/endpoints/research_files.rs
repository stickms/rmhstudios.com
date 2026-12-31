//! RMH Research's two downloads: the saved library as BibTeX, RIS or CSL-JSON, and the kept passages as Markdown or
//! CSV (`lib/rmh-research/api/research.{library,highlights}.export.server.ts`). Both read only the member's own rows,
//! and cite from the records taken when the papers were saved.

use std::collections::HashMap;

use http::{Method, header};

use super::research::{SAVED, private, saved_id, saved_row, tag};
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::research_cite::{self as cite, CiteRecord, Style};

const LIBRARY: Limit = Limit::new("research-library-export", 20.0, 10 * 60_000).by_member();
const QUOTES: Limit = Limit::new("research-highlights-export", 20.0, 10 * 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/research/library/export", library).limit(LIBRARY),
        endpoint(Method::GET, "/api/research/highlights/export", highlights).limit(QUOTES),
    ]
}

/// A kept record as the formatters take it. One that is not whole is Node's to answer: it says what it says.
fn record(kept: &Json) -> Result<CiteRecord, Fail> {
    serde_json::from_slice(&js::stringify(kept)?).map_err(|_| Fail::Node)
}

fn attachment(text: String, mime: &str, name: &str) -> Reply {
    let mut reply = private(Reply::empty(200))
        .header(header::CONTENT_TYPE, &format!("{mime}; charset=utf-8"))
        .header(header::CONTENT_DISPOSITION, &format!("attachment; filename=\"{name}\""))
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    reply.body = text.into();
    reply
}

// ── the library ──────────────────────────────────────────────────────────

struct LibraryFile {
    format: &'static str,
    tag: Option<String>,
    status: Option<&'static str>,
    ids: Option<Vec<String>>,
}

/// `parseIdList`: saved papers' addresses, 1 to 500, without repeats.
fn id_list(raw: &str) -> Option<Vec<String>> {
    if js::points(raw) > 500 * 16 {
        return None;
    }
    let parts: Vec<&str> = raw.split(',').map(js::trim).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || parts.len() > 500 {
        return None;
    }
    let mut ids = parts.into_iter().map(saved_id).collect::<Option<Vec<_>>>()?;
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    Some(ids)
}

impl Input for LibraryFile {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(LibraryFile {
            format: query.one_of("format", &["bibtex", "ris", "csl-json"])?.ok_or(Invalid::Query)?,
            tag: query.last("tag").map(|raw| tag(raw).ok_or(Invalid::Query)).transpose()?,
            status: query.one_of("status", &["to_read", "reading", "done"])?,
            ids: query.last("ids").map(|raw| id_list(raw).ok_or(Invalid::Query)).transpose()?,
        })
    }
}

async fn library(ctx: Ctx, file: LibraryFile) -> Result<Reply, Fail> {
    let mut sql = Sql::new(SAVED);
    let user = sql.arg(ctx.me()?.id.clone());
    sql.push(&format!(r#" where s."userId" = {user}"#));
    if let Some(status) = file.status {
        let status = sql.arg(status.to_owned());
        sql.push(&format!(r#" and s.status = {status}::text::"ResearchReadStatus""#));
    }
    if let Some(tag) = file.tag {
        let tag = sql.arg(vec![tag]);
        sql.push(&format!(" and s.tags @> {tag}"));
    }
    if let Some(ids) = file.ids {
        let ids = sql.arg(ids);
        sql.push(&format!(r#" and s."workId" = any({ids}::text[])"#));
    }
    sql.push(r#" order by s."createdAt", s.id limit 5000"#);
    let rows = sql.all(&ctx.db, "researchSavedWork.export").await?;
    let records = rows.iter().map(|row| record(&saved_row(row)?.work.citation)).collect::<Result<Vec<_>, Fail>>()?;
    let (text, mime, extension) = match file.format {
        "bibtex" => (cite::bibtex(&records), "application/x-bibtex", "bib"),
        "ris" => (cite::ris(&records), "application/x-research-info-systems", "ris"),
        _ => (
            cite::csl_json(&records).map_err(|_| Fail::broke("CSL-JSON"))?,
            "application/vnd.citationstyles.csl+json",
            "json",
        ),
    };
    Ok(attachment(text, mime, &format!("rmh-research-library.{extension}")))
}

// ── the quote bank ───────────────────────────────────────────────────────

struct QuoteFile {
    csv: bool,
    style: Style,
    tag: Option<&'static str>,
}

impl Input for QuoteFile {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let format = query.one_of("format", &["md", "csv"])?.ok_or(Invalid::Query)?;
        let style = match query.one_of("style", &["apa", "mla", "chicago", "harvard", "vancouver"])? {
            Some("mla") => Style::Mla,
            Some("chicago") => Style::Chicago,
            Some("harvard") => Style::Harvard,
            Some("vancouver") => Style::Vancouver,
            _ => Style::Apa,
        };
        let tag = query.one_of("tag", &["none", "finding", "limitation", "method", "question"])?;
        Ok(QuoteFile { csv: format == "csv", style, tag })
    }
}

struct Quote {
    paper: String,
    page: i32,
    section: Option<String>,
    exact: String,
    note: String,
    tag: String,
    origin: String,
    created_at: At,
}

/// Markdown's inline punctuation, escaped so a quote reads as written.
fn markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "\\`*_[]<>#|".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// One CSV field. A leading `= + - @` would be a formula in a spreadsheet.
fn field(value: &str) -> String {
    let safe = if value.starts_with(['=', '+', '-', '@']) { format!("'{value}") } else { value.to_owned() };
    if safe.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", safe.replace('"', "\"\"")) } else { safe }
}

fn markdown_bank(quotes: &[Quote], papers: &HashMap<String, CiteRecord>, style: Style) -> String {
    let mut out: Vec<String> = vec!["# Quotes kept in RMH Research".into(), String::new()];
    let mut current = None;
    for q in quotes {
        let Some(paper) = papers.get(&q.paper) else { continue };
        if current != Some(&q.paper) {
            current = Some(&q.paper);
            out.push(format!("## {}", markdown(&cite::one_line(&paper.title))));
            out.extend([String::new(), markdown(&cite::format(paper, style)), String::new()]);
        }
        out.extend([format!("> {}", markdown(&cite::one_line(&q.exact))), String::new()]);
        let place = match q.section.as_deref().filter(|s| !s.is_empty()) {
            Some(section) => format!("p. {}, {}", q.page, markdown(&cite::one_line(section))),
            None => format!("p. {}", q.page),
        };
        let chosen = if q.origin == "passage" { " (chosen by the passages method)" } else { "" };
        out.extend([format!("{place}{chosen}"), String::new()]);
        if q.tag != "none" {
            out.extend([format!("Tag: {}", q.tag), String::new()]);
        }
        if !js::trim(&q.note).is_empty() {
            out.extend([format!("Note: {}", markdown(&cite::one_line(&q.note))), String::new()]);
        }
    }
    out.join("\n")
}

fn csv_bank(quotes: &[Quote], papers: &HashMap<String, CiteRecord>) -> String {
    let mut rows = vec!["paper,year,doi,page,section,quote,note,tag,origin,created".to_owned()];
    for q in quotes {
        let Some(paper) = papers.get(&q.paper) else { continue };
        let cells = [
            cite::one_line(&paper.title),
            paper.year.map_or_else(String::new, |y| y.to_string()),
            paper.ids.doi.clone().unwrap_or_default(),
            q.page.to_string(),
            q.section.clone().unwrap_or_default(),
            q.exact.clone(),
            q.note.clone(),
            q.tag.clone(),
            q.origin.clone(),
            q.created_at.to_string(),
        ];
        rows.push(cells.map(|cell| field(&cell)).join(","));
    }
    format!("{}\r\n", rows.join("\r\n"))
}

async fn highlights(ctx: Ctx, file: QuoteFile) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new(
        r#"select h."savedWorkId", h.page, h.section, h.exact, h.note, h.tag, h.origin, h."createdAt"
        from research_highlight h join research_saved_work s on s.id = h."savedWorkId""#,
    );
    let user = sql.arg(me.clone());
    sql.push(&format!(r#" where h."userId" = {user}"#));
    if let Some(tag) = file.tag {
        let tag = sql.arg(tag.to_owned());
        sql.push(&format!(" and h.tag = {tag}"));
    }
    sql.push(r#" order by s."createdAt", h."savedWorkId", h.page, h."startOffset", h.id limit 20000"#);
    let rows = sql.all(&ctx.db, "researchHighlight.export").await?;
    let quotes = rows
        .iter()
        .map(|row| {
            Ok(Quote {
                paper: row.try_get(0)?,
                page: row.try_get(1)?,
                section: row.try_get(2)?,
                exact: row.try_get(3)?,
                note: row.try_get(4)?,
                tag: row.try_get(5)?,
                origin: row.try_get(6)?,
                created_at: row.try_get(7)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let ids: Vec<String> = quotes.iter().map(|q| q.paper.clone()).collect();
    // Node reads each highlight's paper by the highlight's own tie to it, whoever's it is; a tie is made only by the
    // owner, and the second look at the owner is one more than that.
    let sql = format!(r#"{SAVED} where s.id = any($1::text[]) and s."userId" = $2"#);
    let works = ctx.db.all("researchSavedWork.quoted", &sql, &[&ids, &me]).await?;
    let mut papers = HashMap::new();
    for row in &works {
        papers.insert(row.try_get::<_, String>(0)?, record(&saved_row(row)?.work.citation)?);
    }
    Ok(if file.csv {
        attachment(csv_bank(&quotes, &papers), "text/csv", "rmh-research-quotes.csv")
    } else {
        let text = markdown_bank(&quotes, &papers, file.style);
        attachment(text, "text/markdown", "rmh-research-quotes.md")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_no_formula() {
        assert_eq!(field("=1+1"), "'=1+1");
        assert_eq!(field("a,\"b\""), "\"a,\"\"b\"\"\"");
        assert_eq!(id_list(" w12 ,PMID:3,W12"), Some(vec!["W12".into(), "pmid:3".into()]));
        assert_eq!(id_list(","), None);
    }
}
