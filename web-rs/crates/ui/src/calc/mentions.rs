//! @mentions in group chats (`lib/group-chat/mentions.ts`): what a message's words name, what is being typed, and who
//! the field offers. A handle is an `@` at the start or after a character that is neither a word character nor `@`,
//! then 1 to 30 word characters; nothing inside a web address counts.

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The byte ranges of the web addresses in `text`.
fn addresses(text: &str) -> Vec<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while from < lower.len() {
        let Some(at) = ["http://", "https://", "www."].iter().filter_map(|p| lower[from..].find(p)).min() else {
            break;
        };
        let start = from + at;
        let end = lower[start..].find(char::is_whitespace).map_or(lower.len(), |n| start + n);
        found.push((start, end));
        from = end;
    }
    found
}

/// Where each `@handle` of a member stands: the byte range with its `@`, and the member's place in `handles`.
pub fn found(text: &str, handles: &[&str]) -> Vec<(usize, usize, usize)> {
    let addresses = addresses(text);
    let mut out = Vec::new();
    for (at, _) in text.match_indices('@') {
        if addresses.iter().any(|(a, b)| (*a..*b).contains(&at))
            || text[..at].chars().next_back().is_some_and(|c| word(c) || c == '@')
        {
            continue;
        }
        let name: String = text[at + 1..].chars().take_while(|c| word(*c)).take(30).collect();
        if let Some(member) = handles.iter().position(|h| !h.is_empty() && h.eq_ignore_ascii_case(&name)) {
            out.push((at, at + 1 + name.len(), member));
        }
    }
    out
}

/// The `@word` being typed immediately before the end of `before` (the field up to its caret): the byte where its `@`
/// stands, and what follows it.
pub fn trigger(before: &str) -> Option<(usize, &str)> {
    let at = before.rfind('@')?;
    let typed = &before[at + 1..];
    let starts = before[..at].chars().next_back().is_none_or(char::is_whitespace);
    (starts && typed.len() <= 30 && typed.chars().all(word)).then_some((at, typed))
}

/// The most members the field offers at once.
pub const OFFERED: usize = 8;

/// Members (handle, name) matching what is typed: a handle that starts with it first, then a handle or name that holds
/// it. Their places in `members`.
pub fn rank(members: &[(&str, &str)], typed: &str) -> Vec<usize> {
    let typed = typed.to_lowercase();
    let starts = |i: &usize| members[*i].0.to_lowercase().starts_with(&typed);
    let holds = |i: &usize| {
        let (handle, name) = members[*i];
        handle.to_lowercase().contains(&typed) || name.to_lowercase().contains(&typed)
    };
    let named = (0..members.len()).filter(|&i| !members[i].0.is_empty());
    let (first, rest): (Vec<usize>, Vec<usize>) = named.partition(starts);
    first.into_iter().chain(rest.into_iter().filter(holds)).take(OFFERED).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_members_handle_on_its_own_is_a_mention() {
        let handles = ["ada", "Bob_1"];
        let text = "@ada, hi@ada @@ada https://x.com/@ada (@bob_1) @eve é@ada";
        let found: Vec<(&str, usize)> = found(text, &handles).iter().map(|(a, b, m)| (&text[*a..*b], *m)).collect();
        // A letter outside ASCII is not a word character to the server's rule either.
        assert_eq!(found, [("@ada", 0), ("@bob_1", 1), ("@ada", 0)]);
    }

    #[test]
    fn a_trigger_and_who_it_offers() {
        assert_eq!(trigger("hi @ad"), Some((3, "ad")));
        assert_eq!(trigger("@"), Some((0, "")));
        assert_eq!(trigger("mail@ad"), None);
        assert_eq!(trigger("@ad done"), None);
        let members = [("zed", "Ada Lovelace"), ("adam", "Adam"), ("", "No handle"), ("bo", "Bo")];
        assert_eq!(rank(&members, "ad"), [1, 0]);
        assert_eq!(rank(&members, ""), [0, 1, 3]);
    }
}
