//! The shapes of `data/*.json`, which `tables.ts` takes from the TypeScript game. A field that is new there stops the
//! build.

use kit::data::{List, Text};
use serde::Deserialize;

/// Names with their numbers, in the order the game has them.
pub type Numbers = List<(Text, f64)>;
/// Names with words, in the order the game has them.
pub type Pairs = List<(Text, Text)>;

macro_rules! tables {
    ($($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $field:ident: $kind:ty),+ $(,)? })+) => {$(
        $(#[$doc])*
        #[derive(Debug, Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $($(#[$about])* pub $field: $kind),+ }
    )+};
}

tables! {
    WordRow {
        id: Text,
        text: Text,
        syllables: f64,
        part_of_speech: Text,
        /// In the order of [`super::scoring::TAGS`].
        tags: [f64; 10],
        categories: List<Text>,
        rhyme_group: Text,
        stress_pattern: Text,
        #[serde(default)]
        is_rare: Option<bool>,
        #[serde(default)]
        is_profound: Option<bool>,
        #[serde(default)]
        is_sensory: Option<bool>,
        #[serde(default)]
        is_musical: Option<bool>,
        #[serde(default)]
        is_weird: Option<bool>,
    }

    Cast {
        characters: List<Character>,
        affinity_levels: List<f64>,
    }
    Character {
        id: Text,
        names: Names,
        surname: Text,
        default_presentation: Text,
        age: f64,
        role: Text,
        poetic_school: Text,
        archetype: Text,
        color: Text,
        accent_color: Text,
        preferences: Numbers,
        loved_word_categories: List<Text>,
        hated_word_categories: List<Text>,
        background: Text,
        secret: Text,
        fear: Text,
        dream: Text,
        unlock_condition: Text,
        signature_poem: Text,
        expressions: List<Text>,
    }
    Names {
        feminine: Name,
        masculine: Name,
        nonbinary: Name,
    }
    Name {
        first: Text,
        nickname: Text,
        pronouns: Text,
    }

    Progress {
        chapters: List<ChapterInfo>,
        routes: List<Route>,
        endings: List<Ending>,
    }
    ChapterInfo {
        id: Text,
        act: f64,
        number: f64,
        title: Text,
    }
    Route {
        id: Text,
        character_id: Text,
        name: Text,
        description: Text,
        chapters: List<Text>,
    }
    Ending {
        id: Text,
        name: Text,
        route: Text,
        description: Text,
    }

    Chapter {
        id: Text,
        title: Text,
        subtitle: Text,
        scenes: List<Scene>,
        /// The scenes after the puzzle.
        post: List<Scene>,
        /// As JSON, which the state holds it as.
        puzzle: Option<Text>,
        puzzle_categories: List<Text>,
    }
    Scene {
        id: Text,
        background: Text,
        time_of_day: Text,
        #[serde(default)]
        bgm: Option<Text>,
        characters_present: List<Text>,
        dialogue_nodes: List<DialogueNode>,
    }
    DialogueNode {
        id: Text,
        speaker: Option<Text>,
        text: Text,
        #[serde(default)]
        expression: Option<Text>,
        #[serde(default)]
        animation: Option<Text>,
        #[serde(default)]
        choices: Option<List<DialogueChoice>>,
    }
    DialogueChoice {
        text: Text,
        #[serde(rename = "type")]
        kind: Text,
        affinity: Numbers,
        /// Each value as JSON.
        flags: Pairs,
    }

    Sprites {
        packs: List<Pack>,
        legacy: List<LegacyPack>,
        /// The files each character of the written story has.
        files: List<(Text, List<Text>)>,
        expressions: List<(Text, Pairs)>,
        hoshiko_files: List<Text>,
        hoshiko: Pairs,
    }
    Pack {
        id: Text,
        name: Text,
        /// The folder under `/sprites/versecraft/`, with its `/`.
        url: Text,
        ext: Text,
        face: Text,
        presentation: Text,
        age: Text,
        hair_color: Text,
        hair_style: Text,
        accent: Text,
        emotions: Pairs,
    }
    LegacyPack {
        id: Text,
        name: Text,
        description: Text,
    }

    Banks {
        settings: List<Setting>,
        names: FirstNames,
        surnames: List<Text>,
        archetypes: List<Archetype>,
        secrets: List<Text>,
        fears: List<Text>,
        dreams: List<Text>,
        speech_styles: List<Text>,
        code_words: List<Text>,
        pronouns: List<(Text, Pronouns)>,
        emotions: List<Text>,
        aliases: Pairs,
    }
    Setting {
        id: Text,
        keywords: List<Text>,
        title: Text,
        premise: Text,
        setting: Text,
        environments: List<Text>,
        roles: List<Text>,
        motifs: List<Text>,
        tone_tags: List<Text>,
    }
    FirstNames {
        feminine: List<Text>,
        masculine: List<Text>,
        neutral: List<Text>,
    }
    Archetype {
        name: Text,
        personality: Text,
        emotional_default: Text,
    }
    Pronouns {
        subject: Text,
        object: Text,
        possessive: Text,
        possessive_pronoun: Text,
        reflexive: Text,
        contraction_be: Text,
        contraction_have: Text,
        plural: bool,
    }

    Lines {
        arcs: List<List<Arc>>,
        spoken: List<(Text, List<Text>)>,
        actions: List<Text>,
        weather: List<(Text, List<Text>)>,
        prompts: List<Text>,
        heavy: List<Choice>,
        light: List<Choice>,
        chase: List<Choice>,
        mc: McLines,
        arrivals: List<Text>,
        turns: List<Text>,
        closes: List<Text>,
        relations: List<Text>,
        taglines: List<Text>,
    }
    Arc {
        title: Text,
        goal: Text,
    }
    Choice {
        text: Text,
        tone: Text,
        direction: Text,
        affinity: Numbers,
        flags: Pairs,
    }
    McLines {
        intro: List<Text>,
        light: List<Text>,
        heavy: List<Text>,
    }

    Craft {
        system: Text,
        format: Text,
        prose: Text,
        setting: Text,
        choice: Text,
        repetition: Text,
        directives: Text,
    }

    Scenery {
        backgrounds: List<(Text, Background)>,
        variants: List<(Text, Pairs)>,
        filters: Pairs,
        generated_filters: Pairs,
        player_color: Text,
        screen_stack_max: f64,
    }
    Background {
        image: Text,
        fallback: Text,
    }
}
