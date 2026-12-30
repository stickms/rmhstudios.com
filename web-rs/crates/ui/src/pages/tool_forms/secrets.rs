//! `components/toolbox/{hash,password,datauri,qr}`.

use crate::calc::tool::secrets as calc;
use crate::icons::{Icon, markup};
use crate::pages::tool::*;

/// A copy button with its own name.
fn copy_as(f: &Form, name: &str, label: &str) -> String {
    let t = crate::i18n::use_t("c-ui");
    let copy = crate::calc::html::esc(t.s("copy", "Copy"));
    copy_button(f, name)
        .replace(&format!(r#"aria-label="{copy}" title="{copy}""#), &format!(r#"aria-label="{label}" title="{label}""#))
}

/// A heading of a part that stands alone.
fn head(title: &str) -> String {
    format!(r#"<h2 class="t-label">{title}</h2>"#)
}

pub fn hash(f: &mut Form) -> String {
    f.say(
        "file-size",
        f.t.s("hash-file-size", "{{name}}, {{size}} bytes. The file is read on this device and never uploaded."),
    );
    f.say("replace", f.t.s("fx-replace", "Choose another file"));
    f.say("match", f.t.s("hash-match", "Matches the {{algorithm}} digest."));
    f.say("no-match", f.t.s("hash-no-match", "Does not match any digest above."));
    f.say("not-hex", f.t.s("hash-not-hex", "A checksum is hexadecimal: 0–9 and a–f."));
    f.say("weak", f.t.s("hash-weak", "{{algorithm}}, checksums only"));
    let source = tabs(
        "source",
        &f.s("hash-source", "What to hash"),
        "text",
        &[("text", f.s("hash-tab-text", "Text")), ("file", f.s("hash-tab-file", "File"))],
    );
    let text = panel("source", "text", true, &plain_area("text", &f.s("hash-text", "Text, as UTF-8"), "", 5, ""));
    let drop = drop_zone(
        f,
        "file",
        &f.s("hash-drop-label", "Choose a file to hash"),
        &f.s("hash-drop-hint", "Any kind of file. It stays on this device."),
        &f.s("fx-choose", "Choose a file"),
        "",
        false,
    );
    let file = panel(
        "source",
        "file",
        false,
        &format!(r#"{drop}<p class="t-meta" data-if="file-size" data-o="file-size" hidden></p>"#),
    );
    let sha = calc::EMPTY_DIGESTS[2];
    let groups: String = (0..8).map(|i| format!("<span>{}</span>", &sha[i * 8..i * 8 + 8])).collect();
    let expected = bare(
        "expected",
        "text",
        "",
        &format!(
            r#"dir="ltr" spellcheck="false" placeholder="{}" aria-label="{}""#,
            f.s("hash-expected-placeholder", "Paste the published checksum"),
            f.s("hash-expected", "Expected checksum")
        ),
    );
    let gauge = format!(
        r#"<section class="tl-part hs-gauge">{}{expected}<p class="hs-verdict" role="status" data-if="verdict" hidden><span data-if="matched" hidden>{}</span><span data-if="unmatched" hidden>{}</span><span data-o="verdict"></span></p><p class="t-label hs-of" data-o="of">SHA-256</p><p class="hs-print" dir="ltr" data-o="print" aria-hidden="true">{groups}</p></section>"#,
        head(&f.s("hash-verify", "Verify a checksum")),
        markup(Icon::Check, ""),
        markup(Icon::X, ""),
    );
    let copy_label = f.s("hash-copy", "Copy {{algorithm}}");
    let rows: String = calc::ALGORITHMS
        .iter()
        .zip(calc::EMPTY_DIGESTS)
        .enumerate()
        .map(|(i, (name, digest))| {
            let title = if calc::weak(name) {
                f.s("hash-weak", "{{algorithm}}, checksums only").replace("{{algorithm}}", name)
            } else {
                (*name).to_owned()
            };
            let copy = copy_as(f, &format!("d{i}"), &copy_label.replace("{{algorithm}}", name));
            format!(
                r#"<li class="hs-row" data-digest="{i}"><span class="flex min-w-0 flex-col gap-1"><span class="t-label">{title}</span><span class="break-all font-mono text-sm" dir="ltr" data-o="d{i}">{digest}</span></span>{copy}</li>"#
            )
        })
        .collect();
    let digests = format!(
        r#"<section class="tl-part" data-if="digests">{}<ul data-o="list">{rows}</ul></section>"#,
        head(&f.s("hash-results", "Digests"))
    );
    [source, text, file, gauge, digests].concat()
}

/// The bar of bits from 0 to 128, with the four places the rating changes.
fn meter(name: &str, bits: f64) -> String {
    let marks: String = [28, 40, 60, 80]
        .iter()
        .map(|at| format!(r#"<span style="inset-inline-start:{}%">{at}</span>"#, f64::from(*at) / 1.28))
        .collect();
    format!(
        r#"<div class="pw-meter" aria-hidden="true" dir="ltr"><div class="pw-bar"><i data-bar="{name}" style="transform:scaleX({})"></i></div><div class="pw-marks">{marks}</div></div>"#,
        (bits / 128.0).min(1.0)
    )
}

pub const RATINGS: [(&str, &str); 5] = [
    ("pw-very-weak", "Very weak"),
    ("pw-weak", "Weak"),
    ("pw-fair", "Fair"),
    ("pw-strong", "Strong"),
    ("pw-very-strong", "Very strong"),
];

pub fn password(f: &mut Form) -> String {
    for (i, (key, english)) in RATINGS.iter().enumerate() {
        f.say(&format!("rating-{i}"), f.t.s(key, english));
    }
    f.say("entropy", f.t.s("pw-entropy", "{{bits}} bits of entropy: {{rating}}"));
    f.say("estimate", f.t.s("pw-estimate-value", "{{rating}}, about {{bits}} bits"));
    f.say("warn-common", f.t.s("pw-warn-common", "This is one of the most used passwords."));
    f.say("warn-repeats", f.t.s("pw-warn-repeats", "Repeated characters add little."));
    f.say("warn-sequence", f.t.s("pw-warn-sequence", "Sequences like abc, 123 or qwerty are tried first."));
    f.say("warn-short", f.t.s("pw-warn-short", "Shorter than 8 characters."));
    f.say("list-failed", f.t.s("pw-list-failed", "The word list could not be loaded. Try again."));

    let mode = tabs(
        "mode",
        &f.s("pw-mode", "Kind"),
        "password",
        &[("password", f.s("pw-tab-password", "Password")), ("passphrase", f.s("pw-tab-passphrase", "Passphrase"))],
    );
    let start = calc::Password { length: 20, sets: [true; 4], exclude_ambiguous: true };
    let bits = calc::password_bits(&start);
    let (key, english) = RATINGS[calc::rate(bits)];
    let entropy = f
        .s("pw-entropy", "{{bits}} bits of entropy: {{rating}}")
        .replace("{{bits}}", &(bits.floor() as u32).to_string())
        .replace("{{rating}}", &f.s(key, english).to_lowercase());
    let gauge = format!(
        r#"<section class="pw-gauge"><div class="pw-top"><span class="t-label" id="tl-value-label">{}</span>{}</div><output class="pw-out" aria-live="off" aria-labelledby="tl-value-label" dir="ltr" data-o="value" data-size="m"></output>{}<p class="pw-bits" aria-live="polite" data-o="entropy">{entropy}</p><div class="tl-buttons">{}</div></section>"#,
        f.s("pw-output", "Generated"),
        copy_button(f, "value"),
        meter("bits", bits),
        button("again", &f.s("pw-regenerate", "Generate another"), Some(Icon::RefreshCw), Look::Primary, ""),
    );

    let toggles: String = [
        switch("lower", &f.s("pw-lower", "Lower case (a–z)"), true, ""),
        switch("upper", &f.s("pw-upper", "Upper case (A–Z)"), true, ""),
        switch("digits", &f.s("pw-digits", "Digits (0–9)"), true, ""),
        switch("symbols", &f.s("pw-symbols", "Symbols (!#$%…)"), true, ""),
        switch("ambiguous", &f.s("pw-ambiguous", "Leave out look-alikes (I, l, 1, O, 0, o)"), true, ""),
    ]
    .concat();
    let length = bare("length", "number", "20", r#"inputmode="numeric" dir="ltr" min="4" max="128""#);
    let options = f.s("pw-options", "Options");
    let characters = section(
        &options,
        "",
        &format!(
            r#"<div class="pw-short">{}</div><div class="pw-switches">{toggles}</div>"#,
            field("length", &f.s("pw-length", "Length"), &length, "")
        ),
    );
    let words = bare("words", "number", "6", r#"inputmode="numeric" dir="ltr" min="3" max="12""#);
    let separators = [
        ("-", f.t.s("pw-sep-hyphen", "Hyphen").to_owned()),
        (" ", f.t.s("pw-sep-space", "Space").to_owned()),
        (".", f.t.s("pw-sep-dot", "Full stop").to_owned()),
        ("_", f.t.s("pw-sep-underscore", "Underscore").to_owned()),
        ("", f.t.s("pw-sep-none", "Nothing").to_owned()),
    ];
    let list = f.t.count(
        "pw-list",
        "Words come from a list of {{count}} common English words.",
        "Words come from a list of {{count}} common English words.",
        calc::WORD_COUNT,
    );
    let phrase = section(
        &options,
        "",
        &format!(
            r#"{}<div class="pw-switches">{}{}</div><p class="t-meta">{}</p>"#,
            grid(
                2,
                &[
                    field("words", &f.s("pw-words", "Words"), &words, ""),
                    select("separator", &f.s("pw-separator", "Between words"), "-", &separators),
                ]
                .concat()
            ),
            switch("capitalize", &f.s("pw-capitalize", "Capitalise each word"), false, ""),
            switch("add-digit", &f.s("pw-add-digit", "Add a digit"), false, ""),
            crate::calc::html::esc(&list),
        ),
    );

    let typed = bare(
        "check",
        "password",
        "",
        &format!(r#"spellcheck="false" aria-label="{}""#, f.s("pw-check-input", "Password to check")),
    );
    let check = section(
        &f.s("pw-check", "Check a password"),
        "",
        &format!(
            r#"<p class="t-body text-site-text-muted">{}</p>{typed}{}<div aria-live="polite">{}<div data-o="warnings"></div></div>"#,
            f.s("pw-check-hint", "The estimate is made on this device. What you type is not saved or sent."),
            meter("check", 0.0),
            when("estimate", &row(&f.s("pw-estimate", "Estimate"), "estimate", "")),
        ),
    );
    [mode, gauge, panel("mode", "password", true, &characters), panel("mode", "passphrase", false, &phrase), check]
        .concat()
}

/// The stage a picture is shown on: the light table.
fn stage(body: &str) -> String {
    format!(r#"<div class="du-stage">{body}</div>"#)
}

pub const SAMPLE_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24.000 24.000\" width=\"24\" height=\"24\">\n  <!-- an icon -->\n  <title>Dot</title>\n  <circle cx=\"12.000\" cy=\"12.000\" r=\"8.500000\" fill=\"#2563eb\"/>\n</svg>";

/// One weight on the scale: its name, a bar as long as it is beside the heaviest, and its size.
fn weight(name: &str, label: &str, value: &str, share: f64) -> String {
    format!(
        r#"<div class="du-weight"><span class="t-label">{label}</span><span class="du-bar" aria-hidden="true"><i data-bar="{name}" style="transform:scaleX({share})"></i></span><span class="du-size" data-o="{name}">{value}</span></div>"#
    )
}

pub fn datauri(f: &mut Form) -> String {
    f.say("replace", f.t.s("du-replace", "Choose another picture"));
    let mode = tabs(
        "mode",
        &f.s("du-mode", "What to do"),
        "encode",
        &[
            ("encode", f.s("du-tab-encode", "Picture to data URI")),
            ("decode", f.s("du-tab-decode", "Data URI to picture")),
            ("svg", f.s("du-tab-svg", "Optimise SVG")),
        ],
    );

    let drop = drop_zone(
        f,
        "picture",
        &f.s("du-drop-label", "Choose a picture to encode"),
        &f.s("fx-drop-hint", "The file stays on this device. A new file replaces the one here."),
        &f.s("du-file", "Choose a picture"),
        "image/*",
        false,
    );
    let weights = [
        weight("original", &f.s("du-original", "File"), "", 0.0),
        weight("encoded", &f.s("du-encoded", "As a data URI"), "", 0.0),
    ]
    .concat();
    let encoded = when(
        "encoded",
        &[
            section(
                &f.s("du-info", "Size"),
                "",
                &format!(
                    r#"{}<p class="t-meta break-all" dir="auto" data-o="name"></p><div>{weights}</div>"#,
                    stage(r#"<img data-picture="shown" alt="">"#)
                ),
            ),
            section("", "", &area(f, "uri", &f.s("du-uri", "Data URI"), "", 4, "readonly", "")),
            grid(
                2,
                &[
                    section("", "", &area(f, "img", &f.s("du-img", "HTML image"), "", 3, "readonly", "")),
                    section("", "", &area(f, "css", &f.s("du-css", "CSS background"), "", 3, "readonly", "")),
                ]
                .concat(),
            ),
        ]
        .concat(),
    );
    // Before a file: what one looks like here, said to be an example. It goes when a picture is chosen.
    let example = f.s("du-example", "Example");
    let drawing = format!("data:image/svg+xml;charset=utf-8,{}", calc::uri_component(SAMPLE_SVG));
    let size = SAMPLE_SVG.len();
    let as_uri = "data:image/svg+xml;base64,".len() + size.div_ceil(3) * 4;
    let weights = [
        weight(
            "sample-original",
            &f.s("du-original", "File"),
            &calc::format_bytes(size),
            size as f64 / as_uri as f64,
        ),
        weight("sample-encoded", &f.s("du-encoded", "As a data URI"), &calc::format_bytes(as_uri), 1.0),
    ]
    .concat();
    let sample = when_shown(
        "sample",
        &section(&example, "", &format!(r#"{}<div>{weights}</div>"#, stage(&format!(r#"<img src="{drawing}" alt="">"#)))),
    );
    let encode = panel(
        "mode",
        "encode",
        true,
        &[drop, error("not-picture", &f.s("cb-error", "That file could not be read as a picture.")), encoded, sample]
            .concat(),
    );

    let paste = [
        area(
            f,
            "pasted",
            &f.s("du-paste", "Data URI"),
            "",
            5,
            r#"placeholder="data:image/png;base64,iVBORw0KGgo...""#,
            "",
        ),
        error(
            "decode-error",
            &f.s("du-decode-error", "This is not a data URI for a picture (PNG, JPEG, GIF, WebP, AVIF, BMP or SVG)."),
        ),
    ]
    .concat();
    let preview = section(
        &f.s("du-preview", "Picture"),
        "",
        &[
            format!(r#"<p class="t-meta" data-if="example">{example}</p>"#),
            stage(&format!(
                r#"<img data-picture="decoded" data-sample="{drawing}" src="{drawing}" alt="{}">"#,
                f.s("du-preview-alt", "The decoded picture")
            )),
            format!(
                r#"<div class="tl-buttons du-get"><a data-download data-slot="button" data-variant="primary" class="{}" hidden>{}<span>{}</span></a></div>"#,
                crate::ui::button::PRIMARY,
                markup(Icon::Download, ""),
                f.s("du-download", "Download")
            ),
        ]
        .concat(),
    );
    let decode = panel("mode", "decode", false, &[section("", "", &paste), preview].concat());

    let start = calc::optimize_svg(SAMPLE_SVG, 2, true).expect("the sample is an SVG");
    let share = start.after as f64 / start.before as f64;
    let after = format!("{} (−{}%)", calc::format_bytes(start.after), calc::saved(start.before, start.after));
    let settings = grid(
        2,
        &[
            number("precision", &f.s("svg-precision", "Decimal places to keep"), "2", r#"min="0" max="6" step="1""#),
            switch("keep", &f.s("svg-keep-text", "Keep title and description"), true, ""),
        ]
        .concat(),
    );
    let typed = [
        area(f, "svg", &f.s("svg-input", "SVG"), SAMPLE_SVG, 9, "", ""),
        settings,
        error("svg-error", &f.s("svg-error", "This does not look like an SVG.")),
    ]
    .concat();
    let weights = [
        weight("before", &f.s("svg-before", "Before"), &calc::format_bytes(start.before), 1.0),
        weight("after", &f.s("svg-after", "After"), &after, share),
    ]
    .concat();
    let result = when_shown(
        "optimised",
        &[
            section(
                &f.s("svg-result", "Result"),
                "",
                &format!(
                    r#"{}<div>{weights}</div>"#,
                    stage(&format!(
                        r#"<img data-picture="svg" alt="{}" src="data:image/svg+xml;charset=utf-8,{}">"#,
                        f.s("svg-preview", "Preview of the optimised SVG"),
                        calc::uri_component(&start.svg)
                    ))
                ),
            ),
            section("", "", &area(f, "output", &f.s("svg-output", "Optimised SVG"), &start.svg, 7, "readonly", "")),
        ]
        .concat(),
    );
    let svg = panel("mode", "svg", false, &[section("", "", &typed), result].concat());
    [mode, encode, decode, svg].concat()
}

/// [`when`] for a part that is there from the start.
fn when_shown(name: &str, body: &str) -> String {
    format!(r#"<div class="tl-when" data-if="{name}">{body}</div>"#)
}

pub fn qr(f: &mut Form) -> String {
    let kind = tabs(
        "kind",
        &f.s("qr-kind", "What the code holds"),
        "text",
        &[
            ("text", f.s("qr-text", "Text or link")),
            ("wifi", f.s("qr-wifi", "Wi-Fi")),
            ("contact", f.s("qr-contact", "Contact")),
            ("email", f.s("qr-email", "Email")),
            ("phone", f.s("qr-phone", "Phone")),
        ],
    );
    let start = "https://rmhstudios.com";
    // Words, not code: the reader's own face and direction.
    let prose = |control: String| control.replace(" font-mono\"", "\"").replace(r#"dir="ltr""#, r#"dir="auto""#);
    let text = |f: &Form, name: &str, key: &str, english: &'static str| input(name, &f.s(key, english), "text", "", "");
    let content = prose(area(f, "text", &f.s("qr-content", "Content"), start, 4, "", ""));
    let securities = [
        ("WPA", "WPA / WPA2 / WPA3".to_owned()),
        ("WEP", "WEP".to_owned()),
        ("nopass", f.t.s("qr-open", "No password").to_owned()),
    ];
    let wifi = [
        grid(
            2,
            &[
                text(f, "ssid", "qr-ssid", "Network name"),
                text(f, "password", "qr-password", "Password"),
                select("security", &f.s("qr-security", "Security"), "WPA", &securities),
            ]
            .concat(),
        ),
        switch("hidden", &f.s("qr-hidden", "Hidden network"), false, ""),
    ]
    .concat();
    let contact = grid(
        2,
        &[
            text(f, "name", "qr-name", "Name"),
            text(f, "org", "qr-org", "Organisation"),
            text(f, "phone", "qr-phone-field", "Phone"),
            text(f, "email", "qr-email-field", "Email"),
            text(f, "url", "qr-website", "Website"),
        ]
        .concat(),
    );
    let email = [
        text(f, "to", "qr-email-to", "To"),
        text(f, "subject", "qr-subject", "Subject"),
        prose(area(f, "message", &f.s("qr-message", "Message"), "", 3, "", "")),
    ]
    .concat();
    let phone = text(f, "number", "qr-phone-number", "Phone number");
    let fields: String = [("text", content), ("wifi", wifi), ("contact", contact), ("email", email), ("phone", phone)]
        .iter()
        .map(|(id, body)| panel("kind", id, *id == "text", &section("", "", body)))
        .collect();

    let levels = [
        ("L", f.t.s("qr-level-l", "Low (7%)").to_owned()),
        ("M", f.t.s("qr-level-m", "Medium (15%)").to_owned()),
        ("Q", f.t.s("qr-level-q", "Quartile (25%)").to_owned()),
        ("H", f.t.s("qr-level-h", "High (30%)").to_owned()),
    ];
    let options = section(
        &f.s("qr-options", "Options"),
        "",
        &grid(
            3,
            &[
                select("level", &f.s("qr-level", "Error correction"), "M", &levels),
                number("margin", &f.s("qr-margin", "Border (modules)"), "4", r#"min="0" max="16" step="1""#),
                number("pixels", &f.s("qr-size", "Download size (px)"), "512", r#"min="64" max="4096" step="1""#),
            ]
            .concat(),
        ),
    );
    let (d, side) = calc::qr_path(&calc::qr(start, "M").unwrap_or_default(), 4);
    let code = format!(
        r##"<section class="qr-stage">{}<div class="qr-plate"><svg role="img" aria-label="{}" viewBox="0 0 {side} {side}" shape-rendering="crispEdges" data-code><rect width="{side}" height="{side}" fill="#ffffff"/><path d="{d}" fill="#000000"/></svg></div>{}<div class="tl-buttons">{}{}</div><p class="t-meta">{}</p></section>"##,
        head(&f.s("qr-code", "Your code")),
        f.s("qr-code-label", "QR code"),
        error(
            "too-long",
            &f.s("qr-too-long", "That is too much data for one QR code. Shorten it or lower the error correction.")
        ),
        button("png", "PNG", Some(Icon::Download), Look::Primary, ""),
        button("svg", "SVG", Some(Icon::Download), Look::Default, ""),
        f.s("qr-note", "Made in your browser. The code is always black on white, which scans most reliably."),
    );
    [kind, format!(r#"<div class="qr-bench"><div class="qr-fields">{fields}{options}</div>{code}</div>"#)].concat()
}
