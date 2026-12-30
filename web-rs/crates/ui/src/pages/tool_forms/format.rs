//! `components/toolbox/{json,csv,data,markdown,sql,codeformat}`.

use crate::calc::html::esc;
use crate::calc::tool::format::{csv, data, json as doc, markdown, sql};
use crate::i18n::use_t;
use crate::pages::tool::*;

/// A copy button that says what it copies.
fn named_copy(html: &str, label: &str) -> String {
    let plain = esc(use_t("c-ui").s("copy", "Copy"));
    html.replace(
        &format!(r#"aria-label="{plain}" title="{plain}""#),
        &format!(r#"aria-label="{label}" title="{label}""#),
    )
}

/// Says that what an instrument shows is not the reader's own.
fn example(f: &Form, name: &str) -> String {
    format!(r#"<span class="tf-example" data-if="{name}">{}</span>"#, f.s("format-example", "Example"))
}

fn lib_failed(f: &mut Form) {
    f.say(
        "lib",
        f.t.s("format-lib-failed", "The formatter could not be downloaded. Check the connection and try again."),
    );
}

pub fn json(f: &mut Form) -> String {
    for (name, key, english) in [
        ("empty", "json-error-empty", "There is nothing to read yet."),
        ("unexpected", "json-error-unexpected", "A value cannot start here."),
        ("end", "json-error-end", "The document ends too early."),
        ("escape", "json-error-escape", "This escape sequence is not valid."),
        ("number", "json-error-number", "This number is not written the JSON way."),
        ("control", "json-error-control", "Strings cannot hold a raw tab or line break; escape it as \\t or \\n."),
        ("trailing", "json-error-trailing", "There is more text after the document ends."),
        ("colon", "json-error-colon", "A colon should follow this key."),
        ("key", "json-error-key", "Object keys must be strings in double quotes."),
        ("comma", "json-error-comma", "A comma or a closing bracket should come here."),
        ("at", "json-error-at", "Line {{line}}, column {{column}}: {{reason}}"),
        ("valid", "json-valid", "Valid JSON"),
    ] {
        f.say(name, f.t.s(key, english));
    }
    // The depth a document may have is fixed, so its plural is too.
    let deep = f.t.s("json-error-deep", "The document nests more than {{max}} levels deep.").replace("{{max}}", "1000");
    f.say("deep", &deep);
    f.say_count("bytes", "json-bytes", "{{count}} byte", "{{count}} bytes");

    let shown = doc::parse(doc::EXAMPLE).unwrap_or(doc::Value::Null);
    let written = doc::stringify(&shown, "  ");
    let depths = doc::silhouette(&shown, 160);
    let tag = example(f, "example");
    let gauge = format!(
        r#"<section class="tl-part tf-gauge tf-json" data-o="gauge" data-state="example">{tag}<div class="tf-verdict"><p class="tf-huge" dir="ltr" aria-hidden="true" data-o="mark">{{ }}</p><div class="tf-says"><p class="tf-say" aria-live="polite" data-o="status">{empty}</p>{error}</div></div><div class="tf-plate" dir="ltr"><svg class="tf-skyline" viewBox="0 0 {bars} 100" preserveAspectRatio="none" aria-hidden="true"><path data-o="skyline" d="{outline}"></path></svg><pre class="tf-spot" hidden><code><span data-o="before"></span><mark data-o="here"></mark><span data-o="after"></span></code></pre></div></section>"#,
        empty = f.s("json-error-empty", "There is nothing to read yet."),
        error = error("error", ""),
        bars = depths.len(),
        outline = doc::skyline(&depths),
    );
    let controls = format!(
        r#"<div class="tf-bar">{}{}</div>"#,
        select(
            "indent",
            &f.s("json-indent", "Layout"),
            "2",
            &[
                ("2", f.t.s("json-indent-2", "Two spaces").to_owned()),
                ("4", f.t.s("json-indent-4", "Four spaces").to_owned()),
                ("tab", f.t.s("json-indent-tab", "Tabs").to_owned()),
                ("minify", f.t.s("json-indent-minify", "Minified").to_owned()),
            ],
        ),
        switch("sort", &f.s("json-sort-keys", "Sort keys"), false, "")
    );
    let placeholder =
        format!(r#"placeholder="{}&#10;&#10;{}""#, f.s("json-placeholder", "Paste JSON here"), esc(&written));
    let hint = format!(r#"readonly placeholder="{}""#, esc(&written));
    let input = section("", "", &area(f, "text", &f.s("json-input", "JSON"), "", 16, &placeholder, ""));
    let output = named_copy(
        &area(f, "output", &f.s("json-output", "Formatted"), "", 16, &hint, ""),
        &f.s("json-copy", "Copy formatted JSON"),
    );
    let stats: String = [
        ("depth", "json-stats-depth", "Depth"),
        ("objects", "json-stats-objects", "Objects"),
        ("arrays", "json-stats-arrays", "Arrays"),
        ("keys", "json-stats-keys", "Keys"),
        ("strings", "json-stats-strings", "Strings"),
        ("numbers", "json-stats-numbers", "Numbers"),
        ("booleans", "json-stats-booleans", "Booleans"),
        ("nulls", "json-stats-nulls", "Nulls"),
        ("size", "json-stats-size", "Size, formatted"),
    ]
    .iter()
    .map(|&(name, key, english)| {
        let counted = doc::stats(&shown);
        let n = match name {
            "depth" => counted.depth,
            "objects" => counted.objects,
            "arrays" => counted.arrays,
            "keys" => counted.keys,
            "strings" => counted.strings,
            "numbers" => counted.numbers,
            "booleans" => counted.booleans,
            "nulls" => counted.nulls,
            _ => written.len(),
        };
        // The browser writes the size with its unit.
        let n = if name == "size" { format!("{n} B") } else { n.to_string() };
        format!(r#"<div><dt class="t-meta">{}</dt><dd><bdi data-o="{name}">{n}</bdi></dd></div>"#, f.s(key, english))
    })
    .collect();
    let stats = section(
        &f.s("json-stats", "Structure"),
        &example(f, "example"),
        &format!(r#"<dl class="tf-stats">{stats}</dl>"#),
    );
    [
        gauge,
        controls,
        grid(2, &[input, section("", "", &output)].concat()),
        format!(r#"<div class="tl-when" data-if="stats">{stats}</div>"#),
    ]
    .concat()
}

pub fn csv(f: &mut Form) -> String {
    for (name, key, english) in [
        ("auto", "csv-delimiter-auto", "Detect"),
        ("found", "csv-delimiter-auto-found", "Detect ({{found}})"),
        ("tab", "csv-delimiter-tab", "Tab"),
        ("semicolon", "csv-delimiter-semicolon", "Semicolon"),
        ("pipe", "csv-delimiter-pipe", "Pipe"),
        ("comma", "csv-delimiter-comma", "Comma"),
        ("unterminated", "csv-unterminated", "A quoted field opened on line {{line}} never closes."),
        ("invalid", "csv-invalid-json", "This is not valid JSON."),
        ("not-array", "csv-not-array", "The JSON must be an array of objects or of arrays."),
        ("preview", "csv-preview", "Preview, {{rows}} rows"),
        ("blank", "csv-preview-empty", "Preview"),
    ] {
        f.say(name, f.t.s(key, english));
    }
    let delimiter = select(
        "delimiter",
        &f.s("csv-delimiter", "Delimiter"),
        "auto",
        &[
            ("auto", f.t.s("csv-delimiter-auto", "Detect").to_owned()),
            (",", f.t.s("csv-delimiter-comma", "Comma").to_owned()),
            (";", f.t.s("csv-delimiter-semicolon", "Semicolon").to_owned()),
            ("tab", f.t.s("csv-delimiter-tab", "Tab").to_owned()),
            ("|", f.t.s("csv-delimiter-pipe", "Pipe").to_owned()),
        ],
    );
    let controls = format!(
        r#"<div class="tf-bar">{delimiter}<div class="tf-switches" data-if="from-csv">{}{}</div></div>"#,
        switch("header", &f.s("csv-header", "First row is a header"), true, ""),
        switch("infer", &f.s("csv-infer", "Read numbers and true/false"), true, "")
    );
    let rows = csv::parse(csv::EXAMPLE, ',').rows;
    let other = doc::stringify(&csv::to_json(&rows, true, true), "  ");
    let word = f.s("format-example", "Example");
    let pane = |f: &Form, side: &str, label: &str, hint: &str| {
        // The box is empty, so what stands in it says what it is.
        let hint = format!(r#"placeholder="{word}&#10;&#10;{}""#, esc(hint));
        section("", "", &[area(f, side, label, "", 12, &hint, ""), error(&format!("error-{side}"), "")].concat())
    };
    let left = pane(f, "csv", &f.s("csv-input-csv", "CSV"), csv::EXAMPLE);
    let right = pane(f, "json", &f.s("csv-input-json", "JSON array"), &other);
    let sheet = format!(
        r#"<section class="tl-part tf-gauge tf-sheet"><div class="tf-sheet-head"><div class="tf-sheet-title"><h2 class="t-label" data-o="title">{title}</h2>{tag}</div><p class="tf-shape" dir="ltr" aria-hidden="true" data-o="shape">3 × 3</p></div><div class="tf-table" data-o="table" role="region" aria-label="{title}" tabindex="0" dir="auto">{table}</div></section>"#,
        title = f.s("csv-preview-empty", "Preview"),
        table = csv::table(&rows, true),
        tag = example(f, "example"),
    );
    [controls, grid(2, &[left, right].concat()), sheet].concat()
}

const DATA_SAMPLE: &str = "name: RMH Studios\ntools:\n  - json\n  - yaml\n  - toml\nopen: true\n";

pub fn data(f: &mut Form) -> String {
    f.say(
        "toml-root",
        f.t.s("data-toml-root", "TOML can only hold a table at the top level, not a list or a single value."),
    );
    f.say("unsupported", f.t.s("data-unsupported", "This data cannot be written in that format."));
    // What a JSON side that cannot be read says.
    for (name, key, english) in [
        ("empty", "json-error-empty", "There is nothing to read yet."),
        ("unexpected", "json-error-unexpected", "A value cannot start here."),
        ("end", "json-error-end", "The document ends too early."),
        ("escape", "json-error-escape", "This escape sequence is not valid."),
        ("number", "json-error-number", "This number is not written the JSON way."),
        ("control", "json-error-control", "Strings cannot hold a raw tab or line break; escape it as \\t or \\n."),
        ("trailing", "json-error-trailing", "There is more text after the document ends."),
        ("colon", "json-error-colon", "A colon should follow this key."),
        ("key", "json-error-key", "Object keys must be strings in double quotes."),
        ("comma", "json-error-comma", "A comma or a closing bracket should come here."),
        ("at", "json-error-at", "Line {{line}}, column {{column}}: {{reason}}"),
    ] {
        f.say(name, f.t.s(key, english));
    }
    let deep = f.t.s("json-error-deep", "The document nests more than {{max}} levels deep.").replace("{{max}}", "1000");
    f.say("deep", &deep);

    let formats = [("json", "JSON".to_owned()), ("yaml", "YAML".to_owned()), ("toml", "TOML".to_owned())];
    let first = select("format-a", &f.s("data-format-a", "First format"), "yaml", &formats);
    let second = select("format-b", &f.s("data-format-b", "Second format"), "json", &formats);
    let bridge = format!(
        r#"<section class="tl-part tf-gauge tf-bridge">{first}<p class="tf-way" dir="ltr" data-o="way" data-from="a"><span data-o="name-a">YAML</span><span class="tf-arrow" aria-hidden="true">→</span><span data-o="name-b">JSON</span></p><p class="sr-only" aria-live="polite" data-o="said">YAML → JSON</p>{second}</section>"#
    );
    let written = data::read(DATA_SAMPLE, data::Format::Yaml)
        .ok()
        .and_then(|value| data::write(&value, data::Format::Json).ok())
        .unwrap_or_default();
    let pane = |f: &Form, side: &str, name: &str, value: &str| {
        let label = format!(r#"<span dir="ltr" data-o="label-{side}">{name}</span>"#);
        section("", "", &[area(f, side, &label, value, 18, "", ""), error(&format!("error-{side}"), "")].concat())
    };
    let panes = grid(2, &[pane(f, "a", "YAML", DATA_SAMPLE), pane(f, "b", "JSON", &written)].concat());
    [bridge, panes].concat()
}

const MARKDOWN_SAMPLE: &str = "# A heading\n\nSome **bold**, some *italic* and a [link](https://example.com).\n\n- A list\n- With [x] items\n\n> A quotation.\n\n| Tool | Where |\n| ---- | ----- |\n| JSON | /tools/json |\n\n`inline code` and a block:\n\n```js\nconsole.log('hello');\n```\n";

pub fn markdown(f: &mut Form) -> String {
    let input = section("", "", &area(f, "text", &f.s("markdown-input", "Markdown"), MARKDOWN_SAMPLE, 22, "", ""));
    let copy = named_copy(&copy_button(f, "html"), &f.s("markdown-copy-html", "Copy as HTML"));
    let proof = format!(
        r#"<section class="tl-part tf-gauge tf-paper"><div class="flex min-h-9 items-center justify-between gap-3"><h2 class="t-label">{}</h2>{copy}</div><div class="tf-proof" data-o="preview" dir="auto">{}</div></section>"#,
        f.s("markdown-preview", "Preview"),
        markdown::proof(&markdown::render(MARKDOWN_SAMPLE))
    );
    format!(r#"<div class="tf-press">{input}{proof}</div>"#)
}

const SQL_SAMPLE: &str = "select u.id, u.name, count(o.id) as orders from users u left join orders o on o.user_id = u.id where u.active = true group by u.id, u.name having count(o.id) > 2 order by orders desc limit 10;";

pub fn sql(f: &mut Form) -> String {
    lib_failed(f);
    f.say("formatted", f.t.s("sql-formatted", "Formatted"));
    f.say("minified", f.t.s("sql-minified", "Minified"));
    let shape = f.s("sql-shape", "Clauses in order");
    let rail = format!(
        r#"<section class="tl-part tf-gauge tf-rail"><h2 class="t-label">{shape}</h2><ol dir="ltr" data-o="rail">{}</ol></section>"#,
        sql::rail(SQL_SAMPLE)
    );
    let modes = tabs(
        "mode",
        &f.s("sql-mode", "Mode"),
        "format",
        &[("format", f.s("sql-format", "Format")), ("minify", f.s("sql-minify", "Minify"))],
    );
    let dialects = [
        ("sql", f.t.s("sql-dialect-sql", "Standard SQL").to_owned()),
        ("postgresql", "PostgreSQL".to_owned()),
        ("mysql", "MySQL".to_owned()),
        ("mariadb", "MariaDB".to_owned()),
        ("sqlite", "SQLite".to_owned()),
        ("transactsql", "SQL Server (T-SQL)".to_owned()),
        ("bigquery", "BigQuery".to_owned()),
    ];
    let options = format!(
        r#"<div data-if="format">{}</div>"#,
        grid(
            3,
            &[
                select("dialect", &f.s("sql-dialect", "Dialect"), "sql", &dialects),
                select(
                    "case",
                    &f.s("sql-case", "Keywords"),
                    "upper",
                    &[
                        ("upper", f.t.s("sql-case-upper", "UPPERCASE").to_owned()),
                        ("lower", f.t.s("sql-case-lower", "lowercase").to_owned()),
                        ("preserve", f.t.s("sql-case-keep", "As written").to_owned()),
                    ],
                ),
                select(
                    "indent",
                    &f.s("sql-indent", "Indent"),
                    "2",
                    &[
                        ("2", f.t.s("sql-indent-2", "2 spaces").to_owned()),
                        ("4", f.t.s("sql-indent-4", "4 spaces").to_owned()),
                    ],
                ),
            ]
            .concat(),
        )
    );
    let input = section(
        "",
        "",
        &[area(f, "text", &f.s("sql-input", "SQL"), SQL_SAMPLE, 18, "", ""), error("error", "")].concat(),
    );
    let out_label = format!(r#"<span data-o="out-label">{}</span>"#, f.s("sql-formatted", "Formatted"));
    let output = section("", "", &area(f, "output", &out_label, "", 18, "readonly", ""));
    [modes, options, rail, grid(2, &[input, output].concat())].concat()
}

const CODE_SAMPLE: &str = r#"function greet(name){const msg="Hello, "+name+"!";console.log(msg);return msg}"#;

pub fn codeformat(f: &mut Form) -> String {
    lib_failed(f);
    f.say("beautified", f.t.s("cf-beautified", "Formatted"));
    f.say("minified", f.t.s("cf-minified", "Minified"));
    f.say(
        "unsupported",
        f.t.s("cf-unsupported", "TypeScript cannot be minified here. Beautify it, or compile it to JavaScript first."),
    );
    // What a JSON that cannot be minified says.
    for (name, key, english) in [
        ("empty", "json-error-empty", "There is nothing to read yet."),
        ("unexpected", "json-error-unexpected", "A value cannot start here."),
        ("end", "json-error-end", "The document ends too early."),
        ("escape", "json-error-escape", "This escape sequence is not valid."),
        ("number", "json-error-number", "This number is not written the JSON way."),
        ("control", "json-error-control", "Strings cannot hold a raw tab or line break; escape it as \\t or \\n."),
        ("trailing", "json-error-trailing", "There is more text after the document ends."),
        ("colon", "json-error-colon", "A colon should follow this key."),
        ("key", "json-error-key", "Object keys must be strings in double quotes."),
        ("comma", "json-error-comma", "A comma or a closing bracket should come here."),
        ("at", "json-error-at", "Line {{line}}, column {{column}}: {{reason}}"),
    ] {
        f.say(name, f.t.s(key, english));
    }
    let deep = f.t.s("json-error-deep", "The document nests more than {{max}} levels deep.").replace("{{max}}", "1000");
    f.say("deep", &deep);

    let modes = tabs(
        "mode",
        &f.s("cf-mode", "What to do"),
        "beautify",
        &[("beautify", f.s("cf-beautify", "Beautify")), ("minify", f.s("cf-minify", "Minify"))],
    );
    let language = select(
        "language",
        &f.s("cf-language", "Language"),
        "javascript",
        &[
            ("javascript", "JavaScript".to_owned()),
            ("typescript", "TypeScript".to_owned()),
            ("css", "CSS".to_owned()),
            ("html", "HTML".to_owned()),
            ("json", "JSON".to_owned()),
        ],
    );
    let indent = select(
        "indent",
        &f.s("cf-indent", "Indent"),
        "2",
        &[("2", f.t.s("cf-indent-2", "2 spaces").to_owned()), ("4", f.t.s("cf-indent-4", "4 spaces").to_owned())],
    );
    let controls = format!(
        r#"<div class="tf-bar">{language}<div class="tf-switches" data-if="beautify">{indent}{}</div></div>"#,
        switch("tabs", &f.s("cf-tabs", "Indent with tabs"), false, "")
    );
    let bytes = CODE_SAMPLE.len();
    let gauge = format!(
        r#"<section class="tl-part tf-gauge tf-weigh"><div class="tf-weigh-head"><h2 class="t-label">{size}</h2><p class="tf-change" dir="ltr" data-o="change">—</p></div><p class="sr-only" aria-live="polite" data-o="sizes">{bytes} B</p><div class="tf-scale"><span class="t-meta">{code}</span><span class="tf-track"><span class="tf-fill" data-o="bar-in" style="transform: scaleX(1)"></span></span><bdi class="tf-bytes" dir="ltr" data-o="bytes-in">{bytes} B</bdi></div><div class="tf-scale"><span class="t-meta" data-o="out-name">{formatted}</span><span class="tf-track"><span class="tf-fill tf-fill-out" data-o="bar-out"></span></span><bdi class="tf-bytes" dir="ltr" data-o="bytes-out">—</bdi></div></section>"#,
        size = f.s("cf-saved", "Size"),
        code = f.s("cf-input", "Code"),
        formatted = f.s("cf-beautified", "Formatted"),
    );
    let input = section(
        "",
        "",
        &[area(f, "text", &f.s("cf-input", "Code"), CODE_SAMPLE, 18, "", ""), error("error", "")].concat(),
    );
    let out_label = format!(r#"<span data-o="out-label">{}</span>"#, f.s("cf-beautified", "Formatted"));
    let output = section("", "", &area(f, "output", &out_label, "", 18, "readonly", ""));
    [modes, controls, gauge, grid(2, &[input, output].concat())].concat()
}
