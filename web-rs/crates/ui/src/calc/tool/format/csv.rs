//! CSV read and written (`lib/toolbox/csv.ts`): RFC 4180 and the variations people paste.

use super::json::{self, Members, Value};
use crate::calc::html::esc;

/// The same for this tool.
pub const EXAMPLE: &str = "name,role,joined\nAda,Engineer,1843\nGrace,Admiral,1944\nAlan,Logician,1936";

pub type Rows = Vec<Vec<String>>;

pub struct Parsed {
    pub rows: Rows,
    /// The line a quoted field that never closed was opened on.
    pub unterminated: Option<usize>,
}

pub fn parse(input: &str, delimiter: char) -> Parsed {
    let mut chars = input.strip_prefix('\u{feff}').unwrap_or(input).chars().peekable();
    let (mut rows, mut row, mut field) = (Vec::new(), Vec::new(), String::new());
    let (mut quoted, mut quote_line, mut line, mut content) = (false, 0, 1, false);
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.next_if_eq(&'"').is_some() {
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                line += usize::from(c == '\n');
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            (quoted, quote_line, content) = (true, line, true);
        } else if c == delimiter {
            row.push(std::mem::take(&mut field));
            content = true;
        } else if c == '\r' || c == '\n' {
            if content || !field.is_empty() {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            content = false;
            if c == '\r' {
                chars.next_if_eq(&'\n');
            }
            line += 1;
        } else {
            field.push(c);
            content = true;
        }
    }
    if content || !field.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Parsed { rows, unterminated: quoted.then_some(quote_line) }
}

/// Comma, semicolon, tab or pipe: whichever splits the first lines into the most even number of columns.
pub fn detect(input: &str) -> char {
    let sample: Vec<&str> = input
        .strip_prefix('\u{feff}')
        .unwrap_or(input)
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.is_empty())
        .take(10)
        .collect();
    let sample = sample.join("\n");
    let mut best = (',', 0.0);
    for delimiter in [',', ';', '\t', '|'] {
        let rows = parse(&sample, delimiter).rows;
        let Some(first) = rows.first().map(Vec::len).filter(|&n| n >= 2) else { continue };
        let even = rows.iter().filter(|row| row.len() == first).count() as f64 / rows.len() as f64;
        let score = even * 100.0 + first as f64;
        if score > best.1 {
            best = (delimiter, score);
        }
    }
    best.0
}

/// Quotes only the fields that need it, with CRLF line ends.
pub fn write(rows: &Rows, delimiter: char) -> String {
    let field = |f: &String| {
        let edge = |c: Option<char>| c.is_some_and(char::is_whitespace);
        if f.contains([delimiter, '"', '\r', '\n']) || edge(f.chars().next()) || edge(f.chars().next_back()) {
            format!("\"{}\"", f.replace('"', "\"\""))
        } else {
            f.clone()
        }
    };
    let mut sep = [0; 4];
    let sep = delimiter.encode_utf8(&mut sep);
    rows.iter().map(|row| row.iter().map(field).collect::<Vec<_>>().join(sep)).collect::<Vec<_>>().join("\r\n")
}

/// A cell as a value: numbers, booleans and empty cells.
pub fn infer(cell: &str) -> Value {
    match cell {
        "" => return Value::Null,
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        _ => {}
    }
    if json::number_length(cell) == Some(cell.len())
        && let Ok(n) = cell.parse::<f64>()
        && n.is_finite()
        && (n.abs() <= 9_007_199_254_740_991.0 || cell.contains('.'))
    {
        return Value::Num(json::js_number(n));
    }
    Value::Str(cell.to_owned())
}

/// With a header row, objects keyed by it (a blank or repeated name gets a number); without one, arrays.
pub fn to_json(rows: &Rows, header: bool, inferred: bool) -> Value {
    let cell = |v: &str| if inferred { infer(v) } else { Value::Str(v.to_owned()) };
    if !header {
        return Value::Arr(rows.iter().map(|r| Value::Arr(r.iter().map(|v| cell(v)).collect())).collect());
    }
    let Some((head, body)) = rows.split_first() else { return Value::Arr(Vec::new()) };
    let mut seen = std::collections::HashMap::new();
    let keys: Vec<String> = head
        .iter()
        .enumerate()
        .map(|(i, raw)| {
            let base = match raw.trim() {
                "" => format!("column{}", i + 1),
                name => name.to_owned(),
            };
            let n = seen.entry(base.clone()).or_insert(0);
            *n += 1;
            if *n == 1 { base } else { format!("{base}_{n}") }
        })
        .collect();
    let row = |r: &Vec<String>| {
        let mut members = Members::default();
        for i in 0..keys.len().max(r.len()) {
            let key = keys.get(i).cloned().unwrap_or_else(|| format!("column{}", i + 1));
            members.insert(key, cell(r.get(i).map_or("", String::as_str)));
        }
        members.done()
    };
    Value::Arr(body.iter().map(row).collect())
}

fn cell_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Str(s) | Value::Date(s) | Value::Num(s) => s.clone(),
        other => json::stringify(other, ""),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    InvalidJson,
    NotArray,
}

/// An array of objects becomes a header of every name seen and a row each; an array of arrays is written as it is.
pub fn from_json(text: &str) -> Result<Rows, Refused> {
    let Ok(value) = json::parse(text) else { return Err(Refused::InvalidJson) };
    let Value::Arr(items) = value else { return Err(Refused::NotArray) };
    if items.iter().all(|v| matches!(v, Value::Arr(_))) {
        let row = |v: &Value| match v {
            Value::Arr(cells) => cells.iter().map(cell_text).collect(),
            _ => Vec::new(),
        };
        return Ok(items.iter().map(row).collect());
    }
    let mut keys: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in &items {
        if let Value::Obj(members) = item {
            for (key, _) in members {
                if seen.insert(key.as_str()) {
                    keys.push(key.clone());
                }
            }
        }
    }
    let mut rows = vec![keys.clone()];
    for item in &items {
        rows.push(match item {
            Value::Obj(members) => {
                let by: std::collections::HashMap<&str, &Value> = members.iter().map(|(k, v)| (&**k, v)).collect();
                keys.iter().map(|k| by.get(&**k).map(|v| cell_text(v)).unwrap_or_default()).collect()
            }
            other => vec![cell_text(other)],
        });
    }
    Ok(rows)
}

/// Rows the preview table draws, and columns; the converted text always holds every one.
const PREVIEW_ROWS: usize = 20;
const PREVIEW_COLUMNS: usize = 100;

/// The preview table of `rows`, the first of them its head when `headed`. An empty one is a ruled, blank sheet.
pub fn table(rows: &Rows, headed: bool) -> String {
    let line = |row: &[String], cell: &str, open: &str| -> String {
        let cells: String =
            row.iter().take(PREVIEW_COLUMNS).map(|c| format!("<{cell}{open}><bdi>{}</bdi></{cell}>", esc(c))).collect();
        format!("<tr>{cells}</tr>")
    };
    if rows.is_empty() {
        let row = format!("<tr>{}</tr>", "<td></td>".repeat(6));
        return format!(r#"<table class="tf-blank" aria-hidden="true"><tbody>{}</tbody></table>"#, row.repeat(7));
    }
    let (head, body) = match rows.split_first() {
        Some((head, body)) if headed => (format!("<thead>{}</thead>", line(head, "th", r#" scope="col""#)), body),
        _ => (String::new(), &rows[..]),
    };
    let body: String = body.iter().take(PREVIEW_ROWS).map(|row| line(row, "td", "")).collect();
    format!("<table>{head}<tbody>{body}</tbody></table>")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(rows: &[&[&str]]) -> Rows {
        rows.iter().map(|r| r.iter().map(|c| (*c).to_owned()).collect()).collect()
    }

    fn said(value: &Value) -> String {
        json::stringify(value, "")
    }

    #[test]
    fn reads_quotes_delimiters_and_line_breaks() {
        let read = parse("name,quote\r\n\"Smith, J\",\"He said \"\"hi\"\"\nthen left\"\r\nLee,ok", ',').rows;
        assert_eq!(read, rows(&[&["name", "quote"], &["Smith, J", "He said \"hi\"\nthen left"], &["Lee", "ok"]]));
        assert_eq!(parse("\u{feff}a,,c\n\n,b,\n", ',').rows, rows(&[&["a", "", "c"], &["", "b", ""]]));
        assert_eq!(parse("a,b\n\"open,field\nmore", ',').unterminated, Some(2));
        assert_eq!(parse("a;b\n1;2", ';').rows, rows(&[&["a", "b"], &["1", "2"]]));
    }

    #[test]
    fn finds_the_delimiter() {
        assert_eq!(detect("a;b;c\n1;2,5;3"), ';');
        assert_eq!(detect("a\tb\n1\t2"), '\t');
        assert_eq!(detect("a|b\n1|2"), '|');
        assert_eq!(detect("a,b\n1,2"), ',');
        assert_eq!(detect("single column"), ',');
    }

    #[test]
    fn quotes_only_what_needs_it_and_round_trips() {
        let data =
            rows(&[&["plain", "with,comma", "with \"quote\"", "line\nbreak", " padded "], &["", "x", "y", "z", "w"]]);
        let text = write(&data, ',');
        assert_eq!(
            text.split("\r\n").next(),
            Some("plain,\"with,comma\",\"with \"\"quote\"\"\",\"line\nbreak\",\" padded \"")
        );
        assert_eq!(parse(&text, ',').rows, data);
    }

    #[test]
    fn keys_rows_by_a_header_and_infers() {
        let data = rows(&[&["id", "id", ""], &["1", "2", "3"]]);
        assert_eq!(said(&to_json(&data, true, false)), r#"[{"id":"1","id_2":"2","column3":"3"}]"#);
        let data = rows(&[&["n", "b", "e", "s"], &["1.5", "true", "", "007"]]);
        assert_eq!(said(&to_json(&data, true, true)), r#"[{"n":1.5,"b":true,"e":null,"s":"007"}]"#);
        assert_eq!(infer("12345678901234567890"), Value::Str("12345678901234567890".to_owned()));
        assert_eq!(said(&to_json(&rows(&[&["a", "b"]]), false, false)), r#"[["a","b"]]"#);
    }

    #[test]
    fn draws_a_preview_safely() {
        let html = table(&rows(&[&["<b>"], &["1"]]), true);
        assert!(html.contains("<th scope=\"col\"><bdi>&lt;b&gt;</bdi></th>"), "{html}");
        assert!(!table(&rows(&[&["a"]]), false).contains("thead"));
        let many: Rows = (0..50).map(|i| vec![i.to_string()]).collect();
        assert_eq!(table(&many, false).matches("<tr>").count(), 20);
    }

    #[test]
    fn writes_json_as_rows() {
        assert_eq!(
            from_json(r#"[{"a":1,"b":{"x":true}},{"c":null,"a":"two"}]"#),
            Ok(rows(&[&["a", "b", "c"], &["1", "{\"x\":true}", ""], &["two", "", ""]]))
        );
        assert_eq!(from_json("[[1,2],[3]]"), Ok(rows(&[&["1", "2"], &["3"]])));
        assert_eq!(from_json("{\"a\":1}"), Err(Refused::NotArray));
        assert_eq!(from_json("{"), Err(Refused::InvalidJson));
    }
}
