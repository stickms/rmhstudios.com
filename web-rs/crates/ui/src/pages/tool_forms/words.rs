//! `components/toolbox/{clean,keywords,ciphers,diff,typing}`.

use crate::icons::Icon;
use crate::pages::tool::*;

/// An area of words rather than code.
fn prose(area: String) -> String {
    area.replacen(" font-mono\"", "\"", 1)
}

pub fn clean(f: &mut Form) -> String {
    f.say_count(
        "summary",
        "clean-summary",
        "{{count}} line, {{removed}} removed",
        "{{count}} lines, {{removed}} removed",
    );
    let toggles = [
        switch("trim", &f.s("clean-trim", "Trim each line"), true, ""),
        switch("spaces", &f.s("clean-collapse-spaces", "Collapse repeated spaces"), false, ""),
        switch("remove-blank", &f.s("clean-remove-blank", "Remove blank lines"), false, ""),
        switch("collapse-blank", &f.s("clean-collapse-blank", "Squeeze blank runs into one"), false, ""),
        switch("dedupe", &f.s("clean-dedupe", "Remove duplicate lines"), false, ""),
        switch("dedupe-case", &f.s("clean-dedupe-case", "Ignore case when comparing"), false, ""),
        switch("number", &f.s("clean-number", "Number the lines"), false, ""),
    ]
    .concat();
    let own = |key: &str, english| f.t.s(key, english).to_owned();
    let sorts = [
        ("none", own("clean-sort-none", "Keep the order")),
        ("az", own("clean-sort-az", "A to Z")),
        ("za", own("clean-sort-za", "Z to A")),
        ("natural", own("clean-sort-natural", "By number")),
        ("length", own("clean-sort-length", "By length")),
        ("reverse", own("clean-sort-reverse", "Reverse")),
    ];
    let lines = section(
        &f.s("clean-lines", "Lines"),
        "",
        &[
            format!(r#"<div class="tl-fields">{toggles}</div>"#),
            select("sort", &f.s("clean-sort", "Sort"), "none", &sorts),
            grid(
                2,
                &[
                    input("prefix", &f.s("clean-prefix", "Add to the start of each line"), "text", "", ""),
                    input("suffix", &f.s("clean-suffix", "Add to the end of each line"), "text", "", ""),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );
    let replace = section(
        &f.s("clean-replace", "Find and replace"),
        "",
        &[
            grid(
                2,
                &[
                    input("find", &f.s("clean-find", "Find"), "text", "", ""),
                    input("replacement", &f.s("clean-replace-with", "Replace with"), "text", "", ""),
                ]
                .concat(),
            ),
            format!(
                r#"<div class="tl-fields">{}{}</div>"#,
                switch("regex", &f.s("clean-regex", "Find is a regular expression"), false, ""),
                switch("ignore-case", &f.s("clean-ignore-case", "Ignore case"), false, ""),
            ),
            error("error", &f.s("clean-regex-error", "That is not a valid regular expression.")),
        ]
        .concat(),
    );
    let sample = "  banana\n\napple  \nApple\nbanana\n\n\ncherry";
    let text = area(f, "text", &f.s("clean-input", "Text"), sample, 8, "", "");
    let out = [
        area(f, "out", &f.s("clean-output", "Result"), "", 8, "readonly", ""),
        r#"<p class="t-meta" aria-live="polite" data-o="summary"></p>"#.to_owned(),
    ]
    .concat();
    [io(&text, &when("result", &section("", "", &out))), lines, replace].concat()
}

pub fn keywords(f: &mut Form) -> String {
    f.say_count("result", "kw-result", "{{count}} word, {{unique}} different", "{{count}} words, {{unique}} different");
    let own = |key: &str, english| f.t.s(key, english).to_owned();
    let sizes = [
        ("1", own("kw-words", "Single words")),
        ("2", own("kw-pairs", "Two-word phrases")),
        ("3", own("kw-triples", "Three-word phrases")),
    ];
    let placeholder = format!(r#"placeholder="{}""#, f.s("kw-placeholder", "Paste an article or page copy"));
    let inputs = section(
        "",
        "",
        &[
            prose(area(f, "text", &f.s("kw-input", "Text"), "", 9, &placeholder, "")),
            grid(
                3,
                &[
                    select("size", &f.s("kw-size", "Count"), "1", &sizes),
                    number("min", &f.s("kw-min", "Shortest word"), "3", r#"min="1" step="1""#),
                    number("top", &f.s("kw-top", "Show the top"), "20", r#"min="1" max="200" step="1""#),
                ]
                .concat(),
            ),
            switch("stop", &f.s("kw-stop", "Ignore common words (the, and, of...)"), true, ""),
        ]
        .concat(),
    );
    let result = r#"<section class="tl-part"><h2 class="t-label" data-o="total"></h2><div class="tl-many" data-o="rows"></div></section>"#;
    [inputs, when("result", result)].concat()
}

pub fn ciphers(f: &mut Form) -> String {
    f.say("key-error", f.t.s("cipher-key-error", "The key needs at least one letter."));
    f.say(
        "morse-error",
        f.t.s(
            "cipher-morse-error",
            "Some of this is not Morse code. Use dots and dashes, a space between letters and a slash between words.",
        ),
    );
    let own = |key: &str, english| f.t.s(key, english).to_owned();
    let kinds = [
        ("morse", own("cipher-morse", "Morse code")),
        ("nato", own("cipher-nato", "NATO phonetic alphabet")),
        ("caesar", own("cipher-caesar", "Caesar shift (13 is ROT13)")),
        ("atbash", own("cipher-atbash", "Atbash")),
        ("vigenere", own("cipher-vigenere", "Vigenère")),
    ];
    let choice = grid(
        2,
        &[
            select("kind", &f.s("cipher-kind", "Code"), "morse", &kinds),
            when("caesar", &number("shift", &f.s("cipher-shift", "Shift by"), "13", r#"step="1""#)),
            when("vigenere", &input("key", &f.s("cipher-key", "Key (letters)"), "text", "LEMON", "")),
        ]
        .concat(),
    );
    [
        section("", "", &choice),
        io(
            &prose(area(f, "plain", &f.s("cipher-plain", "Plain text"), "SOS HELP", 5, "", "")),
            &section("", "", &area(f, "coded", &f.s("cipher-coded", "Coded"), "", 5, "", "")),
        ),
        error("error", ""),
    ]
    .concat()
}

pub fn diff(f: &mut Form) -> String {
    f.say("same", f.t.s("diff-identical", "The texts are the same."));
    f.say("summary", f.t.s("diff-summary", "{{added}} added, {{removed}} removed, {{unchanged}} unchanged"));
    f.say("added", f.t.s("diff-added-line", "Added"));
    f.say("removed", f.t.s("diff-removed-line", "Removed"));
    f.say("truncated", f.t.s("diff-truncated", "Showing the first {{limit}} lines. The unified diff has all of them."));
    let sides = grid(
        2,
        &[
            area(f, "before", &f.s("diff-original", "Original"), "", 10, "", ""),
            area(f, "after", &f.s("diff-changed", "Changed"), "", 10, "", ""),
        ]
        .concat(),
    );
    let toggles = format!(
        r#"<div class="tl-buttons">{}{}</div>"#,
        switch("whitespace", &f.s("diff-ignore-whitespace", "Ignore whitespace"), false, ""),
        switch("case", &f.s("diff-ignore-case", "Ignore case"), false, ""),
    );
    let copy = copy_button(f, "patch");
    let result = section(
        &f.s("diff-result", "Differences"),
        &format!(
            r#"<span class="flex items-center gap-2" data-if="patch" hidden><span class="t-meta">{}</span>{copy}</span>"#,
            f.s("diff-copy-patch", "Copy unified diff")
        ),
        r#"<p class="t-body" aria-live="polite" data-o="summary"></p><ol dir="ltr" class="overflow-x-auto border-y border-site-border font-mono text-sm" data-o="lines"></ol><p class="t-meta" data-if="truncated" data-o="truncated" hidden></p>"#,
    );
    [section("", "", &[sides, toggles].concat()), when("result", &result)].concat()
}

pub fn typing(f: &mut Form) -> String {
    f.say("result", f.t.s("typing-result", "Result"));
    f.say("so-far", f.t.s("typing-so-far", "So far"));
    f.say("wpm", f.t.s("typing-wpm", "{{wpm}} WPM"));
    let work = section(
        "",
        "",
        &format!(
            r#"<p dir="ltr" class="t-prose font-mono leading-8" data-o="target" aria-label="{}"></p>{}<div class="tl-buttons">{}{}{}</div>"#,
            f.s("typing-text", "Text to type"),
            field(
                "typed",
                &f.s("typing-input", "Type here"),
                r#"<textarea id="tl-typed" data-slot="textarea" class="flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text font-mono" data-f="typed" rows="3" spellcheck="false" autocomplete="off" autocapitalize="off" autocorrect="off" dir="ltr"></textarea>"#,
                "",
            ),
            button("passage", &f.s("typing-new-passage", "New passage"), None::<Icon>, Look::Default, ""),
            button("words", &f.s("typing-new-words", "Random words"), None, Look::Default, ""),
            button("restart", &f.s("typing-restart", "Try again"), None, Look::Default, ""),
        ),
    );
    let result = format!(
        r#"<section class="tl-part"><h2 class="t-label" data-o="heading"></h2>{}<div>{}{}{}</div></section>"#,
        big("wpm", ""),
        row(&f.s("typing-accuracy", "Accuracy"), "accuracy", ""),
        row(&f.s("typing-raw", "Raw speed (every key)"), "raw", ""),
        row(&f.s("typing-errors", "Mistakes"), "errors", ""),
    );
    [work, when("result", &result)].concat()
}
