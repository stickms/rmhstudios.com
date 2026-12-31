//! Lists of the games' own that endpoints check against, as the build knows them (`scripts/web-rs/play-lists.ts`).

#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayLists {
    pub ranked_games: Vec<RankedGame>,
    /// The divisions of a rating, the highest first.
    pub rank_tiers: Vec<RankTier>,
    /// RMHType's curated passages, which the daily challenge draws from.
    pub passages: Vec<Passage>,
    /// Its code snippets, each id as a passage has it (`code-…`).
    pub code_snippets: Vec<Passage>,
    /// The lessons of every keyboard layout, each course in order.
    pub lessons: Vec<Lesson>,
    /// Nightrail's tricks by name.
    pub trick_names: Vec<String>,
    /// The time zones, as `Intl` spells them.
    pub time_zones: Vec<String>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RankedGame {
    pub id: String,
    pub name: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RankTier {
    pub key: String,
    pub label: String,
    pub min: i32,
    pub color: String,
}

#[derive(Clone, serde::Deserialize)]
pub struct Passage {
    pub id: String,
    pub text: String,
    /// `passageTitle`.
    pub title: String,
}

#[derive(Clone, serde::Deserialize)]
pub struct Lesson {
    pub id: String,
    pub layout: String,
    /// The speeds for one, two and three stars.
    pub wpm: [f64; 3],
    pub accuracy: f64,
}
