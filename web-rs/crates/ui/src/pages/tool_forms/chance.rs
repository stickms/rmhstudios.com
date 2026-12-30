//! `components/toolbox/{dice,coin,picker}`.

use crate::icons::Icon;
use crate::pages::tool::*;

fn say(f: &mut Form, name: &str, key: &str, english: &'static str) {
    let word = f.t.s(key, english);
    f.say(name, word);
}

const PRESETS: [&str; 11] = ["d4", "d6", "d8", "d10", "d12", "d20", "d100", "2d6", "4d6kh3", "2d20kh1", "2d20kl1"];

pub fn dice(f: &mut Form) -> String {
    say(f, "empty", "dice-error-empty", "Enter dice, such as 2d6+3.");
    say(f, "syntax", "dice-error-syntax", "Write dice as NdS, such as 3d6, 4d6kh3 or d20+2.");
    say(f, "count", "dice-error-count", "Roll from 1 to {{max}} dice at a time.");
    let sides = f.t.count(
        "dice-error-sides",
        "A die has from 2 to {{max}} side.",
        "A die has from 2 to {{max}} sides.",
        10_000,
    );
    f.say("sides", &sides);
    say(f, "terms", "dice-error-terms", "Use at most 20 parts.");
    say(f, "keep", "dice-error-keep", "Keep or drop fewer dice than you roll.");
    say(f, "range", "dice-stats", "Range {{min}} to {{max}}");
    say(f, "average", "dice-average", "average {{avg}}");
    say(f, "dropped", "dice-dropped", "(dropped)");
    let roll = button("roll", &f.s("dice-roll", "Roll"), Some(Icon::Dices), Look::Primary, "")
        .replace(r#"type="button""#, r#"type="submit""#);
    let label = format!(
        r#"<label class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text" data-slot="label" for="tl-text">{}</label>"#,
        f.s("dice-expression", "Dice")
    );
    let form = format!(
        r#"<form class="tl-field">{label}<div class="flex gap-2">{}{roll}</div>{}<p class="t-meta">{}</p></form>"#,
        bare("text", "text", "1d20+5", r#"spellcheck="false" dir="ltr""#),
        error("error", ""),
        f.s(
            "dice-help",
            "kh3 keeps the highest 3, kl1 the lowest, dl1 drops the lowest; ! rerolls and adds a maximum."
        )
    );
    let presets: String = PRESETS
        .iter()
        .map(|p| button("preset", p, None, Look::Default, &format!(r#"data-v="{p}" dir="ltr""#)))
        .collect();
    let inputs =
        [form, format!(r#"<div class="tl-buttons font-mono">{presets}</div><p class="t-meta" data-o="stats"></p>"#)]
            .concat();
    let latest = when(
        "latest",
        r#"<section class="tl-part tl-dial"><h2 class="t-label" data-o="expression" dir="ltr"></h2><p class="tl-big" aria-live="polite" aria-atomic="true" data-o="total"></p><ul data-o="terms"></ul></section>"#,
    );
    let history = when("history", &section(&f.s("dice-history", "Earlier rolls"), "", r#"<ol data-o="history"></ol>"#));
    io(&inputs, &[latest, history].concat())
}

pub fn coin(f: &mut Form) -> String {
    say(f, "heads", "coin-heads", "Heads");
    say(f, "tails", "coin-tails", "Tails");
    say(f, "yes", "coin-yes", "Yes");
    say(f, "no", "coin-no", "No");
    say(f, "maybe", "coin-maybe-answer", "Maybe");
    say(f, "range", "num-error-range", "Enter whole numbers with the first no larger than the second.");
    say(f, "count", "num-error-count", "Draw between 1 and 1,000 numbers.");
    say(f, "unique", "num-error-unique", "There are not enough different numbers in that range.");
    let strip = tabs(
        "mode",
        &f.s("coin-mode", "What to decide"),
        "coin",
        &[
            ("coin", f.s("coin-tab-coin", "Coin flip")),
            ("yesno", f.s("coin-tab-yesno", "Yes or no")),
            ("number", f.s("coin-tab-number", "Random number")),
        ],
    );
    let tally = [
        row(&f.s("coin-heads", "Heads"), "heads", ""),
        row(&f.s("coin-tails", "Tails"), "tails", ""),
        row(&f.s("coin-run", "Longest streak"), "run", ""),
    ]
    .concat();
    let coin = io(
        &[
            number("count", &f.s("coin-count", "How many flips"), "1", r#"min="1" max="1000" step="1""#),
            format!("<div>{}</div>", button("flip", &f.s("coin-flip", "Flip"), None, Look::Primary, "")),
        ]
        .concat(),
        &when(
            "flipped",
            &section(
                &f.s("coin-result", "Result"),
                "",
                &[
                    when("one", r#"<p class="tl-big tl-dial" aria-live="polite" data-o="side"></p>"#),
                    when("many", &format!(r#"<div aria-live="polite">{tally}</div><p dir="ltr" class="break-words font-mono text-sm" data-o="flips"></p>"#)),
                ]
                .concat(),
            ),
        ),
    );
    let yesno = io(
        &[
            switch("maybe", &f.s("coin-maybe", "Allow “maybe”"), false, ""),
            format!("<div>{}</div>", button("decide", &f.s("coin-decide", "Decide for me"), None, Look::Primary, "")),
        ]
        .concat(),
        &when("answered", r#"<p class="tl-big tl-dial" aria-live="polite" data-o="answer"></p>"#),
    );
    let bounds = [
        number("min", &f.s("num-min", "From"), "1", r#"step="1""#),
        number("max", &f.s("num-max", "To (included)"), "100", r#"step="1""#),
        number("how-many", &f.s("num-count", "How many"), "1", r#"min="1" max="1000" step="1""#),
    ]
    .concat();
    let copy = copy_button(f, "numbers");
    let drawn = io(
        &[
            grid(3, &bounds),
            switch("unique", &f.s("num-unique", "No repeats"), false, ""),
            format!("<div>{}</div>", button("draw", &f.s("num-draw", "Draw"), None, Look::Primary, "")),
        ]
        .concat(),
        &[
            error("error", ""),
            when(
                "drawn",
                &section(
                    &f.s("num-result", "Result"),
                    &copy,
                    r#"<p dir="ltr" aria-live="polite" data-o="numbers"></p>"#,
                ),
            ),
        ]
        .concat(),
    );
    [
        strip,
        panel("mode", "coin", true, &coin),
        panel("mode", "yesno", false, &yesno),
        panel("mode", "number", false, &drawn),
    ]
    .concat()
}

pub fn picker(f: &mut Form) -> String {
    say(f, "team", "picker-team", "Team {{n}}");
    f.say_count("entries", "picker-count", "{{count}} entry", "{{count}} entries");
    f.say_count("team-size", "picker-team-size", "Team {{n}}, {{count}} person", "Team {{n}}, {{count}} people");
    say(f, "winners", "picker-winners", "Winners");
    say(f, "teams", "picker-teams", "Teams");
    say(f, "size", "picker-size", "People per team");
    say(f, "draw", "picker-draw", "Draw");
    say(f, "shuffle", "picker-shuffle", "Shuffle");
    say(f, "make", "picker-make-teams", "Make teams");
    let strip = tabs(
        "mode",
        &f.s("picker-mode", "What to do"),
        "winners",
        &[
            ("winners", f.s("picker-tab-winners", "Draw winners")),
            ("shuffle", f.s("picker-tab-shuffle", "Shuffle")),
            ("teams", f.s("picker-tab-teams", "Make teams")),
        ],
    );
    let entries = format!(
        r#"<div class="tl-field"><label class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text" data-slot="label" for="tl-entries">{}</label><textarea id="tl-entries" data-slot="textarea" dir="auto" class="flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text" data-f="entries" rows="8"></textarea><p class="t-meta" data-o="entry-count"></p></div>"#,
        f.s("picker-entries", "Entries, one per line")
    );
    let split = select(
        "split",
        &f.s("picker-split-by", "Split by"),
        "teams",
        &[
            ("teams", f.t.s("picker-split-teams", "Number of teams").to_owned()),
            ("size", f.t.s("picker-split-size", "People per team").to_owned()),
        ],
    );
    let count = field(
        "count",
        &format!(r#"<span data-o="count-label">{}</span>"#, f.s("picker-winners", "Winners")),
        &bare("count", "number", "1", r#"inputmode="numeric" min="1""#),
        "",
    );
    let how = format!(
        r#"<div class="tl-grid" data-columns="2" data-if="how"><div data-if="split" hidden>{split}</div>{count}</div>"#
    );
    let draws = [("winners", Icon::Trophy), ("shuffle", Icon::Shuffle), ("teams", Icon::Users)]
        .map(|(mode, icon)| {
            let label = match mode {
                "winners" => f.s("picker-draw", "Draw"),
                "shuffle" => f.s("picker-shuffle", "Shuffle"),
                _ => f.s("picker-make-teams", "Make teams"),
            };
            panel("mode", mode, mode == "winners", &button("run", &label, Some(icon), Look::Primary, "disabled"))
        })
        .concat();
    let inputs =
        [entries, switch("dedupe", &f.s("picker-dedupe", "Count repeated entries once"), true, ""), how, draws]
            .concat();
    let copy = copy_button(f, "result").replace(
        &format!(r#"aria-label="{}""#, crate::calc::html::esc(crate::i18n::use_t("c-ui").s("copy", "Copy"))),
        &format!(r#"aria-label="{}""#, f.s("picker-copy", "Copy result")),
    );
    let result = when(
        "outcome",
        &section(&f.s("picker-result", "Result"), &copy, r#"<div aria-live="polite" data-o="result"></div>"#),
    );
    [strip, io(&inputs, &result)].concat()
}
