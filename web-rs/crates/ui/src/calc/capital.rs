//! RMH Capital's arithmetic: the sentences of an article, and (for the browser) the tape that every page reads on.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // NaN is answered as the TypeScript answers it.

#[cfg(any(feature = "hydrate", test))]
pub mod art;
#[cfg(any(feature = "hydrate", test))]
pub mod tape;

/// A paragraph as its sentences, each keeping the space after it (as `Intl.Segmenter` splits English prose).
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        if !matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '؟' | '।') {
            continue;
        }
        while chars
            .next_if(|(_, c)| {
                matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '"' | '\'' | '”' | '’' | ')' | ']' | '»')
            })
            .is_some()
        {}
        let mut spaced = false;
        while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {
            spaced = true;
        }
        let Some(&(at, next)) = chars.peek() else { break };
        if matches!(c, '。' | '！' | '？') || (spaced && !next.is_lowercase()) {
            out.push(&text[start..at]);
            start = at;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::sentences;

    #[test]
    fn splits_as_the_browser_does() {
        assert_eq!(sentences("It grew. It \"held.\" Then 1.5 more"), ["It grew. ", "It \"held.\" ", "Then 1.5 more"]);
        assert_eq!(sentences("One sentence, e.g. this one."), ["One sentence, e.g. this one."]);
    }
}
