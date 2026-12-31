//! `lib/studio/keybinds.ts`.

use super::types::KeybindMap;

pub struct Action {
    pub id: &'static str,
    pub category: &'static str,
    pub label: &'static str,
    pub default_keys: &'static [&'static str],
    /// Works even while the typing keyboard is on.
    pub allow_in_typing_keyboard: bool,
}

const fn action(
    id: &'static str,
    category: &'static str,
    label: &'static str,
    default_keys: &'static [&'static str],
    allow_in_typing_keyboard: bool,
) -> Action {
    Action { id, category, label, default_keys, allow_in_typing_keyboard }
}

pub static ACTIONS: [Action; 39] = [
    action("transport.playPause", "Transport", "Play / Pause", &["Space"], true),
    action("transport.stop", "Transport", "Stop", &["Shift+Space"], true),
    action("transport.record", "Transport", "Toggle Record", &["Ctrl+R"], true),
    action("transport.loop", "Transport", "Toggle Loop", &["Ctrl+L"], true),
    action("transport.metronome", "Transport", "Toggle Metronome", &["Ctrl+M"], true),
    action("view.arrangement", "Navigation", "Arrangement View", &["1"], false),
    action("view.pianoRoll", "Navigation", "Piano Roll View", &["2"], false),
    action("view.mixer", "Navigation", "Mixer View", &["3"], false),
    action("view.pattern", "Navigation", "Pattern View", &["4"], false),
    action("view.cycle", "Navigation", "Cycle Views", &["Tab"], true),
    action("edit.undo", "Editing", "Undo", &["Ctrl+Z"], true),
    action("edit.redo", "Editing", "Redo", &["Ctrl+Shift+Z"], true),
    action("edit.copy", "Editing", "Copy", &["Ctrl+C"], true),
    action("edit.paste", "Editing", "Paste", &["Ctrl+V"], true),
    action("edit.cut", "Editing", "Cut", &["Ctrl+X"], true),
    action("edit.delete", "Editing", "Delete Selected", &["Delete", "Backspace"], true),
    action("edit.selectAll", "Editing", "Select All", &["Ctrl+A"], true),
    action("edit.duplicate", "Editing", "Duplicate", &["Ctrl+D"], true),
    action("project.save", "Project", "Save Project", &["Ctrl+S"], true),
    action("project.saveAs", "Project", "Save As...", &["Ctrl+Shift+S"], true),
    action("project.export", "Project", "Export", &["Ctrl+E"], true),
    action("tool.select", "Tools", "Select Tool", &["V"], false),
    action("tool.draw", "Tools", "Draw Tool", &["B"], false),
    action("tool.erase", "Tools", "Erase Tool", &["E"], false),
    action("tool.slice", "Tools", "Slice Tool", &["S"], false),
    action("tool.mute", "Tools", "Mute Tool", &["Q"], false),
    action("pianoRoll.transposeUp", "Piano Roll", "Transpose Up (semitone)", &["Ctrl+ArrowUp"], true),
    action("pianoRoll.transposeDown", "Piano Roll", "Transpose Down (semitone)", &["Ctrl+ArrowDown"], true),
    action("pianoRoll.transposeOctaveUp", "Piano Roll", "Transpose Up (octave)", &["Ctrl+Shift+ArrowUp"], true),
    action("pianoRoll.transposeOctaveDown", "Piano Roll", "Transpose Down (octave)", &["Ctrl+Shift+ArrowDown"], true),
    action("pianoRoll.shiftLeft", "Piano Roll", "Shift Notes Left", &["Ctrl+ArrowLeft"], true),
    action("pianoRoll.shiftRight", "Piano Roll", "Shift Notes Right", &["Ctrl+ArrowRight"], true),
    action("zoom.in", "Zoom", "Zoom In", &["Ctrl+="], true),
    action("zoom.out", "Zoom", "Zoom Out", &["Ctrl+-"], true),
    action("typingKeyboard.toggle", "Typing Keyboard", "Toggle Typing Keyboard", &["\\"], true),
    action("typingKeyboard.octaveUp", "Typing Keyboard", "Octave Up", &["+"], true),
    action("typingKeyboard.octaveDown", "Typing Keyboard", "Octave Down", &["-"], true),
    action("track.muteSelected", "Track", "Mute Selected Track", &["Ctrl+Shift+M"], true),
    action("track.soloSelected", "Track", "Solo Selected Track", &["Ctrl+Shift+S"], true),
];

/// Keys of the typing keyboard, as semitones from the base octave.
pub const TYPING_KEYBOARD_MAP: [(&str, i32); 32] = [
    ("z", 0),
    ("s", 1),
    ("x", 2),
    ("d", 3),
    ("c", 4),
    ("v", 5),
    ("g", 6),
    ("b", 7),
    ("h", 8),
    ("n", 9),
    ("j", 10),
    ("m", 11),
    (",", 12),
    ("l", 13),
    (".", 14),
    ("q", 12),
    ("2", 13),
    ("w", 14),
    ("3", 15),
    ("e", 16),
    ("r", 17),
    ("5", 18),
    ("t", 19),
    ("6", 20),
    ("y", 21),
    ("7", 22),
    ("u", 23),
    ("i", 24),
    ("9", 25),
    ("o", 26),
    ("0", 27),
    ("p", 28),
];

pub fn typing_offset(key: &str) -> Option<i32> {
    TYPING_KEYBOARD_MAP.iter().find(|(k, _)| *k == key).map(|(_, offset)| *offset)
}

/// The bindings in force, in the actions' order (the order a key is looked up in), then overrides of no known action.
pub fn resolve(overrides: &KeybindMap) -> Vec<(String, Vec<String>)> {
    let mut all: Vec<(String, Vec<String>)> = ACTIONS
        .iter()
        .map(|a| {
            let keys = overrides.get(a.id).cloned();
            (a.id.to_owned(), keys.unwrap_or_else(|| a.default_keys.iter().map(|k| (*k).to_owned()).collect()))
        })
        .collect();
    for (id, keys) in overrides {
        if !ACTIONS.iter().any(|a| a.id == id) {
            all.push((id.clone(), keys.clone()));
        }
    }
    all
}

/// A key event as a binding, such as `Ctrl+Shift+z`. Cmd is Ctrl.
pub fn event_to_key_string(key: &str, ctrl_or_meta: bool, alt: bool, shift: bool) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if ctrl_or_meta {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    let lower = key.to_lowercase();
    if !matches!(key, "Control" | "Meta" | "Alt" | "Shift") {
        parts.push(if key == " " {
            "Space"
        } else if key.chars().count() == 1 {
            &lower
        } else {
            key
        });
    }
    parts.join("+")
}

/// A binding with its letter in lower case, as [`event_to_key_string`] writes a press (`pressed` in
/// `lib/studio/keybinds.ts`): `Ctrl+Z` is pressed as `Ctrl+z`.
fn same(binding: &str, pressed: &str) -> bool {
    match (binding.char_indices().next_back(), pressed.char_indices().next_back()) {
        (Some((i, a)), Some((j, b))) => {
            let single = |text: &str, at: usize| at == 0 || text[..at].ends_with('+');
            binding[..i] == pressed[..j] && (a == b || single(binding, i) && a.to_lowercase().eq(b.to_lowercase()))
        }
        _ => binding == pressed,
    }
}

pub fn find_action(key_string: &str, map: &[(String, Vec<String>)], typing_keyboard: bool) -> Option<String> {
    let allowed = |id: &str| ACTIONS.iter().find(|a| a.id == id).is_none_or(|a| a.allow_in_typing_keyboard);
    map.iter()
        .filter(|(_, keys)| keys.iter().any(|k| same(k, key_string)))
        .find(|(id, _)| !typing_keyboard || allowed(id))
        .map(|(id, _)| id.clone())
}

pub fn find_conflicts(action_id: &str, key: &str, map: &[(String, Vec<String>)]) -> Vec<String> {
    map.iter()
        .filter(|(id, keys)| id != action_id && keys.iter().any(|k| same(k, key)))
        .map(|(id, _)| id.clone())
        .collect()
}

/// The actions grouped by category, categories in the order they first appear.
pub fn by_category() -> Vec<(&'static str, Vec<&'static Action>)> {
    let mut groups: Vec<(&'static str, Vec<&'static Action>)> = Vec::new();
    for a in &ACTIONS {
        match groups.iter_mut().find(|(c, _)| *c == a.category) {
            Some((_, list)) => list.push(a),
            None => groups.push((a.category, vec![a])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_shortcut_is_heard() {
        let map = resolve(&KeybindMap::new());
        let found = |key, ctrl, shift| find_action(&event_to_key_string(key, ctrl, false, shift), &map, false);
        assert_eq!(found("z", true, false).as_deref(), Some("edit.undo"));
        assert_eq!(found("Z", true, true).as_deref(), Some("edit.redo"));
        assert_eq!(found("v", false, false).as_deref(), Some("tool.select"));
        assert_eq!(found(" ", false, false).as_deref(), Some("transport.playPause"));
        assert_eq!(found("Delete", false, false).as_deref(), Some("edit.delete"));
        assert_eq!(found("v", false, true), None);
    }
}
