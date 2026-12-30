//! The picture-to-text tool's own rules (`lib/toolbox/ocr.ts`, `ocr-layout.ts`), apart from the browser, with their
//! tests. The reading itself stays in the engines behind the `ocr` widget: the networks find and read each line, and
//! what comes back is put in reading order, paged and tidied here.

use serde::Deserialize;

/// Languages by ISO 639-3 code (Chinese by its script), each named in itself.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("eng", "English"),
    ("spa", "Español"),
    ("fra", "Français"),
    ("deu", "Deutsch"),
    ("ita", "Italiano"),
    ("por", "Português"),
    ("rus", "Русский"),
    ("ara", "العربية"),
    ("hin", "हिन्दी"),
    ("chi_sim", "简体中文"),
    ("jpn", "日本語"),
    ("kor", "한국어"),
];

pub fn is_language(code: &str) -> bool {
    LANGUAGES.iter().any(|(c, _)| *c == code)
}

/// The language to start on for a visitor reading the site in `locale`.
pub fn language_for(locale: &str) -> &'static str {
    let short = locale.to_lowercase();
    match short.split(['-', '_']).next().unwrap_or_default() {
        "es" => "spa",
        "fr" => "fra",
        "de" => "deu",
        "it" => "ita",
        "pt" => "por",
        "ru" => "rus",
        "ar" => "ara",
        "hi" => "hin",
        "zh" => "chi_sim",
        "ja" => "jpn",
        "ko" => "kor",
        _ => "eng",
    }
}

/// What reads a line, by the name the widget takes. Each also reads English.
pub fn model_for(language: &str) -> &'static str {
    match language {
        "rus" => "cyrillic",
        "ara" => "arabic",
        "hin" => "devanagari",
        "jpn" => "japanese",
        "kor" => "korean",
        _ => "common",
    }
}

/// A PDF by its type, or by its name where the browser gives none.
pub fn is_pdf(name: &str, kind: &str) -> bool {
    kind == "application/pdf" || name.to_lowercase().ends_with(".pdf")
}

/// Scripts written with no space between words. Hangul is not one.
fn unspaced(c: char) -> bool {
    matches!(c,
        '\u{2e80}'..='\u{2eff}' | '\u{3005}' | '\u{3007}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}' | '\u{3041}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}'
        | '\u{ff66}'..='\u{ff9d}' | '\u{3001}'..='\u{3011}' | '\u{ff01}'..='\u{ff1f}')
}

/// The lines of each paragraph as one line, with words split over two lines put back together.
pub fn join_lines(text: &str) -> String {
    // A paragraph ends at a line with nothing on it.
    let mut paragraphs: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.split('\n') {
        let line = line.trim();
        if line.is_empty() {
            paragraphs.push(Vec::new());
        } else if let Some(last) = paragraphs.last_mut() {
            last.push(line);
        }
    }
    let joined = paragraphs.into_iter().filter(|p| !p.is_empty()).map(|lines| {
        let mut whole = String::new();
        for line in lines {
            if whole.is_empty() {
                whole.push_str(line);
                continue;
            }
            let mut end = whole.chars().rev();
            let (last, before) = (end.next(), end.next());
            let first = line.chars().next();
            if last == Some('-') && before.is_some_and(char::is_alphabetic) && first.is_some_and(char::is_lowercase) {
                whole.pop();
            } else if !(last.is_some_and(unspaced) && first.is_some_and(unspaced)) {
                whole.push(' ');
            }
            whole.push_str(line);
        }
        whole
    });
    joined.collect::<Vec<_>>().join("\n\n")
}

/// The reader's own confidence, 0 to 100, under which the text is likely wrong in places.
pub const LOW_CONFIDENCE: f64 = 85.0;

/// What has been read of a file so far. A picture is one page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// As read, then as edited.
    pub text: String,
    pub pages_read: u32,
    /// 0 until the file is open.
    pub pages: u32,
    /// Whether any page had text.
    pub found: bool,
    /// Pages, from 1, that are likely wrong in places, or could not be drawn.
    pub unsure: Vec<u32>,
}

impl Reading {
    /// Takes the next page: its text and the reader's confidence, or None for a page that could not be drawn.
    pub fn add_page(&mut self, page: Option<(&str, f64)>) {
        self.pages_read += 1;
        let poor = page.is_none_or(|(text, sure)| !text.is_empty() && sure < LOW_CONFIDENCE);
        if let Some((text, _)) = page.filter(|(text, _)| !text.is_empty()) {
            if !self.text.is_empty() {
                self.text.push_str("\n\n");
            }
            self.text.push_str(text);
            self.found = true;
        }
        if poor {
            self.unsure.push(self.pages_read);
        }
    }
}

/// A line of text: its middle, its length along the text, its height across it, and its tilt in radians.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct TextBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub angle: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Line {
    #[serde(rename = "box")]
    pub area: TextBox,
    pub text: String,
}

impl TextBox {
    /// The box as it was found. The engine hands back a line running up or down the page turned to how it reads, a
    /// quarter turn either way; boxes as found are within 45 degrees of level.
    pub fn as_found(self) -> TextBox {
        let quarter = std::f64::consts::FRAC_PI_2;
        if self.angle.abs() <= quarter / 2.0 + 1e-9 {
            return self;
        }
        let angle = if self.angle < 0.0 { self.angle + quarter } else { self.angle - quarter };
        TextBox { width: self.height, height: self.width, angle, ..self }
    }
}

/// Hebrew and Arabic letters, their extensions and presentation forms.
fn right_to_left(text: &str) -> bool {
    let rtl = text
        .chars()
        .filter(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'))
        .count();
    rtl * 2 > text.chars().filter(|c| c.is_alphabetic()).count()
}

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len().saturating_sub(1) / 2).copied().unwrap_or(0.0)
}

/// A line with the page turned level.
#[derive(Clone)]
struct Placed {
    text: String,
    left: f64,
    right: f64,
    y: f64,
    height: f64,
}
type Row = Vec<Placed>;

/// Lines side by side, each row ordered from the left.
fn rows_of(lines: &[Placed]) -> Vec<Row> {
    let mut sorted: Vec<&Placed> = lines.iter().collect();
    sorted.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut rows: Vec<Row> = Vec::new();
    for line in sorted {
        let row = rows.iter_mut().rev().find(|r| {
            let near = r
                .iter()
                .reduce(|best, l| if (l.left - line.left).abs() < (best.left - line.left).abs() { l } else { best });
            near.is_some_and(|near| (near.y - line.y).abs() < 0.5 * near.height.min(line.height))
                && r.iter().all(|l| line.left >= l.right - l.height || line.right <= l.left + l.height)
        });
        match row {
            Some(row) => row.push(line.clone()),
            None => rows.push(vec![line.clone()]),
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.left.total_cmp(&b.left));
    }
    rows
}

/// A column of prose has this many lines, most of them this many times as long as they are high.
const COLUMN_LINES: usize = 4;
const COLUMN_WIDTH: f64 = 8.0;

/// Where a run of rows starting at `from` splits into two columns of prose. A table or a receipt does not.
fn columns_from(rows: &[Row], from: usize) -> Option<(usize, f64)> {
    let mut found = None;
    let mut boxes: Vec<&Placed> = Vec::new();
    for (to, row) in rows.iter().enumerate().skip(from) {
        boxes.extend(row);
        let height = middle(boxes.iter().map(|b| b.height).collect());
        let mut sorted = boxes.clone();
        sorted.sort_by(|a, b| a.left.total_cmp(&b.left));
        let mut reach = f64::NEG_INFINITY;
        let mut gap: Option<(f64, f64)> = None;
        for b in sorted {
            let size = b.left - reach;
            if size.is_finite() && size > height * 0.5 && size > gap.map_or(0.0, |g| g.1) {
                gap = Some((b.left - size / 2.0, size));
            }
            reach = reach.max(b.right);
        }
        let Some((at, _)) = gap else {
            // One column's first line may come before the other's.
            if to > from {
                break;
            }
            continue;
        };
        let is_column = |left: bool| {
            let side: Vec<&&Placed> = boxes.iter().filter(|b| if left { b.left < at } else { b.left > at }).collect();
            side.len() >= COLUMN_LINES
                && middle(side.iter().map(|b| (b.right - b.left) / b.height).collect()) >= COLUMN_WIDTH
        };
        if is_column(true) && is_column(false) {
            found = Some((to + 1, at));
        }
    }
    found
}

/// The text of `rows`, with an empty line where the space between two says a new paragraph starts.
fn paragraphs(rows: &[Row]) -> String {
    let y: Vec<f64> = rows.iter().map(|r| r.iter().map(|l| l.y).sum::<f64>() / r.len() as f64).collect();
    let height: Vec<f64> = rows.iter().map(|r| r.iter().map(|l| l.height).fold(0.0, f64::max)).collect();
    let steps: Vec<f64> = y.windows(2).map(|w| w[1] - w[0]).collect();
    let usual = middle(steps.clone());
    let mut out = String::new();
    for (i, row) in rows.iter().enumerate() {
        let mut cells: Vec<&str> = row.iter().map(|l| l.text.as_str()).collect();
        if right_to_left(&cells.join(" ")) {
            cells.reverse();
        }
        if i > 0 {
            let step = steps[i - 1];
            let apart = step > usual * 1.35 || step > 2.2 * height[i - 1].max(height[i]);
            out.push_str(if apart { "\n\n" } else { "\n" });
        }
        out.push_str(&cells.join(" "));
    }
    out
}

fn read(lines: &[Placed]) -> Vec<String> {
    let rows = rows_of(lines);
    let mut blocks = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < rows.len() {
        let Some((to, at)) = columns_from(&rows, i) else {
            i += 1;
            continue;
        };
        if i > start {
            blocks.push(paragraphs(&rows[start..i]));
        }
        let both: Vec<Placed> = rows[i..to].iter().flatten().cloned().collect();
        let mut sides: [Vec<Placed>; 2] = [
            both.iter().filter(|l| l.left < at).cloned().collect(),
            both.iter().filter(|l| l.left > at).cloned().collect(),
        ];
        if right_to_left(&both.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ")) {
            sides.reverse();
        }
        for side in &sides {
            blocks.extend(read(side));
        }
        start = to;
        i = to;
    }
    if start < rows.len() {
        blocks.push(paragraphs(&rows[start..]));
    }
    blocks
}

/// Puts the lines read from a picture in reading order: rows, columns, paragraphs.
pub fn lay_out(lines: &[Line]) -> String {
    // The page's tilt is that of its longer lines: a short word's is chance.
    let tilt = middle(
        lines
            .iter()
            .flat_map(|l| {
                let weight = (l.area.width / l.area.height).round().clamp(1.0, 20.0) as usize;
                std::iter::repeat_n(l.area.angle, weight)
            })
            .collect(),
    );
    let (sin, cos) = tilt.sin_cos();
    let placed: Vec<Placed> = lines
        .iter()
        .map(|Line { area: b, text }| {
            let x = b.x * cos + b.y * sin;
            Placed {
                text: text.clone(),
                left: x - b.width / 2.0,
                right: x + b.width / 2.0,
                y: b.y * cos - b.x * sin,
                height: b.height,
            }
        })
        .collect();
    read(&placed).join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f64, y: f64) -> Line {
        let width = text.chars().count() as f64 * 10.0;
        Line { area: TextBox { x: x + width / 2.0, y, width, height: 20.0, angle: 0.0 }, text: text.to_owned() }
    }

    #[test]
    fn starts_on_the_language_of_the_site() {
        let of = ["en", "es", "ar", "hi", "zh", "ja", "fr", "pt-BR", "xx"].map(language_for);
        assert_eq!(of, ["eng", "spa", "ara", "hin", "chi_sim", "jpn", "fra", "por", "eng"]);
        assert_eq!(["fra", "chi_sim", "rus"].map(model_for), ["common", "common", "cyrillic"]);
    }

    #[test]
    fn joins_the_lines_of_a_paragraph() {
        assert_eq!(
            join_lines("An exam-\nple of a\nparagraph.\n\nWell-\nKnown\n"),
            "An example of a paragraph.\n\nWell- Known"
        );
        assert_eq!(join_lines("这是\n中文"), "这是中文");
    }

    #[test]
    fn knows_a_pdf() {
        assert!(is_pdf("scan", "application/pdf"));
        assert!(is_pdf("Scan.PDF", ""));
        assert!(!is_pdf("pdf.png", "image/png"));
    }

    #[test]
    fn puts_the_pages_together_and_says_which_to_check() {
        let mut read = Reading { pages: 4, ..Reading::default() };
        for page in [Some(("One", 97.0)), Some(("", 0.0)), Some(("Thr3e", 60.0)), None] {
            read.add_page(page);
        }
        assert_eq!(
            read,
            Reading { text: "One\n\nThr3e".into(), pages_read: 4, pages: 4, found: true, unsure: vec![3, 4] }
        );
        let mut blank = Reading { pages: 1, ..Reading::default() };
        blank.add_page(Some(("", 0.0)));
        assert!(!blank.found && blank.unsure.is_empty() && blank.text.is_empty());
    }

    #[test]
    fn adds_a_page_after_edited_text() {
        let mut read = Reading { pages: 2, ..Reading::default() };
        read.add_page(Some(("Onc", 90.0)));
        read.text = "Once".into();
        read.add_page(Some(("Two", 90.0)));
        assert_eq!(read.text, "Once\n\nTwo");
    }

    #[test]
    fn keeps_a_receipt_row_together_on_a_slanted_photo() {
        let lines = [
            line("Oat milk", 0.0, 0.0),
            line("2.15", 400.0, 0.0),
            line("Bread", 0.0, 30.0),
            line("3.80", 400.0, 30.0),
            line("Total", 0.0, 90.0),
            line("5.95", 400.0, 90.0),
        ];
        let (sin, cos) = (-0.08f64).sin_cos();
        let turned = lines.clone().map(|Line { area: b, text }| Line {
            area: TextBox { angle: -0.08, x: b.x * cos - b.y * sin, y: b.x * sin + b.y * cos, ..b },
            text,
        });
        for page in [lines, turned] {
            let back: Vec<Line> = page.into_iter().rev().collect();
            assert_eq!(lay_out(&back), "Oat milk 2.15\nBread 3.80\n\nTotal 5.95");
        }
    }

    #[test]
    fn reads_one_column_of_prose_then_the_next() {
        let left = [
            "the harbour froze early",
            "and the ferries stopped",
            "a week before christmas",
            "so people walked across",
        ];
        let right =
            ["by february it cracked", "the council put up signs", "and two boys ignored it", "which made the evening"];
        let mut page = vec![line("A long title over both of the columns", 60.0, -50.0)];
        page.extend(left.iter().enumerate().map(|(i, t)| line(t, 0.0, i as f64 * 30.0)));
        page.extend(right.iter().enumerate().map(|(i, t)| line(t, 300.0, i as f64 * 30.0 + 4.0)));
        let wanted = ["A long title over both of the columns", &left.join("\n"), &right.join("\n")].join("\n\n");
        assert_eq!(lay_out(&page), wanted);
    }

    #[test]
    fn orders_a_right_to_left_row_from_the_right() {
        assert_eq!(lay_out(&[line("السعر", 300.0, 0.0), line("1,250", 0.0, 0.0)]), "السعر 1,250");
    }

    #[test]
    fn gives_a_turned_line_its_box_as_found() {
        let found = TextBox { x: 5.0, y: 5.0, width: 20.0, height: 200.0, angle: 0.1 };
        let quarter = std::f64::consts::FRAC_PI_2;
        for angle in [found.angle - quarter, found.angle + quarter] {
            let turned = TextBox { width: 200.0, height: 20.0, angle, ..found };
            assert!((turned.as_found().angle - 0.1).abs() < 1e-9);
            assert_eq!((turned.as_found().width, turned.as_found().height), (20.0, 200.0));
        }
        assert_eq!(found.as_found(), found);
    }
}
