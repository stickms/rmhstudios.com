//! Regular expressions and colour vision.

use std::fmt::Write as _;

use leptos::prelude::*;

use crate::calc::html::esc;
use crate::calc::tool::inspect as calc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::link::localized;
use crate::pages::tool::{
    Form, Look, area, bare, button, copy_button, drop_zone, error, section, select, switch, tabs,
};
use crate::viewer::Viewer;

const AREA: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text placeholder:text-site-text-muted";
const LABEL: &str = "text-sm font-medium leading-snug tracking-[-0.01em] text-site-text";

/// A copy button that says what it copies.
fn copy_named(f: &Form, name: &str, label: &str) -> String {
    let plain = esc(use_t("c-ui").s("copy", "Copy"));
    copy_button(f, name).replace(
        &format!(r#"aria-label="{plain}" title="{plain}""#),
        &format!(r#"aria-label="{label}" title="{label}""#),
    )
}

fn member() -> bool {
    use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()))
}

/// The pattern, large, between its slashes, with what it finds under it.
fn gauge(f: &Form) -> String {
    let label = f.s("regex-pattern", "Pattern");
    let placeholder = f.s("regex-pattern-placeholder", r"For example: (?<year>\d{4})-(\d{2})");
    let copy = copy_named(f, "pattern", &f.s("regex-copy-pattern", "Copy pattern"));
    let input = bare(
        "pattern",
        "text",
        "",
        &format!(r#"spellcheck="false" autocapitalize="off" dir="ltr" placeholder="{placeholder}""#),
    );
    format!(
        r#"<section class="tl-part rx-gauge" data-field="pattern"><div class="flex min-h-9 items-center justify-between gap-3"><label class="{LABEL}" data-slot="label" for="tl-pattern">{label}</label>{copy}</div><div class="rx-line" dir="ltr"><span class="rx-slash" aria-hidden="true">/</span>{input}<span class="rx-slash" aria-hidden="true">/<span data-o="flags">g</span></span></div>{fault}<div class="rx-foot"><p class="rx-count" aria-live="polite" dir="auto" data-o="count"></p><p class="t-body text-site-text-muted" data-if="example">{note}</p>{use_it}</div></section>"#,
        note = f.s("regex-example-note", "An example. Type your own, or use this one."),
        use_it = button(
            "example",
            &f.s("regex-example-use", "Use this example"),
            None,
            Look::Default,
            r#"data-if="example""#
        ),
        fault = error("error", ""),
    )
}

/// The test text, its matches lit where they stand, and the list of them.
fn specimen(f: &Form) -> String {
    let label = f.s("regex-text", "Test text");
    format!(
        r#"<section class="tl-part rx-specimen"><label class="{LABEL}" data-slot="label" for="tl-text">{label}</label><div class="rx-surface" dir="ltr"><div class="rx-sheet" data-example=""><div class="rx-lit" aria-hidden="true">{ghost}</div><textarea id="tl-text" class="rx-type" data-f="text" spellcheck="false" autocapitalize="off" dir="ltr"></textarea></div></div><ol class="rx-list" data-o="list"></ol></section>"#,
        ghost = calc::lit(calc::EXAMPLE_TEXT, &calc::EXAMPLE_SPANS),
    )
}

fn flags(f: &Form) -> String {
    let words = [
        ("regex-flag-g", "Global (g): every match"),
        ("regex-flag-i", "Ignore case (i)"),
        ("regex-flag-m", "Multiline (m): ^ and $ per line"),
        ("regex-flag-s", "Dot all (s): . matches line breaks"),
        ("regex-flag-u", "Unicode (u)"),
        ("regex-flag-y", "Sticky (y)"),
    ];
    let switches: String = calc::FLAGS
        .iter()
        .zip(words)
        .map(|(flag, (key, english))| switch(&format!("flag-{flag}"), &f.s(key, english), *flag == 'g', ""))
        .collect();
    format!(
        r#"<fieldset class="tl-part rx-flags"><legend class="sr-only">{title}</legend><p class="t-label" aria-hidden="true">{title}</p><div class="rx-switches">{switches}</div></fieldset>"#,
        title = f.s("regex-flags", "Flags")
    )
}

fn build(f: &Form) -> String {
    let blocks: String = calc::BLOCKS
        .iter()
        .map(|block| {
            let word = esc(f.t.s(&format!("regex-block-{}", block.id), block.english));
            let snippet = esc(block.snippet);
            button(
                "insert",
                &format!(r#"{word} <span class="t-meta" dir="ltr" aria-hidden="true">{snippet}</span>"#),
                None,
                Look::Default,
                &format!(r#"data-block="{}" title="{snippet}""#, block.id),
            )
        })
        .collect();
    let mut recipes = vec![("", f.t.s("regex-recipe-none", "Choose a recipe").to_owned())];
    for recipe in &calc::RECIPES {
        recipes.push((recipe.id, f.t.s(&format!("regex-recipe-{}", recipe.id), recipe.english).to_owned()));
    }
    section(
        &f.s("regex-build", "Build it"),
        "",
        &format!(
            r#"<p class="t-body text-site-text-muted">{hint}</p><div class="tl-buttons">{blocks}</div>{recipe}"#,
            hint = f.s(
                "regex-build-hint",
                "Click a piece to add it to the pattern at the cursor, or start from a ready-made recipe."
            ),
            recipe = select("recipe", &f.s("regex-recipe", "Start from a recipe"), "", &recipes),
        ),
    )
}

fn examples(f: &Form) -> String {
    let hint = f.s(
        "regex-examples-hint",
        "One example per line. If they share a shape, you get a pattern that fits all of them.",
    );
    let go = button("examples-go", &f.s("regex-examples-go", "Suggest a pattern"), None, Look::Default, "disabled");
    let miss = error(
        "miss",
        &f.s(
            "regex-examples-miss",
            "These examples do not share one shape. Try fewer, or describe them to the AI helper.",
        ),
    );
    section(
        &f.s("regex-examples", "Build it from examples"),
        "",
        &format!(
            r#"<label class="t-body text-site-text-muted" for="tl-examples">{hint}</label><textarea id="tl-examples" data-slot="textarea" class="{AREA} font-mono" data-f="examples" rows="4" spellcheck="false" dir="ltr" placeholder="555-1234&#10;555-9876"></textarea><div>{go}</div>{miss}"#
        ),
    )
}

fn helper(f: &Form) -> String {
    let title = f.s("regex-ai", "Describe it");
    if !member() {
        let body = format!(
            r#"<p class="t-body text-site-text-muted"><a class="rx-signin underline" href="{}">{}</a> {}</p>"#,
            localized("/login"),
            f.s("regex-ai-sign-in", "Sign in"),
            f.s("regex-ai-sign-in-rest", "to have the AI helper write a pattern from a description."),
        );
        return section(&title, "", &body);
    }
    let hint = f.s("regex-ai-hint", "Say what you want to match in plain words. With a pattern and test text filled in, it fixes or extends that instead.");
    let placeholder = f.s("regex-ai-placeholder", "Order numbers like ORD-2026-00123, but only the 2026 ones");
    let go = button("ai", &f.s("regex-ai-go", "Write the pattern"), Some(Icon::Sparkles), Look::Primary, "disabled");
    let fault = error(
        "ai-error",
        &f.s("regex-ai-error", "The AI helper could not write a usable pattern. Try rewording, or try again shortly."),
    );
    let body = format!(
        r#"<label class="t-body text-site-text-muted" for="tl-prompt">{hint}</label><textarea id="tl-prompt" data-slot="textarea" class="{AREA}" data-f="prompt" rows="3" maxlength="{max}" dir="auto" placeholder="{placeholder}"></textarea><div class="rx-ask">{go}<span class="rx-busy" aria-hidden="true">{spin}</span></div><p class="t-meta">{privacy}</p>{fault}<p class="t-body" role="status" dir="auto" data-o="explanation"></p>"#,
        max = calc::AI_PROMPT,
        spin = markup(Icon::Loader2, ""),
        privacy = f.s("regex-ai-privacy", "Pressing the button sends your description, the current pattern and the first 2,000 characters of your test text to our AI service. Nothing is sent otherwise."),
    );
    section(&title, "", &body)
}

fn outline(f: &Form) -> String {
    let body = section(&f.s("regex-outline", "What it does"), "", r#"<ol class="rx-outline" data-o="outline"></ol>"#);
    format!(r#"<div data-if="outline" hidden>{body}</div>"#)
}

fn code(f: &Form) -> String {
    let rows: String = [
        ("js-literal", "regex-code-js", "JavaScript"),
        ("js-constructor", "regex-code-js-new", "JavaScript, from a string"),
        ("python", "regex-code-python", "Python"),
    ]
    .iter()
    .map(|(name, key, english)| {
        format!(
            r#"<div class="tl-row rx-code"><span class="t-body text-site-text-muted">{}</span><span class="flex min-w-0 items-center gap-2"><code class="min-w-0 break-all font-mono text-sm" dir="ltr" data-o="{name}"></code>{}</span></div>"#,
            f.s(key, english),
            copy_button(f, name)
        )
    })
    .collect();
    section(&f.s("regex-code", "Use it in code"), "", &format!("<div>{rows}</div>"))
}

fn replace(f: &Form) -> String {
    let label = f.s("regex-replacement", "Replacement");
    let placeholder = f.s("regex-replacement-placeholder", "Replacement, for example $2/$<year>");
    let input =
        bare("replacement", "text", "", &format!(r#"spellcheck="false" dir="ltr" placeholder="{placeholder}""#));
    let copy = format!(r#"<span data-if="replaced" hidden>{}</span>"#, copy_button(f, "replaced"));
    section(
        &f.s("regex-replace", "Replace"),
        &copy,
        &format!(
            r#"<label class="sr-only" for="tl-replacement">{label}</label><div class="font-mono">{input}</div><p class="whitespace-pre-wrap break-all font-mono text-sm" dir="ltr" data-o="replaced" data-if="replaced" hidden></p>"#
        ),
    )
}

pub fn regex(f: &mut Form) -> String {
    f.say_count("matches", "regex-matches", "{{count}} match", "{{count}} matches");
    f.say_count("capped", "regex-matches-capped", "First {{count}} match", "First {{count}} matches");
    let t = f.t;
    f.say("span", t.s("regex-span", "{{start}}–{{end}}"));
    f.say("unmatched", t.s("regex-group-unmatched", "did not take part"));
    for (kind, english) in calc::SENTENCES {
        f.say(&format!("x-{kind}"), t.s(&format!("regex-x-{kind}"), english));
    }
    let mut out = gauge(f);
    let _ = write!(
        out,
        r#"<div class="rx-bench">{}<div class="rx-side">{}{}</div></div><div class="rx-pair">{}{}</div>{}<div class="rx-pair" data-if="ok" hidden>{}{}</div>"#,
        specimen(f),
        flags(f),
        build(f),
        examples(f),
        helper(f),
        outline(f),
        code(f),
        replace(f),
    );
    out
}

/// What the colours start as.
const COLOURS: &str = "#d62728, #2ca02c, #1f77b4, #ff7f0e";

pub fn colorblind(f: &mut Form) -> String {
    let t = f.t;
    let start = calc::Vision::Deuteranopia;
    let name = |v: calc::Vision| t.s(&format!("cb-{}", v.id()), v.english());
    for vision in calc::VISIONS {
        f.say(&format!("v-{}", vision.id()), name(vision));
    }
    f.say("not-color", t.s("cb-not-color", "“{{text}}” is not a colour"));
    f.say("simulated", t.s("cb-simulated", "The picture as seen with {{type}}"));
    f.say("replace", t.s("du-replace", "Choose another picture"));

    let choices: Vec<(&str, String)> = calc::VISIONS.iter().map(|v| (v.id(), esc(name(*v)))).collect();
    let see = f.s("cb-type", "See it as");
    let choose = format!(
        r#"<section class="tl-part cb-choose"><p class="t-label" aria-hidden="true">{see}</p>{}</section>"#,
        tabs("vision", &see, start.id(), &choices)
    );
    let not_colour = t.s("cb-not-color", "“{{text}}” is not a colour").replace("{{text}}", "%{text}");
    let band = format!(
        r#"<div class="cb-halves"><p><span class="cb-key" data-half="top" aria-hidden="true"></span>{original}</p><p><span class="cb-key" data-half="bottom" aria-hidden="true"></span><span data-o="seen">{seen}</span></p></div><ul class="cb-band" data-o="band">{swatches}</ul>{field}"#,
        original = f.s("cb-original-caption", "Original"),
        seen = esc(name(start)),
        swatches = calc::swatches(COLOURS, start, &not_colour),
        field = area(f, "colors", &f.s("cb-colors-input", "Colours, separated by commas"), COLOURS, 2, "", ""),
    );
    let colours = section(&f.s("cb-colors", "Your colours"), "", &band);

    let drop = drop_zone(
        f,
        "picture",
        &f.s("cb-drop-label", "Choose a picture to check"),
        &f.s("fx-drop-hint", "The file stays on this device. A new file replaces the one here."),
        &f.s("du-file", "Choose a picture"),
        "image/*",
        false,
    );
    let figure = |id: &str, label: &str, caption: &str| {
        format!(
            r#"<figure class="cb-figure"><canvas data-canvas="{id}" width="1" height="1" role="img" aria-label="{label}"></canvas><figcaption class="t-meta" data-o="{id}-caption">{caption}</figcaption></figure>"#
        )
    };
    let simulated = esc(&t.s("cb-simulated", "The picture as seen with {{type}}").replace("{{type}}", name(start)));
    let picture = section(
        &f.s("cb-picture", "A picture"),
        "",
        &format!(
            r#"{drop}{fault}<div class="cb-pictures" data-if="loaded" hidden>{}{}</div><p class="t-meta">{note}</p>"#,
            figure(
                "original",
                &f.s("cb-original", "The picture as you uploaded it"),
                &f.s("cb-original-caption", "Original")
            ),
            figure("simulated", &simulated, &esc(name(start))),
            fault = error("error", &f.s("cb-error", "That file could not be read as a picture.")),
            note = f.s("cb-note", "An approximation of dichromatic vision, for checking designs. Nothing is uploaded."),
        ),
    );
    choose + &colours + &picture
}
