//! The cases of `lib/toolbox/__tests__/metadata-session.test.ts` and `metadata-batch.test.ts`, but for the ZIP's
//! (`bundle.ts` stays TypeScript, with its test), and what the port added.

use std::cmp::Ordering;
use std::collections::HashSet;

use super::batch::*;
use super::fields::*;
use super::patterns;
use super::save::*;
use super::session::*;

/// Numbers by their value, the rest by lower case, as `Intl.Collator` with `numeric` does for these.
fn collate(a: &str, b: &str) -> Ordering {
    let key = |s: &str| {
        let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        (s[..digits].parse::<u64>().ok(), s[digits..].to_lowercase())
    };
    key(a).cmp(&key(b))
}

fn fields(list: &[(&str, &str)]) -> Fields {
    list.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

fn pic(n: u32, kind: u8) -> Picture {
    Picture { data: n, kind, mime: "image/jpeg".into(), ..Picture::default() }
}

fn format(id: &str, family: Family) -> Format {
    let (main, more) = family_fields(family, |_| true);
    Format {
        id: id.into(),
        fields: main
            .iter()
            .chain(&more)
            .map(|f| (*f).to_owned())
            .filter(|f| family != Family::Audio || f != "gps")
            .collect(),
        pictures: if matches!(family, Family::Audio | Family::Video) { "types".into() } else { "none".into() },
        custom: true,
        strip: true,
        required: Vec::new(),
    }
}

struct Given {
    fields: &'static [(&'static str, &'static str)],
    family: Family,
    name: &'static str,
    folder: &'static str,
    pictures: Vec<Picture>,
}

fn given(fields: &'static [(&'static str, &'static str)]) -> Given {
    Given { fields, family: Family::Audio, name: "", folder: "", pictures: Vec::new() }
}

/// Files made from their fields, already added. Ids count from 0.
fn setup(list: Vec<Given>) -> (Files, Doc) {
    let mut files = Files::new();
    let mut ids = Vec::new();
    for (i, g) in list.into_iter().enumerate() {
        let id = i as u32;
        let name = if g.name.is_empty() { format!("{i}.mp3") } else { g.name.to_owned() };
        files.insert(
            id,
            Loaded {
                id,
                name,
                folder: g.folder.into(),
                size: 1,
                format: format("mp3", g.family),
                family: g.family,
                info: Info::default(),
                tags: Tags { fields: fields(g.fields), pictures: g.pictures, custom: Vec::new() },
                preview: None,
                from: None,
                in_place: false,
                target: 0,
            },
        );
        ids.push(id);
    }
    let doc = add_files(&Doc::default(), &files, &ids, &collate);
    (files, doc)
}

fn numbers(doc: &Doc) -> Vec<String> {
    doc.groups[0].files.iter().map(|&id| format!("{id} {} {}", doc.value(id, "disc"), doc.value(id, "track"))).collect()
}

fn grouped(doc: &Doc) -> Vec<Vec<u32>> {
    doc.groups.iter().map(|g| g.files.clone()).collect()
}

#[test]
fn tracks_of_an_album_go_together_in_order_and_other_kinds_apart() {
    let kind = |family, name| Given { family, name, ..given(&[]) };
    let (_, doc) = setup(vec![
        given(&[("album", "One"), ("track", "2")]),
        given(&[("album", "one "), ("track", "1")]),
        given(&[("album", "Two"), ("track", "1")]),
        kind(Family::Image, "a.jpg"),
        kind(Family::Book, "b.epub"),
        given(&[]),
    ]);
    assert_eq!(grouped(&doc), [vec![1, 0], vec![2], vec![3], vec![4], vec![5]]);
}

#[test]
fn disc_folders_are_one_album_numbered_only_when_asked() {
    let at = |folder, track| Given { folder, ..given(track) };
    let (files, doc) = setup(vec![
        at("Live/CD2", &[("album", "Live"), ("track", "1")]),
        at("Live/CD1", &[("album", "Live"), ("track", "2")]),
        at("Live/CD1", &[("album", "Live"), ("track", "1")]),
    ]);
    assert_eq!(grouped(&doc), [vec![2, 1, 0]]);
    assert_eq!(edit_of(&files[&0], &doc.drafts[&0]), None);
    let g = &doc.groups[0];
    let on = set_numbering(&doc, &files, g.id, Some(suggest_numbering(&doc, g)));
    assert_eq!(numbers(&on), ["2 1 1", "1 1 2", "0 2 1"]);
    assert_eq!(disc_of("A/Disc 02 (Live)"), Some("2"));
    assert_eq!((disc_of("CD"), disc_of("Discovery 2"), album_folder("A/disc_1")), (None, None, "A"));
}

#[test]
fn files_split_off_and_merge_back_as_one_album() {
    let (files, doc) = setup(vec![
        given(&[("album", "One"), ("albumArtist", "A")]),
        given(&[("album", "One"), ("albumArtist", "A")]),
        given(&[("album", "Two")]),
    ]);
    let split = split_off(&doc, &files, 0, &HashSet::from([1]), 100);
    assert_eq!(grouped(&split), [vec![0], vec![1], vec![2]]);
    let merged = merge_into(&split, &files, 2, 0);
    assert_eq!(grouped(&merged), [vec![0, 2], vec![1]]);
    assert_eq!((merged.value(2, "album"), merged.value(2, "albumArtist")), ("One", "A"));
}

#[test]
fn a_field_is_set_on_all_and_differences_are_told() {
    let (files, doc) =
        setup(vec![given(&[("album", "A"), ("genre", "Rock")]), given(&[("album", "A"), ("genre", "Pop")])]);
    let ids = doc.groups[0].files.clone();
    assert_eq!(shared_value(&doc, &files, &ids, "genre"), None);
    let next = set_fields(&doc, &files, &ids, &fields(&[("genre", "Jazz"), ("gps", "1, 2")]));
    assert_eq!(shared_value(&next, &files, &ids, "genre").as_deref(), Some("Jazz"));
    assert_eq!(next.value(0, "gps"), "");
    assert_eq!(edit_of(&files[&0], &next.drafts[&0]).map(|e| e.fields), Some(fields(&[("genre", "Jazz")])));
}

#[test]
fn a_file_put_back_as_it_was_is_not_written() {
    let (files, doc) = setup(vec![given(&[("title", "A")])]);
    let there = set_fields(&doc, &files, &[0], &one_field("title", "B"));
    assert!(is_changed(&files[&0], &there.drafts[&0]));
    let back = set_fields(&there, &files, &[0], &one_field("title", "A"));
    assert!(!is_changed(&files[&0], &back.drafts[&0]));
}

#[test]
fn one_cover_goes_on_every_track_and_other_pictures_stay() {
    let back = pic(9, 4);
    let first = Given { pictures: vec![pic(1, 3), back.clone()], ..given(&[("album", "A")]) };
    let (files, doc) = setup(vec![first, given(&[("album", "A")])]);
    let ids = doc.groups[0].files.clone();
    assert_eq!(shared_covers(&doc, &ids).1, 1);
    let next = set_cover(&doc, &files, &ids, Some(&pic(2, 0)));
    assert_eq!(next.drafts[&0].tags.pictures, [pic(2, 3), back.clone()]);
    assert_eq!(shared_covers(&next, &ids), (vec![pic(2, 3)], 0));
    assert_eq!(set_cover(&next, &files, &ids, None).drafts[&0].tags.pictures, [back]);
}

#[test]
fn everything_is_removed_then_only_what_is_typed_after_is_written() {
    let one = Given { pictures: vec![pic(1, 3)], ..given(&[("title", "A"), ("artist", "B")]) };
    let (files, doc) = setup(vec![one]);
    let next = set_fields(&strip_files(&doc, &files, &[0]), &files, &[0], &one_field("title", "New"));
    let edit = edit_of(&files[&0], &next.drafts[&0]);
    let wanted =
        Edit { fields: fields(&[("title", "New")]), pictures: Some(Vec::new()), custom: Some(Vec::new()), strip: true };
    assert_eq!(edit, Some(wanted));
}

#[test]
fn a_file_saved_over_is_unchanged_and_later_edits_stay() {
    let (mut files, doc) = setup(vec![given(&[("title", "A")]), given(&[("title", "B")])]);
    let saved = strip_files(&set_fields(&doc, &files, &[0], &one_field("date", "2020")), &files, &[1]);
    let later = set_fields(&saved, &files, &[1], &one_field("title", "Late"));
    files.get_mut(&0).unwrap().tags.fields = fields(&[("title", "A"), ("date", "2020-01-01")]);
    files.get_mut(&1).unwrap().tags.fields = Fields::new();
    let next = settle(&later, &files, &[0, 1], &saved);
    assert!(!is_changed(&files[&0], &next.drafts[&0]));
    assert_eq!(edit_of(&files[&1], &next.drafts[&1]).map(|e| e.fields), Some(fields(&[("title", "Late")])));
}

fn album(discs: &[u32]) -> (Files, Doc) {
    let (mut files, _) = setup(discs.iter().map(|_| given(&[("album", "A")])).collect());
    for (i, d) in discs.iter().enumerate() {
        let f = &mut files.get_mut(&(i as u32)).unwrap().tags.fields;
        f.insert("disc".into(), d.to_string());
        f.insert("track".into(), (i + 1).to_string());
    }
    let ids: Vec<u32> = (0..discs.len() as u32).collect();
    let doc = add_files(&Doc::default(), &files, &ids, &collate);
    (files, doc)
}

#[test]
fn numbers_are_left_alone_until_they_follow_the_order() {
    let (files, doc) = album(&[1, 1, 1]);
    let moved = move_file(&doc, &files, 0, 2, 0);
    assert_eq!(numbers(&moved), ["2 1 3", "0 1 1", "1 1 2"]);
    let on = set_numbering(&moved, &files, 0, Some(DEFAULT_NUMBERING));
    assert_eq!(numbers(&on), ["2 1 1", "0 1 2", "1 1 3"]);
}

#[test]
fn a_track_dragged_past_a_disc_is_on_that_disc() {
    let (files, doc) = album(&[1, 1, 2, 2]);
    let on = set_numbering(&doc, &files, 0, Some(DEFAULT_NUMBERING));
    assert_eq!(numbers(&move_file(&on, &files, 0, 1, 2)), ["0 1 1", "2 2 1", "1 2 2", "3 2 3"]);
    assert_eq!(numbers(&move_file(&on, &files, 0, 2, 1)), ["0 1 1", "2 1 2", "1 1 3", "3 2 1"]);
}

#[test]
fn part_of_an_album_is_seen() {
    let (files, doc) = setup(vec![
        given(&[("album", "A"), ("track", "5"), ("trackTotal", "12")]),
        given(&[("album", "A"), ("track", "6"), ("trackTotal", "12")]),
        given(&[("album", "A"), ("track", "7"), ("trackTotal", "12")]),
    ]);
    drop(files);
    assert_eq!(suggest_numbering(&doc, &doc.groups[0]), Numbering { start: 5, restart: true, totals: false });
    let (_, none) = setup(vec![given(&[("album", "A")]), given(&[("album", "A")])]);
    assert_eq!(suggest_numbering(&none, &none.groups[0]), DEFAULT_NUMBERING);
}

#[test]
fn a_disc_starts_partway_and_joins_back_and_a_gap_closes() {
    let (files, doc) = album(&[1, 1, 1]);
    let on = set_numbering(&doc, &files, 0, Some(DEFAULT_NUMBERING));
    let two = start_disc(&on, &files, &on.groups[0], 1);
    assert_eq!(numbers(&two), ["0 1 1", "1 2 1", "2 2 2"]);
    assert_eq!((two.value(0, "trackTotal"), two.value(0, "discTotal")), ("1", "2"));
    assert_eq!(numbers(&join_disc(&two, &files, &two.groups[0], 1)), ["0 1 1", "1 1 2", "2 1 3"]);
    assert_eq!(numbers(&remove_files(&on, &files, &HashSet::from([1]))), ["0 1 1", "2 1 2"]);
    assert_eq!(remove_files(&on, &files, &HashSet::from([0, 1, 2])), Doc::default());
}

#[test]
fn undo_keeps_files_added_after_and_takes_a_word_back_at_once() {
    let (files, doc) = setup(vec![given(&[("album", "A")]), given(&[("album", "B")])]);
    let early = remove_files(&doc, &files, &HashSet::from([1]));
    let edited = set_fields(&early, &files, &[0], &one_field("title", "T"));
    let a = add_files(&early, &files, &[1], &collate);
    let b = add_files(&edited, &files, &[1], &collate);
    assert_eq!(a.groups, b.groups);
    assert_eq!(grouped(&a), [vec![0], vec![1]]);

    let (files, doc) = setup(vec![given(&[])]);
    let mut h = History::default();
    h.doc = doc.clone();
    for (i, title) in ["A", "AB", "ABC"].into_iter().enumerate() {
        let next = set_fields(&h.doc, &files, &[0], &one_field("title", title));
        h.record(next, Some("title".into()), i as f64 * 100.0);
    }
    let next = set_fields(&h.doc, &files, &[0], &one_field("artist", "Z"));
    h.record(next, Some("artist".into()), 400.0);
    let last = h.doc.clone();
    h.undo();
    assert_eq!(h.doc.drafts[&0].tags.fields, fields(&[("title", "ABC")]));
    h.undo();
    assert_eq!(h.doc, doc);
    h.redo();
    h.redo();
    assert_eq!(h.doc, last);
    h.record(last, Some("x".into()), 0.0);
    assert_eq!(h.past.len(), 2);
}

fn discs(list: &[u32]) -> Vec<Fields> {
    list.iter().map(|d| fields(&[("disc", &d.to_string())])).collect()
}

fn numbered(list: &[Fields], o: Numbering, keys: &[&str]) -> Vec<Vec<String>> {
    let list: Vec<&Fields> = list.iter().collect();
    let out = number_list(&list, layout(Family::Audio), o);
    out.iter().map(|f| keys.iter().map(|k| f.get(*k).cloned().unwrap_or_else(|| "-".into())).collect()).collect()
}

#[test]
fn an_album_is_numbered() {
    let none = vec![Fields::new(); 3];
    let got = numbered(&none, DEFAULT_NUMBERING, &["track", "trackTotal", "disc", "discTotal"]);
    assert_eq!(got, [["1", "3", "-", "-"], ["2", "3", "-", "-"], ["3", "3", "-", "-"]]);
    let got = numbered(&discs(&[1, 1, 2]), DEFAULT_NUMBERING, &["track", "trackTotal", "disc", "discTotal"]);
    assert_eq!(got, [["1", "2", "1", "2"], ["2", "2", "1", "2"], ["1", "1", "2", "2"]]);
    let on = Numbering { start: 5, restart: false, totals: false };
    let got = numbered(&discs(&[1, 1, 2]), on, &["track", "trackTotal", "discTotal"]);
    assert_eq!(got, [["5", "", ""], ["6", "", ""], ["7", "", ""]]);
    assert_eq!(start_part(&[1, 1, 1, 2], 2), [1, 1, 2, 3]);
    assert_eq!(join_part(&[1, 1, 2, 3], 2), [1, 1, 1, 2]);
}

#[test]
fn files_sort_by_number_disc_first_and_by_name_as_people_count() {
    let item = |name, track, disc| Item { name, fields: fields(&[("track", track), ("disc", disc)]) };
    let list = [item("10.mp3", "2", "2"), item("2.mp3", "10", "1"), item("1.mp3", "9", "1")];
    for by in [SortBy::Number, SortBy::Name] {
        let mut sorted: Vec<&Item> = list.iter().collect();
        sorted.sort_by(|a, b| compare_files(a, b, by, layout(Family::Audio), &collate));
        assert_eq!(sorted.iter().map(|i| i.name).collect::<Vec<_>>(), ["1.mp3", "2.mp3", "10.mp3"]);
    }
}

#[test]
fn titles_come_from_a_pasted_list() {
    assert_eq!(
        parse_titles("1. Intro 0:45\n2. 99 Problems 3:54\n\n3. Outro (1:02)"),
        ["Intro", "99 Problems", "Outro"]
    );
    assert_eq!(parse_titles("99 Problems\nIntro"), ["99 Problems", "Intro"]);
}

#[test]
fn text_tools() {
    assert_eq!(change_case("THE END OF THE LINE", Case::Title), "The End of the Line");
    assert_eq!(change_case("élan VITAL", Case::Sentence), "Élan vital");
    assert_eq!(replace_text("Song (Live) [live]", "live", "$&", false), "Song ($&) [$&]");
    assert_eq!(replace_text("Song (Live)", "live", "x", true), "Song (Live)");
    assert_eq!(tidy_text("  My__song "), "My song");
    assert_eq!(tidy_text(" a   b "), "a b");
}

#[test]
fn tags_are_read_from_names() {
    let got = patterns::from_name("01 - Artist - Song.mp3", "{track} - {artist} - {title}");
    assert_eq!(got, Some(fields(&[("track", "1"), ("artist", "Artist"), ("title", "Song")])));
    assert_eq!(patterns::from_name("no_number_here.mp3", "{track} {title}"), None);
    assert_eq!(patterns::parse("{nonsense}"), None);
    assert_eq!(patterns::parse("a}b"), None);
    assert_eq!(patterns::guess(&["01 One.mp3", "02 Two.mp3"], |_| true), "{track} {title}");
    assert_eq!(patterns::guess(&["Show S01E02 Pilot.mp4"], |_| true), "{show} S{season}E{episode} {title}");
}

#[test]
fn names_are_made_from_tags() {
    let f = fields(&[("track", "3"), ("title", "A/B: C?"), ("album", "Al"), ("albumArtist", "Me")]);
    let got = patterns::to_name("x.flac", "{albumArtist}/{album}/{track} {title}", &f);
    assert_eq!(got.as_deref(), Some("Me/Al/03 A-B_ C_.flac"));
    let song = fields(&[("title", "Song")]);
    assert_eq!(patterns::to_name("x.mp3", "{track} - {title}", &song).as_deref(), Some("Song.mp3"));
    assert_eq!(patterns::to_name("x.mp3", "{track} - {title}", &Fields::new()), None);
    let up = patterns::to_name("x.mp3", "../../{title}", &fields(&[("title", "..")])).unwrap();
    assert!(!up.contains("../"));
}

#[test]
fn every_field_is_listed_once_and_has_a_name() {
    for family in [Family::Audio, Family::Video, Family::Image, Family::Book, Family::Comic, Family::Document] {
        let (main, more) = family_fields(family, |_| true);
        let all: HashSet<&str> = main.iter().chain(&more).copied().collect();
        assert_eq!(all.len(), main.len() + more.len(), "{family:?}");
        for f in all {
            let key = label_key(f, family);
            assert!(super::words::WORDS.iter().any(|(k, _)| *k == key), "{key}");
            assert!(f == "title" || key != "md-f-title", "{f}");
        }
    }
}

#[test]
fn dates_and_places_are_known() {
    for d in ["1999", "1999-12", "1999-12-31", "2024-03-09T14:05:00", "2024-03-09T14:05:00+01:00"] {
        assert!(valid_date(d), "{d}");
    }
    for d in ["99", "1999-13", "1999-12-32", "June 1999", "1999-"] {
        assert!(!valid_date(d), "{d}");
    }
    for p in ["40.7128, -74.0060", "40.7128° N, 74.006° W", "1 2", "+1;+2"] {
        assert!(valid_place(p), "{p}");
    }
    for p in ["40.7128", "91, 0", "0, 181", "12-3", "north, west"] {
        assert!(!valid_place(p), "{p}");
    }
}

#[test]
fn a_save_is_named() {
    let edited = |id, name: &str, folder: &str, renamed: Option<&str>| Edited {
        id,
        name: name.into(),
        folder: folder.into(),
        renamed: renamed.map(str::to_owned),
    };
    let loose = loose_names(&[edited(1, "a.mp3", "x", None), edited(2, "a.mp3", "x", None)]);
    assert_eq!(loose, [(1, "a.mp3".into()), (2, "a (2).mp3".into())]);
    let two = loose_names(&[edited(1, "a.mp3", "x", None), edited(2, "a.mp3", "y", Some("N/b.mp3"))]);
    assert_eq!(two, [(1, "x/a.mp3".into()), (2, "N/b.mp3".into())]);
    let paths = ["d/a.mp3".to_owned(), "d/b.mp3".to_owned()];
    let whole = archive_names(&paths, &[(0, edited(7, "a.mp3", "A/d", Some("b.mp3")))]);
    assert_eq!(whole, [(Some(7), "d/b (2).mp3".to_owned()), (None, "d/b.mp3".to_owned())]);
    assert_eq!(safe_file_name("..AC/DC:  Live. ", "files"), "ACDC Live");
    assert_eq!(safe_file_name("//", "files"), "files");
    assert_eq!((bytes(12), bytes(2048), bytes(3 * 1024 * 1024)), ("12 B".into(), "2 KB".into(), "3.0 MB".into()));
    let info = Info { format: "FLAC".into(), seconds: Some(225.0), sample_rate: Some(44100.0), ..Info::default() };
    assert_eq!(info_line(&info, 10), "FLAC · 3:45 · 44.1 kHz · 10 B");
    assert!(is_cover_name("AlbumArtSmall.JPG") && is_cover_name("album art.png") && !is_cover_name("cover.gif"));
    assert_eq!(Settings::read(r#"{"id3":"9","coverLimit":600,"saveAs":"separate"}"#).cover_limit, 600);
    assert_eq!(Settings::read("nonsense"), Settings::default());
}
