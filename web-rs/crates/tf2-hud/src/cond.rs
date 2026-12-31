//! What a file says only for some platforms: `[$WIN32]`, `[!$X360]`, `[$WIN32 && !$OSX]`.

/// The names that are defined, without the `$` and in capitals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Env(pub &'static [&'static str]);

pub const PC: Env = Env(&["WIN32", "WINDOWS"]);
pub const LINUX: Env = Env(&["WIN32", "POSIX", "LINUX"]);
pub const MAC: Env = Env(&["WIN32", "POSIX", "OSX"]);
pub const X360: Env = Env(&["X360", "GAMECONSOLE"]);

/// The platforms by the names the editor keeps them under.
pub const ENVS: [(&str, Env); 4] = [("windows", PC), ("linux", LINUX), ("mac", MAC), ("x360", X360)];

/// Deeper than any file goes, and a file may be anybody's.
const DEEPEST: usize = 64;

impl Env {
    pub fn named(name: &str) -> Option<Self> {
        ENVS.iter().find(|(had, _)| *had == name).map(|(_, env)| *env)
    }

    /// Whether what `cond` (the text in the brackets) guards is there. One that makes no sense is: a slip of the pen
    /// must not hide a panel.
    pub fn allows(self, cond: Option<&str>) -> bool {
        let Some(cond) = cond.filter(|cond| !cond.is_empty()) else { return true };
        let tokens = tokens(cond);
        tokens.is_empty() || Reader { env: self, tokens, at: 0, deep: 0 }.or()
    }
}

fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let name = rest.get(1..).unwrap_or_default().find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        let len = match c {
            '$' if name != Some(0) && rest.len() > 1 => name.map_or(rest.len(), |end| end + 1),
            '&' if rest.starts_with("&&") => 2,
            '|' if rest.starts_with("||") => 2,
            '!' | '(' | ')' => 1,
            c => {
                rest = &rest[c.len_utf8()..];
                continue;
            }
        };
        out.push(&rest[..len]);
        rest = &rest[len..];
    }
    out
}

struct Reader<'a> {
    env: Env,
    tokens: Vec<&'a str>,
    at: usize,
    deep: usize,
}

impl Reader<'_> {
    fn takes(&mut self, token: &str) -> bool {
        let is = self.tokens.get(self.at) == Some(&token);
        self.at += usize::from(is);
        is
    }
    fn or(&mut self) -> bool {
        let mut value = self.and();
        while self.takes("||") {
            value |= self.and();
        }
        value
    }
    fn and(&mut self) -> bool {
        let mut value = self.not();
        while self.takes("&&") {
            value &= self.not();
        }
        value
    }
    fn not(&mut self) -> bool {
        let mut turned = false;
        while self.takes("!") {
            turned = !turned;
        }
        self.atom() != turned
    }
    fn atom(&mut self) -> bool {
        let token = self.tokens.get(self.at).copied();
        self.at += 1;
        if token == Some("(") && self.deep < DEEPEST {
            self.deep += 1;
            let value = self.or();
            self.deep -= 1;
            self.takes(")");
            return value;
        }
        match token.and_then(|token| token.strip_prefix('$')) {
            Some(name) => self.env.0.iter().any(|had| had.eq_ignore_ascii_case(name)),
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions() {
        let said = |cond: &str| PC.allows(Some(cond));
        for yes in [
            "$WIN32",
            "$win32",
            "!$X360",
            "$X360 || $WIN32",
            "$WIN32 && !$OSX",
            "!($X360||$OSX)",
            "",
            "?",
            "é",
            "!!$WIN32",
        ] {
            assert!(said(yes), "{yes}");
        }
        for no in ["$X360", "!$WIN32", "$WIN32 && $OSX", "!($WIN32)"] {
            assert!(!said(no), "{no}");
        }
        assert!(PC.allows(None) && said(&"(".repeat(10_000)));
    }
}
