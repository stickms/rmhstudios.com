//! `lib/rmhmusic/learn/input/key-repeat.ts`: a held Enter must not press one button after another as focus moves.
//! The device cancels such a repeat on a button or a link (`isHeldOnControl`), so screens need do nothing.

pub fn is_held_activation(key: &str, repeat: bool) -> bool {
    repeat && key == "Enter"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_repeating_enter() {
        assert!(is_held_activation("Enter", true));
        assert!(!is_held_activation("Enter", false));
        assert!(!is_held_activation(" ", true));
        assert!(!is_held_activation("a", true));
    }
}
