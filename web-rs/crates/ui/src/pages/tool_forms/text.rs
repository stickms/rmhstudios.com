//! `components/toolbox/{case,slug,lorem,text-stats,readability}`.

use crate::icons::Icon;
use crate::pages::tool::*;

fn say(f: &mut Form, name: &str, key: &str, english: &'static str) {
    let word = f.t.s(key, english);
    f.say(name, word);
}

/// Each style, its translation key and English.
const STYLES: [(&str, &str, &str); 11] = [
    ("camel", "case-camel", "camelCase"),
    ("pascal", "case-pascal", "PascalCase"),
    ("snake", "case-snake", "snake_case"),
    ("kebab", "case-kebab", "kebab-case"),
    ("constant", "case-constant", "CONSTANT_CASE"),
    ("dot", "case-dot", "dot.case"),
    ("path", "case-path", "path/case"),
    ("title", "case-title", "Title Case"),
    ("sentence", "case-sentence", "Sentence case"),
    ("lower", "case-lower", "lower case"),
    ("upper", "case-upper", "UPPER CASE"),
];

pub fn case(f: &mut Form) -> String {
    let input = format!(
        r#"<div class="tl-field"><label class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text" data-slot="label" for="tl-text">{}</label><textarea id="tl-text" data-slot="textarea" dir="auto" class="flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text placeholder:text-site-text-muted" data-f="text" rows="4" spellcheck="false" placeholder="{}"></textarea></div>"#,
        f.s("case-input", "Text to convert"),
        f.s("case-placeholder", "For example: user profile id, one per line")
    );
    let copy_label = f.t.s("case-copy", "Copy {{style}}");
    let idle = crate::calc::html::esc(crate::i18n::use_t("c-ui").s("copy", "Copy"));
    let rows: String = STYLES
        .iter()
        .map(|(style, key, english)| {
            let label = f.t.s(key, english);
            let named = crate::calc::html::esc(&copy_label.replace("{{style}}", label));
            let copy = copy_button(f, style).replace(&format!(r#"aria-label="{idle}" title="{idle}""#), &format!(r#"aria-label="{named}" title="{named}" disabled"#));
            format!(
                r#"<li class="tl-style"><span class="flex min-w-0 flex-col gap-1"><span class="t-label">{}</span><span class="min-w-0 whitespace-pre-wrap break-all font-mono text-sm" dir="auto" data-o="{style}">–</span></span>{copy}</li>"#,
                crate::calc::html::esc(label)
            )
        })
        .collect();
    io(&input, &section(&f.s("case-results", "Every style"), "", &format!("<ul>{rows}</ul>")))
}

pub fn slug(f: &mut Form) -> String {
    let strip = tabs(
        "mode",
        &f.s("slug-mode", "What to make"),
        "slug",
        &[("slug", f.s("slug-tab-slug", "URL slug")), ("title", f.s("slug-tab-title", "Title case"))],
    );
    let text = area(
        f,
        "text",
        &f.s("slug-input", "Text, one per line"),
        "The Quick Brown Fox: Jumps Over the Lazy Dog",
        5,
        "",
        "",
    )
    .replace(" font-mono\" data-f", "\" data-f")
    .replace(r#"dir="ltr" >"#, r#"dir="auto">"#);
    let slug = grid(
        2,
        &[
            select(
                "separator",
                &f.s("slug-separator", "Separator"),
                "-",
                &[
                    ("-", f.t.s("slug-hyphen", "Hyphen (-)").to_owned()),
                    ("_", f.t.s("slug-underscore", "Underscore (_)").to_owned()),
                    (".", f.t.s("slug-dot", "Dot (.)").to_owned()),
                ],
            ),
            number("max", &f.s("slug-max", "Longest allowed (0 for no limit)"), "0", r#"min="0" step="1""#),
            switch("lowercase", &f.s("slug-lower", "Lowercase"), true, ""),
        ]
        .concat(),
    );
    let title = select(
        "style",
        &f.s("title-style", "Style"),
        "ap",
        &[
            ("ap", f.t.s("title-ap", "Headline (small words stay lower)").to_owned()),
            ("all", f.t.s("title-all", "Capitalise every word").to_owned()),
            ("sentence", f.t.s("title-sentence", "Sentence case").to_owned()),
        ],
    );
    let output = area(f, "output", &f.s("slug-output", "Result"), "", 5, "readonly", "");
    [strip, io(&[text, panel("mode", "slug", true, &slug), panel("mode", "title", false, &title)].concat(), &output)]
        .concat()
}

const FIELDS: [(&str, &str, &str); 13] = [
    ("id", "fake-id", "ID (UUID)"),
    ("firstName", "fake-first", "First name"),
    ("lastName", "fake-last", "Last name"),
    ("fullName", "fake-full", "Full name"),
    ("email", "fake-email", "Email"),
    ("phone", "fake-phone", "Phone"),
    ("company", "fake-company", "Company"),
    ("address", "fake-address", "Street address"),
    ("city", "fake-city", "City"),
    ("country", "fake-country", "Country"),
    ("date", "fake-date", "Date"),
    ("number", "fake-number", "Number"),
    ("boolean", "fake-boolean", "True or false"),
];

pub fn lorem(f: &mut Form) -> String {
    say(f, "generate", "lorem-generate", "Generate");
    say(f, "again", "lorem-again", "Generate again");
    let strip = tabs(
        "mode",
        &f.s("lorem-mode", "What to generate"),
        "text",
        &[("text", f.s("lorem-tab-text", "Placeholder text")), ("data", f.s("lorem-tab-data", "Fake data"))],
    );
    let text = [
        grid(
            2,
            &[
                number("count", &f.s("lorem-count", "How many"), "3", r#"min="1" max="500" step="1""#),
                select(
                    "unit",
                    &f.s("lorem-unit", "Of"),
                    "paragraphs",
                    &[
                        ("paragraphs", f.t.s("lorem-paragraphs", "Paragraphs").to_owned()),
                        ("sentences", f.t.s("lorem-sentences", "Sentences").to_owned()),
                        ("words", f.t.s("lorem-words", "Words").to_owned()),
                    ],
                ),
            ]
            .concat(),
        ),
        switch("classic", &f.s("lorem-classic", "Start with “Lorem ipsum dolor sit amet”"), true, ""),
    ]
    .concat();
    let fields: String = FIELDS
        .iter()
        .map(|(name, key, english)| {
            switch(name, &f.s(key, english), matches!(*name, "id" | "fullName" | "email" | "city" | "date"), "")
        })
        .collect();
    let data = [
        grid(
            2,
            &[
                number("rows", &f.s("fake-rows", "Rows"), "10", r#"min="1" max="1000" step="1""#),
                select(
                    "format",
                    &f.s("fake-format", "Format"),
                    "json",
                    &[("json", "JSON".to_owned()), ("csv", "CSV".to_owned())],
                ),
            ]
            .concat(),
        ),
        format!(
            r#"<fieldset class="tl-fields"><legend class="t-label pb-1">{}</legend>{fields}</fieldset>"#,
            f.s("fake-fields", "Fields")
        ),
    ]
    .concat();
    let go = button("generate", &f.s("lorem-generate", "Generate"), Some(Icon::RefreshCw), Look::Primary, "");
    let inputs =
        [panel("mode", "text", true, &text), panel("mode", "data", false, &data), format!("<div>{go}</div>")].concat();
    let output = when("output", &area(f, "output", &f.s("lorem-output", "Result"), "", 12, "readonly", ""));
    [strip, io(&inputs, &output)].concat()
}

pub fn text_stats(f: &mut Form) -> String {
    let input = format!(
        r#"<div class="tl-field"><label class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text" data-slot="label" for="tl-text">{}</label><textarea id="tl-text" data-slot="textarea" dir="auto" class="flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text placeholder:text-site-text-muted" data-f="text" rows="10" placeholder="{}"></textarea></div>"#,
        f.s("text-stats-input", "Your text"),
        f.s("text-stats-placeholder", "Paste or type text here")
    );
    let counts: String = [
        ("words", "text-stats-words", "Words"),
        ("characters", "text-stats-characters", "Characters"),
        ("no-spaces", "text-stats-characters-no-spaces", "Characters without spaces"),
        ("sentences", "text-stats-sentences", "Sentences"),
        ("paragraphs", "text-stats-paragraphs", "Paragraphs"),
        ("lines", "text-stats-lines", "Lines"),
    ]
    .iter()
    .map(|(name, key, english)| row(&f.s(key, english), name, ""))
    .collect();
    let details: String = [
        ("reading", "text-stats-reading", "Reading time"),
        ("speaking", "text-stats-speaking", "Speaking time"),
        ("average", "text-stats-average", "Average word length"),
        ("longest", "text-stats-longest", "Longest word"),
        ("code-units", "text-stats-code-units", "UTF-16 code units"),
        ("bytes", "text-stats-bytes", "UTF-8 bytes"),
    ]
    .iter()
    .map(|(name, key, english)| row(&f.s(key, english), name, ""))
    .collect();
    let top = format!(
        r#"<p class="t-body text-site-text-muted" data-if="top-empty">{}</p><ol data-o="top"></ol>"#,
        f.s("text-stats-top-empty", "Words of four letters or more appear here.")
    );
    let results = [
        section(&f.s("text-stats-counts", "Counts"), "", &format!(r#"<div aria-live="polite">{counts}</div>"#)),
        section(&f.s("text-stats-details", "Details"), "", &details),
        section(&f.s("text-stats-top", "Most used words"), "", &top),
    ]
    .concat();
    io(&input, &results)
}

const SAMPLE: &str = "Readable writing is short and plain. Use common words. Keep sentences brief, and your reader will thank you. Long sentences that wander through subordinate clauses, qualifications and digressions tend to exhaust people before they reach the point.";

pub fn readability(f: &mut Form) -> String {
    for (name, key, english) in [
        ("very-easy", "read-very-easy", "Very easy: about age 11"),
        ("easy", "read-easy", "Easy: about age 12"),
        ("fairly-easy", "read-fairly-easy", "Fairly easy: about age 13"),
        ("standard", "read-standard", "Plain English: ages 14 to 15"),
        ("fairly-hard", "read-fairly-hard", "Fairly hard: ages 16 to 17"),
        ("hard", "read-hard", "Hard: college level"),
        ("very-hard", "read-very-hard", "Very hard: graduate level"),
    ] {
        say(f, name, key, english);
    }
    let text = area(f, "text", &f.s("read-input", "Text to score"), SAMPLE, 9, "", "")
        .replace(" font-mono\" data-f", "\" data-f");
    let ease = section(
        &f.s("read-ease", "Reading ease"),
        "",
        r#"<p class="tl-big" aria-live="polite"><bdi data-o="ease">—</bdi> <span class="t-body text-site-text-muted" data-o="band"></span></p>"#,
    );
    let grade = [
        row(&f.s("read-average", "Average of the five below"), "average", ""),
        row("Flesch–Kincaid", "kincaid", ""),
        row("Gunning fog", "fog", ""),
        row("SMOG", "smog", ""),
        row("Coleman–Liau", "liau", ""),
        row(&f.s("read-ari", "Automated readability"), "ari", ""),
    ]
    .concat();
    let counts = [
        row(&f.s("read-words", "Words"), "words", ""),
        row(&f.s("read-sentences", "Sentences"), "sentences", ""),
        row(&f.s("read-per-sentence", "Words per sentence"), "per-sentence", ""),
        row(&f.s("read-complex", "Long words (3+ syllables)"), "complex", ""),
    ]
    .concat();
    let scores = [
        ease,
        section(&f.s("read-grade", "School grade level"), "", &grade),
        section(&f.s("read-counts", "Counts"), "", &counts),
        format!(r#"<p class="t-meta">{}</p>"#, f.s("read-note", "Scores are for English text and use an estimate of syllables, so treat them as a guide for comparing drafts.")),
    ]
    .concat();
    let results = [
        when("scores", &scores),
        format!(
            r#"<p class="t-body text-site-text-muted" data-if="empty" hidden>{}</p>"#,
            f.s("read-empty", "Enter some text to score it.")
        ),
    ]
    .concat();
    io(&text, &results)
}
