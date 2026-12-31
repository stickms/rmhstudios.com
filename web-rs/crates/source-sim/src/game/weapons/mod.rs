//! `sim/weapons`: the real weapons over the base in [`super::weapon`]. A weapon stays in its owner's slot; its
//! methods take a [`Cx`] that names it and borrow it only briefly. The TypeScript's class hierarchy is [`Kind`]
//! and the `match`es on it. A classname with no kind here is the TypeScript's unregistered `StubWeapon`.

pub mod bow;
pub mod builder;
pub mod cannon;
pub mod dragons_fury;
pub mod energy;
pub mod engineer;
pub mod flamethrower;
pub mod gun;
pub mod medigun;
pub mod melee;
pub mod minigun;
pub mod sniper;
pub mod spy;
pub mod tf;
pub mod unlock;

use super::data::{self, WeaponScript};
use super::hitscan::with_rewind;
use super::rules::GameRules;
use super::weapon::Weapon;
use super::world::World;
use crate::types::UserCmd;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    #[default]
    Stub,
    /// CTFWeaponBaseGun: scattergun, shotguns, pistols, SMG, and the launchers that only differ by script.
    Gun,
    Revolver,
    Sticky,
    Minigun,
    Sniper,
    Medigun,
    Flamethrower,
    InvisWatch,
    DisguiseKit,
    /// Bat, shovel, fire axe, kukri, bonesaw.
    Melee,
    Bottle,
    Fists,
    Knife,
    Wrench,
    PdaBuild,
    PdaDestroy,
    /// The blueprint, or the Spy's sapper.
    Builder,
    // Unlocks with a class of their own ([`unlock`]).
    Lunchbox,
    Buff,
    Parachute,
    Jar,
    Flare,
    /// The Huntsman.
    Bow,
    /// The Righteous Bison and the Pomson.
    Raygun,
    /// The Cow Mangler.
    ParticleCannon,
    Manmelter,
    /// The Loose Cannon.
    Cannon,
    DragonsFury,
    Wrangler,
    /// The Short Circuit.
    MechanicalArm,
}

impl Kind {
    /// The PDAs and the builder, which are BaseWeapons.
    pub fn is_tool(self) -> bool {
        matches!(self, Kind::PdaBuild | Kind::PdaDestroy | Kind::Builder)
    }

    /// Whether the base's frame and hooks are all it has: no TF weapon state.
    pub fn is_base(self) -> bool {
        self == Kind::Stub || self.is_tool()
    }

    pub fn is_melee(self) -> bool {
        matches!(
            self,
            Kind::Melee | Kind::Bottle | Kind::Fists | Kind::Knife | Kind::Wrench | Kind::Buff | Kind::Parachute
        )
    }
}

/// `STOCK_WEAPON_FACTORIES`, as far as it is written.
fn stock_kind(classname: &str) -> Kind {
    match classname {
        "tf_weapon_scattergun"
        | "tf_weapon_shotgun_primary"
        | "tf_weapon_shotgun_soldier"
        | "tf_weapon_shotgun_hwg"
        | "tf_weapon_shotgun_pyro"
        | "tf_weapon_pistol"
        | "tf_weapon_pistol_scout"
        | "tf_weapon_smg"
        | "tf_weapon_syringegun_medic"
        | "tf_weapon_rocketlauncher"
        | "tf_weapon_grenadelauncher" => Kind::Gun,
        "tf_weapon_revolver" => Kind::Revolver,
        "tf_weapon_minigun" => Kind::Minigun,
        "tf_weapon_sniperrifle" => Kind::Sniper,
        "tf_weapon_medigun" => Kind::Medigun,
        "tf_weapon_flamethrower" => Kind::Flamethrower,
        "tf_weapon_invis" => Kind::InvisWatch,
        "tf_weapon_pda_spy" => Kind::DisguiseKit,
        "tf_weapon_pipebomblauncher" => Kind::Sticky,
        "tf_weapon_bat" | "tf_weapon_shovel" | "tf_weapon_fireaxe" | "tf_weapon_club" | "tf_weapon_bonesaw" => {
            Kind::Melee
        }
        "tf_weapon_bottle" => Kind::Bottle,
        "tf_weapon_fists" => Kind::Fists,
        "tf_weapon_knife" => Kind::Knife,
        "tf_weapon_wrench" => Kind::Wrench,
        "tf_weapon_pda_engineer_build" => Kind::PdaBuild,
        "tf_weapon_pda_engineer_destroy" => Kind::PdaDestroy,
        "tf_weapon_builder" | "tf_weapon_sapper" => Kind::Builder,
        _ => Kind::Stub,
    }
}

pub use unlock::own_kind;

/// Lowers the scope of a Sniper Rifle that is zoomed.
pub fn zoom_out(w: &mut World, rules: &mut GameRules, id: i32, slot: usize) {
    if let Some(mut cx) = Cx::new(w, rules, id, slot)
        && cx.kind() == Kind::Sniper
    {
        sniper::zoom_out(&mut cx);
    }
}

/// `registerStockWeapons`: a stock script's class, or an unlock script's base's. One with a class of its own takes
/// it from [`own_kind`].
pub fn kind_of(classname: &str) -> Kind {
    match data::UNLOCK_WEAPON_SCRIPTS.get(classname) {
        None => stock_kind(classname),
        Some(script) if script.own_class => own_kind(classname).unwrap_or(Kind::Stub),
        Some(script) => script.base.as_deref().map_or(Kind::Stub, stock_kind),
    }
}

pub fn weapon_script(classname: &str) -> Option<&'static WeaponScript> {
    data::WEAPON_SCRIPTS.get(classname).or_else(|| data::UNLOCK_WEAPON_SCRIPTS.get(classname))
}

/// One method call on the weapon in `slot` of player `id`.
pub struct Cx<'a> {
    pub w: &'a mut World,
    pub rules: &'a mut GameRules,
    pub id: i32,
    pub slot: usize,
    /// Stands in if the weapon is taken away while its method runs.
    orphan: Option<Box<Weapon>>,
}

impl<'a> Cx<'a> {
    /// `None` when there is no weapon there.
    pub fn new(w: &'a mut World, rules: &'a mut GameRules, id: i32, slot: usize) -> Option<Self> {
        w.tf_player(id)?.weapons.get(slot)?.as_ref()?;
        Some(Self { w, rules, id, slot, orphan: None })
    }

    pub fn x(&mut self) -> &mut Weapon {
        let (id, slot) = (self.id, self.slot);
        if self.w.tf_player(id).is_some_and(|p| p.weapons[slot].is_some()) {
            self.orphan = None;
            return self.w.tf_player_mut(id).and_then(|p| p.weapons[slot].as_mut()).expect("checked");
        }
        self.orphan.get_or_insert_with(|| Box::new(Weapon::new(Default::default())))
    }

    pub fn weapon(&self) -> Option<&Weapon> {
        self.w.tf_player(self.id)?.weapons[self.slot].as_ref()
    }

    pub fn kind(&mut self) -> Kind {
        self.x().kind
    }

    pub fn now(&self) -> f64 {
        self.w.curtime
    }
}

/// Runs `f` with the others where the wielder saw them.
fn rewound(cx: &mut Cx, cmd: &UserCmd, f: fn(&mut Cx)) {
    let (id, slot) = (cx.id, cx.slot);
    let rules = &mut *cx.rules;
    with_rewind(cx.w, id, i64::from(cmd.tick_count), |w| {
        if let Some(mut inner) = Cx::new(w, rules, id, slot) {
            f(&mut inner);
        }
    });
}

// ── What the player calls ───────────────────────────────────────────────────

/// `Weapon::itemPostFrame`, for the active weapon.
pub fn item_post_frame(w: &mut World, rules: &mut GameRules, id: i32, slot: usize, cmd: &UserCmd) {
    let Some(mut cx) = Cx::new(w, rules, id, slot) else { return };
    match cx.kind() {
        Kind::Builder => builder::item_post_frame(&mut cx, cmd),
        Kind::Wrangler => engineer::wrangler_post_frame(&mut cx, cmd),
        k if k.is_base() => {
            if k == Kind::PdaBuild {
                cx.x().tf.last_buttons = cmd.buttons;
            }
            super::weapon::item_post_frame(w, rules, id, slot, cmd);
        }
        _ => unlock::item_post_frame(&mut cx, cmd),
    }
}

/// `Weapon::itemHolsterFrame`, for every other weapon.
pub fn item_holster_frame(w: &mut World, rules: &mut GameRules, id: i32, slot: usize, cmd: &UserCmd) {
    let Some(mut cx) = Cx::new(w, rules, id, slot) else { return };
    if cx.kind() == Kind::PdaBuild {
        builder::pda_holster_frame(&mut cx, cmd);
    } else if !cx.kind().is_base() {
        unlock::item_holster_frame(&mut cx);
    }
    if cx.kind() == Kind::DragonsFury {
        dragons_fury::update_pressure(&mut cx);
    }
}

/// `Weapon::deploy`.
pub fn deploy(w: &mut World, rules: &mut GameRules, id: i32, slot: usize) {
    super::weapon::deploy(w, id, slot);
    let Some(mut cx) = Cx::new(w, rules, id, slot) else { return };
    if cx.kind() == Kind::Bow {
        cx.x().tf.charge_begin_time = 0.0;
    }
    if cx.kind() == Kind::Manmelter {
        energy::deployed(&mut cx);
    }
    if cx.kind() == Kind::Wrangler {
        engineer::deployed(&mut cx);
    }
    if cx.kind() == Kind::Builder {
        builder::deployed(&mut cx);
    } else if !cx.kind().is_base() {
        tf::deployed(&mut cx);
    }
}

/// `Weapon::canHolster`: not mid-spin, nor mid-shot through the scope.
pub fn can_holster(w: &World, id: i32, slot: usize) -> bool {
    let Some(p) = w.tf_player(id) else { return true };
    let Some(x) = &p.weapons[slot] else { return true };
    match x.kind {
        Kind::Builder => super::buildings::carried_object_of(w, id).is_none(),
        Kind::Minigun => x.tf.weapon_state <= minigun::AC_STATE_IDLE,
        Kind::Buff => x.tf.raise_time <= 0.0,
        Kind::ParticleCannon => energy::can_holster(x, p),
        Kind::Sniper => !(p.cond.has(super::conditions::tf_cond::ZOOMED) && x.next_primary_attack > w.curtime),
        _ => true,
    }
}

/// `weaponLoopSound`: the looping sound the weapon's state wants on its owner.
pub fn loop_sound<'a>(x: &'a Weapon, ammo: &[i32]) -> &'a str {
    match x.kind {
        Kind::Minigun => x.sound_name(minigun::loop_category(x.tf.weapon_state, x.tf.crit_shot)).unwrap_or(""),
        Kind::Flamethrower | Kind::DragonsFury => {
            let loaded = ammo.get(x.stats.ammo_type).is_some_and(|&a| a > 0);
            x.sound_name(flamethrower::loop_category(x.tf.weapon_state, x.tf.crit_fire, loaded)).unwrap_or("")
        }
        Kind::Manmelter => energy::loop_sound(x),
        _ => "",
    }
}

/// `Weapon::holster`.
pub fn holster(w: &mut World, rules: &mut GameRules, id: i32, slot: usize) {
    let Some(mut cx) = Cx::new(w, rules, id, slot) else { return };
    match cx.kind() {
        Kind::Sticky => gun::sticky_holster(&mut cx),
        Kind::Bow => bow::holster(&mut cx),
        Kind::Wrangler => engineer::put_away(&mut cx),
        Kind::Cannon => cx.x().tf.detonate_time = 0.0,
        k if k.is_energy() => energy::holster(&mut cx),
        Kind::Minigun => minigun::holster(&mut cx),
        Kind::Sniper => sniper::holster(&mut cx),
        Kind::Medigun => medigun::holster(&mut cx),
        Kind::Flamethrower | Kind::DragonsFury => flamethrower::holster(&mut cx),
        Kind::Knife => cx.x().tf.ready_to_backstab = false,
        Kind::Builder => builder::holster(&mut cx),
        k if k.is_melee() => melee::holster(&mut cx),
        _ => {}
    }
    cx.x().abort_reload();
}

/// `Weapon::refill` (equip, resupply, respawn).
pub fn refill(w: &mut World, rules: &mut GameRules, id: i32, slot: usize) {
    let Some(mut cx) = Cx::new(w, rules, id, slot) else { return };
    let alive = cx.w.is_alive(id);
    let x = cx.x();
    x.refill();
    if x.kind.is_base() {
        return;
    }
    x.tf.next_attack = 0.0;
    x.tf.fire_on_empty = false;
    x.tf.current_attack_is_crit = false;
    x.tf.crit_time = 0.0;
    x.tf.effect_bar_regen_time = 0.0;
    match x.kind {
        Kind::Bow => bow::refilled(&mut cx),
        Kind::Cannon => cannon::refilled(&mut cx),
        Kind::Raygun | Kind::ParticleCannon | Kind::Manmelter => energy::refilled(&mut cx),
        Kind::Bottle if !alive => x.tf.broken = false,
        Kind::Sticky => gun::sticky_fizzle(&mut cx),
        Kind::Minigun => minigun::refilled(&mut cx),
        Kind::Sniper => sniper::refilled(&mut cx),
        Kind::Medigun => medigun::refilled(&mut cx, alive),
        Kind::InvisWatch => spy::watch_refilled(&mut cx),
        Kind::Flamethrower => flamethrower::refilled(&mut cx),
        Kind::DragonsFury => dragons_fury::refilled(&mut cx),
        Kind::Lunchbox | Kind::Buff | Kind::Parachute | Kind::Jar | Kind::Flare => unlock::refilled(&mut cx),
        _ => {}
    }
    if cx.kind() == Kind::Sticky {
        cx.x().tf.wants_to_shoot = false;
    }
}

/// `Weapon::onOwnerDeath`.
pub fn on_owner_death(w: &mut World, rules: &mut GameRules, id: i32, slot: usize) {
    let Some(mut cx) = Cx::new(w, rules, id, slot) else { return };
    cx.x().on_owner_death();
    match cx.kind() {
        Kind::Sticky => gun::sticky_fizzle(&mut cx),
        Kind::Bow => bow::owner_died(&mut cx),
        Kind::Wrangler => engineer::put_away(&mut cx),
        Kind::Builder => builder::owner_died(&mut cx),
        Kind::Minigun => minigun::owner_died(&mut cx),
        Kind::Sniper => sniper::owner_died(&mut cx),
        Kind::Medigun => medigun::owner_died(&mut cx),
        Kind::Flamethrower | Kind::DragonsFury => flamethrower::owner_died(&mut cx),
        Kind::InvisWatch => spy::watch_owner_died(&mut cx),
        Kind::DisguiseKit => spy::kit_owner_died(&mut cx),
        _ => {}
    }
}

/// `requestDisguise`: what the disguise menu asks for.
pub fn request_disguise(w: &mut World, rules: &mut GameRules, id: i32, class: i32, team: i32) -> bool {
    let kit = w
        .tf_player(id)
        .and_then(|p| p.weapons.iter().position(|x| x.as_ref().is_some_and(|x| x.kind == Kind::DisguiseKit)));
    kit.and_then(|slot| Cx::new(w, rules, id, slot)).is_some_and(|mut cx| spy::disguise_as(&mut cx, team, class))
}
