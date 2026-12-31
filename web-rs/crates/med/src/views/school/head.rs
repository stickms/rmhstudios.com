//! The school page's head (`app/routes/med/$slug.tsx`, `engine/headline-figures.ts`).

use serde::Deserialize;
use serde_json::json;
use site_ui::address::segment;
use site_ui::pages::{Head, Image};

use super::data::{self, Detail};
use super::facts::rules::qualifier_note;
use crate::query::Cache;

#[derive(Deserialize)]
struct Stat {
    kind: String,
    program: String,
    value: String,
    qualifier: Option<String>,
}

#[derive(Deserialize)]
struct Class {
    #[serde(default)]
    stats: Vec<Stat>,
}

#[derive(Deserialize)]
struct Classes {
    #[serde(default)]
    classes: Vec<Class>,
}

/// The newest class's MCAT and GPA as "median MCAT 519", leaving out a figure with a scope of its own.
fn figures(classes: &[Class]) -> Vec<String> {
    let Some(newest) = classes.first() else { return Vec::new() };
    let pick = |order: [(&str, &str); 3]| {
        order.iter().find_map(|(kind, label)| {
            let stat =
                newest.stats.iter().find(|s| s.kind == *kind && s.program == "REG" && !s.value.trim().is_empty())?;
            Some((label.to_string(), stat.value.trim().to_owned(), qualifier_note(stat.qualifier.as_deref())))
        })
    };
    [
        pick([("MCAT_MEDIAN", "Median MCAT"), ("MCAT_MEAN", "Mean MCAT"), ("MCAT_SCORE", "MCAT")]),
        pick([("GPA_MEDIAN", "Median GPA"), ("GPA_MEAN", "Mean GPA"), ("GPA_SCORE", "GPA")]),
    ]
    .into_iter()
    .flatten()
    .filter(|(_, _, scope)| scope.is_none())
    .map(|(label, value, _)| format!("{} {value}", lower_first(&label)))
    .collect()
}

/// "Median MCAT" reads "median MCAT" in a sentence; a first word in capitals stays.
fn lower_first(text: &str) -> String {
    let first = text.split(' ').next().unwrap_or_default();
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if first != first.to_uppercase() => c.to_lowercase().chain(chars).collect(),
        _ => text.to_owned(),
    }
}

/// Two schools share some names: the degree or the campus tells them apart.
fn head_name(school: &data::School) -> String {
    match school.name.as_str() {
        "Michigan State University" | "Nova Southeastern University" => format!("{} ({})", school.name, school.degree),
        "University of South Carolina" | "Western University of Health Sciences" => {
            format!("{} ({})", school.name, school.city)
        }
        _ => school.name.clone(),
    }
}

fn description(name: &str, figures: &[String]) -> String {
    if figures.is_empty() {
        // A long name takes the room of the second clause.
        let rest = if name.chars().count() > 60 { "" } else { ", with secondaries and interview questions" };
        return format!(
            "Reported interview invites and decisions at {name} by day{rest}. Reported events, not applicants."
        );
    }
    let list = figures.join(", ");
    format!(
        "Reported interview invites and decisions at {name} by day. Entering class: {list}. Reported events, not applicants."
    )
}

pub fn of(slug: &str, cache: &Cache) -> Head {
    let path = format!("/med/{}", segment(slug));
    let image = Some(Image {
        url: format!("/api/og/med-school/{}?v=med-1", segment(slug)),
        size: Some((1200, 630)),
        alt: None,
    });
    let Some(detail) = cache.read::<Detail>(&data::detail_path(slug)) else {
        // An unknown school: React's 404 says what the site says of itself, and names no canonical address.
        return Head {
            title: "RMH Studios \u{2014} The community for making, playing, and sharing.".to_owned(),
            description:
                "A social-first home for original games, creative tools, music, learning, and the people making them."
                    .to_owned(),
            path,
            no_canonical: true,
            ..Head::default()
        };
    };
    let classes = cache.read::<Classes>(&data::facts_path(slug)).map(|c| c.classes).unwrap_or_default();
    let name = head_name(&detail.school);
    let crumb = |position: u32, name: &str, path: &str| json!({ "@type": "ListItem", "position": position, "name": name, "item": format!("https://rmhstudios.com{path}") });
    Head {
        title: format!("{name} | RMH Med Schools"),
        description: description(&name, &figures(&classes)),
        image,
        json_ld: vec![json!({
            "@context": "https://schema.org",
            "@type": "BreadcrumbList",
            "itemListElement": [crumb(1, "RMH Med Schools", "/med"), crumb(2, &detail.school.name, &path)],
        })],
        path,
        ..Head::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_the_newest_class() {
        let stat = |kind: &str, value: &str, qualifier: Option<&str>| Stat {
            kind: kind.into(),
            program: "REG".into(),
            value: value.into(),
            qualifier: qualifier.map(Into::into),
        };
        let classes = [Class {
            stats: vec![stat("MCAT_MEDIAN", "519", None), stat("GPA_MEAN", "3.8", Some("five-year average"))],
        }];
        assert_eq!(figures(&classes), ["median MCAT 519"]);
        assert!(description("X", &figures(&classes)).contains("Entering class: median MCAT 519."));
        assert!(!description(&"x".repeat(61), &[]).contains("secondaries"));
    }
}
