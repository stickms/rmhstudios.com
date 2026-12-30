//! `components/toolbox/{base,escape,url,encode,unicode,units,ids,semver,http-status}`.

use crate::calc::html::esc;
use crate::calc::toolbox::{number as base_calc, status};
use crate::icons::Icon;
use crate::pages::tool::*;

fn say(f: &mut Form, name: &str, key: &str, english: &'static str) {
    let word = f.t.s(key, english);
    f.say(name, word);
}

const LABEL: &str = "text-sm font-medium leading-snug tracking-[-0.01em] text-site-text";
const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted";

/// An input of a row the browser makes, found by `data-k`.
fn row_input(key: &str, label: &str) -> String {
    format!(
        r#"<input data-slot="input" class="{INPUT} font-mono" data-k="{key}" aria-label="{label}" dir="ltr" spellcheck="false" autocomplete="off">"#
    )
}

pub fn base(f: &mut Form) -> String {
    say(f, "bad-digit", "base-bad-digit", "“{{digit}}” is not a digit in base {{base}}.");
    say(f, "empty", "base-empty", "Enter a whole number.");
    say(f, "readings", "base-width-readings", "hex {{hex}} · unsigned {{unsigned}} · signed {{signed}}");
    say(f, "overflow", "base-width-overflow", "Does not fit in {{width}} bits.");
    let t = f.t;
    let name = |base: u32| match base {
        2 => t.s("base-binary", "Binary").to_owned(),
        8 => t.s("base-octal", "Octal").to_owned(),
        10 => t.s("base-decimal", "Decimal").to_owned(),
        16 => t.s("base-hex", "Hexadecimal").to_owned(),
        n => t.s("base-n", "Base {{base}}").replace("{{base}}", &n.to_string()),
    };
    let values: Vec<String> = (2..=36).map(|b| b.to_string()).collect();
    let bases: Vec<(&str, String)> = values.iter().zip(2..).map(|(v, b)| (v.as_str(), name(b))).collect();
    let inputs = grid(
        2,
        &[
            input("text", &f.s("base-value", "Number"), "text", "255", ""),
            select("from", &f.s("base-from", "Written in"), "10", &bases),
        ]
        .concat(),
    );
    let copy_word = f.s("base-copy", "Copy");
    let idle = esc(crate::i18n::use_t("c-ui").s("copy", "Copy"));
    let common: String = [2, 8, 10, 16]
        .iter()
        .map(|&b| {
            let key = format!("b{b}");
            let copy = copy_button(f, &key).replace(
                &format!(r#"aria-label="{idle}" title="{idle}""#),
                &format!(r#"aria-label="{copy_word}" title="{copy_word}""#),
            );
            row(&esc(&name(b)), &key, &copy)
        })
        .collect();
    let custom = format!(
        r#"<div class="tl-row"><label class="sr-only" for="tl-custom">{}</label><span class="w-40">{}</span><span class="flex min-w-0 items-center gap-2"><span class="break-all font-mono text-sm" dir="ltr" data-o="custom-digits"></span>{}</span></div>"#,
        f.s("base-custom", "Another base"),
        pick("custom", "36", &bases, ""),
        copy_button(f, "custom-digits")
    );
    let others = section(
        &f.s("base-results", "In other bases"),
        "",
        &[common, custom, row(&f.s("base-bits", "Bits needed"), "bits", "")].concat(),
    );
    let width_word = f.t.s("base-width", "{{width}}-bit");
    let widths: String = [8u32, 16, 32, 64]
        .iter()
        .map(|w| {
            format!(
                r#"<li class="tl-width" data-width="{w}"><span class="t-label">{}</span><span class="break-all font-mono text-sm" dir="ltr" data-k="bits"></span><span class="t-meta" data-k="readings"></span></li>"#,
                esc(&width_word.replace("{{width}}", &w.to_string()))
            )
        })
        .collect();
    let widths = section(&f.s("base-widths", "Fixed-width integers"), "", &format!("<ul>{widths}</ul>"));
    [error("error", ""), inputs, format!(r#"<div class="tl-cards" data-if="result">{others}{widths}</div>"#)].concat()
}

pub fn escape(f: &mut Form) -> String {
    say(f, "error", "escape-error", "This is not valid {{kind}} escaping.");
    let kinds = [
        ("json", f.t.s("escape-json", "JSON string")),
        ("javascript", f.t.s("escape-javascript", "JavaScript string")),
        ("regex", f.t.s("escape-regex", "Regular expression")),
        ("sql", f.t.s("escape-sql", "SQL string")),
        ("shell", f.t.s("escape-shell", "Shell (single quotes)")),
        ("csv", f.t.s("escape-csv", "CSV field")),
        ("xml", f.t.s("escape-xml", "XML and HTML")),
    ]
    .map(|(v, label)| (v, label.to_owned()));
    let kind = select("kind", &f.s("escape-kind", "Escape for"), "json", &kinds);
    let boxes = io(
        &area(f, "plain", &f.s("escape-plain", "Plain text"), "He said \"hi\"\nand left a\\path.", 6, "", ""),
        &[area(f, "escaped", &f.s("escape-escaped", "Escaped"), "", 6, "", ""), error("error", "")].concat(),
    );
    [kind, boxes].concat()
}

pub fn url(f: &mut Form) -> String {
    say(f, "key", "url-key", "Name");
    let text = input(
        "text",
        &f.s("url-input", "URL"),
        "text",
        "https://example.com:8080/search/results?q=toolbox&page=2&tag=a&tag=b#top",
        "",
    );
    let parts: String = [
        ("protocol", "url-protocol", "Scheme"),
        ("hostname", "url-host", "Host"),
        ("port", "url-port", "Port"),
        ("pathname", "url-path", "Path"),
        ("hash", "url-fragment", "Fragment"),
        ("username", "url-user", "User"),
        ("password", "url-password", "Password"),
        ("origin", "url-origin", "Origin"),
    ]
    .iter()
    .map(|(name, key, english)| when(name, &row(&f.s(key, english), name, &copy_button(f, name))))
    .collect();
    let param = [
        r#"<div class="tl-param">"#,
        &row_input("key", &f.s("url-key", "Name")),
        &row_input("value", &f.s("url-value", "Value")),
        &button(
            "remove",
            "",
            Some(Icon::Trash2),
            Look::Ghost,
            &format!(r#"data-k="remove" aria-label="{}""#, f.s("url-remove", "Remove parameter")),
        ),
        "</div>",
    ]
    .concat();
    let query = format!(
        r#"<p class="t-body text-site-text-muted" data-if="no-params" hidden>{}</p><template data-t="param">{param}</template><div class="tl-params" data-o="params"></div>"#,
        f.s("url-no-params", "This URL has no query parameters.")
    );
    let add = button("add", &f.s("url-add", "Add"), Some(Icon::Plus), Look::Default, "");
    let results = when(
        "result",
        &[
            section(&f.s("url-parts", "Parts"), "", &parts),
            section(
                &f.s("url-result", "Rebuilt URL"),
                &copy_button(f, "rebuilt"),
                r#"<p dir="ltr" class="break-all font-mono text-sm" data-o="rebuilt"></p>"#,
            ),
        ]
        .concat(),
    );
    [
        text,
        error("error", &f.s("url-error", "This is not a URL the browser can read.")),
        io(&when("query", &section(&f.s("url-query", "Query parameters"), &add, &query)), &results),
    ]
    .concat()
}

pub fn encode(f: &mut Form) -> String {
    say(f, "undetected", "encode-undetected", "Could not tell which encoding this is. Pick one from the list.");
    say(f, "invalid-utf8", "encode-invalid-utf8", "This decodes to bytes that are not UTF-8 text.");
    say(f, "invalid", "encode-invalid-input", "This is not valid {{encoding}}.");
    say(f, "detected", "encode-detected", "Detected: {{encoding}}");
    say(f, "hint", "encode-auto-hint", "Paste encoded text to detect its encoding. Plain text is encoded as Base64.");
    let choices = [
        ("auto", f.t.s("encode-auto", "Auto-detect")),
        ("base64", f.t.s("encode-base64", "Base64")),
        ("base64url", f.t.s("encode-base64url", "Base64, URL-safe")),
        ("url", f.t.s("encode-url", "URL (percent-encoding)")),
        ("html", f.t.s("encode-html", "HTML entities")),
        ("hex", f.t.s("encode-hex", "Hexadecimal bytes")),
    ]
    .map(|(v, label)| (v, label.to_owned()));
    let choice = field(
        "choice",
        &f.s("encode-encoding", "Encoding"),
        &pick("choice", "auto", &choices, ""),
        r#"<span aria-live="polite" data-o="hint"></span>"#,
    );
    let boxed = |f: &Form, name: &str, label: String| {
        section(
            &label,
            &copy_button(f, name),
            &format!(
                r#"<label class="sr-only" for="tl-{name}">{label}</label><textarea id="tl-{name}" data-slot="textarea" class="flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text font-mono aria-invalid:border-site-danger" data-f="{name}" rows="6" spellcheck="false" dir="ltr"></textarea>{}"#,
                error(&format!("{name}-error"), "")
            ),
        )
    };
    let plain = boxed(f, "plain", f.s("encode-input-plain", "Plain text"));
    let encoded = boxed(f, "encoded", f.s("encode-input-encoded", "Encoded text"));
    [choice, io(&plain, &encoded)].concat()
}

pub fn unicode(f: &mut Form) -> String {
    for (name, key, english) in [
        ("letter", "uni-letter", "Letter"),
        ("mark", "uni-mark", "Combining mark"),
        ("number", "uni-number", "Number"),
        ("punctuation", "uni-punctuation", "Punctuation"),
        ("symbol", "uni-symbol", "Symbol"),
        ("separator", "uni-separator", "Space"),
        ("control", "uni-control", "Control"),
        ("other", "uni-other", "Other"),
        ("truncated", "uni-truncated", "Showing the first {{shown}} of {{total}} characters."),
    ] {
        say(f, name, key, english);
    }
    let text = area(f, "text", &f.s("uni-input", "Text"), "Café 😀 ½ — e\u{301}", 4, "", "")
        .replace(" font-mono\" data-f", "\" data-f")
        .replace(r#"dir="ltr" >"#, r#"dir="auto">"#);
    let sizes: String = [
        ("graphemes", "uni-graphemes", "Characters as you see them"),
        ("codepoints", "uni-codepoints", "Code points"),
        ("utf8", "uni-utf8", "UTF-8 bytes"),
        ("utf16", "uni-utf16", "UTF-16 units"),
    ]
    .iter()
    .map(|(name, key, english)| row(&f.s(key, english), name, ""))
    .collect();
    let heads = [
        f.s("uni-col-char", "Character"),
        f.s("uni-col-code", "Code point"),
        "UTF-8".to_owned(),
        "UTF-16".to_owned(),
        "HTML".to_owned(),
        f.s("uni-col-kind", "Kind"),
    ];
    let points = when(
        "points",
        &section(
            &f.s("uni-points", "Each character"),
            "",
            &[
                table("table", &heads),
                r#"<p class="t-meta" data-if="truncated" data-o="truncated" hidden></p>"#.to_owned(),
            ]
            .concat(),
        ),
    );
    let lookup = section(
        &f.s("uni-lookup", "Find a character by code"),
        "",
        &[
            input("code", &f.s("uni-code", "Code point"), "text", "", r#"placeholder="U+1F600, 0x41, &amp;#233;""#),
            when("found", &row(&f.s("uni-found", "Character"), "found", &copy_button(f, "found"))),
        ]
        .concat(),
    );
    let forms = ["NFC", "NFD", "NFKC", "NFKD"].map(|v| (v, v.to_owned()));
    let normal = section(
        &f.s("uni-normalize", "Normalise"),
        "",
        &[
            select("form", &f.s("uni-form", "Form"), "NFC", &forms),
            area(f, "normalized", &f.s("uni-normalized", "Result"), "", 3, "readonly", "")
                .replace(" font-mono\" data-f", "\" data-f"),
        ]
        .concat(),
    );
    [io(&text, &section(&f.s("uni-sizes", "Size"), "", &sizes)), points, io(&lookup, &normal)].concat()
}

pub fn units(f: &mut Form) -> String {
    say(f, "all", "units-all", "In every {{category}} unit");
    let categories: Vec<(&str, String)> = [
        ("units-cat-length", "Length"),
        ("units-cat-mass", "Mass"),
        ("units-cat-volume", "Volume and cooking"),
        ("units-cat-temperature", "Temperature"),
        ("units-cat-speed", "Speed"),
        ("units-cat-area", "Area"),
        ("units-cat-data", "Digital storage"),
        ("units-cat-time", "Time"),
    ]
    .iter()
    .zip(base_calc::CATEGORIES)
    .map(|(&(key, english), id)| (id, f.t.s(key, english).to_owned()))
    .collect();
    let category = select("category", &f.s("units-category", "Convert"), "length", &categories);
    // The browser names the units in the reader's language.
    let length: Vec<(&str, String)> = base_calc::units("length").iter().map(|u| (u.0, u.1.to_owned())).collect();
    let side = |name: &str, label: String, unit: &str, unit_label: String, value: &str| {
        format!(
            r#"<div class="tl-field">{}{}</div>"#,
            number(name, &label, value, ""),
            pick(&format!("{name}-unit"), unit, &length, &format!(r#"aria-label="{unit_label}""#))
        )
    };
    let from = side("from", f.s("units-from", "From"), "km", f.s("units-from-unit", "From unit"), "1");
    let to = side("to", f.s("units-to", "To"), "mi", f.s("units-to-unit", "To unit"), "");
    let template = row("", "", &copy_button(f, ""));
    let all = when(
        "all",
        &format!(
            r#"<section class="tl-part"><h2 class="t-label" data-o="all-title"></h2><template data-t="unit">{template}</template><div class="tl-many" data-o="all"></div></section>"#
        ),
    );
    [category, grid(2, &[from, to].concat()), all].concat()
}

pub fn ids(f: &mut Form) -> String {
    say(f, "entropy", "ids-entropy", "{{bits}} random bits per ID.");
    say(f, "time-invalid", "ids-time-invalid", "Not a valid time");
    say(f, "nil", "ids-nil", "The nil UUID");
    say(f, "max", "ids-max", "The max UUID");
    say(f, "version", "ids-uuid-version", "UUID version {{version}}");
    say(f, "rfc", "ids-variant-rfc", "RFC 9562");
    say(f, "microsoft", "ids-variant-microsoft", "Microsoft (legacy GUID)");
    say(f, "ncs", "ids-variant-ncs", "NCS (legacy)");
    say(f, "future", "ids-variant-future", "Reserved");
    say(f, "ulid", "ids-ulid", "ULID");
    let kinds = [
        ("uuid-v4", f.t.s("ids-uuid-v4", "UUID version 4 (random)")),
        ("uuid-v7", f.t.s("ids-uuid-v7", "UUID version 7 (time-ordered)")),
        ("ulid", f.t.s("ids-ulid", "ULID")),
        ("nanoid", f.t.s("ids-nanoid", "Nano ID")),
    ]
    .map(|(v, label)| (v, label.to_owned()));
    let count = field(
        "count",
        &f.s("ids-count", "How many"),
        &bare("count", "number", "5", r#"inputmode="numeric" min="1" max="1000""#),
        "",
    );
    let size = field(
        "size",
        &f.s("ids-size", "Length"),
        &bare("size", "number", "21", r#"inputmode="numeric" min="4" max="64""#),
        "",
    );
    let inputs = [
        select("kind", &f.s("ids-kind", "Kind"), "uuid-v4", &kinds),
        grid(2, &[count, when("nanoid", &size)].concat()),
        r#"<p class="t-meta" data-o="entropy"></p>"#.to_owned(),
        format!(
            "<div>{}</div>",
            button("generate", &f.s("ids-generate", "Generate"), Some(Icon::RefreshCw), Look::Primary, "")
        ),
    ]
    .concat();
    let title = f.s("ids-output", "IDs");
    let idle = esc(crate::i18n::use_t("c-ui").s("copy", "Copy"));
    let all = f.s("ids-copy-all", "Copy all");
    let copy = copy_button(f, "output")
        .replace(&format!(r#"aria-label="{idle}" title="{idle}""#), &format!(r#"aria-label="{all}" title="{all}""#));
    let output = section(
        &title,
        &copy,
        &format!(
            r#"<label class="sr-only" for="tl-output">{title}</label><textarea id="tl-output" data-slot="textarea" class="flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text font-mono" data-f="output" rows="5" readonly spellcheck="false" dir="ltr"></textarea>"#
        ),
    );
    let found = [
        format!(
            r#"<p class="t-body text-site-text-muted" data-if="unknown" hidden>{}</p>"#,
            f.s("ids-unknown", "This is not a UUID or a ULID.")
        ),
        when("format", &row(&f.s("ids-format", "Format"), "format", "")),
        when("variant", &row(&f.s("ids-variant", "Variant"), "variant", "")),
        when("created", &row(&f.s("ids-created", "Created"), "created", "")),
    ]
    .concat();
    let inspect = section(
        &f.s("ids-inspect", "Inspect an ID"),
        "",
        &format!(
            r#"<label class="{LABEL} sr-only" for="tl-probe">{}</label>{}<div aria-live="polite">{found}</div>"#,
            f.s("ids-inspect-input", "ID to inspect"),
            bare(
                "probe",
                "text",
                "",
                &format!(
                    r#"spellcheck="false" dir="ltr" placeholder="{}""#,
                    f.s("ids-inspect-placeholder", "Paste a UUID or ULID")
                )
            )
        ),
    );
    io(&[inputs, inspect].concat(), &output)
}

pub fn semver(f: &mut Form) -> String {
    say(f, "equal", "semver-equal", "The versions are equal.");
    say(f, "newer", "semver-newer", "{{a}} is newer than {{b}}.");
    say(f, "older", "semver-older", "{{a}} is older than {{b}}.");
    say(f, "yes", "semver-yes", "Yes, {{v}} satisfies {{r}}.");
    say(f, "no", "semver-no", "No, {{v}} does not satisfy {{r}}.");
    let version = [
        input("version", &f.s("semver-version", "Version"), "text", "1.4.2", ""),
        error("error", &f.s("semver-error", "A version looks like 1.2.3, with an optional -beta.1 and +build.")),
    ]
    .concat();
    let parts = [
        row(&f.s("semver-major", "Major"), "major", ""),
        row(&f.s("semver-minor", "Minor"), "minor", ""),
        row(&f.s("semver-patch", "Patch"), "patch", ""),
        when("pre-label", &row(&f.s("semver-pre-label", "Pre-release"), "pre-label", "")),
        when("build", &row(&f.s("semver-build", "Build"), "build", "")),
    ]
    .concat();
    let compare = section(
        &f.s("semver-compare", "Compare"),
        "",
        &[
            input("other", &f.s("semver-other", "Against"), "text", "1.10.0", ""),
            r#"<p class="t-body" aria-live="polite" data-o="compared"></p>"#.to_owned(),
        ]
        .concat(),
    );
    let range = section(
        &f.s("semver-range", "Does it satisfy a range?"),
        "",
        &[
            input(
                "range",
                &f.s("semver-range-input", "Range"),
                "text",
                "^1.2.0",
                r#"placeholder="^1.2.0, ~1.2.3, &gt;=1.0.0 &lt;2.0.0, 1.x""#,
            ),
            switch("pre", &f.s("semver-pre", "Allow pre-releases"), false, ""),
            r#"<p class="t-body" aria-live="polite" data-o="satisfied"></p>"#.to_owned(),
            area(
                f,
                "list",
                &f.s("semver-list", "Versions to choose from, one per line"),
                "1.0.0\n1.4.9\n1.9.0\n2.0.0\n2.1.0-beta.1",
                5,
                "",
                "",
            ),
            when(
                "best",
                &row(&f.s("semver-best", "Highest that satisfies the range"), "best", &copy_button(f, "best")),
            ),
        ]
        .concat(),
    );
    let kinds = [
        ("major", f.t.s("semver-major", "Major")),
        ("minor", f.t.s("semver-minor", "Minor")),
        ("patch", f.t.s("semver-patch", "Patch")),
        ("premajor", f.t.s("semver-premajor", "Pre-major")),
        ("preminor", f.t.s("semver-preminor", "Pre-minor")),
        ("prepatch", f.t.s("semver-prepatch", "Pre-patch")),
        ("prerelease", f.t.s("semver-prerelease", "Next pre-release")),
    ]
    .map(|(v, label)| (v, label.to_owned()));
    let bump = section(
        &f.s("semver-bump", "Bump"),
        "",
        &[
            select("bump", &f.s("semver-bump-kind", "Bump the"), "minor", &kinds),
            when("bumped", &row(&f.s("semver-bumped", "Next version"), "bumped", &copy_button(f, "bumped"))),
        ]
        .concat(),
    );
    io(&[version, when("parsed", &section(&f.s("semver-parts", "Parts"), "", &parts)), compare, bump].concat(), &range)
}

pub fn http_status(f: &mut Form) -> String {
    let groups: String = [
        ("http-1xx", "1xx Informational"),
        ("http-2xx", "2xx Success"),
        ("http-3xx", "3xx Redirection"),
        ("http-4xx", "4xx Client error"),
        ("http-5xx", "5xx Server error"),
    ]
    .iter()
    .zip(1u16..)
    .map(|(&(key, english), class)| {
        let rows: String = status::HTTP_STATUS
            .iter()
            .filter(|(code, _, _)| code / 100 == class)
            .map(|(code, name, meaning)| {
                format!(
                    r#"<li class="rule-row flex gap-4 py-2" data-code="{code}"><span class="w-12 shrink-0 font-mono text-sm" dir="ltr">{code}</span><span class="flex min-w-0 flex-col"><span class="t-body font-medium" dir="ltr">{}</span><span class="t-body text-site-text-muted" dir="auto">{}</span></span></li>"#,
                    esc(name),
                    esc(meaning)
                )
            })
            .collect();
        section(&f.s(key, english), "", &format!("<ul>{rows}</ul>"))
    })
    .collect();
    let field = format!(
        r#"<div class="relative min-w-0" data-slot="search-field">{}<input type="search" data-f="query" class="h-10 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-11 text-base sm:text-sm text-site-text placeholder:text-site-text-muted" placeholder="{}" aria-label="{}" value=""><button type="button" hidden data-act="clear" class="absolute end-1 top-1/2 grid size-9 -translate-y-1/2 place-items-center rounded-site text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text pointer-coarse:size-11" aria-label="{}">{}</button></div>"#,
        crate::icons::markup(
            Icon::Search,
            "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted"
        ),
        f.s("http-filter", "A code, a name, or a few words: 404, redirect, rate limit"),
        f.s("http-filter-label", "Search status codes"),
        esc(crate::i18n::use_t("c-ui").s("clear-search", "Clear search")),
        crate::icons::markup(Icon::X, "h-3.5 w-3.5")
    );
    let empty = format!(
        r#"<p class="t-body text-site-text-muted" role="status" data-if="empty" hidden>{}</p>"#,
        f.s("http-empty", "No status code matches that.")
    );
    [field, empty, format!(r#"<div class="tl-lists">{groups}</div>"#)].concat()
}
