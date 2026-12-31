//! The r-index's rules on a list of papers (`lib/rmh-research/r-index.ts`), for the method sheet's worked example.

pub const GRACE_YEARS: i64 = 2;
/// What a resonant citation from another field is worth.
pub const CARRIED_WEIGHT: i64 = 2;

pub struct Paper {
    pub id: &'static str,
    pub year: i64,
    pub authors: &'static [&'static str],
    pub field: &'static str,
    pub refs: &'static [&'static str],
}

const fn p(
    id: &'static str,
    year: i64,
    authors: &'static [&'static str],
    field: &'static str,
    refs: &'static [&'static str],
) -> Paper {
    Paper { id, year, authors, field, refs }
}

/// One paper, P0, the seven that cite it and the papers that cite those. Labels only.
pub const EXAMPLE: [Paper; 11] = [
    p("P0", 2016, &["a", "b"], "biology", &[]),
    p("C1", 2018, &["b"], "biology", &["P0"]),
    p("C2", 2018, &["c"], "biology", &["P0"]),
    p("C3", 2017, &["d"], "biology", &["P0"]),
    p("C4", 2019, &["f"], "physics", &["P0"]),
    p("C5", 2026, &["h"], "biology", &["P0"]),
    p("C6", 2019, &["i"], "economics", &["P0"]),
    p("C7", 2020, &["a", "k"], "biology", &["P0"]),
    p("D1", 2020, &["e"], "biology", &["C2"]),
    p("D2", 2021, &["g"], "physics", &["C4"]),
    p("D3", 2022, &["i"], "economics", &["C6"]),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Shares an author.
    SelfCitation,
    /// Independent, never built on and older than the grace window.
    Dead,
    Live,
    /// Live and from another field.
    Carried,
}

fn independent(citing: &Paper, cited: &Paper) -> bool {
    citing.id != cited.id && !citing.authors.iter().any(|a| cited.authors.contains(a))
}

fn citing<'a>(papers: &'a [Paper], of: &'a Paper) -> impl Iterator<Item = &'a Paper> {
    papers.iter().filter(move |q| q.id != of.id && q.refs.contains(&of.id))
}

pub struct Example {
    /// Every paper that cites P0 with its verdict, by id.
    pub rows: Vec<(&'static Paper, Kind)>,
    pub raw: i64,
    pub independent: i64,
    pub live: i64,
    pub carried: i64,
    pub score: i64,
    /// Live only by the grace years.
    pub graced: Vec<&'static str>,
}

impl Example {
    pub fn ids(&self, kind: Kind) -> Vec<&'static str> {
        self.rows.iter().filter(|r| r.1 == kind).map(|r| r.0.id).collect()
    }
}

pub fn example() -> Example {
    static PAPERS: [Paper; 11] = EXAMPLE;
    let horizon = PAPERS.iter().map(|p| p.year).max().unwrap_or(0);
    let root = &PAPERS[0];
    let built = |q: &'static Paper| citing(&PAPERS, q).any(|r| independent(r, q));
    let mut rows: Vec<(&Paper, Kind)> = citing(&PAPERS, root)
        .map(|q| {
            let kind = if !independent(q, root) {
                Kind::SelfCitation
            } else if !built(q) && q.year <= horizon - GRACE_YEARS {
                Kind::Dead
            } else if q.field != root.field {
                Kind::Carried
            } else {
                Kind::Live
            };
            (q, kind)
        })
        .collect();
    rows.sort_by_key(|r| r.0.id);
    let of = |kind| rows.iter().filter(|r| r.1 == kind).count() as i64;
    let raw = rows.len() as i64;
    let carried = of(Kind::Carried);
    let live = of(Kind::Live) + carried;
    let graced = rows
        .iter()
        .filter(|r| matches!(r.1, Kind::Live | Kind::Carried) && !built(r.0))
        .map(|r| r.0.id)
        .collect();
    Example {
        raw,
        independent: raw - of(Kind::SelfCitation),
        live,
        carried,
        score: live + carried * (CARRIED_WEIGHT - 1),
        graced,
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_comes_out_as_react_computes_it() {
        let ex = example();
        assert_eq!(ex.ids(Kind::SelfCitation), ["C1", "C7"]);
        assert_eq!(ex.ids(Kind::Dead), ["C3", "C6"]);
        assert_eq!(ex.ids(Kind::Carried), ["C4"]);
        assert_eq!(ex.graced, ["C5"]);
        assert_eq!((ex.raw, ex.independent, ex.live, ex.carried, ex.score), (7, 5, 3, 1, 4));
    }
}
