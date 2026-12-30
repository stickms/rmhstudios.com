//! The checks before a takeover, and which inputs scroll the page (`features/mjify/idle/preconditions.ts` and
//! `gestures.ts`, with the low-end read of `lib/low-end.ts`), over plain values.

/// The visitor's switch, and the automated-browser rule.
pub fn allowed_by_pref(pref: Option<&str>, webdriver: bool) -> bool {
    match pref {
        Some("off") => false,
        Some("on") => true,
        _ => !webdriver,
    }
}

/// What has focus.
#[derive(Default)]
pub struct Focused<'a> {
    pub tag: &'a str,
    pub kind: &'a str,
    pub editable: bool,
    /// Characters in the field's value, or in an editable box's text.
    pub length: usize,
}

const TEXT_INPUT_TYPES: [&str; 7] = ["text", "search", "email", "url", "tel", "password", "number"];

/// Whether the visitor may be typing: a select (its popup is drawn outside the page) or a text field in use.
pub fn typing(focused: &Focused, coarse: bool) -> bool {
    if focused.tag == "SELECT" {
        return true;
    }
    let input = focused.tag == "INPUT" && TEXT_INPUT_TYPES.contains(&focused.kind);
    if !input && focused.tag != "TEXTAREA" && !focused.editable {
        return false;
    }
    // A coarse pointer means an on-screen keyboard is probably open. An empty field is not typing.
    coarse || focused.length > 0
}

/// What the browser says of the machine and the connection.
#[derive(Default)]
pub struct Machine<'a> {
    pub save_data: bool,
    pub effective_type: Option<&'a str>,
    /// A software renderer was found in the last twelve hours.
    pub soft_render: bool,
    pub memory_gb: Option<f64>,
    pub cores: Option<f64>,
}

pub fn low_end(machine: &Machine) -> bool {
    machine.save_data
        || matches!(machine.effective_type, Some("2g" | "slow-2g"))
        || machine.soft_render
        || machine.memory_gb.is_some_and(|gb| gb > 0.0 && gb < 4.0)
        || machine.cores.is_some_and(|cores| cores > 0.0 && cores <= 2.0)
}

/// The stored Data Saver setting outranks what the browser says.
pub fn less_data(setting: Option<&str>, save_data: bool, reduced_query: bool) -> bool {
    match setting {
        Some("on") => true,
        Some("off") => false,
        _ => save_data || reduced_query,
    }
}

const SCROLL_KEYS: [&str; 9] =
    ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End", " "];

/// One input, as far as scrolling goes.
#[derive(Default)]
pub struct Input<'a> {
    pub kind: &'a str,
    pub pointer: &'a str,
    pub key: &'a str,
    /// Ctrl, Meta or Alt is held.
    pub modified: bool,
    /// The key went to the body, the root or the document.
    pub on_page: bool,
}

/// Whether this input may be the start of a scroll of the page.
pub fn scroll_gesture(input: &Input) -> bool {
    match input.kind {
        "wheel" | "touchstart" | "touchmove" => true,
        "pointerdown" | "pointermove" => input.pointer != "mouse",
        "keydown" | "keyup" => SCROLL_KEYS.contains(&input.key) && !input.modified && input.on_page,
        _ => false,
    }
}

/// The layout viewport the takeover's square is cut from, at the screen's density.
pub fn layout_key(width: i32, height: i32, density: f64) -> String {
    format!("{width}x{height}@{density}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn focused<'a>(tag: &'a str, kind: &'a str, editable: bool, length: usize) -> Focused<'a> {
        Focused { tag, kind, editable, length }
    }

    #[test]
    fn the_switch_and_automated_browsers() {
        assert!(!allowed_by_pref(Some("off"), false));
        assert!(allowed_by_pref(Some("on"), true));
        assert!(!allowed_by_pref(None, true));
        assert!(allowed_by_pref(None, false));
        assert!(allowed_by_pref(Some("other"), false));
    }

    #[test]
    fn typing_in_progress() {
        assert!(!typing(&Focused::default(), false));
        assert!(typing(&focused("SELECT", "", false, 0), false));
        assert!(!typing(&focused("INPUT", "checkbox", false, 2), false));
        assert!(!typing(&focused("INPUT", "search", false, 0), false));
        assert!(typing(&focused("INPUT", "search", false, 3), false));
        assert!(typing(&focused("INPUT", "password", false, 6), false));
        assert!(typing(&focused("TEXTAREA", "", false, 0), true));
        assert!(!typing(&focused("TEXTAREA", "", false, 0), false));
        assert!(!typing(&focused("DIV", "", true, 0), false));
        assert!(typing(&focused("DIV", "", true, 1), false));
        assert!(!typing(&focused("BUTTON", "", false, 3), true));
    }

    #[test]
    fn weak_machines_and_data_saving() {
        assert!(!low_end(&Machine::default()));
        assert!(low_end(&Machine { save_data: true, ..Machine::default() }));
        assert!(low_end(&Machine { effective_type: Some("2g"), ..Machine::default() }));
        assert!(!low_end(&Machine { effective_type: Some("4g"), memory_gb: Some(8.0), ..Machine::default() }));
        assert!(low_end(&Machine { memory_gb: Some(2.0), ..Machine::default() }));
        assert!(low_end(&Machine { cores: Some(2.0), ..Machine::default() }));
        assert!(less_data(Some("on"), false, false));
        assert!(!less_data(Some("off"), true, true));
        assert!(less_data(None, false, true));
    }

    #[test]
    fn what_scrolls() {
        let of = |kind, pointer| scroll_gesture(&Input { kind, pointer, ..Input::default() });
        assert!(of("wheel", "") && of("touchstart", "") && of("touchmove", ""));
        assert!(of("pointerdown", "touch") && of("pointermove", "pen"));
        assert!(!of("pointerdown", "mouse") && !of("pointermove", "mouse"));
        assert!(!of("pointerup", "touch") && !of("focusin", ""));
        let key = |key, modified, on_page| {
            scroll_gesture(&Input { kind: "keydown", key, modified, on_page, ..Input::default() })
        };
        for k in ["ArrowDown", "PageDown", " ", "End"] {
            assert!(key(k, false, true));
        }
        assert!(!key(" ", false, false));
        assert!(!key("ArrowDown", true, true));
        assert!(!key("a", false, true));
        assert_eq!(layout_key(390, 844, 3.0), "390x844@3");
        assert_ne!(layout_key(390, 844, 2.0), layout_key(390, 844, 3.0));
    }
}
