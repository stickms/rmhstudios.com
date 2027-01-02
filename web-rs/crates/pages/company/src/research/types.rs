//! The shapes of the research API's answers (`lib/rmh-research/scholar/types.ts`), with the fields the pages read.

use serde::Deserialize;

#[derive(Deserialize, Default, Clone)]
pub struct FieldRef {
    pub id: i64,
    #[serde(default)]
    pub name: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Author {
    pub id: Option<String>,
    pub name: String,
    pub orcid: Option<String>,
    pub institutions: Vec<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Locations {
    pub pdf_url: Option<String>,
    pub landing_url: Option<String>,
    pub is_open_access: bool,
    pub oa_status: Option<String>,
    pub readable: bool,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Ids {
    pub openalex: Option<String>,
    pub doi: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub arxiv: Option<String>,
}

/// One row of a result list (`WorkSummary`).
#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Work {
    pub id: String,
    pub title: String,
    pub year: Option<i64>,
    pub date: Option<String>,
    #[serde(rename = "type")]
    pub kind_of: Option<String>,
    pub venue: Option<String>,
    pub authors: Vec<Author>,
    pub more_authors: bool,
    pub cited_by: i64,
    pub field: Option<FieldRef>,
    pub ids: Ids,
    pub locations: Locations,
    pub source: String,
    pub kind: Option<String>,
    pub retracted: bool,
}
