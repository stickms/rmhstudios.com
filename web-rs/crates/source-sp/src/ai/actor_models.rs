//! `ai/actor-models.ts`: the actors' classes, and the model each has when its map leaves `model` blank.

pub const ACTOR_CLASSES: [&str; 14] = [
    "npc_citizen",
    "npc_barney",
    "npc_breen",
    "npc_kleiner",
    "npc_vortigaunt",
    "npc_cscanner",
    "npc_strider",
    "npc_pigeon",
    "npc_metropolice",
    "npc_security_camera",
    "npc_combine_camera",
    "generic_actor",
    "cycler_actor",
    "monster_generic",
];

/// "" for a class that has none.
pub fn default_actor_model(classname: &str) -> &'static str {
    match classname {
        "npc_metropolice" => "models/police.mdl",
        "npc_barney" => "models/barney.mdl",
        "npc_breen" => "models/breen.mdl",
        "npc_kleiner" => "models/kleiner.mdl",
        "npc_vortigaunt" => "models/vortigaunt.mdl",
        "npc_cscanner" => "models/combine_scanner.mdl",
        "npc_strider" => "models/combine_strider.mdl",
        "npc_pigeon" => "models/pigeon.mdl",
        "npc_combine_camera" => "models/combine_camera/combine_camera.mdl",
        "npc_security_camera" => "models/props/security_camera.mdl",
        "npc_citizen" => "models/humans/group01/male_01.mdl",
        _ => "",
    }
}
