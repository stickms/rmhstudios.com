//! A single-player game's view model (render/entities/sp-viewmodel.ts): one model, told what to play.

use super::common::LightProbe;
use super::context::Context;
use super::draw::DrawList;
use super::model_instance::ModelInstance;
use super::animator::SequenceOptions;
use super::viewmodel::BobState;
use source_formats::math::{Vec3, js};

const ACT_VM_IDLE: &str = "ACT_VM_IDLE";

#[derive(Clone, Copy, Debug, Default)]
pub struct SpViewModelInput {
    pub eye_origin: Vec3,
    pub eye_angles: Vec3,
    pub velocity: Vec3,
    /// False when dead, unarmed or seen through another camera.
    pub visible: bool,
}

pub struct SpViewModelRenderer {
    /// The model's path (`models/weapons/v_portalgun.mdl`).
    pub mdl: String,
    inst: Option<ModelInstance>,
    /// Activities to start on the next update, in order of preference.
    pending: Vec<String>,
    visible: bool,
    bob: BobState,
    probe: LightProbe,
}

impl SpViewModelRenderer {
    pub fn new(mdl: &str) -> Self {
        SpViewModelRenderer {
            mdl: mdl.to_owned(),
            inst: None,
            pending: Vec::new(),
            visible: false,
            bob: BobState::default(),
            probe: LightProbe::default(),
        }
    }

    /// (Re)starts the first of `activities` the model has (SendWeaponAnim).
    pub fn play(&mut self, activities: &[&str]) {
        self.pending = activities.iter().map(|a| (*a).to_owned()).collect();
    }

    pub fn update(&mut self, input: &SpViewModelInput, ctx: &mut Context) {
        if self.inst.is_none() {
            let Some(asset) = ctx.models.ready(&self.mdl) else {
                self.visible = false;
                return;
            };
            let mut inst = ModelInstance::new(asset, true);
            if let Some(a) = &mut inst.animator {
                a.set_activity(ACT_VM_IDLE, false);
            }
            self.inst = Some(inst);
        }
        let Some(inst) = &mut self.inst else { return };
        self.visible = input.visible;
        if !input.visible {
            // A hidden view model does not animate, and what it was told to play is moot.
            self.pending.clear();
            return;
        }
        if let Some(anim) = &mut inst.animator {
            for act in std::mem::take(&mut self.pending) {
                let roll = anim.random.next_f64();
                let Some(seq) = anim.set().select_weighted_sequence(&act, roll).cloned() else { continue };
                let opts = SequenceOptions { restart: true, fade: !seq.snap, ..Default::default() };
                anim.set_sequence(Some(&seq), opts);
                break;
            }
            if anim.main.as_ref().is_none_or(|m| !m.seq.looping && m.cycle >= 1.0) {
                anim.set_activity(ACT_VM_IDLE, false);
            }
        }
        let (mut origin, mut angles) = (input.eye_origin, input.eye_angles);
        self.bob.calc(js::hypot(&[input.velocity.x, input.velocity.y]), ctx.time);
        self.bob.apply(&mut origin, &mut angles);
        inst.place(origin, angles, 1.0);
        self.probe.update(ctx.world, ctx.time, &mut inst.look, input.eye_origin, 0.0, false);
        inst.animate(ctx.dt);
        inst.update_matrices();
    }

    /// Whether the model is loaded and drawn this frame.
    pub fn shown(&self) -> bool {
        self.visible && self.inst.is_some()
    }

    pub fn draw(&self, list: &mut dyn DrawList) {
        if let Some(inst) = self.inst.as_ref().filter(|_| self.visible) {
            inst.draw(list, true);
        }
    }
}
