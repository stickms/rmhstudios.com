//! `gen/world-types.ts`. Words the server writes (an emotion, a tone, a place) stay as they are written, so that a new
//! one does not close a save.

use kit::json::Raw;

use crate::engine::data::{BANKS, under};
use crate::engine::json::{Ordered, record};

/// The speaker who is the player, talking aloud.
pub const MC_SPEAKER: &str = "__mc__";
pub const WORLD_SCHEMA_VERSION: f64 = 1.0;

/// Any word for a feeling as one of the sixteen there are faces for.
pub fn normalize_emotion(raw: &str) -> &'static str {
    let word = raw.to_lowercase();
    let word = word.trim();
    if let Some(known) = BANKS.emotions.0.iter().find(|e| e.0 == word) {
        return known.0;
    }
    under(BANKS.aliases.0, word).map_or("neutral", |to| to.0)
}

record!(Character {
    "id" id: String,
    "name" name: String,
    "fullName" full_name: String,
    "pronouns" pronouns: String,
    "age" age: f64,
    "role" role: String,
    "archetype" archetype: String,
    "personality" personality: String,
    "speechStyle" speech_style: String,
    "background" background: String,
    "secret" secret: String,
    "fear" fear: String,
    "dream" dream: String,
    "relationToMC" relation_to_mc: String,
    "emotionalDefault" emotional_default: String,
    "packId" pack_id: String,
    "color" color: String,
    "accentColor" accent_color: String,
    "romanceable" romanceable: bool,
});

record!(Beat {
    "act" act: f64,
    "title" title: String,
    "emotionalGoal" emotional_goal: String,
    "focus" focus: Vec<String>,
});

record!(RoutePlan {
    "totalChapters" total_chapters: f64,
    "actCount" act_count: f64,
    "beats" beats: Vec<Beat>,
});

record!(Mc {
    "name" name: String,
    "pronouns" pronouns: String,
    "attraction" attraction: Option<String> [Option::is_none],
    "premise" premise: String,
    "situation" situation: String,
});

record!(World {
    "schema" schema: f64,
    "seed" seed: String,
    "mcPrompt" mc_prompt: String,
    "source" source: String,
    "title" title: String,
    "tagline" tagline: String,
    "premise" premise: String,
    "setting" setting: String,
    "toneTags" tone_tags: Vec<String>,
    "motifs" motifs: Vec<String>,
    "environments" environments: Vec<String>,
    "mc" mc: Mc,
    "characters" characters: Vec<Character>,
    "routePlan" route_plan: RoutePlan,
    "createdAt" created_at: f64,
});

impl World {
    pub fn character(&self, id: &str) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }
}

record!(Choice {
    "text" text: String,
    "tone" tone: String,
    "direction" direction: Option<String> [Option::is_none],
    "affinity" affinity: Option<Ordered<f64>> [Option::is_none],
    "flags" flags: Option<Ordered<Raw>> [Option::is_none],
});

record!(Node {
    "id" id: String,
    "speaker" speaker: Option<String>,
    "text" text: String,
    "emotion" emotion: Option<String> [Option::is_none],
    "choices" choices: Option<Vec<Choice>> [Option::is_none],
});

record!(GenScene {
    "id" id: String,
    "environment" environment: String,
    "timeOfDay" time_of_day: String,
    "charactersPresent" characters_present: Vec<String>,
    "nodes" nodes: Vec<Node>,
});

record!(GenChapter {
    "index" index: f64,
    "act" act: f64,
    "title" title: String,
    "subtitle" subtitle: String,
    "emotionalGoal" emotional_goal: String,
    "scenes" scenes: Vec<GenScene>,
    "source" source: String,
    "partial" partial: Option<bool> [Option::is_none],
});

impl GenChapter {
    pub fn is_partial(&self) -> bool {
        self.partial == Some(true)
    }
}

record!(ActPlan {
    "act" act: f64,
    "goal" goal: String,
    "endpoint" endpoint: String,
    "focusArc" focus_arc: String,
});

record!(ChapterBeat {
    "index" index: f64,
    "act" act: f64,
    "dramaticQuestion" dramatic_question: String,
    "plant" plant: Vec<String>,
    "payoff" payoff: Vec<String>,
    "intent" intent: String,
});

record!(ArcOutline {
    "acts" acts: Vec<ActPlan>,
    "chapters" chapters: Vec<ChapterBeat>,
    "source" source: String,
});

record!(LedgerEntry {
    "index" index: f64,
    "summary" summary: String,
    "revealed" revealed: Vec<String>,
    "threadsOpened" threads_opened: Vec<String>,
    "threadsClosed" threads_closed: Vec<String>,
    "relationshipShifts" relationship_shifts: Vec<String>,
    "facts" facts: Vec<String>,
});
