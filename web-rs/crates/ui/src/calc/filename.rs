//! The title an uploaded file starts with (`humanizeFilename` in `UploadModal.tsx`).

pub fn title_of(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let stem =
        [".pdf", ".epub"].iter().find(|end| lower.ends_with(**end)).map_or(name, |end| &name[..name.len() - end.len()]);
    let spaced = stem.replace(['-', '_'], " ");
    let words: Vec<String> = spaced
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
        })
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_name_reads_as_a_title() {
        assert_eq!(super::title_of("my_first-book.PDF"), "My First Book");
        assert_eq!(super::title_of("  a  b.epub"), "A B");
        assert_eq!(super::title_of("notes"), "Notes");
    }
}
