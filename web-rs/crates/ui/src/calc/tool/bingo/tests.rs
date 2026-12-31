use super::*;

fn words(n: usize) -> String {
    (1..=n).map(|i| format!("word {i}")).collect::<Vec<_>>().join("\n")
}

fn setup() -> Setup {
    Setup { text: words(40), seed: "abc".into(), ..Setup::default() }
}

fn values(card: &Card) -> Vec<&str> {
    card.cells.iter().filter_map(|c| if let Cell::Item { value } = c { Some(value.as_str()) } else { None }).collect()
}

fn seeded(seed: u32) -> impl FnMut() -> u32 {
    let mut state = seed.max(1);
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    }
}

/// What the TypeScript dealt: a set made before this page must deal the same cards.
#[test]
fn deals_what_react_dealt() {
    let all: Value = serde_json::from_str(include_str!("dealt.json")).unwrap();
    for case in all["cases"].as_array().unwrap() {
        let mut given = serde_json::to_value(Setup::default()).unwrap();
        for (name, value) in case["setup"].as_object().unwrap() {
            given[name] = value.clone();
        }
        let setup = parse_setup(&given);
        assert_eq!(deal_key(&setup), case["key"].as_str().unwrap());
        let cards: Vec<String> = deal_cards(&setup)
            .iter()
            .map(|card| {
                let cells = card.cells.iter().map(|c| match c {
                    Cell::Item { value } => value.as_str(),
                    Cell::Free => "*",
                    Cell::Blank => "",
                });
                cells.collect::<Vec<_>>().join("|")
            })
            .collect();
        assert_eq!(serde_json::to_value(cards).unwrap(), case["cards"], "{}", case["setup"]);
    }
    for fit in all["fits"].as_array().unwrap() {
        let text = fit["text"].as_str().unwrap();
        let expected: Fitted = serde_json::from_value(fit.clone()).unwrap();
        assert_eq!(fit_text(text, 0.23, 1.0, &estimate_width), expected, "{text}");
    }
}

#[test]
fn reads_one_square_a_line() {
    assert_eq!(parse_items(" Cat \n\ncat\r\nDog, big\n"), ["Cat", "Dog, big"]);
    assert_eq!(parse_items("a, b; c,,a"), ["a", "b", "c"]);
    assert_eq!(parse_items("just one"), ["just one"]);
    assert_eq!(parse_items(&words(MAX_ITEMS + 20)).len(), MAX_ITEMS);
}

#[test]
fn word_cards_need_a_full_card() {
    assert_eq!(items_needed(&setup()), 24);
    assert_eq!(items_needed(&Setup { free: false, ..setup() }), 25);
    assert_eq!(items_needed(&Setup { size: 4, ..setup() }), 16);
    assert_eq!(items_needed(&Setup { size: 3, ..setup() }), 8);
    assert!(deal_cards(&Setup { text: words(23), ..setup() }).is_empty());
    assert_eq!(deal_cards(&Setup { text: words(24), ..setup() }).len(), 10);
    for size in [3, 4, 5] {
        let cards = deal_cards(&Setup { size, cards: 200, ..setup() });
        assert_eq!(cards.len(), 200);
        for card in &cards {
            assert_eq!(card.cells.len(), usize::from(size * size));
            assert_eq!(values(card).iter().collect::<HashSet<_>>().len(), values(card).len());
            assert_eq!(card.cells[usize::from(size * size / 2)] == Cell::Free, size != 4);
        }
        assert_eq!(cards.iter().map(|c| &c.cells).collect::<HashSet<_>>().len(), 200);
    }
    let mut counts = BTreeMap::<&str, i32>::new();
    let cards = deal_cards(&Setup { cards: 200, ..setup() });
    for card in &cards {
        for value in values(card) {
            *counts.entry(value).or_default() += 1;
        }
    }
    assert_eq!(counts.len(), 40);
    assert!(counts.values().all(|n| (n - 120).abs() < 35));
    assert_eq!(deal_cards(&Setup { cards: 5, ..setup() }), deal_cards(&Setup { cards: 50, ..setup() })[..5]);
}

#[test]
fn number_cards() {
    for card in deal_cards(&Setup { kind: Kind::Balls75, cards: 100, ..setup() }) {
        assert_eq!(values(&card).iter().collect::<HashSet<_>>().len(), 24);
        for (i, cell) in card.cells.iter().enumerate() {
            match cell {
                Cell::Item { value } => assert_eq!((value.parse::<usize>().unwrap() - 1) / 15, i % 5),
                _ => assert_eq!(i, 12),
            }
        }
    }
    for card in deal_cards(&Setup { kind: Kind::Balls90, cards: 200, ..setup() }) {
        assert_eq!((card.rows, card.cols, values(&card).len()), (3, 9, 15));
        for row in card.cells.chunks(9) {
            assert_eq!(row.iter().filter(|c| **c != Cell::Blank).count(), 5);
        }
        for c in 0..9 {
            let column: Vec<usize> = (0..3)
                .filter_map(
                    |r| if let Cell::Item { value } = &card.cells[r * 9 + c] { value.parse().ok() } else { None },
                )
                .collect();
            assert!(!column.is_empty() && column.is_sorted());
            assert!(column.iter().all(|n| (n / 10).min(8) == c));
        }
    }
    let balls = Setup { kind: Kind::Balls75, ..Setup::default() };
    assert_eq!(call_pool(&balls).len(), 75);
    assert_eq!(call_pool(&Setup { kind: Kind::Balls90, ..balls.clone() }).last().unwrap(), "90");
    let letters: String = ["1", "15", "16", "45", "61", "75"].iter().map(|n| call_letter(Kind::Balls75, n)).collect();
    assert_eq!(letters, "BBINOO");
    assert_eq!(call_letter(Kind::Balls90, "5"), "");
}

#[test]
fn the_key_changes_only_with_the_cards() {
    let key = deal_key(&setup());
    let looks = Setup {
        title: "x".into(),
        cards: 99,
        accent: "#000000".into(),
        goal: Goal::Full,
        free_text: "y".into(),
        ..setup()
    };
    assert_eq!(deal_key(&looks), key);
    assert_eq!(deal_key(&Setup { text: format!("{}\n\n", words(40)), ..setup() }), key);
    assert_ne!(deal_key(&Setup { size: 4, ..setup() }), key);
    assert_ne!(deal_key(&Setup { seed: "zzz".into(), ..setup() }), key);
}

#[test]
fn winning() {
    let card = deal_cards(&setup()).remove(0);
    let ticket = deal_cards(&Setup { kind: Kind::Balls90, ..setup() }).remove(0);
    assert_eq!(card_lines(&card).len(), 12);
    assert_eq!(card_lines(&ticket).iter().map(Vec::len).collect::<Vec<_>>(), [5, 5, 5]);
    let with = |card: &Card, goal, cells: &[usize]| progress(card, goal, |i, _| cells.contains(&i));
    assert_eq!(with(&card, Goal::Line, &[]).0, 4);
    assert_eq!(with(&card, Goal::Line, &[10, 11, 13]).0, 1);
    assert_eq!(with(&card, Goal::Line, &[10, 11, 13, 14]), (0, vec![10, 11, 12, 13, 14]));
    assert_eq!(with(&card, Goal::Line, &[0, 6, 18, 24]).1, [0, 6, 12, 18, 24]);
    assert!(with(&card, Goal::Line, &[0, 1, 2, 3, 5, 9]).0 > 0);
    assert_eq!(with(&card, Goal::TwoLines, &[0, 1, 2, 3, 4]).0, 3);
    assert_eq!(with(&card, Goal::TwoLines, &[0, 1, 2, 3, 4, 7, 17, 22]).0, 0);
    assert_eq!(with(&card, Goal::Corners, &[0, 4, 20]).0, 1);
    assert_eq!(with(&card, Goal::Corners, &[0, 4, 20, 24]).1, [0, 4, 20, 24]);
    assert_eq!(progress(&card, Goal::Full, |_, _| true).0, 0);
    assert_eq!(with(&ticket, Goal::Full, &[]).0, 15);
    assert_eq!(progress(&ticket, Goal::Full, |_, _| true).1.len(), 15);
    assert_eq!(goal_of(Kind::Balls90, Goal::Corners), Goal::Line);
    assert_eq!(goal_of(Kind::Words, Goal::Corners), Goal::Corners);
}

#[test]
fn calls_everything_once() {
    let pool = call_pool(&Setup { kind: Kind::Balls75, ..Setup::default() });
    let mut called = Vec::new();
    let mut source = seeded(3);
    while let Some(next) = draw_call(&pool, &called, &mut source) {
        called.push(next);
    }
    assert_eq!(called.len(), 75);
    assert_eq!(called.iter().collect::<HashSet<_>>().len(), 75);
    assert_eq!(new_seed(&mut source).len(), 8);
}

#[test]
fn headers_and_fitting() {
    assert_eq!(header_letters("BINGO", 5).unwrap(), ['B', 'I', 'N', 'G', 'O']);
    assert!(header_letters("BINGO", 4).is_none() && header_letters("A BCD", 5).is_none());
    assert!(!has_free(&Setup { size: 4, ..Setup::default() }));
    assert_eq!(fit_text("7", 0.44, 1.0, &estimate_width).size, 0.44);
    for text in ["Honorificabilitudinitatibus", &"a".repeat(60), "長い日本語のマス目のテキスト"] {
        let fit = fit_text(text, 0.23, 1.0, &estimate_width);
        assert!(fit.lines.iter().all(|l| estimate_width(l) * fit.size <= 0.88 + 1e-9));
        assert!(fit.lines.len() as f64 * fit.size * 1.15 <= 0.9);
    }
    let long = "many words here ".repeat(40);
    assert!(fit_text(&long, 0.23, 1.0, &estimate_width).lines.last().unwrap().ends_with('…'));
    assert_eq!(ink_on("#000000"), PAPER);
    assert_eq!(ink_on("#ffff00"), INK);
}

#[test]
fn every_field_from_outside_is_checked() {
    assert_eq!(parse_setup(&Value::Null), Setup::default());
    let bad = json!({ "kind": "x", "size": 9, "cards": 1e9, "accent": "red;}", "seed": "../", "goal": 1, "title": "T".repeat(500) });
    let expected = Setup { cards: MAX_CARDS, title: "T".repeat(TITLE_MAX), ..Setup::default() };
    assert_eq!(parse_setup(&bad), expected);
    let play = parse_play(&json!({ "key": "k", "called": ["1", 2], "marks": { "0": [1, 99, "a"], "x": [1] } }));
    assert_eq!(play, Play { key: "k".into(), called: vec!["1".into()], marks: [(0, vec![1])].into() });
}

#[test]
fn a_saved_set_keeps_what_its_kind_uses() {
    let typed = Setup {
        title: "Trip".into(),
        text: "Cow\ncow\n\nTrain".into(),
        free_text: "Hi".into(),
        seed: "abcd2345".into(),
        ..Setup::default()
    };
    assert_eq!(saved(&typed), Setup { text: "Cow\nTrain".into(), ..typed.clone() });
    let four = saved(&Setup { size: 4, ..typed.clone() });
    assert_eq!((four.size, four.free_text.as_str()), (4, ""));
    let ticket = saved(&Setup { kind: Kind::Balls90, ..typed });
    assert_eq!((ticket.text.as_str(), ticket.free_text.as_str(), ticket.size), ("", "", 5));
    assert!(same(&ticket, &saved(&ticket)));
}

#[test]
fn addresses() {
    assert_eq!(path("k3m9x2wqpa", None), "/tools/bingo/k3m9x2wqpa");
    assert_eq!(path("k3m9x2wqpa", Some(6)), "/tools/bingo/k3m9x2wqpa?card=7");
    let link = |id: &str, packed, card| Some(Link { id: id.into(), packed, card });
    assert_eq!(read_hash("#k3m9x2wqpa-7"), link("k3m9x2wqpa", false, Some(6)));
    assert_eq!(read_hash("#k3m9x2wqpa"), link("k3m9x2wqpa", false, None));
    assert_eq!(read_hash("#section"), None);
    assert_eq!(read_hash("#set=abc&card=3"), link("abc", true, Some(2)));
}
