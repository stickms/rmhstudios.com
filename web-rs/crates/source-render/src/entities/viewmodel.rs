//! The first-person view model (render/entities/viewmodel.ts): the class's arms with the weapon bone-merged onto
//! them, drawn after the world with its own projection. TF2 bobs it and does not lag it.

use super::common::LightProbe;
use super::context::{Context, FxCommand};
use super::draw::DrawList;
use super::game::{HeldItem, WeaponLook};
use super::loadout_models::{ItemInstance, WEAPON_ATTACHMENT};
use super::math::{Mat4, quat_axis};
use super::model_instance::ModelInstance;
use super::vm_anim::play_vm_activity;
use crate::particles::FxPlacement;
use source_formats::math::{Vec3, angle_vectors, js};

/// viewmodel_fov's default.
pub const VIEWMODEL_FOV: f64 = 54.0;
/// cl_bobcycle and cl_bobup.
pub const CL_BOBCYCLE: f64 = 0.8;
pub const CL_BOBUP: f64 = 0.5;
/// The entity id effects use to follow the view model.
pub const VIEWMODEL_ENTITY: i32 = -2;
const TF_TEAM_BLUE: i32 = 3;

/// BobState_t and CalcViewModelBobHelper.
#[derive(Clone, Copy, Debug, Default)]
pub struct BobState {
    pub bob_time: f64,
    pub last_bob_time: f64,
    pub last_speed: f64,
    pub vertical_bob: f64,
    pub lateral_bob: f64,
}

impl BobState {
    /// Advances with the player's horizontal speed at time `now`.
    pub fn calc(&mut self, speed_2d: f64, now: f64) {
        let dtime = now - self.last_bob_time;
        if dtime <= 0.0 {
            self.last_bob_time = now;
            return;
        }
        let max_delta = (dtime * 320.0).max(0.0);
        let speed = speed_2d.max(self.last_speed - max_delta).min(self.last_speed + max_delta).clamp(-320.0, 320.0);
        self.last_speed = speed;
        self.bob_time += dtime * (speed / 320.0);
        self.last_bob_time = now;
        let bob_time = self.bob_time;
        let phase = |cycle: f64| {
            let c = (bob_time - (bob_time / cycle).trunc() * cycle) / cycle;
            let pi = std::f64::consts::PI;
            if c < CL_BOBUP { pi * c / CL_BOBUP } else { pi + pi * (c - CL_BOBUP) / (1.0 - CL_BOBUP) }
        };
        let bob = |cycle: f64| {
            let v = speed * 0.005;
            (v * 0.3 + v * 0.7 * js::sin(phase(cycle))).clamp(-7.0, 4.0)
        };
        self.vertical_bob = bob(CL_BOBCYCLE);
        self.lateral_bob = bob(CL_BOBCYCLE * 2.0);
    }

    /// AddViewModelBobHelper.
    pub fn apply(&self, origin: &mut Vec3, angles: &mut Vec3) {
        let basis = angle_vectors(*angles);
        let v = self.vertical_bob;
        *origin = origin.ma(v * 0.4, basis.forward);
        origin.z += v * 0.1;
        angles.z += v * 0.5;
        angles.x -= v * 0.4;
        angles.y -= self.lateral_bob * 0.3;
        *origin = origin.ma(self.lateral_bob * 0.2, basis.right);
    }
}

#[derive(Clone, Debug, Default)]
pub struct ViewModelInput {
    pub cls: i32,
    pub team: i32,
    /// The active weapon; −1 for none.
    pub defindex: i32,
    pub vm_activity: i32,
    pub vm_activity_seq: i32,
    pub eye_origin: Vec3,
    pub eye_angles: Vec3,
    pub velocity: Vec3,
    /// False when zoomed, dead, spectating or in third person.
    pub visible: bool,
    /// Cloak, 0 to 1.
    pub invis: f64,
    pub uber: bool,
    pub crit: bool,
    /// The player's replicated `items`.
    pub items: String,
}

#[derive(Default)]
pub struct ViewModelRenderer {
    arms: Option<ModelInstance>,
    arms_model: String,
    weapon_model: String,
    /// Set when the held weapon is a loadout item.
    item: Option<ItemInstance>,
    last_seq: Option<i32>,
    last_activity: i32,
    last_def: i32,
    bob: BobState,
    probe: LightProbe,
    barrel_angle: f64,
    barrel_speed: f64,
    barrel_target: f64,
    visible: bool,
    weapon_fx: String,
}

/// The tags the weapon child is found by.
const WEAPON_TAG: u32 = 1;

impl ViewModelRenderer {
    fn hide(&mut self, ctx: &mut Context) {
        self.visible = false;
        if !self.weapon_fx.is_empty() {
            ctx.fx.stop(&std::mem::take(&mut self.weapon_fx));
        }
    }

    pub fn update(&mut self, input: &ViewModelInput, ctx: &mut Context) {
        let Some(hands) = ctx.data.hands_model(input.cls) else { return self.hide(ctx) };
        if hands != self.arms_model || self.arms.is_none() {
            let Some(asset) = ctx.models.ready(&hands) else { return self.hide(ctx) };
            self.arms = Some(ModelInstance::new(asset, true));
            self.arms_model = hands;
            self.item = None;
            self.weapon_model.clear();
            self.last_seq = None;
        }
        let look = ctx.data.weapon_look(input.defindex, input.cls);
        let held = ctx.data.held_item(&input.items, input.defindex, input.cls, input.team, 0);
        self.update_weapon(look.as_ref(), held.as_ref(), input, ctx);
        let Some(arms) = &mut self.arms else { return };
        let skin = i32::from(input.team == TF_TEAM_BLUE);
        arms.set_skin(skin);
        if self.item.is_none()
            && let Some(w) = arms.child_mut(WEAPON_TAG)
        {
            w.set_skin(skin);
        }
        // Activity to sequence.
        let restart = self.last_seq != Some(input.vm_activity_seq);
        if restart || input.defindex != self.last_def || input.vm_activity != self.last_activity {
            self.last_seq = Some(input.vm_activity_seq);
            self.last_def = input.defindex;
            self.last_activity = input.vm_activity;
            if let Some(base) = ctx.data.vm_activity_name(input.vm_activity) {
                self.play(&base, look.as_ref(), restart, ctx);
            }
        }
        self.update_weapon_effect(if input.visible { held.as_ref() } else { None }, ctx);
        self.visible = input.visible;
        if !input.visible {
            return self.hide(ctx);
        }
        let Some(arms) = &mut self.arms else { return };
        // Placement: eye and bob (no lag in TF2).
        let (mut origin, mut angles) = (input.eye_origin, input.eye_angles);
        self.bob.calc(js::hypot(&[input.velocity.x, input.velocity.y]), ctx.time);
        self.bob.apply(&mut origin, &mut angles);
        arms.place(origin, angles, 1.0);
        arms.look.cloak = input.invis.min(0.85) as f32;
        arms.look.glow = [0.0; 3];
        if input.crit {
            let blue = input.team == TF_TEAM_BLUE;
            arms.look.glow = [if blue { 0.15 } else { 0.9 }, 0.2, if blue { 0.9 } else { 0.12 }].map(|c: f32| c * 0.5);
        }
        if input.uber {
            arms.set_skin(skin + 2);
        }
        self.probe.update(ctx.world, ctx.time, &mut arms.look, input.eye_origin, 0.0, false);
        arms.animate(ctx.dt);
        self.spin_barrel(ctx.dt);
        if let Some(arms) = &mut self.arms {
            arms.update_matrices();
        }
    }

    fn update_weapon(
        &mut self,
        look: Option<&WeaponLook>,
        held: Option<&HeldItem>,
        input: &ViewModelInput,
        ctx: &mut Context,
    ) {
        let Some(arms) = &mut self.arms else { return };
        let part = held.and_then(|h| h.part.as_deref()).and_then(|name| ctx.loadout.ready(name));
        if let Some(part) = part {
            let key = format!("loadout:{}", part.name);
            if key != self.weapon_model {
                arms.detach(WEAPON_TAG);
                self.item = ItemInstance::attach_to(part, arms, WEAPON_TAG);
                self.weapon_model = key;
            }
            if let Some(item) = &self.item
                && let Some(child) = arms.child_mut(WEAPON_TAG)
            {
                item.dress(child, held.and_then(|h| h.paint), held.is_some_and(|h| h.festive), input.team);
            }
        } else {
            let model = look.filter(|w| w.attach_to_hands).and_then(|w| w.view_model.clone()).unwrap_or_default();
            if model != self.weapon_model {
                let asset = match model.as_str() {
                    "" => None,
                    m => match ctx.models.peek(m) {
                        super::model_asset::Peek::Loading => return,
                        super::model_asset::Peek::Absent => None,
                        super::model_asset::Peek::Ready(a) => Some(a),
                    },
                };
                arms.detach(WEAPON_TAG);
                self.item = None;
                self.weapon_model = model;
                if let Some(asset) = asset {
                    let mut weapon = ModelInstance::new(asset, false);
                    weapon.shares_look = true;
                    weapon.tag = WEAPON_TAG;
                    arms.attach(weapon);
                }
            }
        }
        if let Some(w) = arms.child_mut(WEAPON_TAG) {
            set_sheen(w, held.and_then(|h| h.sheen), ctx.time);
        }
    }

    fn play(&mut self, base: &str, look: Option<&WeaponLook>, restart: bool, ctx: &mut Context) {
        let Some(anim) = self.arms.as_mut().and_then(|a| a.animator.as_mut()) else { return };
        play_vm_activity(anim, base, look, restart);
        // Minigun barrel (CTFMinigun::SendWeaponAnim).
        match base {
            "ACT_MP_ATTACK_STAND_PREFIRE" | "ACT_VM_PRIMARYATTACK" => self.barrel_target = 20.0,
            "ACT_MP_ATTACK_STAND_POSTFIRE" => self.barrel_target = 0.0,
            _ => {}
        }
        // The shooter gets no muzzle-flash event of their own.
        let fires = matches!(base, "ACT_VM_PRIMARYATTACK" | "ACT_VM_SECONDARYATTACK");
        if restart
            && fires
            && let Some(flash) = look.and_then(|w| w.muzzle_flash.clone())
        {
            let place = FxPlacement {
                entity: Some(VIEWMODEL_ENTITY),
                attachment: Some("muzzle".to_owned()),
                ..Default::default()
            };
            ctx.fx.0.push(FxCommand::OneShot { system: flash, place, viewmodel: true });
        }
    }

    /// The weapon's unusual effect at its `unusual_<n>` attachments, in the view model's pass.
    fn update_weapon_effect(&mut self, held: Option<&HeldItem>, ctx: &mut Context) {
        let system = held.and_then(|h| h.unusual.clone());
        let on_weapon = self.arms.as_ref().is_some_and(|a| {
            a.children.iter().any(|(_, c)| c.tag == WEAPON_TAG && c.asset.attachments.contains_key("unusual_0"))
        });
        let key = system.as_ref().filter(|_| on_weapon).map_or(String::new(), |s| format!("wfx:vm:{s}"));
        if key != self.weapon_fx {
            if !self.weapon_fx.is_empty() {
                ctx.fx.stop(&self.weapon_fx);
            }
            self.weapon_fx = key.clone();
        }
        if let Some(system) = system.filter(|_| !key.is_empty()) {
            let place = FxPlacement {
                entity: Some(VIEWMODEL_ENTITY),
                schema_prefix: Some(WEAPON_ATTACHMENT.to_owned()),
                ..Default::default()
            };
            ctx.fx.0.push(FxCommand::Loop { key, system, place, viewmodel: true });
        }
    }

    fn spin_barrel(&mut self, dt: f64) {
        let accel = 6.0 * dt;
        self.barrel_speed = if self.barrel_speed < self.barrel_target {
            (self.barrel_speed + accel).min(self.barrel_target)
        } else {
            (self.barrel_speed - accel).max(self.barrel_target)
        };
        self.barrel_angle += self.barrel_speed * dt;
        let angle = self.barrel_angle;
        if let Some(w) = self.arms.as_mut().and_then(|a| a.child_mut(WEAPON_TAG)) {
            turn_barrel(w, angle);
        }
    }

    /// An attachment, in the renderer's space (the view model shares the world camera's view).
    pub fn attachment(&self, name: &str) -> Option<Mat4> {
        let arms = self.arms.as_ref().filter(|_| self.visible)?;
        match name.strip_prefix(WEAPON_ATTACHMENT) {
            Some(rest) => arms.children.iter().find(|(_, c)| c.tag == WEAPON_TAG)?.1.attachment_matrix(rest),
            None => arms.attachment_matrix(name),
        }
    }

    pub fn instance(&self) -> Option<&ModelInstance> {
        self.arms.as_ref()
    }

    pub fn draw(&self, list: &mut dyn DrawList) {
        if let Some(arms) = self.arms.as_ref().filter(|_| self.visible) {
            arms.draw(list, true);
        }
    }
}

/// Turns the `barrel` bone about its Z axis.
pub fn turn_barrel(weapon: &mut ModelInstance, angle: f64) {
    if let Some(b) = weapon.bone("barrel") {
        weapon.quat[b] = quat_axis([0.0, 0.0, 1.0], angle).map(|v| v as f32);
    }
}

/// The rim and the sweep stay below the lit colour.
const SHEEN_STRENGTH: f32 = 0.9;

/// The killstreak sheen's colour on an instance, or none.
pub fn set_sheen(inst: &mut ModelInstance, color: Option<[f32; 3]>, time: f64) {
    inst.look.sheen = color.map_or([0.0; 4], |c| [c[0], c[1], c[2], SHEEN_STRENGTH]);
    inst.look.sheen_time = time as f32;
}
