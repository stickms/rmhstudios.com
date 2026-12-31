//! The writer that needs no server (`gen/fallback.ts`), draw for draw: the same seed is the same story in both.

use kit::data::Text;
use kit::json::Raw;

use super::world::*;
use crate::engine::data::{BANKS, LINES, under};
use crate::engine::json::{Ordered, number, raw};
use crate::engine::rng::{Rng, is_space};
use crate::engine::sprites::{self, Assigner};
use crate::engine::tables::{self, Setting};

const PRESENTATIONS: [&str; 3] = ["she/her", "he/him", "they/them"];
const TOTAL_CHAPTERS: f64 = 26.0;
const ACT_COUNT: usize = 5;
const TIMES: [&str; 4] = ["morning", "afternoon", "evening", "night"];

fn owned(list: &[Text]) -> Vec<String> {
    list.iter().map(|t| t.0.to_owned()).collect()
}

fn one<'a>(rng: &mut Rng, list: &'a [Text]) -> &'a str {
    rng.pick(list).map_or("", |t| t.0)
}

/// A line with what `@…@` stands for.
fn fill(line: &str, with: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match with.iter().find(|(mark, _)| rest.starts_with(mark)) {
            Some((mark, value)) => {
                out.push_str(value);
                rest = &rest[mark.len()..];
            }
            None => {
                out.push('@');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn cap(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn pick_setting(rng: &mut Rng, prompt: &str) -> &'static Setting {
    let low = prompt.to_lowercase();
    let all = BANKS.settings.0;
    let matched: Vec<&Setting> = all.iter().filter(|s| s.keywords.iter().any(|k| low.contains(k.0))).collect();
    match rng.pick(&matched).copied() {
        Some(setting) => setting,
        None => rng.pick(all).unwrap_or(&all[0]),
    }
}

fn route_plan(rng: &mut Rng, characters: &[Character]) -> RoutePlan {
    let ids: Vec<String> = characters.iter().map(|c| c.id.clone()).collect();
    let mut beats = Vec::new();
    for (act, arcs) in LINES.arcs.0.iter().take(ACT_COUNT).enumerate() {
        for arc in arcs.iter() {
            beats.push(Beat {
                act: (act + 1) as f64,
                title: arc.title.0.to_owned(),
                emotional_goal: arc.goal.0.to_owned(),
                focus: rng.sample(&ids, ids.len().min(2)),
                ..Default::default()
            });
        }
    }
    RoutePlan { total_chapters: TOTAL_CHAPTERS, act_count: ACT_COUNT as f64, beats, ..Default::default() }
}

/// The world of a seed. `name` is "You" and `pronouns` "they/them" where the TypeScript leaves them out.
pub fn world(seed: &str, prompt: &str, name: &str, pronouns: &str) -> World {
    let mut rng = Rng::new(&["world|", seed, "|", prompt].concat());
    let setting = pick_setting(&mut rng, prompt);
    let mut assigner = Assigner::default();
    let count = rng.int(4, 5) as usize;
    let mut used_names: Vec<&str> = Vec::new();
    let mut used_archetypes: Vec<i64> = Vec::new();
    let mut used_roles: Vec<i64> = Vec::new();
    let mut characters = Vec::new();

    for i in 0..count {
        let pronouns = *rng.pick(&PRESENTATIONS).unwrap_or(&"they/them");
        let names = match pronouns {
            "she/her" => BANKS.names.feminine.0,
            "he/him" => BANKS.names.masculine.0,
            _ => BANKS.names.neutral.0,
        };
        let mut first = one(&mut rng, names);
        for _ in 0..6 {
            if !used_names.contains(&first) {
                break;
            }
            first = one(&mut rng, names);
        }
        used_names.push(first);

        let distinct = |rng: &mut Rng, len: usize, used: &mut Vec<i64>| {
            let mut at = rng.int(0, len as i64 - 1);
            for _ in 0..6 {
                if !used.contains(&at) {
                    break;
                }
                at = rng.int(0, len as i64 - 1);
            }
            used.push(at);
            at as usize
        };
        let archetype = &BANKS.archetypes[distinct(&mut rng, BANKS.archetypes.len(), &mut used_archetypes)];
        let role = distinct(&mut rng, setting.roles.len(), &mut used_roles);

        // The last one is often an older mentor.
        let mature = i == count - 1 && rng.bool(0.45);
        let pack = assigner.assign(&mut rng, pronouns, mature);
        let id = ["c", &number((i + 1) as f64), "_", &first.to_lowercase()].concat();
        characters.push(Character {
            id,
            name: first.to_owned(),
            full_name: [first, " ", one(&mut rng, BANKS.surnames.0)].concat(),
            pronouns: pronouns.to_owned(),
            age: (if mature { rng.int(31, 44) } else { rng.int(18, 23) }) as f64,
            role: setting.roles.get(role).map_or("", |r| r.0).to_owned(),
            archetype: archetype.name.0.to_owned(),
            personality: archetype.personality.0.to_owned(),
            speech_style: one(&mut rng, BANKS.speech_styles.0).to_owned(),
            background: ["Came to ", setting.title.0, " carrying more than they let on."].concat(),
            secret: ["Secretly ", one(&mut rng, BANKS.secrets.0), "."].concat(),
            fear: ["Afraid of ", one(&mut rng, BANKS.fears.0), "."].concat(),
            dream: ["Dreams ", one(&mut rng, BANKS.dreams.0), "."].concat(),
            relation_to_mc: if i == 0 {
                "the first to welcome you in".to_owned()
            } else {
                one(&mut rng, LINES.relations.0).to_owned()
            },
            emotional_default: normalize_emotion(&archetype.emotional_default).to_owned(),
            pack_id: pack.id.0.to_owned(),
            color: pack.accent.0.to_owned(),
            accent_color: sprites::pack(&pack.id).map_or("#e0c890", |p| p.accent.0).to_owned(),
            romanceable: !mature,
            ..Default::default()
        });
    }

    let tagline = one(&mut rng, LINES.taglines.0).to_owned();
    let mut motifs = rng.shuffle(setting.motifs.0).iter().map(|m| m.0.to_owned()).collect::<Vec<_>>();
    motifs.truncate(3);
    let trimmed = prompt.trim();
    let plan = route_plan(&mut rng, &characters);
    World {
        schema: WORLD_SCHEMA_VERSION,
        seed: seed.to_owned(),
        mc_prompt: prompt.to_owned(),
        source: "fallback".to_owned(),
        title: setting.title.0.to_owned(),
        tagline,
        premise: setting.premise.0.to_owned(),
        setting: setting.setting.0.to_owned(),
        tone_tags: owned(&setting.tone_tags),
        motifs,
        environments: owned(&setting.environments),
        mc: Mc {
            name: name.to_owned(),
            pronouns: pronouns.to_owned(),
            premise: if trimmed.is_empty() {
                "You are a college student who has been drifting, looking for somewhere that feels like yours."
                    .to_owned()
            } else {
                ["You are ", trimmed].concat()
            },
            situation: [
                "On an ordinary afternoon, you cross paths with ",
                setting.title.0,
                ", and nothing after stays ordinary.",
            ]
            .concat(),
            ..Default::default()
        },
        characters,
        route_plan: plan,
        created_at: 0.0,
        rest: Ordered::default(),
    }
}

// ── Chapters ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// The beat of a chapter, spread over the acts.
pub fn beat_for(world: &World, index: f64) -> Beat {
    let beats = &world.route_plan.beats;
    let ratio = index / world.route_plan.total_chapters.max(1.0);
    let at = (ratio * beats.len() as f64).floor().max(0.0) as usize;
    beats.get(at.min(beats.len().saturating_sub(1))).cloned().unwrap_or_default()
}

fn mood_emotion(goal: &str, mut rng: Rng) -> &'static str {
    let g = goal.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| g.contains(w));
    let pool: [&str; 3] = if has(&["joy", "warm", "good"]) {
        ["happy", "joyful", "confident"]
    } else if has(&["hurt", "conflict", "fracture", "tension"]) {
        ["angry", "hurt", "annoyed"]
    } else if has(&["grief", "secret", "bare", "bittersweet"]) {
        ["sad", "crying", "hurt"]
    } else if has(&["intimacy", "confession", "repair"]) {
        ["blush", "nervous", "happy"]
    } else {
        ["neutral", "thoughtful", "nervous"]
    };
    rng.pick(&pool).copied().unwrap_or("neutral")
}

/// One not yet used in this chapter, while there is one.
fn pick_unique(pool: &[String], rng: &mut Rng, used: &mut Vec<String>) -> String {
    let fresh: Vec<&String> = pool.iter().filter(|p| !used.contains(p)).collect();
    let chosen = match rng.pick(&fresh) {
        Some(line) => (*line).clone(),
        None => rng.pick(pool).cloned().unwrap_or_default(),
    };
    if !used.contains(&chosen) {
        used.push(chosen.clone());
    }
    chosen
}

fn filled(list: &[Text], with: &[(&str, &str)]) -> Vec<String> {
    list.iter().map(|line| fill(line.0, with)).collect()
}

fn mood_lines(table: &'static [(Text, kit::data::List<Text>)], mood: &str) -> &'static [Text] {
    under(table, mood).or_else(|| under(table, "neutral")).map_or(&[], |l| l.0)
}

fn character_line(mood: &str, motif: &str, rng: Rng, used: &mut Vec<String>) -> String {
    let mut rng = rng;
    // `{mc}` is for `personalize`: the marks in the table stand for the same.
    let lines = filled(mood_lines(LINES.spoken.0, mood), &[("@mc@", "{mc}"), ("@motif@", motif)]);
    pick_unique(&lines, &mut rng, used)
}

/// Without the full stops and spaces at its end.
fn trim_end_stops(text: &str) -> &str {
    text.trim_end_matches(|c| c == '.' || is_space(c))
}

fn action_beat(c: &Character, mut rng: Rng, used: &mut Vec<String>) -> String {
    let fear = c.fear.to_lowercase();
    let fear = match fear.strip_prefix("afraid of ") {
        Some(rest) => ["the fear of ", rest].concat(),
        None => fear,
    };
    let dream = c.dream.to_lowercase();
    let with = [("@name@", c.name.as_str()), ("@fear@", trim_end_stops(&fear)), ("@dream@", trim_end_stops(&dream))];
    pick_unique(&filled(LINES.actions.0, &with), &mut rng, used)
}

fn narration(env: &str, mood: &str, motif: &str, world: &World, mut rng: Rng, used: &mut Vec<String>) -> String {
    let place = env.replace('_', " ");
    let capital = cap(motif);
    let with = [("@place@", place.as_str()), ("@Motif@", &capital), ("@motif@", motif), ("@title@", &world.title)];
    pick_unique(&filled(mood_lines(LINES.weather.0, mood), &with), &mut rng, used)
}

fn choice_of(from: &tables::Choice, with: &[(&str, &str)]) -> Choice {
    let mut affinity: Ordered<f64> = Ordered::default();
    for (id, change) in from.affinity.iter() {
        affinity.insert(&fill(id.0, with), *change);
    }
    let mut flags: Ordered<Raw> = Ordered::default();
    for (key, value) in from.flags.iter() {
        flags.insert(key.0, raw(&fill(value.0, with)));
    }
    Choice {
        text: fill(&from.text, with),
        tone: from.tone.0.to_owned(),
        direction: Some(fill(&from.direction, with)),
        affinity: Some(affinity),
        flags: Some(flags),
        ..Default::default()
    }
}

fn last_move(choice: &Choice) -> String {
    choice
        .flags
        .as_ref()
        .and_then(|f| f.get("last_move"))
        .and_then(crate::engine::json::read::<String>)
        .unwrap_or_else(|| "undefined".to_owned())
}

fn make_choice(
    speaker: &Character,
    mood: &str,
    mut rng: Rng,
    used: &mut Vec<String>,
    used_moves: &mut Vec<String>,
    others: &[&Character],
) -> (String, Vec<Choice>) {
    let heavy = matches!(mood, "sad" | "crying" | "hurt" | "afraid" | "angry");
    let prompt = pick_unique(&filled(LINES.prompts.0, &[("@name@", &speaker.name)]), &mut rng, used);
    let other = others.iter().find(|o| o.id != speaker.id);
    let mut with = vec![("@name@", speaker.name.as_str()), ("@id@", speaker.id.as_str())];
    if let Some(other) = other {
        with.extend([("@other@", other.name.as_str()), ("@oid@", other.id.as_str())]);
    }
    let pool: Vec<Choice> =
        if heavy { LINES.heavy.iter() } else { LINES.light.iter() }.map(|c| choice_of(c, &with)).collect();
    let wholesome = |c: &Choice| c.affinity.as_ref().is_none_or(|a| a.iter().all(|(_, v)| *v >= 0.0));
    let chase = if other.is_some() { LINES.chase.0 } else { &[] };
    let spicy: Vec<Choice> =
        pool.iter().filter(|c| !wholesome(c)).cloned().chain(chase.iter().map(|c| choice_of(c, &with))).collect();
    let good: Vec<Choice> = pool.iter().filter(|c| wholesome(c)).cloned().collect();
    let unused = |list: &[Choice], moves: &[String]| -> Vec<Choice> {
        list.iter().filter(|c| !moves.contains(&last_move(c))).cloned().collect()
    };
    let fresh = unused(&good, used_moves);
    let mut picks = rng.sample(if fresh.len() >= 2 { &fresh } else { &good }, 2);
    let fresh = unused(&spicy, used_moves);
    picks.extend(rng.sample(if fresh.is_empty() { &spicy } else { &fresh }, 1));
    let choices = rng.shuffle(&picks);
    for choice in &choices {
        used_moves.push(last_move(choice));
    }
    (prompt, choices)
}

fn establishment(world: &World, lead: &Character, env: &str, mut rng: Rng) -> Vec<String> {
    let place = env.replace('_', " ");
    let premise = world.mc.premise.as_str();
    // `.replace(/\.\s*$/, '')`
    let premise = premise.trim_end_matches(is_space).strip_suffix('.').unwrap_or(premise);
    let with = [("@name@", lead.name.as_str())];
    vec![
        world.setting.clone(),
        [premise, ". ", &world.mc.situation].concat(),
        ["Today that path leads here: the ", &place, ", where ", &world.title, " keeps its hours."].concat(),
        [
            lead.name.as_str(),
            " — ",
            &lead.role,
            ", ",
            &number(lead.age),
            ", ",
            &lead.archetype.to_lowercase(),
            " — is the first to notice you in the doorway. ",
            &cap(&lead.personality),
            ".",
        ]
        .concat(),
        fill(one(&mut rng, LINES.arrivals.0), &with),
    ]
}

/// The chapter of a world, written here.
pub fn chapter(world: &World, index: f64) -> GenChapter {
    let mut rng = Rng::new(&["chapter|", &world.seed, "|", &number(index)].concat());
    let beat = beat_for(world, index);
    let everyone: Vec<String> = world.characters.iter().map(|c| c.id.clone()).collect();
    let focus: Vec<&Character> = if beat.focus.is_empty() { &everyone } else { &beat.focus }
        .iter()
        .filter_map(|id| world.character(id))
        .collect();
    // A world with no one in it has no story; the TypeScript throws.
    let nobody = Character::default();
    let lead = focus.first().copied().or_else(|| world.characters.first()).unwrap_or(&nobody);
    let second =
        focus.get(1).copied().or_else(|| world.characters.get(1 % world.characters.len().max(1))).unwrap_or(&nobody);
    let at = index.max(0.0) as usize;
    let motif = match world.motifs.get(at % world.motifs.len().max(1)) {
        Some(motif) => motif.clone(),
        None => rng.pick(&world.motifs).cloned().unwrap_or_default(),
    };
    let scene_count = rng.int(3, 4) as usize;
    // Two choices in a chapter: in the first scene and a later one.
    let choice_scenes = [0, (scene_count - 1).min(2)];

    let (mut used_lines, mut used_weather, mut used_actions) = (Vec::new(), Vec::new(), Vec::new());
    let (mut used_turns, mut used_closes, mut used_prompts, mut used_moves) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut scenes = Vec::new();
    let mut seq = 0;
    let index_word = number(index);
    let heavy = |mood: &str| matches!(mood, "sad" | "crying" | "hurt" | "afraid" | "angry");

    for s in 0..scene_count {
        let s_word = number(s as f64);
        let label = |a: &str, b: &str| [a, &s_word, b].concat();
        let env = world.environments.get((at * 2 + s) % world.environments.len().max(1)).cloned().unwrap_or_default();
        let time = TIMES[(at + s) % TIMES.len()];
        let pair = rng.shuffle(&[lead.id.clone(), second.id.clone()]);
        let present: Vec<String> = if s == 1 { vec![pair[0].clone()] } else { pair[..rng.int(1, 2) as usize].to_vec() };
        let speaker = world.character(&present[0]).unwrap_or(lead);
        let other = present.get(1).and_then(|id| world.character(id));
        let mood = mood_emotion(&beat.emotional_goal, rng.fork(&label("m", "")));
        let mut nodes: Vec<Node> = Vec::new();
        let mut push = |nodes: &mut Vec<Node>, speaker: Option<&str>, text: String, emotion: Option<&str>| {
            let id = ["ch", &index_word, "_n", &number(f64::from(seq))].concat();
            seq += 1;
            nodes.push(Node {
                id,
                speaker: speaker.map(str::to_owned),
                text,
                emotion: emotion.map(str::to_owned),
                ..Default::default()
            });
        };
        let me = Some(speaker.id.as_str());

        if index == 0.0 && s == 0 {
            for line in establishment(world, speaker, &env, rng.fork("est")) {
                push(&mut nodes, None, line, None);
            }
        } else {
            let line = narration(&env, mood, &motif, world, rng.fork(&label("n", "")), &mut used_weather);
            push(&mut nodes, None, line, None);
        }
        push(&mut nodes, None, action_beat(speaker, rng.fork(&label("a", "")), &mut used_actions), None);
        let line = character_line(mood, &motif, rng.fork(&label("l", "a")), &mut used_lines);
        push(&mut nodes, me, line, Some(mood));

        if s == 0 {
            let spoken = if index == 0.0 {
                one(&mut rng.fork("mci"), LINES.mc.intro.0)
            } else {
                let pool = if heavy(mood) { LINES.mc.heavy.0 } else { LINES.mc.light.0 };
                one(&mut rng.fork(&["mc", &index_word].concat()), pool)
            };
            push(&mut nodes, Some(MC_SPEAKER), spoken.to_owned(), None);
        }
        if let Some(other) = other {
            let om = mood_emotion(&beat.emotional_goal, rng.fork(&label("o", "m")));
            let line = character_line(om, &motif, rng.fork(&label("o", "l")), &mut used_lines);
            push(&mut nodes, Some(&other.id), line, Some(om));
        }
        let line = character_line(mood, &motif, rng.fork(&label("l", "b")), &mut used_lines);
        push(&mut nodes, me, line, Some(mood));

        if choice_scenes.contains(&s) {
            let others: Vec<&Character> =
                other.into_iter().chain(world.characters.iter()).filter(|c| c.id != speaker.id).collect();
            let (text, choices) =
                make_choice(speaker, mood, rng.fork(&label("p", "")), &mut used_prompts, &mut used_moves, &others);
            push(&mut nodes, None, text, None);
            if let Some(node) = nodes.last_mut() {
                node.choices = Some(choices);
            }
            let line = character_line(mood, &motif, rng.fork(&label("l", "r")), &mut used_lines);
            push(&mut nodes, me, line, Some(mood));
        }

        let turns = filled(LINES.turns.0, &[]);
        push(&mut nodes, None, pick_unique(&turns, &mut rng.fork(&label("t", "")), &mut used_turns), None);
        let cm = mood_emotion(&beat.emotional_goal, rng.fork(&label("c", "m")));
        let line = character_line(cm, &motif, rng.fork(&label("l", "c")), &mut used_lines);
        push(&mut nodes, me, line, Some(cm));
        if let Some(other) = other {
            let line = character_line(mood, &motif, rng.fork(&label("o", "2")), &mut used_lines);
            push(&mut nodes, Some(&other.id), line, Some(mood));
        }
        let closes = filled(LINES.closes.0, &[]);
        push(&mut nodes, None, pick_unique(&closes, &mut rng.fork(&label("z", "")), &mut used_closes), None);

        scenes.push(GenScene {
            id: ["ch", &index_word, "_s", &s_word].concat(),
            environment: env,
            time_of_day: time.to_owned(),
            characters_present: present,
            nodes,
            ..Default::default()
        });
    }

    GenChapter {
        index,
        act: beat.act,
        title: title_case(&beat.title),
        subtitle: ["Act ", &number(beat.act), " — ", &world.title].concat(),
        emotional_goal: beat.emotional_goal,
        scenes,
        source: "fallback".to_owned(),
        partial: None,
        rest: Ordered::default(),
    }
}

/// `.replace(/\b\w/g, upper)`: the first of each run of ASCII letters, digits and `_`.
fn title_case(text: &str) -> String {
    let mut inside = false;
    text.chars()
        .map(|c| {
            let word = c.is_ascii_alphanumeric() || c == '_';
            let out = if word && !inside { c.to_ascii_uppercase() } else { c };
            inside = word;
            out
        })
        .collect()
}
