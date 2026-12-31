//! The slash commands of a chat (`lib/chat-plus/commands.ts`): which the field offers, and what `/remind` asks for.
//! The server parses every other command itself.

/// Name, what follows it, the catalog key of what it does in `f-messaging`, and that in English.
pub const COMMANDS: [(&str, &str, &str, &str); 8] = [
    ("roll", "[N]d<M>", "cmd-roll", "Roll dice for everyone, e.g. /roll 2d6"),
    ("flip", "", "cmd-flip", "Flip a coin"),
    ("poll", "question | option | option", "cmd-poll", "Start a poll (2 to 6 options)"),
    ("checklist", "title | item | item", "cmd-checklist", "Post a checklist anyone can tick"),
    ("remind", "<time> <text>", "cmd-remind", "Remind yourself later, e.g. /remind 2h call back"),
    ("tip", "<amount> [@name]", "cmd-tip", "Tip coins from your balance"),
    ("gif", "[search]", "cmd-gif", "Search for a GIF"),
    ("gm", "<what you do>", "cmd-gm", "Ask the AI Game Master to narrate what happens next"),
];

/// The Game Master only answers in a group.
fn offered(name: &str, group: bool) -> bool {
    group || name != "gm"
}

/// Which commands what is typed so far could become (`/ro` could be `roll`).
pub fn suggest(draft: &str, group: bool) -> Vec<usize> {
    let Some(typed) = draft.strip_prefix('/').filter(|t| t.bytes().all(|b| b.is_ascii_alphabetic())) else {
        return Vec::new();
    };
    let typed = typed.to_ascii_lowercase();
    (0..COMMANDS.len()).filter(|&i| offered(COMMANDS[i].0, group) && COMMANDS[i].0.starts_with(&typed)).collect()
}

/// The command a whole line is, and what follows its name.
pub fn resolve(text: &str, group: bool) -> Option<(&'static str, &str)> {
    let rest = text.trim().strip_prefix('/')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let found = COMMANDS.iter().find(|c| offered(c.0, group) && c.0.eq_ignore_ascii_case(name))?;
    Some((found.0, args.trim()))
}

#[derive(Debug, PartialEq)]
pub enum When {
    /// Milliseconds from now.
    In(f64),
    Tonight,
    Tomorrow,
    Week,
}

/// `2h call back`: when, and what about. None where either is missing or the time is not one.
pub fn remind(args: &str) -> Option<(When, String)> {
    let (when, text) = args.trim().split_once(char::is_whitespace)?;
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let when = match when.to_ascii_lowercase().as_str() {
        "tonight" => When::Tonight,
        "tomorrow" => When::Tomorrow,
        "week" => When::Week,
        spelled => When::In(duration(spelled)?),
    };
    Some((when, text.chars().take(140).collect()))
}

/// `1h30m` in milliseconds.
fn duration(spelled: &str) -> Option<f64> {
    let (mut total, mut number) = (0u64, None::<u64>);
    for c in spelled.chars() {
        if let Some(digit) = c.to_digit(10) {
            number = Some(number.unwrap_or(0).saturating_mul(10).saturating_add(digit.into()));
            continue;
        }
        let unit = match c {
            'w' => 7 * 86_400_000,
            'd' => 86_400_000,
            'h' => 3_600_000,
            'm' => 60_000,
            _ => return None,
        };
        total = total.saturating_add(number.take()?.saturating_mul(unit));
    }
    (number.is_none() && total > 0).then_some(total as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_narrows_the_list() {
        assert_eq!(suggest("/", true).len(), COMMANDS.len());
        assert_eq!(suggest("/g", false), [6]);
        assert_eq!(suggest("/g", true), [6, 7]);
        assert_eq!(suggest("/ro", false), [0]);
        assert!(suggest("/roll ", false).is_empty());
        assert!(suggest("a /ro", false).is_empty());
    }

    #[test]
    fn a_line_is_a_command_only_by_its_whole_name() {
        assert_eq!(resolve("/Roll 2d6 ", false), Some(("roll", "2d6")));
        assert_eq!(resolve("/flip", false), Some(("flip", "")));
        assert_eq!(resolve("/usr/bin is a path", true), None);
        assert_eq!(resolve("/gm hello", false), None);
        assert_eq!(resolve("/gm hello", true), Some(("gm", "hello")));
    }

    #[test]
    fn a_reminder_reads_its_time() {
        assert_eq!(remind("1h30m call back"), Some((When::In(5_400_000.0), "call back".into())));
        assert_eq!(remind("Tonight water the plants"), Some((When::Tonight, "water the plants".into())));
        assert_eq!(remind("2h"), None);
        assert_eq!(remind("soon call"), None);
        assert_eq!(remind("5 call"), None);
    }
}
