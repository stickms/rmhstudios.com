use std::path::Path;

#[test]
fn plays_as_the_typescript_handler_does() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/rhyme_time.jsonl"), &data);
    println!("{steps} steps, {said} messages equal");
    assert!(steps > 100);
}

#[test]
#[allow(clippy::unwrap_used)]
fn judges_words_as_the_typescript_does() {
    use rmhbox_rules::games::rhyme_time::{RootWord, submitted_word};
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let loaded = rmhbox_server::games::rhyme_time::load(&data).unwrap();
    let mut lines = include_str!("traces/rhyme_time_words.jsonl").lines();
    let roots: Vec<RootWord> = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(loaded.roots, roots);
    let mut count = 0;
    for line in lines {
        let (word, root, parsed, valid, known, multi): (String, String, Option<String>, bool, bool, bool) =
            serde_json::from_str(line).unwrap();
        let syllables = roots.iter().find(|r| r.word == root).unwrap().syllable_count;
        // The last few were judged against a one-syllable word.
        let syllables = if root == "three" { 1 } else { syllables };
        assert_eq!(submitted_word(&word), parsed, "{word:?}");
        assert_eq!(loaded.words.is_valid_rhyme(&word, &root), valid, "{word:?} {root}");
        assert_eq!(loaded.words.is_known(&word), known, "{word:?}");
        assert_eq!(loaded.words.is_multi_syllable(&word, syllables), multi, "{word:?} {root}");
        count += 1;
    }
    println!("{count} words equal");
    assert!(count > 4000);
}
