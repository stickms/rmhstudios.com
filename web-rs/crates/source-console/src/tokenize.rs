//! The console's parser, as the engine does it: `CCommandBuffer::GetNextCommandLength` and `CCommand::Tokenize`.
//! `$` is never expanded.

/// `CCommand::COMMAND_MAX_ARGC`.
pub const MAX_ARGC: usize = 64;
/// `CCommand::COMMAND_MAX_LENGTH`.
pub const MAX_LENGTH: usize = 512;

/// JavaScript's length of a text, in UTF-16 units.
pub fn length(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A line's commands: split at every `;` and newline outside quotes, `//` comments out the rest of the line.
pub fn split_commands(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let (mut cur, mut quoted) = (String::new(), false);
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' => quoted = !quoted,
                '/' if !quoted && chars.peek() == Some(&'/') => break,
                ';' if !quoted => {
                    push(&mut out, std::mem::take(&mut cur));
                    continue;
                }
                _ => {}
            }
            cur.push(c);
        }
        push(&mut out, cur);
    }
    out
}

fn push(out: &mut Vec<String>, command: String) {
    if !command.trim().is_empty() {
        out.push(command);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    /// The first is the command's name.
    pub argv: Vec<String>,
    /// The raw text from the second on, quotes kept.
    pub arg_s: String,
    pub clamped: bool,
}

fn space(c: char) -> bool {
    c <= ' '
}

/// `"{}()':"`: each is a word of its own.
fn breaks(c: char) -> bool {
    matches!(c, '{' | '}' | '(' | ')' | '\'' | ':')
}

/// None when the command overflows the tokenizer's buffer (the engine skips it).
pub fn tokenize(command: &str) -> Option<Tokens> {
    if length(command) >= MAX_LENGTH - 1 {
        return None;
    }
    let mut out = Tokens { argv: Vec::new(), arg_s: String::new(), clamped: false };
    let mut rest = command;
    loop {
        rest = rest.trim_start_matches(space);
        if rest.is_empty() || rest.starts_with("//") {
            break;
        }
        if out.argv.len() >= MAX_ARGC {
            out.clamped = true;
            break;
        }
        if out.argv.len() == 1 {
            rest.clone_into(&mut out.arg_s);
        }
        let first = rest.chars().next()?;
        let (word, after) = if first == '"' {
            let inside = &rest[1..];
            inside.split_once('"').unwrap_or((inside, ""))
        } else if breaks(first) {
            rest.split_at(1)
        } else {
            let end = rest.find(|c| breaks(c) || c == '"' || space(c)).unwrap_or(rest.len());
            rest.split_at(end)
        };
        out.argv.push(word.to_owned());
        rest = after;
    }
    Some(out)
}

/// `arg_s` without one pair of quotes around it: what `say "hello there"` sends.
pub fn unquote(arg_s: &str) -> &str {
    let s = arg_s.trim();
    s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s)
}

/// Quoted where the tokenizer would split it.
pub fn quote(arg: &str) -> String {
    let split = |c: char| c.is_whitespace() || breaks(c) || c == ';' || c == '"';
    if arg.is_empty() || arg.contains(split) || arg.contains("//") {
        format!("\"{}\"", arg.replace('"', "'"))
    } else {
        arg.to_owned()
    }
}

/// Where the last command of a line starts, a byte index.
pub fn last_command_start(line: &str) -> usize {
    let (mut quoted, mut start) = (false, 0);
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => start = i + 1,
            _ => {}
        }
    }
    start
}
