//! The open globe's keyboard rules (`components/shell/globe-nav-state.ts`).

#[derive(Debug, PartialEq, Eq)]
pub enum KeyAction {
    Close,
    Focus(usize),
    None,
}

/// Escape closes. Tab never leaves: past either end it wraps, and from outside it comes back to the nearest end.
/// `stops` counts the focusable places; `active` is the focused one.
pub fn globe_key_action(key: &str, shift: bool, open: bool, stops: usize, active: Option<usize>) -> KeyAction {
    if !open {
        return KeyAction::None;
    }
    if key == "Escape" {
        return KeyAction::Close;
    }
    if key != "Tab" || stops == 0 {
        return KeyAction::None;
    }
    let last = stops - 1;
    match (shift, active) {
        (true, None | Some(0)) => KeyAction::Focus(last),
        (false, None) => KeyAction::Focus(0),
        (false, Some(i)) if i == last => KeyAction::Focus(0),
        _ => KeyAction::None,
    }
}

#[cfg(test)]
mod tests {
    use super::KeyAction::{Close, Focus, None as Nothing};
    use super::*;

    #[test]
    fn tab_stays_inside_and_escape_closes() {
        let act = |key, shift, open, active| globe_key_action(key, shift, open, 5, active);
        assert_eq!(act("Escape", false, false, None), Nothing);
        assert_eq!(act("Escape", false, true, Some(2)), Close);
        assert_eq!(act("a", false, true, Some(2)), Nothing);
        assert_eq!(act("Tab", false, true, Some(4)), Focus(0));
        assert_eq!(act("Tab", false, true, None), Focus(0));
        assert_eq!(act("Tab", true, true, Some(0)), Focus(4));
        assert_eq!(act("Tab", true, true, None), Focus(4));
        assert_eq!(act("Tab", false, true, Some(2)), Nothing);
        assert_eq!(globe_key_action("Tab", false, true, 0, None), Nothing);
    }
}
