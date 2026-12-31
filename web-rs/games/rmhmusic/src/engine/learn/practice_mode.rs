//! `learn/practice-mode.ts`: Learning or Test. The page keeps the current one and stores it (as a JSON string).

kit::names!(PracticeMode { Learning = "learning", Test = "test" });

pub const PRACTICE_MODES: [PracticeMode; 2] = [PracticeMode::Learning, PracticeMode::Test];
pub const DEFAULT_PRACTICE_MODE: PracticeMode = PracticeMode::Learning;
pub const PRACTICE_MODE_STORAGE_KEY: &str = "rmhmusic-practice-mode";

impl PracticeMode {
    pub fn parse(word: &str) -> Option<Self> {
        PRACTICE_MODES.into_iter().find(|m| m.word() == word)
    }
}

pub fn is_practice_mode(v: &str) -> bool {
    PracticeMode::parse(v).is_some()
}
