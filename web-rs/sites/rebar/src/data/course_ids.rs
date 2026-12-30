//! `lib/rebar-rutabaga/course-ids.ts`: the nine course ids in running order, the allow-list of
//! `/rebar-rutabaga/menu/:course`.

pub const COURSE_IDS: [&str; 9] = [
    "birch-caviar",
    "rye-espuma",
    "oyster-reverse",
    "rutabaga-400",
    "cod-nitro",
    "marrow-pearls",
    "reindeer-smoke",
    "cloudberry-frozen",
    "gravel",
];

pub fn is_course_id(value: &str) -> bool {
    COURSE_IDS.contains(&value)
}
