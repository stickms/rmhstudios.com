//! `game-console.test.ts`, the main cases, and who may run what of `console-server.test.ts`'s table.

use source_console::core::Level;
use source_console::files::Storage;
use source_console::game::GameConsole;
use source_console::host::{Admin, Authority, ConsoleHost};
use source_console::server::{self, Access};
use source_play::client::HudCommand;
use source_sim::net::lobby::Arg;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tf2_client::Game;
use tf2_client::input::Action;
use tf2_client::settings::{Crosshair, Settings, Switch};

#[derive(Clone, Default)]
struct Memory(Rc<RefCell<HashMap<String, String>>>);

impl Storage for Memory {
    fn get(&self, key: &str) -> Option<String> {
        self.0.borrow().get(key).cloned()
    }
    fn set(&mut self, key: &str, value: &str) -> bool {
        self.0.borrow_mut().insert(key.into(), value.into());
        true
    }
    fn remove(&mut self, key: &str) {
        self.0.borrow_mut().remove(key);
    }
}

struct Host {
    settings: Settings,
    sent: Vec<HudCommand>,
    held: Vec<(Action, bool)>,
    admin: Vec<Admin>,
    owner: bool,
    authority: Authority,
    changed: Vec<String>,
}

impl ConsoleHost for Host {
    fn send(&mut self, command: HudCommand) {
        self.sent.push(command);
    }
    fn settings(&self) -> Settings {
        self.settings.clone()
    }
    fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }
    fn hold(&mut self, action: Action, down: bool) {
        self.held.push((action, down));
    }
    fn authority(&self) -> Authority {
        self.authority
    }
    fn maps(&self) -> Vec<String> {
        vec!["cp_dustbowl".into(), "koth_viaduct".into()]
    }
    fn change_level(&mut self, map: &str) -> bool {
        self.changed.push(map.into());
        true
    }
    fn admin(&mut self, action: Admin) -> bool {
        self.admin.push(action);
        true
    }
    fn is_admin(&self) -> bool {
        self.owner
    }
    fn players(&self) -> Vec<(i32, String)> {
        vec![(7, "Scout".into()), (9, "Heavy".into())]
    }
}

fn setup_with(memory: &Memory) -> (GameConsole, Host) {
    let settings = Settings::usual(Game::Tf2);
    let mut host = Host {
        settings: settings.clone(),
        sent: Vec::new(),
        held: Vec::new(),
        admin: Vec::new(),
        owner: true,
        authority: Authority::Listen,
        changed: Vec::new(),
    };
    let mut con = GameConsole::new(Game::Tf2, Box::new(memory.clone()), settings, false);
    con.start(&mut host);
    (con, host)
}

fn setup() -> (GameConsole, Host) {
    setup_with(&Memory::default())
}

fn last(con: &GameConsole) -> &str {
    con.console().lines().back().map_or("", |l| l.text.as_str())
}

fn extra(command: &str, args: &[&str]) -> HudCommand {
    let args = args.iter().map(|a| Arg::Str((*a).into())).collect();
    HudCommand::Extra { command: command.into(), args }
}

#[test]
fn settings_and_variables_are_one() {
    let (mut c, mut h) = setup();
    c.submit("sensitivity 2.5; fov_desired 80; volume 0.3; tf_dingalingaling 0; viewmodel_fov 999", &mut h);
    let s = &h.settings;
    assert_eq!((s.sensitivity, s.fov, s.volume.master, s.hit_sound, s.viewmodel_fov), (2.5, 80.0, 0.3, false, 70.0));
    c.submit("m_pitch -0.022; cl_crosshair_style dot; crosshair 0", &mut h);
    assert!(h.settings.invert_y);
    assert_eq!(h.settings.crosshair.style, Crosshair::None);
    c.submit("crosshair 1; con_enable off", &mut h);
    assert_eq!((h.settings.crosshair.style, h.settings.dev_console), (Crosshair::Dot, Switch::Off));
    assert!(!c.enabled());
    c.force_open();
    assert!(c.is_open());
    let panel = Settings { sensitivity: 4.0, ..h.settings.clone() };
    c.sync_settings(panel);
    assert_eq!(c.console().cvar("sensitivity").unwrap().float(), 4.0);
}

#[test]
fn binds_go_to_the_settings_or_the_table() {
    let memory = Memory::default();
    let (mut c, mut h) = setup_with(&memory);
    c.submit("bind f +jump; bind q \"say gg\"", &mut h);
    assert_eq!(h.settings.keybinds.keys(Action::Jump), ["KeyF", "Space"]);
    assert_eq!(c.binds().get("KeyQ"), Some("say gg"));
    assert!(c.key("KeyQ", true, false, false, &mut h));
    assert!(h.sent.contains(&HudCommand::Chat { text: "gg".into(), team_only: false }));
    c.submit("bind q", &mut h);
    assert_eq!(last(&c), "\"q\" = \"say gg\"");
    c.submit("alias +spin \"+forward\"; alias -spin \"-forward\"; bind g +spin; host_writeconfig", &mut h);
    c.key("KeyG", true, false, false, &mut h);
    c.key("KeyG", true, true, false, &mut h);
    c.key("KeyG", false, false, false, &mut h);
    assert_eq!(h.held, [(Action::Forward, true), (Action::Forward, false)]);
    c.set_open(true);
    assert!(!c.key("KeyG", true, false, false, &mut h));
    let (again, _) = setup_with(&memory);
    assert_eq!(again.binds().get("KeyG"), Some("+spin"));
    c.submit("bind ` echo", &mut h);
    assert!(last(&c).contains("is reserved"));
    c.submit("bind nokey x", &mut h);
    assert_eq!(last(&c), "\"nokey\" isn't a valid key");
    c.submit("unbindall", &mut h);
    assert!(c.binds().is_empty() && h.settings.keybinds.0.iter().all(|(a, _)| a.is_fixed()));
}

#[test]
fn autoexec_runs_after_config() {
    let memory = Memory::default();
    memory.0.borrow_mut().insert("rmh:tf2-game:console:tf2:cfg:config.cfg".into(), "net_graph 1".into());
    memory.0.borrow_mut().insert("rmh:tf2-game:console:tf2:cfg:autoexec.cfg".into(), "net_graph 3".into());
    let (c, _) = setup_with(&memory);
    assert_eq!(c.cvar_int("net_graph"), 3);
}

#[test]
fn commands_go_where_they_run() {
    let (mut c, mut h) = setup();
    c.submit("sv_cheats 1; noclip; impulse 101; tf_bot_add 3; setpos 1 2 3", &mut h);
    let wanted = [
        extra("sv_cheats", &["1"]),
        extra("noclip", &[]),
        extra("impulse", &["101"]),
        extra("tf_bot_add", &["3"]),
        extra("setpos", &["1", "2", "3"]),
    ];
    assert_eq!(h.sent, wanted);
    h.sent.clear();
    c.submit("setpos one two", &mut h);
    assert!(h.sent.is_empty() && last(&c).contains("must be a number"));
    c.submit(
        "jointeam blue; joinclass heavyweapons; voicemenu 0 0; build 2 0; say_team \"push now\"; disguise 9 -1",
        &mut h,
    );
    assert_eq!(
        h.sent,
        [
            HudCommand::Team("blue".into()),
            HudCommand::Class("heavy".into()),
            HudCommand::Voice { menu: 0, item: 0 },
            HudCommand::Build { destroy: false, kind: 2, mode: 0 },
            HudCommand::Chat { text: "push now".into(), team_only: true },
            HudCommand::Disguise { class: 9, team: 3 },
        ]
    );
}

#[test]
fn the_replicated_sv_cheats_gates_the_client() {
    let (mut c, mut h) = setup();
    c.submit("thirdperson", &mut h);
    assert!(!c.third_person() && last(&c).starts_with("Can't use cheat command thirdperson"));
    c.replicated("sv_cheats", "1", &mut h);
    c.submit("thirdperson", &mut h);
    assert!(c.third_person());
    c.replicated("sv_cheats", "0", &mut h);
    assert!(!c.third_person() && !c.cheats());
    // A server sets its own variables and none of the player's.
    c.replicated("sensitivity", "20", &mut h);
    assert_eq!(c.console().cvar("sensitivity").unwrap().float(), 3.0);
    c.reply("noclip ON", 0, None, &mut h);
    assert_eq!(c.console().lines().back().map(|l| l.level), Some(Level::Info));
}

#[test]
fn the_room_is_the_owners_and_the_map_the_listen_servers() {
    let (mut c, mut h) = setup();
    c.submit("kick sco; kickid 9; sv_password pw; sv_lock 0; rcon say hi there", &mut h);
    assert_eq!(
        h.admin,
        [
            Admin::Kick(7),
            Admin::Kick(9),
            Admin::Password("pw".into()),
            Admin::Lock(false),
            Admin::Say("hi there".into())
        ]
    );
    h.admin.clear();
    h.owner = false;
    c.submit("rcon say hi", &mut h);
    assert!(h.admin.is_empty() && last(&c) == "rcon: only the host has rcon here");
    c.submit("changelevel cp_dustbowl; changelevel de_dust2; map koth_viaduct", &mut h);
    assert_eq!(h.changed, ["cp_dustbowl", "koth_viaduct"]);
    h.authority = Authority::Remote;
    c.submit("changelevel cp_dustbowl", &mut h);
    assert!(h.changed.len() == 2 && last(&c).contains("only the host"));
}

#[test]
fn completes_arguments() {
    let (mut c, mut h) = setup();
    let items = c.complete("changelevel cp", 8, &mut h).items;
    assert_eq!(items, ["changelevel cp_dustbowl"]);
    assert!(!c.complete("give tf_weapon_rocket", 8, &mut h).items.is_empty());
    assert_eq!(c.complete("ent_fire !pi", 8, &mut h).items, ["ent_fire !picker"]);
}

/// Who may run each, as `server-commands.ts` has it: a change here is a change of permissions.
#[test]
fn the_tables_permissions_are_the_typescripts() {
    let of = |access: Access| {
        let commands = server::COMMANDS.iter().filter(move |c| c.access == access);
        commands.map(|c| c.name).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(of(Access::Player), "kill explode status ping getpos save load buy drop");
    assert_eq!(of(Access::Cheat), "noclip god buddha notarget impulse give setpos setang hurtme ent_fire portal_place");
    assert_eq!(
        of(Access::Host),
        "mp_restartgame tf_bot_add tf_bot_kick tf_bot_kill changelevel map bot_add bot_add_t bot_add_ct bot_kick \
         bot_kill"
    );
    let cheats: Vec<_> = server::CVARS.iter().filter(|c| c.is_cheat()).map(|c| c.name).collect();
    assert_eq!(cheats, ["host_timescale", "sv_portal_placement_never_fail"]);
    assert!(server::CVARS.iter().all(|c| c.access != Access::Player));
}

#[test]
fn server_words_are_checked() {
    let words = |w: &[&str]| w.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        server::arg_words(&[Arg::Num(1.0), Arg::Str("a".into()), Arg::Bool(true)]),
        Some(words(&["1", "a", "1"]))
    );
    for bad in [Arg::Str("x".repeat(65)), Arg::Num(f64::NAN), Arg::Str("\u{7}".into())] {
        assert_eq!(server::arg_words(&[bad]), None);
    }
    assert_eq!(server::arg_words(&vec![Arg::Bool(true); 9]), None);
    let bot = server::parse_bot_add(&words(&["3", "heavyweapons", "red", "expert"]), 32).unwrap();
    assert_eq!((bot.count, bot.class, bot.team, bot.difficulty), (3, Some("heavy"), "red", Some(3)));
    let named = server::parse_bot_add(&words(&["Gentlemanne", "noquota"]), 32).unwrap();
    assert_eq!((named.name.as_deref(), named.quota), (Some("Gentlemanne"), false));
    assert!(server::parse_bot_add(&words(&["2", "Named"]), 32).is_err());
    let nasty = ["", " ", "1", "-1", "1e309", "NaN", "Infinity", "\u{0}", "__proto__", "!picker", "*", "1000000000"];
    for spec in &server::COMMANDS {
        for (i, word) in nasty.iter().enumerate() {
            let args = words(&[word, nasty[(i + 3) % nasty.len()]]);
            let Ok(values) = server::check_args(spec, &args) else { continue };
            for (value, arg) in values.iter().zip(spec.args) {
                if let (server::Value::Num(n), Some((min, max))) = (value, arg.range) {
                    assert!(n.is_finite() && *n >= min && *n <= max);
                }
            }
        }
    }
}
