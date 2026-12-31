//! OpenAlex's 26 fields in the site's order (`lib/rmh-research/scholar/fields.ts`): id, address and domain.

/// The domains as the site shows them: the physical world, life, health, then people.
pub const DOMAINS: [i64; 4] = [3, 1, 4, 2];

pub const FIELDS: [(i64, &str, i64); 26] = [
    (26, "mathematics", 3),
    (31, "physics-astronomy", 3),
    (16, "chemistry", 3),
    (17, "computer-science", 3),
    (22, "engineering", 3),
    (25, "materials-science", 3),
    (15, "chemical-engineering", 3),
    (21, "energy", 3),
    (19, "earth-planetary", 3),
    (23, "environmental-science", 3),
    (13, "biochemistry-genetics", 1),
    (11, "agriculture-biology", 1),
    (24, "immunology-microbiology", 1),
    (28, "neuroscience", 1),
    (30, "pharmacology", 1),
    (27, "medicine", 4),
    (29, "nursing", 4),
    (36, "health-professions", 4),
    (35, "dentistry", 4),
    (34, "veterinary", 4),
    (32, "psychology", 2),
    (33, "social-sciences", 2),
    (20, "economics-finance", 2),
    (14, "business-management", 2),
    (18, "decision-sciences", 2),
    (12, "arts-humanities", 2),
];

pub fn by_slug(slug: &str) -> Option<(i64, &'static str, i64)> {
    FIELDS.iter().copied().find(|f| f.1 == slug)
}

pub fn slug_of(id: i64) -> Option<&'static str> {
    FIELDS.iter().find(|f| f.0 == id).map(|f| f.1)
}

pub fn in_domain(domain: i64) -> impl Iterator<Item = (i64, &'static str)> {
    FIELDS.iter().filter(move |f| f.2 == domain).map(|f| (f.0, f.1))
}

pub fn href(slug: &str) -> String {
    ["/rmh-research/fields/", slug].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_is_in_one_domain() {
        assert_eq!(DOMAINS.iter().map(|d| in_domain(*d).count()).sum::<usize>(), 26);
        assert_eq!(by_slug("physics-astronomy"), Some((31, "physics-astronomy", 3)));
        assert_eq!(slug_of(12), Some("arts-humanities"));
        assert_eq!(by_slug("biology"), None);
    }
}
