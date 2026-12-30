//! Holds the arithmetic to `cases.json`: each case is the inputs and, last, what the TypeScript answered.

use serde_json::{Value, json};

use super::{colour, data, lorem, money, number, random, semver, sums, text, time, words};

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        _ => a == b,
    }
}

fn check(name: &str, run: impl Fn(&[Value]) -> Value) {
    let cases: Value = serde_json::from_str(include_str!("cases.json")).unwrap();
    let list = cases[name].as_array().unwrap_or_else(|| panic!("no cases named {name}"));
    assert!(!list.is_empty());
    for case in list {
        let (expected, inputs) = case.as_array().unwrap().split_last().unwrap();
        let got = run(inputs);
        assert!(same(&got, expected), "{name} {inputs:?}: got {got}, TypeScript says {expected}");
    }
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

fn b(v: &Value) -> bool {
    v.as_bool().unwrap()
}

fn i(v: &Value) -> i64 {
    v.as_i64().unwrap()
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(f).collect()
}

/// `seededWords` of `random.ts`: xorshift.
fn seeded(seed: &Value) -> impl FnMut() -> u32 {
    let mut state = seed.as_u64().unwrap() as u32;
    if state == 0 {
        state = 1;
    }
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    }
}

/// `mulberry32` of `lib/core/rng.ts`.
fn mulberry(seed: &Value) -> impl FnMut() -> f64 {
    let mut s = seed.as_u64().unwrap() as u32;
    move || {
        s = s.wrapping_add(0x6d2b_79f5);
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[test]
fn money_is_the_typescripts() {
    check("percent", |a| {
        let (x, y) = (f(&a[0]), f(&a[1]));
        json!([
            money::percent_of(x, y),
            money::what_percent(x, y),
            money::percent_change(x, y),
            money::add_percent(x, y),
            money::before_percent_added(x, y)
        ])
    });
    check("sale", |a| {
        let (o, d, e, t) = (f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]));
        match money::sale_fault(o, d, e, t) {
            Some(at) => json!(["original", "discount", "extra", "tax"][at]),
            None => {
                let r = money::sale(o, d, e, t);
                json!([r.after, r.savings, r.savings_percent, r.tax, r.total])
            }
        }
    });
    check("savings", |a| {
        let (initial, monthly, rate, years) = (f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]));
        let per = match s(&a[4]) {
            "yearly" => 1.0,
            "quarterly" => 4.0,
            "monthly" => 12.0,
            _ => 365.0,
        };
        let rows: Vec<Value> = money::project_savings(initial, monthly, rate, years as u32, per, f(&a[5]))
            .iter()
            .map(|y| json!([y.year, y.put_in, y.interest, y.balance, y.real]))
            .collect();
        json!([
            money::monthly_rate(rate, per),
            rows,
            money::required_contribution(250_000.0, initial, rate, years, per)
        ])
    });
    check("loan", |a| {
        let (p, r, m, e) = (f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]));
        if let Some(at) = money::loan_fault(p, r, m, e) {
            return json!(["principal", "rate", "months", "extra"][at]);
        }
        let loan = money::amortize(p, r, m, e);
        let months = loan.schedule.len() as u32;
        // TypeScript's rows are period, payment, principal, interest, balance.
        let level = money::round(loan.monthly * 100.0) + money::round(e * 100.0);
        let rows: Vec<Value> = loan
            .schedule
            .iter()
            .filter(|x| x.period % 7 == 1 || x.period == months)
            .map(|x| {
                let paid = money::round((x.principal + x.interest) * 100.0) / 100.0;
                let paid = if x.period == months { paid } else { level / 100.0 };
                json!([x.period, paid, x.principal, x.interest, x.balance])
            })
            .collect();
        let years: Vec<Value> = money::yearly(&loan.schedule)
            .iter()
            .map(|y| json!([y.period, y.principal, y.interest, y.balance]))
            .collect();
        json!([loan.monthly, loan.paid, loan.interest, months, rows, years])
    });
    check("split", |a| {
        let r = money::split_bill(f(&a[0]), f(&a[1]), f(&a[2]), s(&a[3]) == "post-tax", &floats(&a[4]), f(&a[5]));
        json!([r.tax, r.tip, r.total, r.shares, r.surplus])
    });
    check("trip", |a| {
        let t = money::trip(f(&a[0]), s(&a[1]) == "mi", f(&a[2]), s(&a[3]), f(&a[4]), b(&a[5]), f(&a[6]));
        json!([t.litres, t.gallons, t.cost, t.per_person, t.per_km, t.per_mile])
    });
}

fn date_text(d: time::Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}

#[test]
fn time_is_the_typescripts() {
    check("dates", |a| match (time::parse_date(s(&a[0])), time::parse_date(s(&a[1]))) {
        (Some(x), Some(y)) => {
            let d = time::difference(x, y, b(&a[2]));
            let (years, months, days) = d.calendar;
            json!({"totalDays": d.days, "weeks": d.weeks, "remainderDays": d.rest,
                "calendar": {"years": years, "months": months, "days": days}, "businessDays": d.business})
        }
        _ => Value::Null,
    });
    check("added", |a| {
        let d = time::parse_date(s(&a[0])).unwrap();
        let sum = time::add(d, i(&a[1]), i(&a[2]), i(&a[3]), i(&a[4])).unwrap();
        json!([date_text(sum), date_text(time::add_business_days(d, i(&a[5])))])
    });
    check("age", |a| {
        let (birth, on) = (time::parse_date(s(&a[0])).unwrap(), time::parse_date(s(&a[1])).unwrap());
        let Some(g) = time::age_on(birth, on) else { return Value::Null };
        let (date, days, turning) = time::next_birthday(birth, on);
        let age = [g.years, g.months, g.days, g.total_days, g.total_weeks, g.total_months, g.born_weekday];
        json!([age, date_text(date), days, turning])
    });
    check("iso", |a| match time::parse_duration(s(&a[0])) {
        Some(p) => {
            let back = time::from_seconds(0.0);
            assert_eq!(back, [0.0; 7]);
            json!([p, time::total_seconds(&p), iso(&p)])
        }
        None => Value::Null,
    });
    check("seconds", |a| {
        let p = time::from_seconds(f(&a[0]));
        json!([p, iso(&p)])
    });
    check("timecard", |a| {
        let minutes: Vec<Option<f64>> = a[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|shift| time::shift_minutes(s(&shift[0]), s(&shift[1]), f(&shift[2])))
            .collect();
        let c = time::timecard(&minutes, f(&a[1]), f(&a[2]), f(&a[3]));
        json!([minutes, c.total, c.regular, c.overtime, c.pay, time::hours(c.total)])
    });
    check("unit", |a| {
        json!(["seconds", "milliseconds", "microseconds", "nanoseconds"].get(time::guess_unit(s(&a[0]))))
    });
    check("instant", |a| {
        let (day, year, week) = time::year_and_week(f(&a[0]));
        let (n, unit) = time::relative(f(&a[0]), f(&a[1]));
        let unit = ["year", "month", "week", "day", "hour", "minute", "second"][unit];
        json!([day, year, week, n, unit])
    });
    check("remaining", |a| {
        let (done, [d, h, m, s]) = time::remaining(f(&a[0]), f(&a[1]));
        json!([done, d, h, m, s])
    });
    check("clocks", |a| json!([time::clock(f(&a[0])), time::stopwatch(f(&a[0]))]));
    check("pomodoro", |a| {
        let rounds = i(&a[0]) as u32;
        let mut state = time::Pomodoro::default();
        let states: Vec<Value> = (0..i(&a[1]))
            .map(|_| {
                state = time::next_block(state, rounds);
                let phase = ["focus", "short", "long"][state.phase];
                json!([phase, state.completed, state.total])
            })
            .collect();
        json!(states)
    });
}

/// As `formatIsoDuration` writes it; the page's own is in the browser, where numbers are written by JavaScript.
fn iso(p: &time::Parts) -> String {
    let join = |range: std::ops::Range<usize>, letters: &str| {
        range.zip(letters.chars()).filter(|(at, _)| p[*at] != 0.0).map(|(at, c)| format!("{}{c}", p[at])).collect()
    };
    let date: String = join(0..4, "YMWD");
    let time: String = join(4..7, "HMS");
    match (date.is_empty(), time.is_empty()) {
        (true, true) => "PT0S".to_owned(),
        (_, true) => format!("P{date}"),
        _ => format!("P{date}T{time}"),
    }
}

#[test]
fn draws_are_the_typescripts() {
    check("dice", |a| {
        let terms = match random::parse_dice(s(&a[0])) {
            Ok(terms) => terms,
            Err(fault) => {
                use random::Fault as F;
                return json!(match fault {
                    F::Empty => "empty",
                    F::Syntax => "syntax",
                    F::TooManyDice => "too-many-dice",
                    F::TooManySides => "too-many-sides",
                    F::TooManyTerms => "too-many-terms",
                    F::BadKeep => "bad-keep",
                });
            }
        };
        let (total, rolled) = random::roll(&terms, &mut seeded(&a[1]));
        let rolled: Vec<Value> = rolled
            .iter()
            .map(|r| {
                let dice: Vec<Value> = r.dice.iter().take(40).map(|d| json!([d.faces, d.value, d.kept])).collect();
                json!([r.subtotal, dice])
            })
            .collect();
        let (min, max) = random::range(&terms);
        json!([random::format_dice(&terms), total, rolled, min, max, random::average(&terms)])
    });
    check("flips", |a| {
        let flips = random::flips(f(&a[0]), &mut seeded(&a[1]));
        let (heads, tails, run) = random::tally(&flips);
        json!([flips, heads, tails, run])
    });
    check("decide", |a| {
        let n = random::int(if b(&a[0]) { 3 } else { 2 }, &mut seeded(&a[1]));
        json!(["yes", "no", "maybe"].get(n as usize))
    });
    check("numbers", |a| match random::numbers(f(&a[0]), f(&a[1]), f(&a[2]), b(&a[3]), &mut seeded(&a[4])) {
        Ok(numbers) => json!(numbers),
        Err(why) => json!(["range", "count", "unique"][why]),
    });
    check("picker", |a| {
        let names = vec!["Ada", "Grace", "Alan", "Linus", "Ken", "Barbara", "Radia"];
        let n = i(&a[0]) as usize;
        let mut winners = names.clone();
        random::shuffle(&mut winners, &mut seeded(&a[1]));
        winners.truncate(n);
        let teams = random::deal(names.clone(), n, &mut seeded(&a[1]));
        let sized = random::deal(names.clone(), random::teams_of(names.len(), n), &mut seeded(&a[1]));
        json!([winners, teams, sized])
    });
    check("lorem", |a| json!(lorem::lorem(s(&a[0]), f(&a[1]), b(&a[2]), &mut mulberry(&a[3]))));
    check("records", |a| {
        let records = lorem::records(f(&a[0]), &lorem::FIELDS, &mut mulberry(&a[1]));
        json!(records.iter().map(|r| r.iter().map(|c| c.text.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>())
    });
    check("ids", |a| {
        let now = a[0].as_u64().unwrap();
        let mut words = seeded(&a[1]);
        let mut fill = |out: &mut [u8]| out.iter_mut().for_each(|b| *b = words() as u8);
        let mut sixteen = || {
            let mut out = [0; 16];
            fill(&mut out);
            out
        };
        let (v4, v7) = (random::uuid_v4(sixteen()), random::uuid_v7(now, sixteen()));
        let mut ten = [0; 10];
        fill(&mut ten);
        let ulid = random::ulid(now, ten);
        json!([
            v4,
            v7,
            ulid,
            random::nanoid(21, &mut fill),
            random::nanoid(4, &mut fill),
            random::nanoid(64, &mut fill)
        ])
    });
    check("inspect", |a| match random::inspect(s(&a[0])) {
        random::Inspected::Uuid { version, variant, time, special } => {
            let variant = ["ncs", "rfc", "microsoft", "future"][variant];
            json!(["uuid", version, variant, time, special])
        }
        random::Inspected::Ulid(time) => json!(["ulid", time]),
        random::Inspected::Unknown => json!(["unknown"]),
    });
}

#[test]
fn text_is_the_typescripts() {
    check("readability", |a| {
        let c = text::count(s(&a[0]));
        let r = text::readability(&c);
        let bands = ["very-easy", "easy", "fairly-easy", "standard", "fairly-hard", "hard", "very-hard"];
        json!([[c.sentences, c.words, c.syllables, c.letters, c.complex], r, r.map(|r| bands[text::ease_band(r[0])])])
    });
    check("escape", |a| {
        let kinds =
            text::ESCAPES[1..].iter().map(|kind| json!([text::escape(s(&a[0]), kind), text::unescape(s(&a[0]), kind)]));
        json!(kinds.collect::<Vec<_>>())
    });
    check("codec", |a| {
        let input = s(&a[0]);
        let read = |bytes: Option<Vec<u8>>| match bytes {
            Some(bytes) => String::from_utf8(bytes).unwrap_or_else(|_| "invalid-utf8".to_owned()),
            None => "invalid-input".to_owned(),
        };
        json!([
            [text::base64(input.as_bytes(), false), read(text::base64_bytes(input, false))],
            [text::base64(input.as_bytes(), true), read(text::base64_bytes(input, true))],
            [text::escape_html(input), text::entities(input, text::named_entity)],
            [text::hex(input.as_bytes()), read(text::hex_bytes(input))],
        ])
    });
    check("detect", |a| {
        let input = s(&a[0]).trim();
        match detect(input) {
            Some((kind, out)) => json!([kind, out]),
            None => Value::Null,
        }
    });
}

/// `detectEncoding`, without percent-encoding: the page's own is in the browser.
fn detect(input: &str) -> Option<(&'static str, String)> {
    if input.is_empty() {
        return None;
    }
    let decoded = |kind: &str| match kind {
        "html" => Some(text::entities(input, text::named_entity)),
        "hex" => text::hex_bytes(input).and_then(|b| String::from_utf8(b).ok()),
        _ => text::base64_bytes(input, kind == "base64url").and_then(|b| String::from_utf8(b).ok()),
    };
    super::text::candidates(input).into_iter().filter(|k| *k != "url").find_map(|kind| {
        let out = decoded(kind)?;
        (text::looks_like_text(&out) && (kind == "html" || out != input)).then_some((kind, out))
    })
}

#[test]
fn numbers_are_the_typescripts() {
    check("base", |a| {
        let v = match number::parse(s(&a[0]), a[1].as_u64().unwrap() as u32) {
            Ok(v) => v,
            Err(number::Fault::Empty) => return json!(["empty", Value::Null]),
            Err(number::Fault::Digit(c)) => return json!(["bad-digit", c.to_string()]),
        };
        let widths: Vec<Value> = [8, 16, 32, 64]
            .into_iter()
            .map(|w| {
                v.width(w).map_or(Value::Null, |(pattern, signed)| {
                    let bits = format!("{pattern:0w$b}", w = w as usize);
                    let hex = format!("{pattern:0w$x}", w = w as usize / 4);
                    json!([bits, hex, pattern.to_string(), signed.to_string()])
                })
            })
            .collect();
        let all: Vec<String> = [2, 8, 10, 16, 36, 7].into_iter().map(|b| v.format(b)).collect();
        json!([all, number::group(&v.format(10), 3), v.bits(), widths])
    });
    check("units", |a| {
        let category = s(&a[0]);
        let units = number::units(category);
        // Rounded to twelve significant digits there, here by the browser: compared within that.
        let row =
            |from: &str| units.iter().map(|to| number::convert(category, f(&a[1]), from, to.0)).collect::<Vec<_>>();
        json!(units.iter().map(|from| row(from.0)).collect::<Vec<_>>())
    });
    check("unitList", |a| {
        json!(number::units(s(&a[0])).iter().map(|u| json!([u.0, u.1, u.2, u.3])).collect::<Vec<_>>())
    });
}

#[test]
fn versions_are_the_typescripts() {
    check("version", |a| {
        let Some(v) = semver::parse(s(&a[0])) else { return Value::Null };
        let [major, minor, patch] = v.main;
        let bumps: Vec<String> = (0..7).map(|k| v.bump(k).text()).collect();
        json!([v.text(), major, minor, patch, v.pre.join("."), v.build.join("."), bumps])
    });
    check("compare", |a| match (semver::parse(s(&a[0])), semver::parse(s(&a[1]))) {
        (Some(x), Some(y)) => json!(semver::compare(&x, &y) as i8),
        _ => Value::Null,
    });
    let against =
        ["1.4.2", "1.2.0", "2.0.0", "0.2.4", "0.0.3", "1.2.3-beta.3", "1.4.0-rc.1", "2.1.0-beta.1", "0.0.0", "2.3.4"];
    check("satisfies", |a| {
        let range = s(&a[0]).trim();
        let each = against.map(|v| {
            let v = semver::parse(v).unwrap();
            [false, true].map(|pre| semver::range(range, pre).map(|r| r.holds(&v)))
        });
        json!(each)
    });
    check("best", |a| {
        let best = semver::range(s(&a[0]).trim(), false).and_then(|r| r.best(against.into_iter()));
        json!(best.map(|v| v.text()))
    });
}

#[test]
fn status_codes_are_the_typescripts() {
    let cases: Value = serde_json::from_str(include_str!("cases.json")).unwrap();
    assert_eq!(json!(super::status::HTTP_STATUS.to_vec()), cases["status"]);
}

#[test]
fn sums_are_the_typescripts() {
    check("health", |a| {
        let (kg, cm, age) = (f(&a[0]), f(&a[1]), f(&a[2]));
        let (lo, hi) = sums::healthy_range(cm);
        let value = sums::bmi(kg, cm);
        json!([value, sums::bmi_category(value), lo, hi, sums::bmr(true, kg, cm, age), sums::bmr(false, kg, cm, age)])
    });
    check("afford", |a| {
        let r = sums::affordability(std::array::from_fn(|i| f(&a[i])));
        json!([r.max_payment, r.max_loan, r.max_price, r.front])
    });
    check("rentbuy", |a| {
        let r = sums::rent_vs_buy(std::array::from_fn(|i| f(&a[i])), f(&a[9]) as usize);
        let years: Vec<[f64; 2]> = r.years.iter().map(|&(buy, rent)| [buy, rent]).collect();
        json!([years, r.break_even, r.monthly_ownership])
    });
    check("ratio", |a| json!(sums::aspect_ratio(f(&a[0]), f(&a[1])).map(|(w, h)| [w, h])));
    check("pixels", |a| json!(sums::mm_to_pixels(f(&a[0]), f(&a[1]))));
    check("quantity", |a| {
        let Some(n) = sums::parse_quantity(s(&a[0])) else { return Value::Null };
        let mut out = vec![json!(n)];
        out.extend([1.0, 1.5, 3.0, 0.25, 7.0 / 3.0, 12.0].map(|k| json!(sums::format_quantity(n * k))));
        Value::Array(out)
    });
}

#[test]
fn words_are_the_typescripts() {
    check("ciphers", |a| {
        let t = s(&a[0]);
        json!([
            words::to_morse(t),
            words::to_nato(t),
            words::from_morse(t),
            words::caesar(t, 13.0),
            words::caesar(t, -29.0),
            words::atbash(t),
            words::vigenere(t, "Lemon 1", false),
            words::vigenere(t, "Lemon", true),
            words::vigenere(t, "123", false),
        ])
    });
    check("diff", |a| {
        let lines = words::diff_lines(&words::split_lines(s(&a[0])), &words::split_lines(s(&a[1])), b(&a[2]), b(&a[3]));
        let (added, removed, unchanged) = words::summarise(&lines);
        let rows: Vec<Value> = lines
            .iter()
            .map(|l| {
                let op = match l.op {
                    words::Op::Equal => "equal",
                    words::Op::Insert => "insert",
                    words::Op::Delete => "delete",
                };
                json!([op, l.text, l.old, l.new])
            })
            .collect();
        json!([rows, [added, removed, unchanged], words::unified_diff(&lines)])
    });
    check("typing", |a| {
        let r = words::typing_result(s(&a[0]), s(&a[1]), f(&a[2]));
        json!([r.errors, r.wpm, r.raw_wpm, r.accuracy])
    });
    check("base32", |a| match data::base32_decode(s(&a[0])) {
        Some(bytes) => json!([bytes.clone(), data::base32_encode(&bytes)]),
        None => Value::Null,
    });
}

#[test]
fn colours_are_the_typescripts() {
    check("colour", |a| {
        let t = s(&a[0]);
        let Some(c) = colour::parse_any_color(t) else { return Value::Null };
        let shades: Vec<String> = colour::shades(c).into_iter().map(|(_, c)| colour::to_hex(c)).collect();
        let schemes: Vec<Vec<String>> = colour::HARMONIES
            .iter()
            .map(|(kind, _)| colour::harmony(c, kind).into_iter().map(colour::to_hex).collect())
            .collect();
        json!([
            colour::parse_color(t).is_some(),
            colour::to_hex(c),
            colour::rgb_string(c),
            colour::hsl_string(c),
            colour::oklch_string(c),
            shades,
            schemes
        ])
    });
    check("contrast", |a| {
        let (fg, bg) = (colour::parse_color(s(&a[0])).unwrap(), colour::parse_color(s(&a[1])).unwrap());
        let near = colour::suggest_foreground(fg, bg, 4.5).map(colour::to_hex);
        json!([colour::format_ratio(colour::contrast_ratio(fg, bg)), near])
    });
    check("css", |a| {
        let (x, opacity, angle, tl, br) = (f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]), f(&a[4]));
        let layer =
            colour::Shadow { x, y: 8.0, blur: 24.0, spread: -2.0, color: "#000000".into(), opacity, inset: x < 0.0 };
        let stops = [("#ff5c7a".to_owned(), 100.0), ("#2563eb".to_owned(), 0.0), ("#ffffff".to_owned(), 33.33)];
        let gradients = ["linear", "radial", "conic"].map(|k| colour::gradient(k, angle, &stops));
        let radii = [
            colour::border_radius([tl, tl, br, br], "px"),
            colour::border_radius([tl, br, tl, br], "%"),
            colour::border_radius([tl, br, 0.0, br], "px"),
            colour::border_radius([1.0, 2.0, tl, br], "px"),
        ];
        let fluid =
            [colour::fluid_clamp([tl, br, 320.0, 1280.0, 16.0]), colour::fluid_clamp([tl, br, 320.0, 320.0, 16.0])];
        let shadow = colour::box_shadow(&[layer]);
        json!([shadow, gradients, radii, fluid])
    });
    check("flex", |a| json!(colour::flex_css(s(&a[0]), s(&a[1]), s(&a[2]), s(&a[3]), f(&a[4]))));
}
