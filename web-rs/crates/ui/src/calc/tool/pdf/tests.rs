use super::*;

const SIZE: Size = Size { width: 400.0, height: 300.0, turn: 0 };

fn text(id: &str, x: f64, words: &str) -> Text {
    let line = TextLine { text: words.into(), x, y: 50.0, size: 10.0, stretch: 1.0, ..TextLine::default() };
    item_of_line(&line, 0, id.into(), false)
}

/// Five points a letter.
fn width(t: &Text) -> f64 {
    t.text.chars().count() as f64 * 5.0
}

fn erase(x: f64, y: f64, w: f64, h: f64) -> Item {
    Item::Erase(Erase { id: "e".into(), x, y, width: w, height: h, angle: 0.0, black: false, paper: "#fff".into() })
}

fn close(a: Point, b: Point) {
    assert!((a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9, "{a:?} {b:?}");
}

#[test]
fn a_turned_page_takes_a_place_on_the_screen_back_to_the_page() {
    assert_eq!(from_shown(pt(10.0, 20.0), 0, SIZE), pt(10.0, 20.0));
    assert_eq!(from_shown(pt(0.0, 0.0), 90, SIZE), pt(0.0, 300.0));
    assert_eq!(from_shown(pt(0.0, 0.0), 180, SIZE), pt(400.0, 300.0));
    assert_eq!(from_shown(pt(0.0, 0.0), 270, SIZE), pt(400.0, 0.0));
}

#[test]
fn a_box_is_found_and_resized_by_its_corner() {
    let item = erase(10.0, 10.0, 40.0, 20.0);
    let corners = outline_of(&item, &width);
    assert_eq!(corners[2], pt(50.0, 30.0));
    assert_eq!(distance_to(pt(20.0, 20.0), &corners), 0.0);
    assert_eq!(distance_to(pt(20.0, 35.0), &corners), 5.0);
    let Item::Erase(e) = resized(&item, pt(110.0, 60.0), &width) else { panic!() };
    assert_eq!((e.x, e.y, e.width, e.height), (10.0, 10.0, 100.0, 50.0));
    assert_eq!(nearest(pt(52.0, 20.0), [corners.as_slice()], 3.0), Some(0));
    assert_eq!(nearest(pt(60.0, 20.0), [corners.as_slice()], 3.0), None);
}

#[test]
fn text_grows_with_its_corner_and_keeps_its_top_left() {
    let item = Item::Text(text("a", 10.0, "abcd"));
    let before = outline_of(&item, &width);
    let far = pt(
        before[0].x + 2.0 * (before[2].x - before[0].x),
        before[0].y + 2.0 * (before[2].y - before[0].y),
    );
    let out = resized(&item, far, &width);
    let Item::Text(t) = &out else { panic!() };
    assert_eq!(t.size, 20.0);
    close(outline_of(&out, &width)[0], before[0]);
}

#[test]
fn a_run_of_changes_is_one_step_to_undo() {
    let mut h = History::begin(Edits { pages: vec![Page::new("p".into(), "s".into(), 0)], ..Edits::default() });
    assert!(!h.can_undo());
    for n in ["a", "ab", "abc"] {
        h.change(Some("text:a"), |e| e.page_mut("p").unwrap().put(Item::Text(text("a", 0.0, n))));
    }
    assert!(!h.change(None, |_| {}));
    h.undo();
    assert!(h.now.pages[0].items.is_empty() && h.can_redo() && !h.can_undo());
    h.redo();
    assert_eq!(h.now.pages[0].items[0].text().unwrap().text, "abc");
}

#[test]
fn longer_text_moves_what_follows_and_a_line_is_removed_by_standing_in() {
    let mut head = text("a", 0.0, "ab");
    head.tail = Some(vec!["b".into()]);
    let mut page = Page::new("p".into(), "s".into(), 0);
    page.items = vec![Item::Text(head.clone()), Item::Text(text("b", 20.0, "c"))];
    let mut edits = Edits { pages: vec![page], ..Edits::default() };
    put_item(&mut edits, "p", Item::Text(Text { text: "abcd".into(), ..head }), &width);
    assert_eq!(edits.pages[0].items[1].text().unwrap().x, 30.0);
    remove_item(&mut edits, "p", "a");
    assert_eq!(edits.pages[0].items[0].text().unwrap().text, "");
    edits.pages[0].items.push(erase(0.0, 0.0, 1.0, 1.0));
    remove_item(&mut edits, "p", "e");
    assert_eq!(edits.pages[0].items.len(), 2);
}

#[test]
fn pages_move_and_turn() {
    let mut edits = Edits {
        pages: ["a", "b", "c"].map(|id| Page::new(id.into(), "s".into(), 0)).to_vec(),
        ..Edits::default()
    };
    edits.move_page("c", -4);
    assert_eq!(edits.pages.iter().map(|p| p.id.as_str()).collect::<String>(), "cab");
    edits.move_page("c", 99);
    assert_eq!(edits.pages.iter().map(|p| p.id.as_str()).collect::<String>(), "abc");
    assert_eq!((turned(0, -90), turned(270, 90)), (270, 0));
}

#[test]
fn a_line_and_what_follows_it_are_taken_together() {
    let line = |next| TextLine { next, size: 10.0, width: 20.0, ..TextLine::default() };
    let lines = [line(Some(1)), line(Some(2)), line(None)];
    let mut page = Page::new("p".into(), "s".into(), 0);
    assert_eq!(chain(&lines, 0, &page), [0, 1, 2]);
    page.put(Item::Text(item_of_line(&lines[1], 1, "x".into(), true)));
    assert_eq!(chain(&lines, 0, &page), [0, 2]);
}

#[test]
fn words_taken_off_a_page_are_not_searchable() {
    let read = |x| ReadBox { text: "w".into(), x, y: 100.0, width: 50.0, height: 12.0, angle: 0.0 };
    let left = words_left(&[read(40.0), read(300.0)], &[erase(20.0, 90.0, 40.0, 20.0)]);
    assert_eq!(left, [read(300.0)]);
}

#[test]
fn the_saved_file_is_named_after_the_one_opened() {
    assert_eq!(edited_name("Report.v2.pdf"), "Report.v2-edited.pdf");
    assert_eq!(edited_name(" a:b?/c "), "abc -edited.pdf");
    assert_eq!(safe_file_name("...", "edited"), "edited");
    assert!(is_rtl("مرحبا 12") && !is_rtl("hello مر"));
}

#[test]
fn an_item_is_written_as_the_engine_reads_it() {
    let json = serde_json::to_value(Item::Text(text("a", 1.0, "x"))).unwrap();
    assert_eq!(json["kind"], "text");
    assert!(json["wordGap"].is_null() && json["own"].is_null() && json.get("tail").is_none());
    let back: Item = serde_json::from_value(json).unwrap();
    assert_eq!(back.id(), "a");
}

#[test]
fn what_is_put_on_a_turned_page_is_level_and_within_it() {
    let (at, angle) = place((200.0, 100.0), 240.0, pt(0.5, 0.5), 0, SIZE);
    assert_eq!((at.width, at.height, at.x, angle), (240.0, 120.0, 80.0, 0.0));
    let (strokes, width) = placed_strokes(&[vec![pt(0.0, 0.0), pt(10.0, 10.0)]], 2.5, at, 0.0);
    assert_eq!(width, 60.0);
    close(strokes[0][0], pt(80.0, 30.0));
}
