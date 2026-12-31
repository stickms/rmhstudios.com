//! `gen/bible.ts`: a world's fixed facts, for a prompt.

use super::world::World;
use crate::engine::json::number;

pub fn render(world: &World) -> String {
    let cast = world
        .characters
        .iter()
        .map(|c| {
            [
                "- id=",
                &c.id,
                " | NAME=",
                &c.name,
                " (",
                &c.full_name,
                ") | ",
                &c.pronouns,
                " | age ",
                &number(c.age),
                " | ",
                &c.archetype,
                ", ",
                &c.role,
                ". Voice: ",
                &c.speech_style,
                " Personality: ",
                &c.personality,
                " Secret: ",
                &c.secret,
                " Fear: ",
                &c.fear,
                " Dream: ",
                &c.dream,
            ]
            .concat()
        })
        .collect::<Vec<_>>()
        .join("\n");
    [
        "STORY BIBLE (authoritative — these facts are FIXED):\nTITLE: \"",
        &world.title,
        "\". PREMISE: ",
        &world.premise,
        "\nSETTING: ",
        &world.setting,
        "\nTONE: ",
        &world.tone_tags.join(", "),
        ". MOTIFS: ",
        &world.motifs.join(", "),
        ".\nPLAYER (the MC, written in second person): ",
        &world.mc.premise,
        "\nCAST (refer to characters ONLY by these exact names and ids):\n",
        &cast,
        "\nALLOWED environments: ",
        &world.environments.join(", "),
        ".\nRULES: Never rename a character. Never change a character's pronouns, age, or established secret/fear. \
         Keep each character flawlessly in their established voice. Never contradict an established fact from the \
         bible or the story-so-far. Never assume the player's name or gender — address them by the literal token {mc} \
         and use {they}/{them}/{their} for their pronouns.",
    ]
    .concat()
}
