//! Data files in the converter (`data.ts`): read as their name says and written as the target, by the format tools'
//! readers and writers (`calc/tool/format/`), and kept from running as formulas in a spreadsheet.

use super::formats::extension_of;
use super::settings::Data;
use crate::calc::tool::format::data::{Format, Unreadable, Unwritable, read, write};
use crate::calc::tool::format::json::{Value, stringify};
use crate::calc::tool::format::{csv, json};

/// Why a data file could not be converted.
#[derive(Debug, PartialEq)]
pub enum Failure {
    Parse(String),
    TomlRoot,
    CsvShape,
    Unsupported,
}

fn value_of(text: &str, ext: &str, settings: &Data) -> Result<Value, Failure> {
    if ext == "csv" || ext == "tsv" {
        let delimiter = if ext == "tsv" { '\t' } else { csv::detect(text) };
        return Ok(csv::to_json(&csv::parse(text, delimiter).rows, settings.csv_header, settings.csv_infer));
    }
    let format = match ext {
        "yaml" | "yml" => Format::Yaml,
        "toml" => Format::Toml,
        _ => Format::Json,
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    read(text, format).map_err(|e| {
        Failure::Parse(match e {
            Unreadable::Said(said) => said,
            Unreadable::Json(e) => format!("{e:?}"),
        })
    })
}

/// A YAML document at four spaces a level. A list's items keep their two, which their dash sets.
fn wider(yaml: String) -> String {
    if yaml.lines().any(|line| line.trim_start().starts_with('-')) {
        return yaml;
    }
    let widen = |line: &str| {
        let pad = line.len() - line.trim_start_matches(' ').len();
        format!("{}{line}\n", " ".repeat(pad))
    };
    yaml.lines().map(widen).collect()
}

/// A cell a spreadsheet would run as a formula gets a `'` before it; a plain number is left alone.
pub fn guard_cell(cell: &str) -> String {
    if !cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        return cell.to_owned();
    }
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let s = cell.strip_prefix(['+', '-']).unwrap_or(cell);
    let (mantissa, exponent) = s.find(['e', 'E']).map_or((s, None), |i| (&s[..i], Some(&s[i + 1..])));
    let mantissa = match mantissa.split_once('.') {
        Some((a, "")) => digits(a),
        Some((a, b)) => (a.is_empty() || digits(a)) && digits(b),
        None => digits(mantissa),
    };
    let number = mantissa && exponent.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)));
    if number { cell.to_owned() } else { format!("'{cell}") }
}

/// `text`, read as the format its file name says, written as `target`.
pub fn convert(text: &str, file_name: &str, target: &str, settings: &Data) -> Result<String, Failure> {
    let value = value_of(text, &extension_of(file_name), settings)?;
    if target == "csv" {
        // An object holding one list is written as that list; anything else must be a list.
        let value = match value {
            Value::Obj(members) => {
                let mut lists = members.iter().filter(|(_, v)| matches!(v, Value::Arr(_)));
                match (lists.next(), lists.next()) {
                    (Some((_, list)), None) => list.clone(),
                    _ => Value::Obj(members.clone()),
                }
            }
            other => other,
        };
        let mut rows = csv::from_json(&stringify(&value, "")).map_err(|_| Failure::CsvShape)?;
        if settings.csv_guard {
            for cell in rows.iter_mut().flatten() {
                *cell = guard_cell(cell);
            }
        }
        return Ok(csv::write(&rows, settings.csv_delimiter.chars().next().unwrap_or(',')));
    }
    let format = match target {
        "json" => Format::Json,
        "yaml" => Format::Yaml,
        "toml" => Format::Toml,
        _ => return Err(Failure::Unsupported),
    };
    let mut out = match format {
        Format::Json if settings.indent == 0 => return Ok(stringify(&value, "")),
        Format::Json => stringify(&value, json::indent(if settings.indent == 4 { "4" } else { "2" })),
        _ => write(&value, format).map_err(|e| match e {
            Unwritable::TomlRoot => Failure::TomlRoot,
            Unwritable::Unsupported => Failure::Unsupported,
        })?,
    };
    if format == Format::Yaml && settings.indent == 4 {
        out = wider(out);
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}
