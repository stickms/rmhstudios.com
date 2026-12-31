//! What is drawn in three dimensions and behind the menus, on `games/gl` (`components/kowloon-knockout/arena/`,
//! `MenuFighters3D.tsx`, `MenuBackdrop.tsx` and `lib/kowloon-knockout/render/`). All of it but the renderer's own
//! calls works in a plain `cargo test`.

use std::sync::LazyLock;

pub mod arena;
pub mod fighter;
pub mod impact;
pub mod rig;
pub mod script;
pub mod stage;
pub mod street;
pub mod tables;

/// The boxing clips, the menu's scripts and the signs' strokes, written by `tables.ts`.
pub static SCENE: LazyLock<tables::Scene> = LazyLock::new(|| {
    use kit::data::{List, Text};
    use tables::{Beat, ClipDef, Frame, Hips, Limb, Pose, Scene, Segment};
    include!(concat!(env!("OUT_DIR"), "/scene.rs"))
});

/// `#ff3366` as three.js reads it.
pub fn color(word: &str) -> u32 {
    u32::from_str_radix(word.trim_start_matches('#'), 16).unwrap_or(0xcccccc)
}

/// Everything drawn, in one store: the models are read once for the match and the menus alike.
pub struct World {
    pub scene: gl::Scene,
    pub library: fighter::Library,
    pub arena: arena::Arena,
    pub menu: stage::Menu,
    pub preview: stage::Preview,
}

impl Default for World {
    fn default() -> Self {
        let mut scene = gl::Scene::new();
        let arena = arena::Arena::new(&mut scene, arena::Tier::default());
        let menu = stage::Menu::new(&mut scene);
        let preview = stage::Preview::new(&mut scene);
        Self { scene, library: fighter::Library::default(), arena, menu, preview }
    }
}

#[cfg(test)]
mod tests {
    use gl::{Node, Scene, Vec3, gltf, vec3};

    use super::fighter::Shown;
    use super::{rig, script};

    fn file(path: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../../public/kowloon/fighter/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn every_fighter_of_a_match_stands_up_from_the_files() {
        let mut world = super::World::default();
        let shown = Shown::of(script::actor(0, crate::engine::Class::JadeDragon, "ybot"));
        let no_other = |_: &str| Some(None);
        let super::World { scene, library, arena, .. } = &mut world;
        // Asked for at the first step, then made from what came.
        for i in 0..3 {
            arena.step(
                scene,
                library,
                &no_other,
                std::slice::from_ref(&shown),
                &[],
                true,
                1.0 / 60.0,
                f64::from(i) * 16.0,
                false,
            );
            if i == 0 {
                for name in ["ybot.glb", "idle.glb", "walk.glb"] {
                    library.loader.arrive(format!("/kowloon/fighter/{name}"), Some(file(name)));
                }
            }
        }
        assert!(arena.fighters[0].is_skinned());
        assert_eq!(arena.plates(scene, 1.6).len(), 1);
    }

    /// A skeleton of a game's naming, standing with its arms out and facing +Z.
    fn skeleton(scene: &mut Scene, root: gl::Id<Node>) {
        let mut bone = |parent, name: &str, at: Vec3| scene.add(parent, Node::group().named(name).at(at.x, at.y, at.z));
        let hips = bone(root, "bip_pelvis", vec3(0.0, 1.0, 0.0));
        let chest = bone(hips, "bip_spine_2", vec3(0.0, 0.3, 0.0));
        bone(chest, "bip_head", vec3(0.0, 0.4, 0.0));
        for (side, x) in [("L", 1.0), ("R", -1.0)] {
            let upper = bone(chest, &format!("bip_upperArm_{side}"), vec3(0.2 * x, 0.2, 0.0));
            let lower = bone(upper, &format!("bip_lowerArm_{side}"), vec3(0.3 * x, 0.0, 0.0));
            let hand = bone(lower, &format!("bip_hand_{side}"), vec3(0.3 * x, 0.0, 0.0));
            for (finger, z) in [("index", 0.03), ("middle", 0.01), ("ring", -0.01), ("pinky", -0.03), ("thumb", 0.05)] {
                let mut at = hand;
                for i in 0..3 {
                    at = bone(
                        at,
                        &format!("bip_{finger}_{i}_{side}"),
                        vec3(0.03 * x, 0.0, if i == 0 { z } else { 0.0 }),
                    );
                }
            }
            let thigh = bone(hips, &format!("bip_hip_{side}"), vec3(0.1 * x, 0.0, 0.0));
            let shin = bone(thigh, &format!("bip_knee_{side}"), vec3(0.0, -0.5, 0.0));
            bone(shin, &format!("bip_foot_{side}"), vec3(0.0, -0.5, 0.0));
        }
    }

    #[test]
    fn the_poses_land_on_a_skeleton_and_the_hands_close() {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        skeleton(&mut scene, root);
        scene.settle(root);
        let joints = rig::resolve(&scene, root, rig::Family::Bip);
        assert!(joints[rig::HIPS].is_some() && joints[rig::UPPER_ARM_L].is_some() && joints[rig::FOOT_R].is_some());
        let mut clips = rig::source_clips(&scene, joints, 1.8, 1.0);
        rig::apply_fists(&mut scene, &mut clips, root, rig::Family::Bip);
        assert!(clips.iter().all(Option::is_some));
        let jab = clips[3].clone().unwrap();
        assert!(jab.tracks.iter().any(|t| t.node == "bip_index_1_L"));
        // In the guard the left fist is before the chest, not out to the side as at rest.
        let mut mixer = gl::Mixer::new(root);
        let idle = mixer.add(&scene, clips[0].clone().unwrap());
        mixer.play(idle);
        mixer.update(&mut scene, 0.1);
        scene.settle(root);
        let hand = scene.find(root, "bip_hand_L").unwrap();
        let at = rig::world_at(&scene, hand);
        assert!(at.z > 0.15 && at.x < 0.6, "{at}");
        assert!(gltf::read(&file("jab.glb"), "").is_ok());
    }

    #[test]
    fn the_scripts_and_the_frames_of_other_games() {
        assert!((script::period() - 12.4).abs() < 1e-9);
        assert_eq!(script::duel_impacts(0.0, script::period()).len(), 7);
        assert!(script::preview_at(2.5).punch.is_some());
        // A character compiled the usual way needs no turn.
        let turn = rig::model_frame(None, true, (Vec3::ZERO, Vec3::ONE));
        assert!(turn.angle_between(gl::Quat::IDENTITY) < 1e-4);
        let matched = script::pick_matchup(&["ybot", "tf2_scout", "tf2_spy", "tf2_heavy"], 1, None);
        assert!(matched[0] != matched[1] && !matched.contains(&"ybot"));
    }
}
