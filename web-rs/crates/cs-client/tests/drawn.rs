//! What is drawn of a match, with a made-up model in the place of each published one.

use cs_client::render::{CsViewModel, make, preload, set_items};
use serde_json::Value;
use source_cs::constants::{CS_TEAM_CT, CS_TEAM_T, VM_FIRE};
use source_cs::data::WeaponTable;
use source_formats::model::{ActivityChoice, Bone, Clip, Material, Mesh, Model, SeqLayer, SequenceDesc};
use source_render::entities::common::{EntityState, NetValue};
use source_render::entities::draw::{DrawList, ModelDraw};
use source_render::entities::game::{GameData, WeaponLook};
use source_render::entities::model_asset::{ModelAsset, ModelIndexEntry};
use source_render::entities::player_renderer::DeathNotice;
use source_render::entities::renderer::{EntityRenderer, FrameInfo};
use source_render::entities::viewmodel::ViewModelInput;
use source_render::particle_library::ParticleLibrary;
use source_render::particles::EffectDraw;
use source_sim::events::{EffectEvent, EffectKind};
use source_sim::{Vec3, game::damage_info::TF_DMG_CUSTOM_HEADSHOT};
use std::collections::HashMap;
use std::sync::Arc;

const KNIFE: i32 = 42;
const AK47: i32 = 7;

fn model(player: bool) -> Model {
    let bone = |name: &str, parent| Bone { name: name.into(), parent, ..Bone::default() };
    let mesh = Mesh {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        joints: vec![[0; 4]; 3],
        weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
        indices: vec![0, 1, 2],
        material: Some(0),
        ..Mesh::default()
    };
    let named = |name: &str, activity: Option<&str>| SequenceDesc {
        name: name.into(),
        fps: 30.0,
        frames: 31.0,
        clips: vec!["step".into()],
        activity: activity.map(Into::into),
        ..SequenceDesc::default()
    };
    let mut sequences = if player {
        vec![
            named("move", None),
            named("run", None),
            named("rifle_aim", None),
            named("rifle_fire", None),
            named("death", Some("ACT_DIE_STAND_HEADSHOT")),
        ]
    } else {
        vec![named("idle", Some("ACT_VM_IDLE")), named("swing", Some("ACT_VM_MISSCENTER"))]
    };
    if player {
        sequences[0].layers =
            vec![SeqLayer { seq: "run".into(), pose: Some("move_blend_run".into()), ..SeqLayer::default() }];
    }
    let mut activities = std::collections::BTreeMap::new();
    for seq in &sequences {
        if let Some(activity) = &seq.activity {
            let choice = ActivityChoice { seq: seq.name.clone(), weight: 1.0 };
            activities.insert(activity.clone(), vec![choice]);
        }
    }
    Model {
        bones: vec![bone("pelvis", None), bone("weapon_hand_r", Some(0))],
        meshes: vec![mesh],
        materials: vec![Material::default()],
        skinned: true,
        clips: vec![Clip { name: "step".into(), fps: 30.0, frames: 31.0, ground_speed: 200.0, ..Clip::default() }],
        sequences,
        activities,
        ..Model::default()
    }
}

/// The models that are drawn, and whether over the world.
#[derive(Default)]
struct Seen(Vec<(String, bool)>);

impl DrawList for Seen {
    fn model(&mut self, draw: ModelDraw) {
        self.0.push((draw.asset.mdl.clone(), draw.viewmodel));
    }
    fn effect(&mut self, _: EffectDraw) {}
}

struct Nothing;

impl GameData for Nothing {
    fn class_model(&self, _: i32) -> Option<String> {
        None
    }
    fn hands_model(&self, _: i32) -> Option<String> {
        None
    }
    fn weapon_look(&self, _: i32, _: i32) -> Option<WeaponLook> {
        None
    }
    fn class_weapon(&self, _: i32, _: usize) -> Option<i32> {
        None
    }
    fn vm_activity_name(&self, _: i32) -> Option<String> {
        None
    }
}

struct Match {
    renderer: EntityRenderer<ParticleLibrary>,
    items: Arc<WeaponTable>,
    time: f64,
}

impl Match {
    fn new() -> Self {
        let items = concat!(env!("CARGO_MANIFEST_DIR"), "/../source-cs/tests/fixtures/weapons.json");
        let mut items: Value = serde_json::from_str(&std::fs::read_to_string(items).unwrap()).unwrap();
        for (name, item) in items["items"].as_object_mut().unwrap() {
            item["model_player"] = ["models/weapons/v_", name, ".mdl"].concat().into();
            item["model_world"] = ["models/weapons/w_", name, ".mdl"].concat().into();
        }
        let items = Arc::new(WeaponTable::from_json(&items.to_string()).unwrap());
        set_items(items.clone());
        let mut renderer = EntityRenderer::new(None);
        renderer.factory = Some(make);
        renderer.own_view = Some(Box::new(CsViewModel::default()));
        let mut it = Self { renderer, items, time: 0.0 };
        preload(&mut it.renderer.models, false);
        let mut names = it.renderer.models.take_wanted();
        let ak47 = &it.items.by_defindex(AK47).unwrap().world_model;
        names.push(ak47.replace(".mdl", "_dropped.mdl"));
        it.renderer
            .models
            .set_index(names.iter().map(|name| (name.clone(), ModelIndexEntry::default())).collect::<HashMap<_, _>>());
        for name in names {
            let asset = ModelAsset::new(&name, model(name.contains("custom_player")));
            it.renderer.models.insert(&name, Some(asset));
        }
        it
    }

    fn frame(&mut self, states: &[EntityState], hand: Option<&ViewModelInput>) -> Vec<(String, bool)> {
        self.time += 0.02;
        let info = FrameInfo { time: self.time, dt: 0.02, local_player: 9, first_person: true, ..FrameInfo::default() };
        self.renderer.frame(info, states.to_vec(), hand, &Nothing, None);
        let mut seen = Seen::default();
        self.renderer.draw(&mut seen);
        seen.0
    }
}

fn state(id: i32, kind: &str, fields: &[(&str, f64)]) -> EntityState {
    let fields = fields.iter().map(|(name, n)| ((*name).to_owned(), NetValue::Number(*n))).collect();
    EntityState { id, kind: kind.into(), fields, ..EntityState::default() }
}

fn player(id: i32, team: i32, life: f64, fields: &[(&str, f64)]) -> EntityState {
    let mut s = state(id, "cs_player", fields);
    s.fields.insert("team".into(), NetValue::Number(team.into()));
    s.fields.insert("lifeState".into(), NetValue::Number(life));
    s.fields.insert("weaponName".into(), NetValue::Text("weapon_ak47".into()));
    s
}

#[test]
fn players_live_with_their_weapon_and_die() {
    let mut it = Match::new();
    let ak47 = it.items.by_defindex(AK47).unwrap().world_model.clone();
    let alive = |shots: f64| {
        [player(1, CS_TEAM_T, 0.0, &[("vx", 250.0), ("animEventSeq", shots)]), player(9, CS_TEAM_CT, 0.0, &[])]
    };
    for frame in 0..30 {
        let seen = it.frame(&alive(f64::from(frame / 10)), None);
        // One's own body is not before one's eyes.
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(seen[0].0.contains("tm_phoenix") && seen[1].0 == ak47);
    }
    assert!(it.renderer.attachment(1, "muzzle").is_some());
    let push = EffectEvent {
        kind: EffectKind::Ragdoll,
        entity: Some(1),
        force: Some(Vec3::new(-500.0, 0.0, 0.0)),
        ..EffectEvent::default()
    };
    it.renderer.effect(&push);
    let headshot = DeathNotice { victim: 1, attacker: 9, custom_kill: TF_DMG_CUSTOM_HEADSHOT, ..Default::default() };
    it.renderer.death(&headshot, &Nothing);
    let dead = [player(1, CS_TEAM_T, 2.0, &[])];
    for _ in 0..100 {
        let seen = it.frame(&dead, None);
        assert!(seen.len() == 1 && seen[0].0.contains("tm_phoenix"), "{seen:?}");
    }
    // Back in the game: the new body takes the old one's place, as in the TypeScript.
    assert_eq!(it.frame(&alive(0.0)[..1], None).len(), 2);
}

#[test]
fn what_lies_about_is_drawn_and_an_exploded_bomb_is_not() {
    let mut it = Match::new();
    let things = |exploded: f64| {
        [
            state(3, "cs_dropped_weapon", &[("defindex", AK47.into())]),
            state(4, "cs_planted_c4", &[("exploded", exploded)]),
            state(5, "cs_grenade", &[("kind", 0.0)]),
            state(6, "cs_area", &[("kind", 1.0)]),
        ]
    };
    let seen = it.frame(&things(0.0), None);
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert!(seen[0].0.ends_with("_dropped.mdl") && seen[1].0.contains("w_c4_planted"));
    assert_eq!(it.frame(&things(1.0), None).len(), 2);
}

#[test]
fn the_weapon_in_hand_wears_the_teams_arms() {
    let mut it = Match::new();
    let mut hand = ViewModelInput { team: CS_TEAM_CT, defindex: AK47, visible: true, ..ViewModelInput::default() };
    it.frame(&[], Some(&hand));
    let seen = it.frame(&[], Some(&hand));
    assert!(seen.iter().all(|(_, over)| *over));
    let names: Vec<_> = seen.iter().map(|(name, _)| name.rsplit('/').next().unwrap()).collect();
    assert_eq!(names[1..], ["v_glove_hardknuckle.mdl", "v_sleeve_sas.mdl"]);
    // Another weapon, another team; then a scope.
    (hand.defindex, hand.team, hand.vm_activity, hand.vm_activity_seq) = (KNIFE, CS_TEAM_T, VM_FIRE, 1);
    let seen = it.frame(&[], Some(&hand));
    assert!(seen.len() == 2 && seen[1].0.ends_with("v_glove_fingerless.mdl"), "{seen:?}");
    hand.visible = false;
    assert!(it.frame(&[], Some(&hand)).is_empty() && it.frame(&[], None).is_empty());
}
