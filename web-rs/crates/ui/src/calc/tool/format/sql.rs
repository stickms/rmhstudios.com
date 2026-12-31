//! SQL minified (`lib/toolbox/sql.ts`), and its clauses in order, for the page's rail. Formatting is the
//! `sql-formatter` library's (`components/toolbox/widgets/sql.ts`).

/// The bytes of a quoted string or name that starts at `at`, its closing quote with it.
fn quoted(text: &str, at: usize) -> usize {
    let b = text.as_bytes();
    let mark = b[at];
    let mut j = at + 1;
    while j < b.len() {
        if b[j] == mark {
            if b.get(j + 1) == Some(&mark) {
                j += 2;
                continue;
            }
            return j + 1;
        }
        j += 1;
    }
    b.len()
}

#[derive(PartialEq)]
enum Piece<'a> {
    /// White space or a comment.
    Gap,
    Quoted(&'a str),
    Char(char),
}

fn pieces(text: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut i = 0;
    std::iter::from_fn(move || {
        let rest = &text[i..];
        let c = rest.chars().next()?;
        Some(match c {
            '\'' | '"' | '`' => {
                let end = quoted(text, i);
                let piece = &text[i..end];
                i = end;
                Piece::Quoted(piece)
            }
            '-' if rest.starts_with("--") => {
                i += rest.find('\n').unwrap_or(rest.len());
                Piece::Gap
            }
            '/' if rest.starts_with("/*") => {
                i += rest[2..].find("*/").map_or(rest.len(), |end| end + 4);
                Piece::Gap
            }
            c => {
                i += c.len_utf8();
                if c.is_whitespace() || c == '\u{feff}' { Piece::Gap } else { Piece::Char(c) }
            }
        })
    })
}

/// White space collapsed and comments dropped; quoted strings and names are left as they are.
pub fn minify(text: &str) -> String {
    const PUNCT: &str = "(),;=<>";
    let mut out = String::new();
    let mut pending = false;
    for piece in pieces(text) {
        let mut one = [0; 4];
        let part = match piece {
            Piece::Gap => {
                pending = true;
                continue;
            }
            Piece::Quoted(part) => part,
            Piece::Char(c) => c.encode_utf8(&mut one),
        };
        if pending
            && !out.is_empty()
            && !out.ends_with(|c| PUNCT.contains(c))
            && !part.starts_with(|c| PUNCT.contains(c))
        {
            out.push(' ');
        }
        pending = false;
        out.push_str(part);
    }
    out
}

const CLAUSES: [&[&str]; 28] = [
    &["with"],
    &["select"],
    &["insert", "into"],
    &["update"],
    &["delete"],
    &["create"],
    &["alter"],
    &["drop"],
    &["from"],
    &["left", "outer", "join"],
    &["left", "join"],
    &["right", "outer", "join"],
    &["right", "join"],
    &["full", "outer", "join"],
    &["full", "join"],
    &["inner", "join"],
    &["cross", "join"],
    &["join"],
    &["set"],
    &["values"],
    &["where"],
    &["group", "by"],
    &["having"],
    &["order", "by"],
    &["limit"],
    &["offset"],
    &["union"],
    &["returning"],
];

/// The clauses of the statements outside brackets, in order; `;` stands between two statements. At most `most`.
pub fn clauses(text: &str, most: usize) -> (Vec<String>, usize) {
    let mut words = Vec::new();
    let (mut word, mut depth) = (String::new(), 0_i32);
    for piece in pieces(text).chain(std::iter::once(Piece::Gap)) {
        match piece {
            Piece::Char(c) if c.is_alphanumeric() || c == '_' => word.push(c),
            other => {
                if !word.is_empty() {
                    if depth <= 0 {
                        words.push(word.to_ascii_lowercase());
                    }
                    word.clear();
                }
                match other {
                    Piece::Char('(') => depth += 1,
                    Piece::Char(')') => depth -= 1,
                    Piece::Char(';') => {
                        depth = 0;
                        words.push(";".to_owned());
                    }
                    _ => {}
                }
            }
        }
    }
    let mut found: Vec<String> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let clause =
            CLAUSES.iter().find(|c| words[at..].iter().map(String::as_str).take(c.len()).eq(c.iter().copied()));
        match clause {
            Some(c) => {
                found.push(c.join(" ").to_ascii_uppercase());
                at += c.len();
            }
            None => {
                if words[at] == ";" && found.last().is_some_and(|l| l != ";") {
                    found.push(";".to_owned());
                }
                at += 1;
            }
        }
    }
    if found.last().is_some_and(|l| l == ";") {
        found.pop();
    }
    let more = found.len().saturating_sub(most);
    found.truncate(most);
    (found, more)
}

/// The rail's blocks: each clause, a mark between two statements, and how many more there are.
pub fn rail(text: &str) -> String {
    let (clauses, more) = clauses(text, 40);
    if clauses.is_empty() {
        return r#"<li class="tf-clause-none" aria-hidden="true">—</li>"#.to_owned();
    }
    let mut out: String = clauses
        .iter()
        .map(|c| match c.as_str() {
            ";" => r#"<li class="tf-clause-end">;</li>"#.to_owned(),
            c => format!(r#"<li class="tf-clause">{c}</li>"#),
        })
        .collect();
    if more > 0 {
        out += &format!(r#"<li class="tf-clause-end">+{more}</li>"#);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minifies_without_touching_strings_or_losing_meaning() {
        let q = "SELECT  'a   b' , x -- note\n FROM  t /* c */ WHERE y = \"q  r\";";
        assert_eq!(minify(q), "SELECT 'a   b',x FROM t WHERE y=\"q  r\";");
        assert_eq!(minify("select 'it''s'  /* open"), "select 'it''s'");
        assert_eq!(minify("select 'é  "), "select 'é  ");
    }

    #[test]
    fn names_the_clauses_in_order() {
        let (found, more) =
            clauses("select a, (select 1 from x) from t left join u on 1 where a='from' group by a; drop table t;", 20);
        assert_eq!(found, ["SELECT", "FROM", "LEFT JOIN", "WHERE", "GROUP BY", ";", "DROP"]);
        assert_eq!(more, 0);
        assert_eq!(clauses("select 1 from a", 1), (vec!["SELECT".to_owned()], 1));
    }
}
