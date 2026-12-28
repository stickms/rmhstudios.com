//! The toolbox's filter and pins (`lib/toolbox/`).

/// Whether every word of `query` is somewhere in `words`, in any case (`matchesToolQuery`).
pub fn matches(words: &str, query: &str) -> bool {
    let words = words.to_lowercase();
    query.to_lowercase().split_whitespace().all(|term| words.contains(term))
}

/// What is stored as pins, in pin order, without repeats or tools there are not (`parseToolPins`).
pub fn pins(stored: Vec<String>, known: impl Fn(&str) -> bool) -> Vec<String> {
    let mut pins: Vec<String> = Vec::new();
    for slug in stored {
        // The image tool became part of the file compressor.
        let slug = if slug == "image" { "compress".to_owned() } else { slug };
        if known(&slug) && !pins.contains(&slug) {
            pins.push(slug);
        }
    }
    pins
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_of_a_filter_must_be_there() {
        assert!(matches("JSON formatter pretty print", "json  PRINT"));
        assert!(!matches("JSON formatter", "json yaml"));
        assert!(matches("anything", "   "));
    }

    #[test]
    fn pins_are_tools_there_are_once_each_in_order() {
        let stored = ["image", "regex", "gone", "regex", "compress"].map(str::to_owned).to_vec();
        assert_eq!(pins(stored, |slug| slug != "gone"), ["compress", "regex"]);
    }
}
