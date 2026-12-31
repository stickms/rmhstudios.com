//! A player's own HUD in the game: the panels of its files, drawn by the editor's own scene builder from the state of
//! the game. What the game's code decides is here: which files are on the screen, which panels in them show, how full
//! each bar is, what it writes into them, and what it paints over them. Nothing of a file is ever more than data.

mod brush;
mod buildings;
pub mod chat;
mod clocks;
mod death;
pub mod elements;
pub mod events;
mod feed;
pub mod files;
mod match_bar;
pub mod menus;
mod meters;
pub mod moments;
mod mvm;
mod notices;
mod payload;
mod pda;
mod player;
mod points;
pub mod prints;
pub mod scene;
pub mod selection;
mod targets;
pub mod test;
pub mod typing;
mod view;
mod weapons;
mod win;
pub mod words;

use source_sim::constants::TF_TEAM_BLUE;
use tf2_hud::gate;
use tf2_hud::js::{Named, round, show};
use tf2_hud::language::Tokens;
use tf2_hud::layout::Screen;
use tf2_hud::props::Props;
use tf2_hud::scene::{Embed, FILL_KEY};
use tf2_hud::state::State as Test;

pub use brush::{Brush, Drawing, Layer};
pub use elements::{Element, Env, MenuLine, Page, Times};
pub use moments::Moments;
pub use pda::{Pda, PdaKind};

use crate::hud::State;
use crate::hud::state::{AmmoKind, KillerKind, Local};
use crate::scene::Source;

/// What the game's code sets on a panel, over what its file says.
pub type Over = Vec<(&'static str, String)>;

/// All that the panels are made from, for one frame. The source is made for the frame too, over the page's own
/// (`read: &|path| (page.read)(path)`), or all else would have to live as long as that.
#[derive(Clone, Copy)]
pub struct Live<'a> {
    pub state: &'a State,
    /// The same as the editor has it, for what it already answers.
    pub test: &'a Test,
    pub source: &'a Source<'a>,
    pub screen: Screen,
    pub moments: &'a Moments,
    /// Nothing flashes, and what moves is where it ends up.
    pub still: bool,
    /// The key of each action, as the game writes it. None without a keyboard.
    pub keys: Option<&'a Tokens>,
    /// The menu in the player's hand.
    pub pda: Option<Pda>,
    /// How wide a text is in a font of the scheme, on the screen of 480 lines.
    pub measure: &'a dyn Fn(&str, Option<&str>) -> f64,
}

impl<'a> Live<'a> {
    fn local(&self) -> Option<&'a Local> {
        self.state.local.as_ref()
    }
    fn say(&self, token: &str, otherwise: &str, args: &[&str]) -> String {
        words::say(self.source.strings, token, otherwise, args)
    }
    /// Real pixels for each line of 480.
    fn scale(&self) -> f64 {
        self.screen.h / 480.0
    }
    /// `XRES(1)`, in lines of 480: a unit of the width.
    fn across(&self) -> f64 {
        self.screen.w * 480.0 / (640.0 * self.screen.h)
    }
}

/// One part of the HUD, as what it changes in the files of panels. The first part with an answer gives it. Names of
/// panels are in small letters.
trait Part {
    /// Whether a panel shows.
    fn gate(&self, _file: &str, _name: &str, _host: &str) -> Option<bool> {
        None
    }
    /// How full a bar is.
    fn progress(&self, _file: &str, _name: &str) -> Option<f64> {
        None
    }
    /// `parent` is the panel it is in.
    fn set(&self, _file: &str, _name: &str, _host: &str, _parent: &str) -> Option<Over> {
        None
    }
    fn embeds(&self, _file: &str, _name: &str) -> Option<Vec<Embed>> {
        None
    }
    fn draw(&self, _file: &str, _name: &str) -> Option<Drawing<'_>> {
        None
    }
    /// The panel's own variables, over all others.
    fn vars(&self, _file: &str) -> Option<Vec<(&'static str, String)>> {
        None
    }
}

/// `text` for a label.
fn label(text: impl Into<String>) -> Over {
    vec![("labeltext", text.into())]
}
fn shown(yes: bool) -> (&'static str, String) {
    ("visible", if yes { "1" } else { "0" }.to_owned())
}
fn bar_color(color: &str) -> Over {
    vec![("fgcolor", color.to_owned()), ("fgcolor_override", color.to_owned())]
}
fn props(over: &Over) -> Props {
    Props::from_pairs(over.iter().map(|(key, value)| (*key, value.as_str())))
}
fn share_of(n: f64, of: f64) -> f64 {
    if of > 0.0 { (n / of).clamp(0.0, 1.0) } else { 0.0 }
}
/// The digit at the end of a name that begins so.
fn digit(name: &str, start: &str) -> Option<usize> {
    let rest = name.strip_prefix(start)?;
    (rest.len() == 1).then(|| rest.parse().ok())?
}
fn color_word(team: i32) -> &'static str {
    if team == TF_TEAM_BLUE { "blue" } else { "red" }
}
fn embed(file: String, panels: Vec<(&str, Over)>) -> Embed {
    let panels: Named<Props> = panels.iter().map(|(name, over)| ((*name).to_owned(), props(over))).collect();
    Embed { file, panels, ..Embed::default() }
}

/// How far something has come that began then and takes so long. It is over at once where nothing moves.
fn since(live: &Live, at: Option<f64>, seconds: f64) -> f64 {
    let at = at.filter(|_| !live.still);
    at.map_or(1.0, |at| ((live.state.now - at) / seconds).clamp(0.0, 1.0))
}
/// So that nothing is drawn again for each digit of a share.
fn step(share: f64) -> f64 {
    round(share * 100.0) / 100.0
}

/// The answers of all parts to what the scene builder asks.
pub struct Bindings<'a> {
    live: Live<'a>,
    mvm: Option<mvm::Wave<'a>>,
    bar: match_bar::MatchBar<'a>,
    clocks: clocks::Clocks<'a>,
    flags: clocks::Flags<'a>,
    payload: payload::Payload<'a>,
    win: win::WinPanel<'a>,
    notices: notices::Notices<'a>,
    meters: meters::Meters<'a>,
    buildings: buildings::Buildings<'a>,
    targets: targets::Targets<'a>,
    player: player::Player<'a>,
    death: death::Death<'a>,
    pda: pda::Menus<'a>,
    marks: buildings::Marks<'a>,
}

impl<'a> Bindings<'a> {
    pub fn new(live: Live<'a>) -> Self {
        Self {
            live,
            mvm: mvm::Wave::new(live, mvm::STATUS),
            bar: match_bar::MatchBar::new(live),
            clocks: clocks::Clocks::new(live),
            flags: clocks::Flags::new(live),
            payload: payload::Payload::new(live),
            win: win::WinPanel::new(live),
            notices: notices::Notices::new(live),
            meters: meters::Meters::new(live),
            buildings: buildings::Buildings::new(live),
            targets: targets::Targets::new(live),
            player: player::Player::new(live),
            death: death::Death { live },
            pda: pda::Menus::new(live),
            marks: buildings::Marks(live),
        }
    }

    /// What the round has.
    fn round(&self) -> [&dyn Part; 6] {
        [&self.bar, &self.clocks, &self.flags, &self.payload, &self.win, &self.notices]
    }
    /// What the player has.
    fn own(&self) -> [&dyn Part; 5] {
        [&self.pda, &self.buildings, &self.targets, &self.player, &self.death]
    }
    fn wave(&self) -> Option<&dyn Part> {
        self.mvm.as_ref().map(|wave| wave as &dyn Part)
    }

    /// The files of panels that are on the screen, in the order they are painted.
    pub fn files(&self) -> Vec<String> {
        let state = self.live.state;
        let mut out: Vec<String> = Vec::new();
        let local = self.live.local();
        let playing = local.filter(|local| local.team >= 2 && local.cls > 0);
        let up = playing.filter(|local| local.alive);
        if let Some(local) = up {
            out.extend([player::CLASS, player::HEALTH, player::AMMO].map(str::to_owned));
            if self.live.test.player_class.word() == "engineer" {
                out.extend(ENGINEER.map(files::ui));
            }
            if player::shows_charge(local) {
                out.push(player::MEDIC.to_owned());
            }
            if self.live.test.player_class.word() == "spy" && local.conditions.disguised {
                out.push(player::DISGUISE.to_owned());
            }
            if local.sapper.is_some() {
                out.push(buildings::SAPPER.to_owned());
            }
            out.extend(self.meters.on.iter().cloned());
        }
        // Who killed the player is seen without them. The credits stay up while he is dead.
        if state.mvm.is_some() && state.freezecam.is_none() {
            out.extend(playing.map(|_| mvm::CURRENCY.to_owned()));
            out.push(mvm::STATUS.to_owned());
        }
        if local.is_some_and(|local| local.alive || local.team < 2) {
            out.extend(self.targets.on().into_iter().map(str::to_owned));
        }
        out.extend(match_bar::MatchBar::is_on(state).then(|| match_bar::FILE.to_owned()));
        let round = self.clocks.on().into_iter().chain(self.flags.on()).chain(self.payload.on());
        out.extend(round.chain(self.win.on()).chain(self.notices.on()).map(str::to_owned));
        let frozen = state.freezecam.is_some();
        if playing.is_some_and(|local| !local.alive) && frozen {
            out.push(death::FREEZE.to_owned());
        }
        // `CTFSpectatorGUI`: once he has seen who did it, and for one who watches.
        if let Some(local) = local.filter(|local| !local.alive || local.team < 2)
            && !(playing.is_some() && frozen)
        {
            out.push(death::SPECTATOR.to_owned());
            if local.spectating.is_some() {
                out.push(death::SPECTATOR_TARGET.to_owned());
            }
        }
        out.extend(pda::menu(state, self.live.pda).map(str::to_owned));
        let mut once: Vec<String> = Vec::new();
        for file in out {
            if !once.contains(&file) {
                once.push(file);
            }
        }
        once
    }

    pub fn conditions(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.mvm.is_some() {
            out.push("if_mvm".to_owned());
        } else {
            out.push("if_match".to_owned());
        }
        out.extend(self.flags.conditions().iter().map(|one| (*one).to_owned()));
        out
    }
    pub fn conditions_for(&self, file: &str) -> Vec<String> {
        self.payload.conditions(file)
    }
    /// For all files, over those of [`test::vars`].
    pub fn vars(&self) -> Vec<(&'static str, String)> {
        let wave = self.mvm.as_ref().map(mvm::Wave::all_vars).unwrap_or_default();
        [wave, self.flags.all_vars(), self.win.all_vars(), self.notices.all_vars()].concat()
    }
    /// A file's own, over all others.
    pub fn vars_for(&self, file: &str) -> Vec<(&'static str, String)> {
        let parts: [&dyn Part; 4] = [&self.meters, &self.buildings, &self.player, &self.pda];
        parts.iter().find_map(|part| part.vars(file)).unwrap_or_default()
    }

    /// `host` is the file of the scene that `file` is loaded into, or `file` itself.
    pub fn gate(&self, file: &str, name: &str, host: &str) -> Option<bool> {
        let name = &name.to_lowercase();
        let ask = |part: &&dyn Part| part.gate(file, name, host);
        if let Some(yes) = self.wave().as_ref().and_then(ask).or_else(|| self.round().iter().find_map(ask)) {
            return Some(yes);
        }
        let base = files::base(file);
        if meters::is_meter(&base) {
            return self.meters.gate(file, name, host);
        }
        if let Some(yes) = self.own().iter().find_map(ask) {
            return Some(yes);
        }
        let state = self.live.state;
        let local = self.live.local();
        match (base.as_str(), name.as_str()) {
            ("hudcurrencyaccount", "currencystatuspanel") => return Some(self.mvm.is_some()),
            // A weapon with a clip shows both numbers, one without shows one, and a club none
            // (`CTFHudWeaponAmmo`).
            ("hudammoweapons", _) => match local.map_or(AmmoKind::None, |local| local.ammo.kind) {
                AmmoKind::None => return Some(false),
                kind if name.starts_with("ammoinclip") || name.starts_with("ammoinreserve") => {
                    return Some(kind == AmmoKind::Clip);
                }
                kind if name.starts_with("ammonoclip") => return Some(kind == AmmoKind::ReserveOnly),
                _ => {}
            },
            ("freezepanelkillerhealth", "buildingstatushealthimagebg" | "playerstatushealthimagebg") => {
                let building = state.freezecam.as_ref().is_some_and(|by| by.kind == KillerKind::Object);
                return Some(name.starts_with("building") == building);
            }
            // No face, item or streak of whoever is watched.
            ("cspectatortargetid", _) => {
                let watched = local.and_then(|local| local.spectating.as_ref());
                match name.as_str() {
                    // `hudlayout.res` has it hidden, and the game shows it.
                    "cspectatortargetid" | "spectatorguihealth" => return Some(watched.is_some()),
                    "targetidbg_spec_blue" => return Some(watched.is_some_and(|one| one.team == 3)),
                    "targetidbg_spec_red" => return Some(watched.is_some_and(|one| one.team == 2)),
                    "targetidbg" | "ammoicon" | "killstreakicon" | "moveablesubpanel" | "avatarimage" => {
                        return Some(false);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        gate::gate(self.live.test, file, name)
    }

    pub fn progress(&self, file: &str, name: &str) -> Option<f64> {
        let name = &name.to_lowercase();
        let own: [&dyn Part; 3] = [&self.meters, &self.buildings, &self.player];
        let ask = |part: &&dyn Part| part.progress(file, name);
        let found = own.iter().find_map(ask).or_else(|| self.round().iter().find_map(ask));
        found.or_else(|| gate::progress(self.live.test, file, name))
    }

    pub fn embeds(&self, file: &str, name: &str) -> Vec<Embed> {
        let name = &name.to_lowercase();
        let ask = |part: &&dyn Part| part.embeds(file, name);
        let found = self.wave().as_ref().and_then(ask).or_else(|| self.round().iter().find_map(ask));
        found.or_else(|| self.pda.embeds(file, name)).unwrap_or_default()
    }

    pub fn draw(&self, file: &str, name: &str) -> Option<Drawing<'_>> {
        let found = self.buildings.draw(file, name);
        let found = found.or_else(|| self.mvm.as_ref().and_then(|wave| wave.draw(file, name)));
        found
            .or_else(|| self.bar.draw(file, name))
            .or_else(|| self.clocks.draw(file, name))
            .or_else(|| self.payload.draw(file, name))
            .or_else(|| self.marks.draw(file, name))
    }

    /// What the code sets on the panel that the names lead to.
    pub fn set(&self, file: &str, path: &[String], host: &str) -> Option<Props> {
        let small = |at: usize| path.len().checked_sub(at).and_then(|at| path.get(at)).map(|name| name.to_lowercase());
        let name = &small(1).unwrap_or_default();
        let parent = &small(2).unwrap_or_default();
        let ask = |part: &&dyn Part| part.set(file, name, host, parent);
        let first: [&dyn Part; 5] = [&self.meters, &self.buildings, &self.targets, &self.player, &self.death];
        let found = self.wave().as_ref().and_then(ask).or_else(|| first.iter().find_map(ask));
        let found = found.or_else(|| self.round().iter().find_map(ask)).or_else(|| self.health(file, name));
        found.or_else(|| self.marks.set(file, name, host, parent)).map(|over| props(&over))
    }

    /// The cross of whoever killed the player, or whom he watches, or his own (`CTFHealthPanel`), and its number.
    fn health(&self, file: &str, name: &str) -> Option<Over> {
        let local = self.live.local();
        let base = files::base(file);
        let by = self.live.state.freezecam.as_ref().filter(|_| base == "freezepanelkillerhealth");
        let watched = local.filter(|local| !local.alive && base == "spectatorguihealth");
        let watched = watched.and_then(|local| local.spectating.as_ref());
        let other = by.map(|by| (by.killer_health, by.killer_max_health));
        let other = other.or_else(|| watched.map(|one| (one.health, one.max_health)));
        match name {
            "playerstatushealthvalue" => other.map(|(health, _)| label(show(health.max(0.0)))),
            "playerstatushealthimage" => {
                let own = || local.map_or((0.0, 1.0), |own| (if own.alive { own.health } else { 0.0 }, own.max_health));
                let (health, max) = other.unwrap_or_else(own);
                if health <= 0.0 {
                    return Some(vec![("image", "../hud/health_dead".into()), ("scaleimage", "1".into())]);
                }
                let mut out = player::cross(health, max);
                out.retain(|(key, _)| *key != FILL_KEY);
                out.push((FILL_KEY, show(share_of(health, max))));
                Some(out)
            }
            _ => None,
        }
    }
}

const ENGINEER: [&str; 5] =
    ["hudaccountpanel", "hud_obj_sentrygun", "hud_obj_dispenser", "hud_obj_tele_entrance", "hud_obj_tele_exit"];

/// Every file that the HUD may draw or load into another, to be fetched before it is shown.
pub fn all_files() -> Vec<String> {
    let mut out: Vec<String> = ENGINEER.map(files::ui).to_vec();
    out.extend(
        [
            player::CLASS,
            player::HEALTH,
            player::AMMO,
            player::MEDIC,
            player::DISGUISE,
            buildings::SAPPER,
            match_bar::FILE,
            match_bar::COUNTER,
            clocks::KOTH,
            clocks::FLAGS,
            clocks::TIME_PANEL,
            clocks::FLAG_STATUS,
            payload::FILE,
            payload::RACE,
            win::FILE,
            notices::GOAL,
            notices::STALEMATE,
            notices::ARENA_COUNT,
            notices::ARENA_CAP,
            points::ICON,
            points::COUNTDOWN,
            points::BAR,
            death::FREEZE,
            death::SPECTATOR,
            death::SPECTATOR_TARGET,
            targets::MAIN,
            targets::HEAD,
            mvm::STATUS,
            mvm::CURRENCY,
            "resource/ui/freezepanelkillerhealth.res",
            "resource/ui/spectatorguihealth.res",
            view::DAMAGE,
            view::ACCOUNT,
            view::CALLER,
            chat::FILE,
            chat::SCHEME,
            prints::NOTE_BASE,
            files::ICONS_FILE,
        ]
        .map(str::to_owned),
    );
    out.extend(mvm::FILES.map(str::to_owned));
    out.extend(pda::MENUS.map(str::to_owned));
    out.extend(pda::files());
    out.extend(meters::files());
    out.extend(prints::files());
    out
}

/// The points, the lights that fall, and all else without a file.
pub fn all_elements<'a>(env: Env<'a>) -> Vec<Element<'a>> {
    if env.page.scores {
        return Vec::new();
    }
    let has = |raw: &str| env.has(&tf2_hud::scene::image_path(raw));
    let mut out = points::elements(&env.live, &has);
    out.extend(payload::swoops(&env.live));
    out.extend(elements::all(env));
    out
}
