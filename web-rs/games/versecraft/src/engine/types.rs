//! The state, with the names the save has (`lib/versecraft/types.ts`).

use kit::json::Raw;
use kit::names;

use super::generate::world::{ArcOutline, GenChapter, LedgerEntry, World};
use super::json::{Ordered, record};

names!(Screen {
    Menu = "menu",
    Settings = "settings",
    WorldSetup = "world_setup",
    Dialogue = "dialogue",
    GenPoem = "gen_poem",
    Cast = "cast",
    Complete = "complete",
    PuzzleWordSelect = "puzzle_word_select",
    PuzzleLineArrange = "puzzle_line_arrange",
    Presentation = "presentation",
    Summary = "summary",
    Journal = "journal",
    Save = "save",
    Load = "load",
    Progress = "progress",
});

#[allow(clippy::derivable_impls)] // `names!` has no place for `#[default]`.
impl Default for Screen {
    fn default() -> Self {
        Screen::Menu
    }
}

record!(Affinity {
    "affinity" affinity: f64,
    "romance" romance: f64,
    "level" level: f64,
    "romanceLevel" romance_level: f64,
    "poemsShared" poems_shared: f64,
    "poemsLoved" poems_loved: f64,
    "poemsHated" poems_hated: f64,
    "routeStarted" route_started: bool,
    "routeCompleted" route_completed: bool,
});

record!(Settings {
    "playerName" player_name: String,
    "playerPronouns" player_pronouns: String,
    "customPronouns" custom_pronouns: Option<String> [Option::is_none],
    "attraction" attraction: Option<String> [Option::is_none],
    "characterPresentations" character_presentations: Ordered<String>,
    "spritePack" sprite_pack: Option<String> [Option::is_none],
    "textSpeed" text_speed: String,
    "musicVolume" music_volume: f64,
    "sfxVolume" sfx_volume: f64,
    "matureDefault" mature_default: Option<bool> [Option::is_none],
    "reducedMotion" reduced_motion: Option<bool> [Option::is_none],
});

record!(Word {
    "id" id: String,
    "text" text: String,
    "syllables" syllables: f64,
    "partOfSpeech" part_of_speech: String,
    "tags" tags: Ordered<f64>,
    "categories" categories: Vec<String>,
    "rhymeGroup" rhyme_group: String,
    "stressPattern" stress_pattern: String,
    "isRare" is_rare: Option<bool> [Option::is_none],
    "isProfound" is_profound: Option<bool> [Option::is_none],
    "isSensory" is_sensory: Option<bool> [Option::is_none],
    "isMusical" is_musical: Option<bool> [Option::is_none],
    "isWeird" is_weird: Option<bool> [Option::is_none],
});

record!(PoemLine {
    "id" id: String,
    "text" text: String,
    "flowsWellAfter" flows_well_after: Vec<String>,
    "flowsWellBefore" flows_well_before: Vec<String>,
    "clashesWith" clashes_with: Vec<String>,
    "strongOpener" strong_opener: bool,
    "strongCloser" strong_closer: bool,
    "emotionalIntensity" emotional_intensity: f64,
    "toneShift" tone_shift: f64,
});

record!(
    /// Either kind of puzzle: one of words has `word_pool`, one of lines has `lines`.
    Puzzle {
    "id" id: String,
    "chapter" chapter: Option<String> [Option::is_none],
    "theme" theme: String,
    "promptText" prompt_text: String,
    "requiredWordCount" required_word_count: Option<f64> [Option::is_none],
    "wordPool" word_pool: Option<Vec<Word>> [Option::is_none],
    "bonuses" bonuses: Option<Raw> [Option::is_none],
    "lines" lines: Option<Vec<PoemLine>> [Option::is_none],
    "optimalOrders" optimal_orders: Option<Vec<Vec<String>>> [Option::is_none],
    "scoringMode" scoring_mode: Option<String> [Option::is_none],
});

record!(CharacterScore {
    "score" score: f64,
    "grade" grade: String,
    "affinityChange" affinity_change: f64,
    "reaction" reaction: String,
});

record!(PoemScore {
    "score" score: f64,
    "grade" grade: String,
    "characterScores" character_scores: Ordered<CharacterScore>,
    "bonuses" bonuses: Vec<String>,
});

record!(PoemRecord {
    "id" id: String,
    "words" words: Vec<String>,
    "text" text: String,
    "timestamp" timestamp: f64,
    "chapter" chapter: String,
    "puzzleType" puzzle_type: String,
    "scores" scores: Ordered<f64>,
    "grade" grade: String,
});

record!(ChoiceEntry {
    "chapter" chapter: f64,
    "tone" tone: String,
    "text" text: String,
    "direction" direction: Option<String> [Option::is_none],
});

record!(GenPoem {
    "prompt" prompt: String,
    "characterId" character_id: String,
    "characterName" character_name: String,
    "words" words: Vec<Word>,
});

record!(
    /// The store's data: the TypeScript `GameState` and what the store holds beside it, which its saves have too.
    State {
        "screen" screen: Screen,
        "screenStack" screen_stack: Vec<Screen>,
        "currentChapter" current_chapter: String,
        "currentSceneIndex" current_scene_index: i64,
        "currentDialogueIndex" current_dialogue_index: i64,
        "completedChapters" completed_chapters: Vec<String>,
        "storyFlags" story_flags: Ordered<Raw>,
        "affinity" affinity: Ordered<Affinity>,
        "settings" settings: Settings,
        "poemHistory" poem_history: Vec<PoemRecord>,
        "currentPuzzle" current_puzzle: Option<Puzzle>,
        "currentPoemScore" current_poem_score: Option<PoemScore>,
        "selectedWords" selected_words: Vec<String>,
        "arrangedLineIds" arranged_line_ids: Vec<String>,
        "playtime" playtime: f64,
        "gameStarted" game_started: bool,
        "totalPoemsWritten" total_poems_written: f64,
        "mode" mode: String,
        "seed" seed: String,
        "mcPrompt" mc_prompt: String,
        "world" world: Option<World>,
        "generatedChapters" generated_chapters: Ordered<GenChapter>,
        "currentChapterIndex" current_chapter_index: i64,
        "genChoiceLog" gen_choice_log: Vec<ChoiceEntry>,
        "ledger" ledger: Vec<LedgerEntry>,
        "outline" outline: Option<ArcOutline>,
        "genLoading" gen_loading: bool,
        "currentGenPoem" current_gen_poem: Option<GenPoem>,
        "isLoggedIn" is_logged_in: bool,
        "isSyncing" is_syncing: bool,
    }
);
