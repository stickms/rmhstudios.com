//! All that the HUD of a game shows, as plain data, made anew for each frame of it. Whoever draws reads this and
//! nothing else.
//!
//! Times are seconds. An `at` is on the clock of `State::now`, an `…in` is how long there is left. Shares are from 0 to
//! 1. Teams and classes are the game's numbers.

use serde::{Deserialize, Serialize};

pub use crate::Game;

/// A struct of the state: its fields have the names there that they have in the browser's messages, and one that is not
/// said is as in `Default`.
macro_rules! state {
    ($($(#[$note:meta])* $name:ident { $($(#[$about:meta])* $field:ident: $type:ty,)* })*) => {$(
        $(#[$note])*
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase", default)]
        pub struct $name { $($(#[$about])* pub $field: $type,)* }
    )*};
}
macro_rules! usual {
    ($($name:ident { $($field:ident: $value:expr,)* })*) => {$(
        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $value,)* }
            }
        }
    )*};
}
macro_rules! kinds {
    ($($(#[$note:meta])* $name:ident { $($(#[$about:meta])* $kind:ident,)* })*) => {$(
        $(#[$note])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$about])* $kind,)* }
    )*};
}

kinds! {
    /// What a weapon shows of its ammunition.
    AmmoKind {
        Clip,
        #[serde(rename = "reserve-only")]
        ReserveOnly,
        #[default]
        None,
    }
    BuildingKind {
        #[default]
        Sentry,
        Dispenser,
        Entrance,
        Exit,
    }
    /// Who heals whom, for the second name under the crosshair.
    Heals {
        #[default]
        Target,
        Healer,
    }
    RobotKind {
        #[default]
        Normal,
        #[serde(rename = "miniboss")]
        Giant,
        Support,
        Mission,
    }
    MvmPhase {
        #[default]
        Setup,
        Wave,
        Tank,
        Complete,
    }
    LoadoutStatus {
        Applied,
        Pending,
        #[default]
        Refused,
    }
    Mode {
        Ctf,
        Cp,
        CpAd,
        Koth,
        Pl,
        Arena,
        #[default]
        #[serde(rename = "")]
        Other,
    }
    RoundState {
        #[default]
        Pregame,
        Preround,
        Running,
        TeamWin,
        Stalemate,
        GameOver,
        Other,
    }
    FlagStatus {
        #[default]
        Home,
        Stolen,
        Dropped,
    }
    /// How a player reaches the one who holds the match.
    Link {
        Host,
        #[default]
        Direct,
        Turn,
        Relayed,
    }
    KillerKind {
        #[default]
        Player,
        /// A building.
        Object,
        World,
        Suicide,
    }
    MessageKind {
        #[default]
        Center,
        Announce,
        Alert,
        Training,
        Text,
    }
}

state! {
    #[derive(Default)]
    Slot {
        /// 0 primary, 1 secondary, 2 melee, 3 and 4 the kits, 5 what builds.
        slot: i32,
        defindex: i32,
        name: String,
        active: bool,
        /// Nothing left to fire.
        empty: bool,
    }

    /// The row of weapons while one is being picked (`CHudWeaponSelection`).
    #[derive(Default)]
    Selection {
        selected: i32,
        weapons: Vec<Slot>,
        /// It runs through them by itself after a change of class, without numbers.
        demo: bool,
    }

    Ammo {
        kind: AmmoKind,
        /// -1 for a weapon without a clip.
        clip: f64,
        max_clip: f64,
        reserve: f64,
        max_reserve: f64,
        reloading: bool,
    }

    /// Each is None for a player whose loadout has no such thing.
    Meters {
        uber: Option<f64>,
        /// It is let out now.
        uber_deployed: bool,
        sniper_charge: Option<f64>,
        cloak: Option<f64>,
        /// While the attack is held.
        sticky_charge: Option<f64>,
        sticky_count: Option<f64>,
        sticky_max: f64,
        minigun_spin: Option<f64>,
        items: Vec<ItemMeter>,
        shield_equipped: bool,
        /// Of the weapon in hand (`ITFChargeUpWeapon`).
        charge_up: Option<f64>,
        /// 0 stock, 1 Kritzkrieg, 2 Quick-Fix, 3 Vaccinator.
        medigun_type: Option<f64>,
        /// What the Vaccinator is set to: 0 bullets, 1 blasts, 2 fire.
        resist_type: Option<f64>,
        /// Whom a Medi Gun heals.
        heal_target: Option<i32>,
    }

    /// The meter of an unlock (`CHudItemEffectMeter`).
    #[derive(Default)]
    ItemMeter {
        /// Which it is; the panel of the HUD goes by it.
        kind: String,
        label: String,
        value: f64,
        /// A number with the bar, or instead of it.
        count: Option<f64>,
        percent: bool,
        flash: bool,
        /// It says so when it is full.
        beep: bool,
        /// For a bar that is not white.
        color: Option<String>,
    }

    #[derive(Default)]
    Conditions {
        burning: bool,
        bleeding: bool,
        ubered: bool,
        crit_boosted: bool,
        mini_crit_boosted: bool,
        cloaked: bool,
        disguised: bool,
        disguising: bool,
        disguise_team: i32,
        disguise_class: i32,
        zoomed: bool,
        taunting: bool,
        jarated: bool,
        milked: bool,
        marked_for_death: bool,
        overhealed: bool,
        stunned: bool,
        /// Those in effect that the HUD has something for, by their numbers.
        active: Vec<i32>,
        /// How far from sight a Spy is.
        invis: Option<f64>,
        disguise: Option<Disguise>,
    }

    /// What others take a Spy for (`CDisguiseStatus`).
    #[derive(Default)]
    Disguise {
        name: String,
        health: f64,
        max_health: f64,
        weapon_name: String,
    }

    #[derive(Default)]
    Building {
        kind: BuildingKind,
        exists: bool,
        level: f64,
        health: f64,
        max_health: f64,
        build_progress: f64,
        building: bool,
        upgrade_metal: f64,
        upgrade_metal_required: f64,
        sapped: bool,
        disabled: bool,
        carried: bool,
        shells: f64,
        max_shells: f64,
        rockets: f64,
        max_rockets: f64,
        kills: f64,
        /// Of a dispenser.
        metal: f64,
        /// Of a teleporter, as are the next ones.
        charge: f64,
        ready: bool,
        linked: bool,
        recharging: bool,
        times_used: f64,
        assists: f64,
        /// Without a level.
        mini: bool,
    }

    /// The building that a Spy's sapper is on, and how much of the sapper is left.
    #[derive(Default)]
    Sapper {
        kind: BuildingKind,
        level: f64,
        health: f64,
        max_health: f64,
        own: f64,
    }

    Engineer {
        metal: f64,
        max_metal: f64,
        sentry: Building,
        dispenser: Building,
        entrance: Building,
        exit: Building,
    }

    /// Whom one watches while dead.
    #[derive(Default)]
    Watched {
        /// Through his eyes, and not from behind.
        in_eye: bool,
        id: i32,
        name: String,
        team: i32,
        cls: i32,
        health: f64,
        max_health: f64,
    }

    /// Whom the crosshair is on (`CMainTargetID`).
    #[derive(Default)]
    Target {
        id: i32,
        name: String,
        team: i32,
        cls: i32,
        health: f64,
        max_health: f64,
        /// Of a Medic.
        uber: Option<f64>,
        /// The most he can be healed to. One and a half times his health when it is not said.
        max_buffed: Option<f64>,
        disguised_as: Option<DisguisedAs>,
        /// A building, and `name` is who made it.
        object: Option<TargetObject>,
        heals: Option<Heals>,
        /// Where the icon over his head is, across and down the screen.
        head: Option<Spot>,
    }
    #[derive(Default)]
    DisguisedAs {
        cls: i32,
        enemy: bool,
    }
    #[derive(Default)]
    TargetObject {
        kind: BuildingKind,
        level: f64,
        upgrade_metal: f64,
        upgrade_metal_required: f64,
    }
    #[derive(Copy, Default)]
    Spot {
        x: f64,
        y: f64,
    }

    /// A kind of robot in a wave.
    #[derive(Default)]
    Robot {
        /// `hud/leaderboard_class_<icon>`.
        icon: String,
        count: f64,
        kind: RobotKind,
        crit: bool,
        /// Support that runs out. Its icon stays while some of it is about.
        limited: bool,
        active: bool,
    }
    #[derive(Default)]
    Boss {
        icon: String,
        health: f64,
    }
    #[derive(Default)]
    WaveSummary {
        collected: f64,
        missed: f64,
        bonus: f64,
        age: f64,
    }

    Mvm {
        phase: MvmPhase,
        wave: f64,
        waves: f64,
        enemies: Vec<Robot>,
        /// Of the robots without the support: how many are left, and were at the start.
        remaining: f64,
        total: f64,
        credits: f64,
        /// Lying about.
        world_credits: f64,
        /// None while a wave runs.
        starts_in: Option<f64>,
        bosses: Vec<Boss>,
        bomb_bearing: Option<f64>,
        bomb_carried: bool,
        /// It is close to the hatch.
        bomb_alarm: bool,
        bomb_level: Option<f64>,
        bomb_upgrade: Option<f64>,
        /// Credits of this wave that nobody picked up in time.
        missed: Option<f64>,
        /// How long ago Spies came in.
        spies_age: Option<f64>,
        summary: Option<WaveSummary>,
    }

    Local {
        id: i32,
        name: String,
        team: i32,
        /// 0 before one is picked.
        cls: i32,
        desired_cls: Option<i32>,
        alive: bool,
        health: f64,
        max_health: f64,
        max_buffed_health: f64,
        ammo: Ammo,
        active_slot: i32,
        active_weapon: Option<Slot>,
        slots: Vec<Slot>,
        meters: Meters,
        conditions: Conditions,
        engineer: Option<Engineer>,
        sapper: Option<Sapper>,
        respawn_in: Option<f64>,
        spectating: Option<Watched>,
        /// What he has on, as it is sent.
        items: String,
        /// A loadout waits for his next life, or for a cabinet.
        loadout_pending: bool,
        /// The control point he stands on, -1 for none.
        cap_area: i32,
        in_spawn_room: bool,
    }

    /// The answer to the loadout that was put on last.
    #[derive(Default)]
    LoadoutAnswer {
        cls: i32,
        status: LoadoutStatus,
        reason: Option<String>,
        at: f64,
    }

    #[derive(Default)]
    Timer {
        remaining: f64,
        setup: bool,
        paused: bool,
        overtime: bool,
        /// What it counts from, 0 when that is not known.
        length: f64,
        /// Which timer of the map it is. The time of another one is not time that was added.
        id: Option<i32>,
    }

    #[derive(Default)]
    Koth {
        red: f64,
        blue: f64,
        /// The team whose clock runs, 0 for none.
        active: i32,
        red_length: f64,
        blue_length: f64,
        overtime: bool,
    }

    ControlPoint {
        index: i32,
        name: String,
        owner: i32,
        /// 0 for none.
        capping_team: i32,
        progress: f64,
        cappers: f64,
        required_cappers: f64,
        locked: bool,
        blocked: bool,
        unlocks_in: Option<f64>,
        /// Along the track of a cart. None is a point like any other.
        track_position: Option<f64>,
        icon: String,
        overlay: String,
        can_cap_red: bool,
        can_cap_blue: bool,
        /// The team has the points before it.
        may_cap_red: bool,
        may_cap_blue: bool,
        /// Of two carts, which: 0 RED's, 1 BLU's.
        group: i32,
        in_mini_round: bool,
    }

    Flag {
        /// Whose it is.
        team: i32,
        status: FlagStatus,
        carrier_name: String,
        carried_by_local: bool,
        /// What its carrier sees of it.
        icon: String,
        /// -1 for none.
        carrier_id: i32,
        returns_in: Option<f64>,
        /// Degrees to the right of straight ahead.
        bearing: Option<f64>,
    }

    #[derive(Default)]
    Checkpoint {
        at: f64,
        captured: bool,
        owner: i32,
    }

    #[derive(Default)]
    Payload {
        team: i32,
        progress: f64,
        pushers: f64,
        receding: bool,
        /// -1 rolls back, 0 stands, 1 to 3 is pushed.
        speed_level: f64,
        recede_in: Option<f64>,
        /// Close to the end.
        alarm: bool,
        /// Someone pushes, and an enemy is in the way.
        blocked: bool,
        checkpoints: Vec<Checkpoint>,
    }

    #[derive(Default)]
    TopPlayer {
        name: String,
        team: i32,
        cls: i32,
        score: f64,
    }

    Win {
        /// 0 for a stalemate.
        team: i32,
        reason: i32,
        red_score: f64,
        blue_score: f64,
        /// What the panel opens with: the point for the win is added two seconds in.
        red_score_before: Option<f64>,
        blue_score_before: Option<f64>,
        /// False when a part of the map was won.
        round_complete: bool,
        rounds_remaining: f64,
        since: Option<f64>,
        cappers: Vec<String>,
        /// The best of those who won, without anyone who scored nothing.
        top: Vec<TopPlayer>,
        next_round_in: Option<f64>,
    }

    /// What each team is to do, and whether it is 1 to defend or 2 to attack.
    #[derive(Default)]
    Goals {
        red: String,
        blue: String,
        red_role: i32,
        blue_role: i32,
    }

    Match {
        mode: Mode,
        round_state: RoundState,
        timer: Option<Timer>,
        koth: Option<Koth>,
        red_score: f64,
        blue_score: f64,
        red_flag_caps: f64,
        blue_flag_caps: f64,
        flag_cap_limit: f64,
        control_points: Vec<ControlPoint>,
        flags: Vec<Flag>,
        payloads: Vec<Payload>,
        /// Those along the tracks.
        track_points: Vec<ControlPoint>,
        win: Option<Win>,
        map: String,
        /// 0 for none.
        win_limit: f64,
        /// For players.
        waiting: bool,
        /// The rows the points stand in (`caplayout`).
        cap_layout: String,
        playing_mini_rounds: bool,
        goals: Option<Goals>,
        /// Where to take the flag, as a flag's `bearing`.
        capture_bearing: Option<f64>,
        arena_cap_in: Option<f64>,
        server: Option<String>,
        map_time_left: Option<f64>,
        stalemate_reason: i32,
    }

    #[derive(Default)]
    ScoreRow {
        id: i32,
        name: String,
        team: i32,
        cls: i32,
        score: f64,
        kills: f64,
        deaths: f64,
        assists: f64,
        ping: f64,
        link: Option<Link>,
        /// Of his packets on their way to the host.
        loss: Option<f64>,
        dead: bool,
        health: Option<f64>,
        max_health: Option<f64>,
        respawn_in: Option<f64>,
        /// A Spy who plays dead. Everyone else's HUD takes him for dead.
        feigning: bool,
        bot: bool,
        is_local: bool,
        /// By the player.
        dominated: bool,
        /// Dominates the player.
        nemesis: bool,
        dominating: f64,
        /// The player's own numbers.
        stats: Option<Stats>,
    }

    /// In the order they are sent (`SCORE_STATS`).
    #[derive(Copy, Default)]
    Stats {
        destruction: f64,
        captures: f64,
        defenses: f64,
        dominations: f64,
        revenge: f64,
        healing: f64,
        invulns: f64,
        teleports: f64,
        headshots: f64,
        backstabs: f64,
        bonus: f64,
        support: f64,
        damage: f64,
    }

    #[derive(Default)]
    Party {
        id: i32,
        name: String,
        team: i32,
    }

    #[derive(Default)]
    Kill {
        id: i32,
        at: f64,
        attacker: Option<Party>,
        assister: Option<Party>,
        victim: Party,
        /// What the simulation calls the weapon.
        icon: String,
        weapon_name: String,
        /// 1 small, 2 whole.
        crit: i32,
        custom_kill: i32,
        domination: bool,
        revenge: bool,
        involves_local: bool,
        /// A building, and not a player.
        object: bool,
        /// The feed's own picture for it. Without one there are only words.
        death_icon: Option<String>,
        /// A `#Token` beside the picture.
        info: Option<String>,
        /// Nobody else did it: the words come after the name.
        self_inflicted: bool,
        /// Who took a point.
        cappers: Option<Vec<String>>,
        /// In the place of the one who died: the name of a point, or a building's.
        subject: Option<String>,
    }

    #[derive(Default)]
    ChatLine {
        id: i32,
        at: f64,
        name: String,
        team: i32,
        text: String,
        team_only: bool,
        dead: bool,
        /// From the server or the game.
        system: bool,
        /// The token of a voice command's words, without its `#`.
        voice: Option<String>,
    }

    /// The strip that says one thing at a time (`NotificationPanel`).
    #[derive(Default)]
    Notification {
        id: i32,
        at: f64,
        /// One of the game's, by its file in `resource/ui/notifications/` without the team.
        file: Option<String>,
        /// Words, or a `#Token`, of one that the map makes up.
        text: Option<String>,
        /// For when no language has the token.
        fallback: Option<String>,
        icon: Option<String>,
        team: Option<i32>,
    }

    /// A number that rises from someone who was hit.
    #[derive(Default)]
    DamageNumber {
        id: i32,
        at: f64,
        amount: f64,
        crit: i32,
        /// Where on the screen, once that is worked out.
        screen: Option<Spot>,
        world: Option<Place>,
    }
    #[derive(Copy, Default)]
    Place {
        x: f64,
        y: f64,
        z: f64,
    }

    /// A hit on the player, for the wedge that points to where it came from.
    #[derive(Default)]
    Hurt {
        id: i32,
        at: f64,
        amount: f64,
        /// Towards it, in the world.
        dir: Spot,
        /// Degrees to the right of straight ahead.
        angle: f64,
    }

    /// A teammate who called for a Medic and is not in sight.
    #[derive(Default)]
    Caller {
        id: i32,
        /// None is off the screen.
        screen: Option<Spot>,
        angle: f64,
        /// From 1 close by to a half far away.
        scale: f64,
        /// How much of his health is gone.
        hurt: f64,
        burning: bool,
        bleeding: bool,
    }

    /// Metal that came or went.
    #[derive(Default)]
    MetalDelta {
        id: i32,
        at: f64,
        amount: f64,
    }

    /// What the sounds go by. The counts only grow.
    #[derive(Copy, Default)]
    Cues {
        hit_seq: i32,
        kill_seq: i32,
        last_hit_crit: bool,
    }

    /// Who killed the player.
    #[derive(Default)]
    Freezecam {
        killer_name: String,
        killer_team: i32,
        killer_cls: i32,
        killer_health: f64,
        killer_max_health: f64,
        kind: KillerKind,
        dominated: bool,
        revenge: bool,
        at: f64,
        killer_id: Option<i32>,
        nemesis: bool,
        killer_dead: bool,
        /// Higher up, for the panel of the win is under it.
        raised: bool,
    }

    #[derive(Default)]
    Caption {
        id: i32,
        at: f64,
        duration: f64,
        text: String,
        /// For CSS.
        color: Option<String>,
        /// Of a sound, and not of someone who speaks.
        sfx: bool,
        speaker: Option<String>,
    }

    #[derive(Default)]
    Message {
        id: i32,
        at: f64,
        duration: f64,
        text: String,
        kind: MessageKind,
    }

    /// Something Half-Life 2's player picked up.
    #[derive(Default)]
    Pickup {
        id: i32,
        at: f64,
        label: String,
        amount: f64,
    }
    #[derive(Default)]
    Direction {
        id: i32,
        at: f64,
        angle: f64,
    }
    #[derive(Default)]
    Hl2 {
        has_suit: bool,
        health: f64,
        armor: f64,
        aux: f64,
        aux_sprint: bool,
        aux_flashlight: bool,
        aux_oxygen: bool,
        flashlight_on: bool,
        weapon_name: String,
        /// -1 for no clip.
        clip: f64,
        reserve: f64,
        alt_ammo: f64,
        pickups: Vec<Pickup>,
        damage_directions: Vec<Direction>,
    }

    #[derive(Default)]
    Portal {
        has_gun: bool,
        can_fire_blue: bool,
        can_fire_orange: bool,
        blue_placed: bool,
        orange_placed: bool,
        /// `blue` or `orange`.
        last_fired: Option<String>,
        health: f64,
    }

    #[derive(Default)]
    Fade {
        color: String,
        alpha: f64,
    }

    State {
        game: Game,
        now: f64,
        connected: bool,
        local: Option<Local>,
        #[serde(rename = "match")]
        round: Match,
        scoreboard: Vec<ScoreRow>,
        killfeed: Vec<Kill>,
        chat: Vec<ChatLine>,
        damage_numbers: Vec<DamageNumber>,
        hurts: Vec<Hurt>,
        weapon_selection: Option<Selection>,
        callers: Vec<Caller>,
        metal_deltas: Vec<MetalDelta>,
        cues: Cues,
        freezecam: Option<Freezecam>,
        center: Vec<Message>,
        notification: Option<Notification>,
        captions: Vec<Caption>,
        hl2: Option<Hl2>,
        portal: Option<Portal>,
        fade: Option<Fade>,
        fps: f64,
        loadout: Option<LoadoutAnswer>,
        target: Option<Target>,
        /// Whom a Medic heals, or who heals the player.
        target2: Option<Target>,
        mvm: Option<Mvm>,
    }
}

usual! {
    Ammo { kind: AmmoKind::None, clip: -1.0, max_clip: 0.0, reserve: 0.0, max_reserve: 0.0, reloading: false, }
    Meters {
        uber: None,
        uber_deployed: false,
        sniper_charge: None,
        cloak: None,
        sticky_charge: None,
        sticky_count: None,
        sticky_max: 8.0,
        minigun_spin: None,
        items: Vec::new(),
        shield_equipped: false,
        charge_up: None,
        medigun_type: None,
        resist_type: None,
        heal_target: None,
    }
    Engineer {
        metal: 0.0,
        max_metal: 200.0,
        sentry: Building::of(BuildingKind::Sentry),
        dispenser: Building::of(BuildingKind::Dispenser),
        entrance: Building::of(BuildingKind::Entrance),
        exit: Building::of(BuildingKind::Exit),
    }
    Mvm {
        phase: MvmPhase::Setup,
        wave: 1.0,
        waves: 1.0,
        enemies: Vec::new(),
        remaining: 0.0,
        total: 0.0,
        credits: 0.0,
        world_credits: 0.0,
        starts_in: None,
        bosses: Vec::new(),
        bomb_bearing: None,
        bomb_carried: true,
        bomb_alarm: false,
        bomb_level: None,
        bomb_upgrade: None,
        missed: None,
        spies_age: None,
        summary: None,
    }
    Local {
        id: 0,
        name: String::new(),
        team: 0,
        cls: 0,
        desired_cls: None,
        alive: false,
        health: 0.0,
        max_health: 0.0,
        max_buffed_health: 0.0,
        ammo: Ammo::default(),
        active_slot: -1,
        active_weapon: None,
        slots: Vec::new(),
        meters: Meters::default(),
        conditions: Conditions::default(),
        engineer: None,
        sapper: None,
        respawn_in: None,
        spectating: None,
        items: String::new(),
        loadout_pending: false,
        cap_area: -1,
        in_spawn_room: false,
    }
    ControlPoint {
        index: 0,
        name: String::new(),
        owner: 0,
        capping_team: 0,
        progress: 0.0,
        cappers: 0.0,
        required_cappers: 1.0,
        locked: false,
        blocked: false,
        unlocks_in: None,
        track_position: None,
        icon: String::new(),
        overlay: String::new(),
        can_cap_red: false,
        can_cap_blue: false,
        may_cap_red: true,
        may_cap_blue: true,
        group: 0,
        in_mini_round: true,
    }
    Flag {
        team: 0,
        status: FlagStatus::Home,
        carrier_name: String::new(),
        carried_by_local: false,
        icon: String::new(),
        carrier_id: -1,
        returns_in: None,
        bearing: None,
    }
    Win {
        team: 0,
        reason: 0,
        red_score: 0.0,
        blue_score: 0.0,
        red_score_before: None,
        blue_score_before: None,
        round_complete: true,
        rounds_remaining: 0.0,
        since: None,
        cappers: Vec::new(),
        top: Vec::new(),
        next_round_in: None,
    }
    Match {
        mode: Mode::Other,
        round_state: RoundState::Pregame,
        timer: None,
        koth: None,
        red_score: 0.0,
        blue_score: 0.0,
        red_flag_caps: 0.0,
        blue_flag_caps: 0.0,
        flag_cap_limit: 3.0,
        control_points: Vec::new(),
        flags: Vec::new(),
        payloads: Vec::new(),
        track_points: Vec::new(),
        win: None,
        map: String::new(),
        win_limit: 0.0,
        waiting: false,
        cap_layout: String::new(),
        playing_mini_rounds: false,
        goals: None,
        capture_bearing: None,
        arena_cap_in: None,
        server: None,
        map_time_left: None,
        stalemate_reason: 0,
    }
    State {
        game: Game::Tf2,
        now: 0.0,
        connected: false,
        local: None,
        round: Match::default(),
        scoreboard: Vec::new(),
        killfeed: Vec::new(),
        chat: Vec::new(),
        damage_numbers: Vec::new(),
        hurts: Vec::new(),
        weapon_selection: None,
        callers: Vec::new(),
        metal_deltas: Vec::new(),
        cues: Cues::default(),
        freezecam: None,
        center: Vec::new(),
        notification: None,
        captions: Vec::new(),
        hl2: None,
        portal: None,
        fade: None,
        fps: 0.0,
        loadout: None,
        target: None,
        target2: None,
        mvm: None,
    }
}

impl Building {
    pub fn of(kind: BuildingKind) -> Self {
        Self { kind, ..Self::default() }
    }
}

/// The time on a clock of TF2's. Hours are minutes there too.
pub fn clock(seconds: f64) -> String {
    let all = seconds.ceil().max(0.0) as u64;
    let (minutes, rest) = (all / 60, all % 60);
    [minutes.to_string().as_str(), if rest < 10 { ":0" } else { ":" }, &rest.to_string()].concat()
}

/// The most that healing gives: half as much again, down to a multiple of five (`GetMaxBuffedHealth`).
pub fn max_buffed(max_health: f64) -> f64 {
    (max_health * 1.5 / 5.0).floor() * 5.0
}

/// So little is left that the cross warns (`HealthDeathWarning`).
pub fn is_low(health: f64, max_health: f64) -> bool {
    max_health > 0.0 && health > 0.0 && health / max_health <= 0.49
}
