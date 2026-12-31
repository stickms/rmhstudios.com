//! The multiplayer session runtime (`lobby/runtime.ts`): one per opened pack, wired to Lua through the mailbox and to
//! the hub, holding at most one role or a practice session, plus the match that outlives a role change.
//!
//! One thread and many callbacks into each other: no borrow is held across a call out.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::super::bridge_protocol::{self, Account, CreateKind, HubState, J2L, L2J, MatchLeftHow, MatchStart, SeatOp};
use super::super::chat::{Chat, ChatLine};
use super::super::history::{MatchResultKind, kv_get, kv_set, read_history, record_result};
use super::super::hub_gate::HubGate;
use super::super::identity::{GlyphTable, glyphs_for, guess_lang, parse_glyphs};
use super::super::match_::match_host::{RefereeDriver, RefereeDriverOptions};
use super::super::match_::match_member::{MatchClient, MatchClientOptions};
use super::super::rejoin::catchup::{rejoin_hint, set_rejoin_hint};
use super::super::rejoin::rejoin_store::RejoinSnapshot;
use super::super::replay::tap::ReplayTap;
use super::super::rulesets::{ResolveInput, default_options_for, required_packs, resolve_ruleset, shape_for};
use super::super::seams::{Cancel, HubLike, HubStatus};
use super::super::timer::timer_model::CueMode;
use super::super::types::{
    Id, LobbyKind, LobbyState, OptionalPack, PlayerResult, PlayerRole, QueueMode, RefCheckpoint, RefMsg, RosterEntry,
    StartedMatch,
};
use super::super::value::{Record, Value};
use super::super::wire::{DeckRes, Log, PeerMsg, StatsRes, WireMsg, limits};
use super::context::{HostIntent, MatchMemory, MpSettings, RoleKind, RoleRef, RuntimeDeps};
use super::lobby_host::LobbyHost;
use super::lobby_member::{JoinOptions, LobbyMember};
use crate::net::events::{C2S, S2C};

pub use super::super::bridge_protocol::Intent as StartIntent;
pub use super::context::Role;

pub const SETTINGS_KEY: &str = "rmh-balatro-mp-settings";
/// At most this many site blocks are seeded as chat mutes.
pub const MAX_SEEDED_MUTES: usize = 512;

pub struct RuntimeOptions {
    pub intent: StartIntent,
    pub invite: Option<String>,
    /// `navigator.language`.
    pub language: Option<String>,
}

#[derive(Clone)]
struct Practice {
    driver: Rc<RefereeDriver>,
    client: Rc<MatchClient>,
}

pub type PracticeGuard = Rc<dyn Fn() -> Option<String>>;
pub type JoinHook = Rc<dyn Fn(&str) -> bool>;
pub type RoleEndHook = Rc<dyn Fn(&str, Option<&str>) -> bool>;

type Intent = Box<dyn FnOnce(&Rc<MpRuntime>)>;

pub struct MpRuntime {
    me_weak: Weak<MpRuntime>,
    pub deps: RuntimeDeps,
    /// The hub as the roles see it: a host's drained `leave` goes out before any later emit.
    hub_gate: Rc<HubGate>,
    account: RefCell<Option<Id>>,
    name: RefCell<String>,
    avatar_url: RefCell<Option<String>>,
    role: RefCell<Option<RoleRef>>,
    client: RefCell<Option<Rc<MatchClient>>>,
    practice: RefCell<Option<Practice>>,
    /* Extension hooks (queue and replay attach here). */
    replay_tap: RefCell<Option<Rc<dyn ReplayTap>>>,
    practice_guard: RefCell<Option<PracticeGuard>>,
    join_hook: RefCell<Option<JoinHook>>,
    role_end_hook: RefCell<Option<RoleEndHook>>,
    settings: RefCell<MpSettings>,
    chat: RefCell<Chat>,
    lang: String,
    glyph_table: RefCell<Option<GlyphTable>>,
    glyphs_loaded: Cell<bool>,
    checkpoint: RefCell<Option<RefCheckpoint>>,
    hub_status: Cell<HubStatus>,
    /// A seat held elsewhere: its code and run.
    held: RefCell<Option<(String, Option<String>)>>,
    /// A rejoin seat query waiting for the hub to connect.
    seat_query_pending: Cell<bool>,
    awaiting_catch_up: Cell<bool>,
    results: RefCell<Record<PlayerResult>>,
    local_deck: RefCell<Option<DeckRes>>,
    local_stats: RefCell<Option<StatsRes>>,
    offs: RefCell<Vec<Cancel>>,
    /// Muted because the site block list has them (not saved with the player's own mutes).
    site_blocked: RefCell<Vec<String>>,
    pack_loads: RefCell<Vec<OptionalPack>>,
    stopped: Cell<bool>,
    hidden: Cell<bool>,
    ready: Cell<bool>,
    pending: RefCell<Vec<Intent>>,
}

fn load_settings(raw: Option<String>) -> MpSettings {
    let mut s = MpSettings::default();
    let Some(o) = raw.and_then(|raw| Value::parse(&raw)) else { return s };
    let text = |key| o.get(key).and_then(Value::as_str);
    if let Some(v) = text("avatarJoker").filter(|v| {
        v.strip_prefix("j_").is_some_and(|rest| {
            (1..=40).contains(&rest.len())
                && rest.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
    }) {
        s.avatar_joker = v.to_owned();
    }
    if let Some(n) = o.get("blindCol").and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && (1.0..=25.0).contains(n))
    {
        s.blind_col = n as u32;
    }
    use bridge_protocol::{NemesisLayout, TimerSound};
    match text("timerSound") {
        Some("always") => s.timer_sound = TimerSound::Always,
        Some("once") => s.timer_sound = TimerSound::Once,
        Some("off") => s.timer_sound = TimerSound::Off,
        _ => {}
    }
    if let Some(chat) = o.get("chat").and_then(Value::as_bool) {
        s.chat = chat;
    }
    match text("nemesisLayout") {
        Some("standard") => s.nemesis_layout = NemesisLayout::Standard,
        Some("mirrored") => s.nemesis_layout = NemesisLayout::Mirrored,
        Some("classic") => s.nemesis_layout = NemesisLayout::Classic,
        _ => {}
    }
    if let Some(show) = o.get("showMpContent").and_then(Value::as_bool) {
        s.show_mp_content = show;
    }
    if let Some(muted) = o.get("muted").and_then(Value::as_array) {
        s.muted = muted
            .iter()
            .filter_map(Value::as_str)
            .filter(|x| x.encode_utf16().count() <= 64)
            .take(256)
            .map(str::to_owned)
            .collect();
    }
    s
}

fn head(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

impl MpRuntime {
    pub fn new(deps: RuntimeDeps, opts: RuntimeOptions) -> Rc<Self> {
        let settings = load_settings(kv_get(deps.kv.as_deref(), SETTINGS_KEY));
        let lang = guess_lang(opts.language.as_deref());
        let clock = deps.sched.clone();
        let mut chat = Chat::new(Rc::new(move || clock.mono()));
        chat.enabled = settings.chat;
        for id in &settings.muted {
            chat.mute(id, true);
        }
        let hub_gate = HubGate::new(deps.hub.clone(), deps.sched.clone());
        let status = deps.hub.status();
        let this = Rc::new_cyclic(|me| Self {
            me_weak: me.clone(),
            deps,
            hub_gate,
            account: RefCell::default(),
            name: RefCell::new("Player".to_owned()),
            avatar_url: RefCell::default(),
            role: RefCell::default(),
            client: RefCell::default(),
            practice: RefCell::default(),
            replay_tap: RefCell::default(),
            practice_guard: RefCell::default(),
            join_hook: RefCell::default(),
            role_end_hook: RefCell::default(),
            settings: RefCell::new(settings),
            chat: RefCell::new(chat),
            lang,
            glyph_table: RefCell::default(),
            glyphs_loaded: Cell::new(false),
            checkpoint: RefCell::default(),
            hub_status: Cell::new(status),
            held: RefCell::default(),
            seat_query_pending: Cell::new(false),
            awaiting_catch_up: Cell::new(false),
            results: RefCell::default(),
            local_deck: RefCell::default(),
            local_stats: RefCell::default(),
            offs: RefCell::default(),
            site_blocked: RefCell::default(),
            pack_loads: RefCell::default(),
            stopped: Cell::new(false),
            hidden: Cell::new(false),
            ready: Cell::new(false),
            pending: RefCell::default(),
        });
        this.bind_bridge();
        this.bind_hub();
        this.boot(opts.intent, opts.invite);
        this
    }

    /* ─── Public surface ─── */

    pub fn me(&self) -> Option<Id> {
        self.account.borrow().clone()
    }

    pub fn name(&self) -> String {
        self.name.borrow().clone()
    }

    pub fn avatar_url(&self) -> Option<String> {
        self.avatar_url.borrow().clone()
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }

    pub fn role(&self) -> Option<RoleRef> {
        self.role.borrow().clone()
    }

    /// The host role, when this peer hosts.
    pub fn host(&self) -> Option<Rc<LobbyHost>> {
        match self.role() {
            Some(RoleRef::Host(h)) => Some(h),
            _ => None,
        }
    }

    /// The running match on this peer (None outside one).
    pub fn client(&self) -> Option<Rc<MatchClient>> {
        self.client.borrow().clone()
    }

    pub fn practice_client(&self) -> Option<Rc<MatchClient>> {
        self.practice.borrow().as_ref().map(|p| p.client.clone())
    }

    pub fn in_practice(&self) -> bool {
        self.practice.borrow().is_some()
    }

    pub fn settings(&self) -> MpSettings {
        self.settings.borrow().clone()
    }

    pub fn replay_tap(&self) -> Option<Rc<dyn ReplayTap>> {
        self.replay_tap.borrow().clone()
    }

    pub fn set_replay_tap(&self, tap: Option<Rc<dyn ReplayTap>>) {
        self.replay_tap.replace(tap);
    }

    /// Returns a `lobby_error` code that refuses Practice (never while searching).
    pub fn set_practice_guard(&self, guard: Option<PracticeGuard>) {
        self.practice_guard.replace(guard);
    }

    /// May take over a `ui_join` (true means handled; party reclaim).
    pub fn set_join_hook(&self, hook: Option<JoinHook>) {
        self.join_hook.replace(hook);
    }

    /// Sees why a role ended before Lua is told (true means handled, no `lobby_error`).
    pub fn set_role_end_hook(&self, hook: Option<RoleEndHook>) {
        self.role_end_hook.replace(hook);
    }

    pub fn create_lobby(
        &self,
        queue_mode: QueueMode,
        kind: LobbyKind,
        reclaim: Option<(String, String)>,
    ) -> Option<Rc<LobbyHost>> {
        if !self.require_account() {
            return None;
        }
        self.drop_role();
        let host = LobbyHost::new(self.me_weak.upgrade()?);
        self.role.replace(Some(RoleRef::Host(host.clone())));
        host.create(queue_mode, kind, reclaim);
        if self.hidden.get() {
            Role::set_hidden(&*host, true);
        }
        Some(host)
    }

    pub fn join_code(&self, code: &str, role: PlayerRole, rejoin_run_id: Option<String>) -> Option<Rc<LobbyMember>> {
        if !self.require_account() {
            return None;
        }
        if let Some(RoleRef::Member(m)) = self.role()
            && m.code().as_deref() == Some(code)
        {
            return Some(m);
        }
        self.drop_role();
        let member =
            LobbyMember::new(self.me_weak.upgrade()?, JoinOptions { code: code.to_owned(), role, rejoin_run_id });
        self.role.replace(Some(RoleRef::Member(member.clone())));
        if self.hidden.get() {
            Role::set_hidden(&*member, true);
        }
        Some(member)
    }

    /// The page's join (an invite while a session runs).
    pub fn join(&self, code: &str) {
        let code = code.to_owned();
        self.when_ready(Box::new(move |me| {
            me.join_code(&code, PlayerRole::Player, None);
        }));
    }

    /// The page's tab was hidden or shown. On return Lua drains its backlog; what it shows is sent again.
    pub fn set_hidden(&self, hidden: bool) {
        if self.stopped.get() {
            return;
        }
        self.hidden.set(hidden);
        if let Some(role) = self.role() {
            role.set_hidden(hidden);
        }
        if hidden {
            return;
        }
        if let Some(c) = self.current_client() {
            c.refresh();
        }
        self.view_again();
    }

    fn view_again(&self) {
        let Some(role) = self.role() else { return };
        if let Some(l) = role.lobby() {
            self.view(&l, role.kind() == RoleKind::Host, None);
        }
    }

    /// The browser tests' view of the session (`RuntimeSnapshot`), as JSON.
    #[cfg(feature = "mp-test")]
    pub fn snapshot_json(&self) -> String {
        use super::super::value::to_value;
        let client = self.current_client();
        let role = self.role();
        let kind = if self.in_practice() {
            Some("practice")
        } else {
            match &role {
                Some(RoleRef::Host(_)) => Some("host"),
                Some(RoleRef::Member(m)) if m.role == PlayerRole::Spectator => Some("spectator"),
                Some(RoleRef::Member(_)) => Some("member"),
                None => None,
            }
        };
        let hub = match self.hub_status.get() {
            HubStatus::Connected => "connected",
            HubStatus::Connecting => "connecting",
            HubStatus::Offline => "offline",
        };
        let lives = client.as_ref().map(|c| c.routing.borrow().lives.clone()).unwrap_or_default();
        let fields = [
            ("me", to_value(&self.me()).to_json()),
            ("role", to_value(&kind).to_json()),
            ("code", to_value(&role.as_ref().and_then(|r| r.code())).to_json()),
            ("lobby", to_value(&role.as_ref().and_then(|r| r.lobby())).to_json()),
            ("runId", to_value(&client.as_ref().map(|c| c.run_id().to_owned())).to_json()),
            ("hub", to_value(hub).to_json()),
            ("lastHs", client.as_ref().map_or(-1, |c| c.last_hs.get()).to_string()),
            (
                "result",
                to_value(&client.as_ref().and_then(|c| c.result.get()).map(|r| format!("{r:?}").to_lowercase()))
                    .to_json(),
            ),
            ("target", to_value(&client.as_ref().and_then(|c| c.target())).to_json()),
            ("lives", to_value(&lives).to_json()),
            ("checkpointSeq", to_value(&self.held_checkpoint().map(|cp| cp.seq)).to_json()),
        ];
        let body: Vec<String> = fields.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
        format!("{{{}}}", body.join(","))
    }

    pub fn stopped(&self) -> bool {
        self.stopped.get()
    }

    pub fn stop(&self) {
        if self.stopped.replace(true) {
            return;
        }
        if let Some(role) = self.role.take() {
            role.stop();
        }
        if let Some(c) = self.client.take() {
            c.stop();
        }
        self.stop_practice();
        for off in self.offs.take() {
            off();
        }
        self.pending.borrow_mut().clear();
    }

    /* ─── Boot ─── */

    fn boot(&self, intent: StartIntent, invite: Option<String>) {
        let weak = self.me_weak.clone();
        self.deps.hub.account(Box::new(move |account| {
            let Some(me) = weak.upgrade() else { return };
            let weak = me.me_weak.clone();
            me.deps.sched.soon(Box::new(move || {
                let Some(me) = weak.upgrade().filter(|me| !me.stopped.get()) else { return };
                let signed_in = account.is_some();
                if let Some(account) = account {
                    me.account.replace(Some(account.id));
                    me.name.replace(account.name);
                    me.avatar_url.replace(account.avatar_url);
                }
                me.push_net_status(None);
                me.ask_results();
                if signed_in {
                    me.seed_blocked_mutes();
                }
                me.send_history(read_history(me.deps.kv.as_deref()));
                me.load_glyphs();
                if let Some(invite) = invite {
                    me.join_code(&invite, PlayerRole::Player, None);
                } else if intent == StartIntent::Rejoin || rejoin_hint(me.deps.kv.as_deref()).is_some() {
                    // The hub drops an emit made before the socket is up, so the query waits for 'connected'.
                    me.seat_query_pending.set(true);
                    me.query_seat();
                }
                me.ready.set(true);
                for intent in me.pending.take() {
                    me.when_ready(intent);
                }
            }));
        }));
    }

    /// Runs `f` once the account is known, after the current call.
    fn when_ready(&self, f: Intent) {
        if !self.ready.get() {
            self.pending.borrow_mut().push(f);
            return;
        }
        let weak = self.me_weak.clone();
        self.deps.sched.soon(Box::new(move || {
            if let Some(me) = weak.upgrade().filter(|me| !me.stopped.get()) {
                f(&me);
            }
        }));
    }

    fn query_seat(&self) {
        if !self.seat_query_pending.get() || self.stopped.get() || self.deps.hub.status() != HubStatus::Connected {
            return;
        }
        self.seat_query_pending.set(false);
        self.hub_gate.emit(C2S::SeatQuery);
    }

    /// Results of matches this account left, queued at the hub.
    fn ask_results(&self) {
        if self.account.borrow().is_some() && !self.stopped.get() && self.deps.hub.status() == HubStatus::Connected {
            self.hub_gate.emit(C2S::MatchPending);
        }
    }

    /// Site blocks become chat mutes for this session (never written to the saved mute list).
    fn seed_blocked_mutes(&self) {
        let Some(load) = &self.deps.blocked_ids else { return };
        let weak = self.me_weak.clone();
        load(Box::new(move |ids| {
            let Some(me) = weak.upgrade().filter(|me| !me.stopped.get()) else { return };
            for id in ids.into_iter().take(MAX_SEEDED_MUTES) {
                if id.is_empty() || id.encode_utf16().count() > 64 {
                    continue;
                }
                me.chat.borrow_mut().mute(&id, true);
                me.site_blocked.borrow_mut().push(id);
            }
        }));
    }

    /* ─── Settings, glyphs, status ─── */

    fn save_settings(&self) {
        let text = kit::json::write(&*self.settings.borrow());
        kv_set(self.deps.kv.as_deref(), SETTINGS_KEY, text.as_deref());
    }

    fn load_glyphs(&self) {
        if self.glyphs_loaded.get() {
            return;
        }
        let Some(fs) = &self.deps.fs else { return };
        let path = bridge_protocol::paths::GLYPHS;
        if !fs.exists(path) {
            return;
        }
        let Some(bytes) = fs.read_file(path) else {
            (self.deps.log)("[mp] glyph table unreadable", true);
            return;
        };
        self.glyphs_loaded.set(true);
        let table = parse_glyphs(&bytes);
        let font = table
            .as_ref()
            .and_then(|t| t.fonts.get(t.index_of(&self.lang).unwrap_or(0)))
            .map_or_else(|| "unknown".to_owned(), |f| head(&f.0, 64));
        self.glyph_table.replace(table);
        self.deps.bridge.send(&J2L::Glyphs { font_key: font, path: path.to_owned() });
    }

    /// Runs `f` with the glyph bitmap of the player's language.
    pub fn with_glyphs<R>(&self, f: impl FnOnce(Option<&[u8]>) -> R) -> R {
        self.load_glyphs();
        f(glyphs_for(self.glyph_table.borrow().as_ref(), &self.lang))
    }

    fn push_net_status(&self, reason: Option<&str>) {
        let hub = match self.hub_status.get() {
            HubStatus::Connected => HubState::Connected,
            HubStatus::Connecting => HubState::Connecting,
            HubStatus::Offline => HubState::Offline,
        };
        self.deps.bridge.send(&J2L::NetStatus {
            hub,
            reason: reason.filter(|r| !r.is_empty()).map(|r| head(r, 64)),
            account: Account { name: head(&self.name.borrow(), 64), avatar_url: self.avatar_url() },
        });
    }

    fn send_history(&self, h: super::super::history::MatchHistory) {
        self.deps.bridge.send(&J2L::History {
            wins: h.wins,
            losses: h.losses,
            games: h.games,
            pvp_games: h.pvp_games,
            streak: h.streak,
            days: h.days,
        });
    }

    /* ─── The role context ─── */

    pub(super) fn role_hub(&self) -> Rc<HubGate> {
        self.hub_gate.clone()
    }

    pub(super) fn packs_held(&self) -> Vec<OptionalPack> {
        self.deps.packs.as_ref().map(|p| p.held()).unwrap_or_default()
    }

    /// Lua's lobby screen.
    pub(super) fn view(&self, state: &LobbyState, is_host: bool, block: Option<&str>) {
        self.sync_packs(state);
        self.deps.bridge.send(&J2L::LobbyView {
            state: Box::new(state.clone()),
            me: self.me().unwrap_or_default(),
            is_host,
            can_start: is_host && block.is_none(),
            start_block_reason: block.filter(|_| is_host).map(str::to_owned),
        });
    }

    pub(super) fn error(&self, code: &str) {
        self.deps.bridge.send(&J2L::LobbyError { code: head(code, 32) });
    }

    pub(super) fn chat_line(&self, line: ChatLine) {
        self.deps.bridge.send(&J2L::ChatLine { from: line.from, name: line.name, text: line.text, kind: line.kind });
    }

    pub(super) fn chat_state(&self) -> &RefCell<Chat> {
        &self.chat
    }

    /// A received chat line, shown unless muted, flooding or empty.
    pub(super) fn chat_received(&self, from: &str, name: &str, text: &str, system: bool) {
        let me = self.me();
        let line =
            self.with_glyphs(|bits| self.chat.borrow_mut().receive(from, name, text, system, me.as_deref(), bits));
        if let Some(line) = line {
            self.chat_line(line);
        }
    }

    /// The line shown for our own message.
    pub(super) fn chat_own(&self, name: &str, text: &str) {
        let me = self.me().unwrap_or_default();
        let line = self.with_glyphs(|bits| Chat::own_line(&me, name, text, bits));
        self.chat_line(line);
    }

    /// The lobby's ruleset needs optional packs: fetch the ones this peer lacks and tell the host.
    fn sync_packs(&self, state: &LobbyState) {
        let Some(store) = self.deps.packs.clone() else { return };
        let Some(me) = self.me() else { return };
        let Some(mine) = state.players.iter().find(|p| p.id == me && p.role == PlayerRole::Player) else { return };
        for kind in required_packs(&state.options.ruleset) {
            if store.has(kind) || self.pack_loads.borrow().contains(&kind) {
                continue;
            }
            self.pack_loads.borrow_mut().push(kind);
            let weak = self.me_weak.clone();
            store.ensure(
                kind,
                Box::new(move |ok| {
                    let Some(me) = weak.upgrade() else { return };
                    me.pack_loads.borrow_mut().retain(|k| *k != kind);
                    if me.stopped.get() {
                        return;
                    }
                    if !ok {
                        me.error("pack-failed");
                    } else if let Some(role) = me.role() {
                        role.player_info();
                    }
                }),
            );
        }
        let held = store.held();
        let mut shown = mine.packs.clone().unwrap_or_default();
        shown.dedup();
        if !held.is_empty()
            && held != shown
            && self.client.borrow().is_none()
            && let Some(role) = self.role()
        {
            role.player_info();
        }
    }

    pub(super) fn held_checkpoint(&self) -> Option<RefCheckpoint> {
        self.checkpoint.borrow().clone()
    }

    pub(super) fn hold_checkpoint(&self, cp: &RefCheckpoint) {
        let mut held = self.checkpoint.borrow_mut();
        if held.as_ref().is_none_or(|h| cp.run_id != h.run_id || cp.seq > h.seq) {
            *held = Some(cp.clone());
        }
    }

    /* ─── Roles ─── */

    fn require_account(&self) -> bool {
        if self.account.borrow().is_some() {
            return true;
        }
        self.error("auth-required");
        false
    }

    fn drop_role(&self) {
        if let Some(role) = self.role.take() {
            role.leave();
            role.stop();
        }
        self.end_match();
        self.stop_practice();
    }

    /// The role ended (left, kicked, closed).
    pub(super) fn role_ended(&self, why: &str) {
        let ended = self.role.take().and_then(|r| r.code());
        if let Some(code) = why.strip_prefix("seat-held:") {
            self.held.replace(Some((code.to_owned(), None)));
            self.error("seat-held");
            return;
        }
        if why != "left" {
            let hook = self.role_end_hook.borrow().clone();
            if !hook.is_some_and(|hook| hook(why, ended.as_deref())) {
                self.error(why);
            }
        }
        // Kicked, closed or refused while a match runs: the match is over for this peer.
        if self.client().is_some_and(|c| c.result.get().is_none()) {
            self.end_match();
        }
    }

    /// This member was promoted (hub `promote`).
    pub(super) fn promoted(
        &self,
        code: &str,
        token: &str,
        ice: Vec<super::super::seams::IceServerConfig>,
        lobby: LobbyState,
    ) {
        let Some(me) = self.me_weak.upgrade().filter(|me| !me.stopped.get()) else { return };
        let host = LobbyHost::new(me);
        self.role.replace(Some(RoleRef::Host(host.clone())));
        let memory = self.client().map(|c| MatchMemory {
            match_: c.match_().clone(),
            checkpoint: self.held_checkpoint().filter(|cp| cp.run_id == c.run_id()),
            last_hs: c.last_hs.get(),
        });
        (self.deps.log)(&["[mp] promoted to host of ", code].concat(), false);
        let previous = lobby.host_id.clone();
        host.adopt(code, token, ice, lobby, memory, &previous);
        if self.hidden.get() {
            Role::set_hidden(&*host, true);
        }
    }

    /// This host was replaced (hub `host-changed` naming someone else).
    pub(super) fn demoted(&self, code: &str) {
        if let Some(old) = self.role.take() {
            old.stop();
        }
        let Some(me) = self.me_weak.upgrade() else { return };
        let member =
            LobbyMember::new(me, JoinOptions { code: code.to_owned(), role: PlayerRole::Player, rejoin_run_id: None });
        self.role.replace(Some(RoleRef::Member(member.clone())));
        if self.hidden.get() {
            Role::set_hidden(&*member, true);
        }
    }

    /* ─── The match on this peer ─── */

    fn cue(&self) -> CueMode {
        use bridge_protocol::TimerSound;
        match self.settings.borrow().timer_sound {
            TimerSound::Always => CueMode::Always,
            TimerSound::Once => CueMode::Once,
            TimerSound::Off => CueMode::Off,
        }
    }

    /// Starts (or adopts) the local match. `how` is `start`, `rejoin` or `live`; `log_next` (a rejoin) is where this
    /// player's replay log continues.
    pub(super) fn begin_match(&self, m: &StartedMatch, how: &str, log_next: Option<u32>) {
        let me = self.me().unwrap_or_default();
        if how == "live" && self.client().is_some_and(|c| c.run_id() == m.run_id) {
            return;
        }
        if how == "rejoin" {
            let last = self.held_checkpoint().filter(|cp| cp.run_id == m.run_id).and_then(|cp| cp.last_outcome);
            if matches!(last, Some(RefMsg::Win { .. } | RefMsg::PlayerWon { .. })) {
                return; // the match is over: nothing to restore
            }
        }
        self.end_match();
        self.stop_practice();
        self.results.borrow_mut().clear();
        self.local_deck.take();
        self.local_stats.take();
        let (game, peer, result, heard) =
            (self.me_weak.clone(), self.me_weak.clone(), self.me_weak.clone(), self.me_weak.clone());
        let run_id = m.run_id.clone();
        let client = MatchClient::new(MatchClientOptions {
            sched: self.deps.sched.clone(),
            bridge: self.deps.bridge.clone(),
            match_: m.clone(),
            me: me.clone(),
            cue: self.cue(),
            send_game: Box::new(move |e| {
                if let Some(role) = game.upgrade().and_then(|me| me.role()) {
                    role.send_game(e);
                }
            }),
            send_peer: Box::new(move |msg, to| {
                if let Some(role) = peer.upgrade().and_then(|me| me.role()) {
                    role.send_peer(msg.into(), to);
                }
            }),
            on_result: Box::new(move |kind| {
                if let Some(me) = result.upgrade() {
                    me.on_result(&run_id, kind);
                }
            }),
            on_peer: Box::new(move |from, msg| {
                let (Some(me), PeerMsg::PlayerResult(d)) = (heard.upgrade(), msg) else { return };
                me.results.borrow_mut().insert(from, d.clone());
                if me.client().is_some_and(|c| c.result.get().is_some()) {
                    me.push_end_data();
                }
            }),
        });
        self.client.replace(Some(client));
        set_rejoin_hint(self.deps.kv.as_deref(), Some(&m.run_id));
        // A reload rejoin: Lua's replay recorder continues this player's log at the host's count of it.
        self.deps.bridge.send(&J2L::MatchStart(Box::new(MatchStart {
            started: m.clone(),
            me,
            log_next: log_next.filter(|_| how == "rejoin"),
        })));
        if how == "rejoin" {
            self.restore_snapshot(&m.run_id);
        }
    }

    fn restore_snapshot(&self, run_id: &str) {
        let weak = self.me_weak.clone();
        let run_id = run_id.to_owned();
        let restore = move |snap: Option<RejoinSnapshot>| {
            let Some(me) = weak.upgrade() else { return };
            let weak = me.me_weak.clone();
            me.deps.sched.soon(Box::new(move || {
                if let Some(me) = weak.upgrade() {
                    me.restore(&run_id, snap);
                }
            }));
        };
        match &self.deps.snapshots {
            Some(store) => {
                let id = self.client().map(|c| c.run_id().to_owned()).unwrap_or_default();
                store.get(&id, Box::new(restore));
            }
            None => restore(None),
        }
    }

    fn restore(&self, run_id: &str, snap: Option<RejoinSnapshot>) {
        let found = snap.filter(|_| self.client().is_some_and(|c| c.run_id() == run_id));
        let (Some(snap), Some(fs)) = (found, &self.deps.fs) else {
            (self.deps.log)(&format!("[mp] no snapshot for {run_id}: the run restarts from its seed"), true);
            self.awaiting_catch_up.set(true);
            return;
        };
        for dir in ["/rmh", "/rmh/mp"] {
            if !fs.exists(dir) {
                fs.mkdir(dir);
            }
        }
        self.awaiting_catch_up.set(true);
        use bridge_protocol::paths::{MP_RUN, MP_STATE};
        if !fs.write_file(MP_RUN, &snap.run) || !fs.write_file(MP_STATE, snap.state.as_bytes()) {
            (self.deps.log)("[mp] writing the snapshot failed", true);
            return;
        }
        self.deps.bridge.send(&J2L::RejoinRestore {
            run_id: run_id.to_owned(),
            snapshot_path: MP_RUN.to_owned(),
            state_path: MP_STATE.to_owned(),
        });
    }

    fn delete_snapshot(&self, run_id: &str) {
        if let Some(store) = &self.deps.snapshots {
            store.delete(run_id);
        }
    }

    fn record(&self, kind: MatchResultKind) {
        let h = record_result(self.deps.kv.as_deref(), kind, self.deps.sched.now());
        self.send_history(h);
    }

    fn on_result(&self, run_id: &str, kind: MatchResultKind) {
        self.record(kind);
        set_rejoin_hint(self.deps.kv.as_deref(), None);
        self.delete_snapshot(run_id);
        self.push_end_data();
    }

    fn push_end_data(&self) {
        let msg = J2L::EndData {
            players: self.results.borrow().clone(),
            deck: self.local_deck.borrow().clone(),
            stats: self.local_stats.borrow().clone(),
        };
        self.deps.bridge.send(&msg);
    }

    fn end_match(&self) {
        let client = self.client.take();
        self.awaiting_catch_up.set(false);
        let Some(c) = client else { return };
        c.stop();
        if c.result.get().is_none() {
            // Left before the end: the seat is given up, nothing to rejoin.
            set_rejoin_hint(self.deps.kv.as_deref(), None);
            self.delete_snapshot(c.run_id());
        }
    }

    /* ─── Practice: a local session, no network ─── */

    pub fn start_practice(&self, ruleset: &str, deck: &str, stake: u32, seed: Option<&str>) {
        if self.role.borrow().is_some() {
            return self.error("practice-busy");
        }
        let guard = self.practice_guard.borrow().clone();
        if let Some(block) = guard.and_then(|guard| guard()) {
            return self.error(&block);
        }
        // A ruleset with an optional pack starts once the pack is mounted.
        let missing: Vec<OptionalPack> = required_packs(ruleset)
            .into_iter()
            .filter(|k| !self.deps.packs.as_ref().is_some_and(|p| p.has(*k)))
            .collect();
        if !missing.is_empty() {
            let Some(store) = self.deps.packs.clone() else { return self.error("pack-failed") };
            let left = Rc::new(Cell::new((missing.len(), true)));
            for kind in missing {
                let (left, weak) = (left.clone(), self.me_weak.clone());
                let args = (ruleset.to_owned(), deck.to_owned(), stake, seed.map(str::to_owned));
                store.ensure(
                    kind,
                    Box::new(move |ok| {
                        let (n, all) = left.get();
                        left.set((n - 1, all && ok));
                        if n > 1 {
                            return;
                        }
                        let Some(me) = weak.upgrade().filter(|me| !me.stopped.get()) else { return };
                        if all && ok {
                            me.start_practice(&args.0, &args.1, args.2, args.3.as_deref());
                        } else {
                            me.error("pack-failed");
                        }
                    }),
                );
            }
            return;
        }
        let mut options = default_options_for(QueueMode::PvpNemesis);
        options.ruleset = ruleset.to_owned();
        let Ok(r) = resolve_ruleset(&ResolveInput { options, practice: true }) else { return self.error("invalid") };
        self.stop_practice();
        self.end_match();
        let me = self.me().unwrap_or_else(|| "me".to_owned());
        let settings = self.settings();
        let m = StartedMatch {
            run_id: (self.deps.random_id)(),
            seed: seed.map_or_else(|| (self.deps.random_seed)(), str::to_owned),
            stake,
            mp_stake: None,
            deck: deck.to_owned(),
            challenge: None,
            per_player: None,
            queue_mode: QueueMode::PvpNemesis,
            shape: shape_for(QueueMode::PvpNemesis, true),
            ruleset: r.options.ruleset.clone(),
            layers: r.resolved.layers.clone(),
            options: r.options,
            resolved: r.resolved.clone(),
            roster: vec![RosterEntry {
                id: me.clone(),
                name: head(&self.name.borrow(), 64),
                team: None,
                blind_col: settings.blind_col,
                avatar_joker: settings.avatar_joker,
            }],
            started_at: self.deps.sched.now(),
            host_id: me.clone(),
            content_hash: self.deps.content_hash.clone(),
        };
        let driver: Rc<RefCell<Weak<RefereeDriver>>> = Rc::default();
        let (to_driver, from) = (driver.clone(), me.clone());
        let client = MatchClient::new(MatchClientOptions {
            sched: self.deps.sched.clone(),
            bridge: self.deps.bridge.clone(),
            match_: m.clone(),
            me: me.clone(),
            cue: CueMode::Always,
            send_game: Box::new(move |e| {
                if let Some(driver) = to_driver.borrow().upgrade() {
                    driver.event(&from, e);
                }
            }),
            send_peer: Box::new(|_, _| {}),
            on_result: Box::new(|_| {}),
            on_peer: Box::new(|_, _| {}),
        });
        let (outcomes, mine) = (Rc::downgrade(&client), me);
        let made = RefereeDriver::new(RefereeDriverOptions {
            sched: self.deps.sched.clone(),
            match_: m,
            emit: Box::new(move |to, msg, hs| {
                if (to == "*" || to == mine)
                    && let Some(client) = outcomes.upgrade()
                {
                    client.outcome(msg, hs);
                }
            }),
            checkpoint: Box::new(|_| {}),
            on_over: Box::new(|_| {}),
            on_reseed: Box::new(|_| {}),
            first_hs: 0,
        });
        driver.replace(Rc::downgrade(&made));
        self.practice.replace(Some(Practice { driver: made.clone(), client }));
        self.deps.bridge.send(&J2L::PracticeStart {
            resolved: Box::new(r.resolved),
            deck: deck.to_owned(),
            stake,
            seed: seed.map(str::to_owned),
        });
        made.reset((self.deps.random_int)());
    }

    fn stop_practice(&self) {
        if let Some(p) = self.practice.take() {
            p.driver.stop();
            p.client.stop();
        }
    }

    /* ─── Lua to runtime ─── */

    fn bind_bridge(&self) {
        const HEARD: [&str; 27] = [
            "ui_create_lobby",
            "ui_join",
            "ui_spectate",
            "ui_leave",
            "ui_ready",
            "ui_set_team",
            "ui_set_option",
            "ui_set_deck",
            "ui_start",
            "ui_kick",
            "ui_mute",
            "ui_vote",
            "ui_draft",
            "ui_chat",
            "ui_practice",
            "ui_settings",
            "ui_return_lobby",
            "ui_seat",
            "ev",
            "peer",
            "flags",
            "timer_input",
            "snapshot",
            "log",
            "match_left",
            "deck_res_local",
            "stats_local",
        ];
        for t in HEARD {
            let weak = self.me_weak.clone();
            let off = self.deps.bridge.on(
                t,
                Rc::new(move |msg, _| {
                    if let Some(me) = weak.upgrade() {
                        me.on_lua(msg);
                    }
                }),
            );
            self.offs.borrow_mut().push(off);
        }
    }

    fn intent(&self, i: HostIntent) {
        if let Some(role) = self.role() {
            role.host_intent(i);
        }
    }

    fn on_lua(&self, msg: &L2J) {
        match msg {
            L2J::UiCreateLobby { queue_mode, kind } => {
                let queue_mode = *queue_mode;
                let kind = if *kind == CreateKind::Party { LobbyKind::Party } else { LobbyKind::Private };
                self.when_ready(Box::new(move |me| {
                    me.create_lobby(queue_mode, kind, None);
                }));
            }
            L2J::UiJoin { code } => {
                let code = code.clone();
                self.when_ready(Box::new(move |me| {
                    let hook = me.join_hook.borrow().clone();
                    if !hook.is_some_and(|hook| hook(&code)) {
                        me.join_code(&code, PlayerRole::Player, None);
                    }
                }));
            }
            L2J::UiSpectate { code } => {
                let code = code.clone();
                self.when_ready(Box::new(move |me| {
                    me.join_code(&code, PlayerRole::Spectator, None);
                }));
            }
            L2J::UiLeave {} => {
                self.drop_role();
                self.held.take();
            }
            L2J::UiReady { ready } => {
                if let Some(role) = self.role() {
                    role.ready(*ready);
                }
            }
            L2J::UiSetTeam { team } => {
                if let Some(role) = self.role() {
                    role.set_team(*team);
                }
            }
            L2J::UiSetOption { key, value } => {
                self.intent(HostIntent::SetOption { key: key.clone(), value: value.clone() });
            }
            L2J::UiSetDeck { deck, stake, mp_stake, challenge } => self.intent(HostIntent::SetDeck {
                deck: deck.clone(),
                stake: *stake,
                mp_stake: *mp_stake,
                challenge: challenge.clone(),
            }),
            L2J::UiStart {} => self.intent(HostIntent::Start),
            L2J::UiKick { user_id, .. } => self.intent(HostIntent::Kick { user_id: user_id.clone() }),
            L2J::UiMute { user_id, on } => {
                {
                    let mut chat = self.chat.borrow_mut();
                    let on = on.unwrap_or_else(|| !chat.is_muted(user_id));
                    chat.mute(user_id, on);
                    let site = self.site_blocked.borrow();
                    let mut own: Vec<String> = chat.muted.iter().filter(|id| !site.contains(id)).cloned().collect();
                    let extra = own.len().saturating_sub(256);
                    own.drain(..extra);
                    self.settings.borrow_mut().muted = own;
                }
                self.save_settings();
            }
            L2J::UiVote { step_id, option } => {
                if let Some(role) = self.role() {
                    role.vote(step_id, option);
                }
            }
            L2J::UiDraft { step_id, key } => {
                if let Some(role) = self.role() {
                    role.draft(step_id, key);
                }
            }
            L2J::UiChat { text } => {
                if let Some(role) = self.role() {
                    role.chat(text);
                }
            }
            L2J::UiPractice { ruleset, deck, stake, seed } => {
                let (ruleset, deck, stake, seed) = (ruleset.clone(), deck.clone(), *stake, seed.clone());
                self.when_ready(Box::new(move |me| me.start_practice(&ruleset, &deck, stake, seed.as_deref())));
            }
            L2J::UiSettings { avatar_joker, blind_col, nemesis_layout, timer_sound, show_mp_content, chat } => {
                let mut info = false;
                {
                    let mut s = self.settings.borrow_mut();
                    if let Some(v) = avatar_joker.as_ref().filter(|v| !v.is_empty() && **v != s.avatar_joker) {
                        s.avatar_joker.clone_from(v);
                        info = true;
                    }
                    if let Some(v) = blind_col.filter(|&v| v != 0 && v != s.blind_col) {
                        s.blind_col = v;
                        info = true;
                    }
                    if let Some(v) = timer_sound {
                        s.timer_sound = *v;
                    }
                    if let Some(v) = nemesis_layout {
                        s.nemesis_layout = *v;
                    }
                    if let Some(v) = show_mp_content {
                        s.show_mp_content = *v;
                    }
                    if let Some(v) = chat {
                        s.chat = *v;
                        self.chat.borrow_mut().enabled = *v;
                    }
                }
                self.save_settings();
                if info
                    && self.client().is_none()
                    && let Some(role) = self.role()
                {
                    role.player_info();
                }
            }
            L2J::UiReturnLobby {} => {
                self.intent(HostIntent::ReturnLobby);
                if self.client().is_some_and(|c| c.result.get().is_some()) {
                    self.end_match();
                }
                self.view_again();
            }
            L2J::UiSeat { op } => {
                let op = *op;
                self.when_ready(Box::new(move |me| me.on_seat(op)));
            }
            L2J::Ev { e } => {
                if let Some(c) = self.current_client() {
                    c.lua_event(e.clone());
                }
            }
            L2J::Peer(d) => {
                if let Some(c) = self.current_client() {
                    c.lua_peer(d.clone());
                }
            }
            L2J::Flags(flags) => {
                if let Some(c) = self.current_client() {
                    c.lua_flags(flags);
                }
                if self.awaiting_catch_up.get() && flags.ante > 0 {
                    self.awaiting_catch_up.set(false);
                    if let Some(role) = self.role() {
                        role.caught_up();
                    }
                }
            }
            L2J::TimerInput { op } => {
                if let Some(c) = self.current_client() {
                    c.lua_timer_input(*op);
                }
            }
            L2J::Snapshot { run_id } => self.on_snapshot(run_id),
            L2J::Log { batch } => {
                let Some(c) = self.client() else { return };
                for part in batch.chunks(limits::LOG_BATCH_MAX) {
                    // `log` is a broadcast like the peer kinds (replays); the roles relay it as one.
                    if let Some(role) = self.role() {
                        role.send_peer(WireMsg::Log(Log { run_id: c.run_id().to_owned(), batch: part.to_vec() }), "*");
                    }
                }
            }
            L2J::MatchLeft { how } => self.on_match_left(*how),
            L2J::DeckResLocal(d) => {
                self.local_deck.replace(Some(d.clone()));
                if self.client().is_some_and(|c| c.result.get().is_some()) {
                    self.push_end_data();
                }
            }
            L2J::StatsLocal(d) => {
                self.local_stats.replace(Some(d.clone()));
                if self.client().is_some_and(|c| c.result.get().is_some()) {
                    self.push_end_data();
                }
            }
            _ => {}
        }
    }

    fn current_client(&self) -> Option<Rc<MatchClient>> {
        self.client().or_else(|| self.practice_client())
    }

    fn on_snapshot(&self, run_id: &str) {
        let (Some(c), Some(fs), Some(store)) = (self.client(), &self.deps.fs, &self.deps.snapshots) else { return };
        let Some(code) = self.role().and_then(|r| r.code()) else { return };
        if c.run_id() != run_id {
            return;
        }
        use bridge_protocol::paths::{MP_RUN, MP_STATE};
        let state = if fs.exists(MP_STATE) { fs.read_file(MP_STATE) } else { Some(b"{}".to_vec()) };
        let (Some(run), Some(state)) = (fs.read_file(MP_RUN), state) else {
            (self.deps.log)("[mp] snapshot not saved: the run is unreadable", true);
            return;
        };
        store.put(RejoinSnapshot {
            run_id: run_id.to_owned(),
            code,
            saved_at: self.deps.sched.now(),
            run,
            state: String::from_utf8_lossy(&state).into_owned(),
        });
    }

    fn on_match_left(&self, how: MatchLeftHow) {
        if self.in_practice() {
            self.stop_practice();
            self.record(MatchResultKind::Practice);
            return;
        }
        match how {
            // `continue_sp`: the match is over for us and the run continues alone. Give the seat up.
            MatchLeftHow::Leave | MatchLeftHow::ContinueSp => self.drop_role(),
            MatchLeftHow::ReturnLobby => {
                self.intent(HostIntent::ReturnLobby);
                self.end_match();
            }
        }
    }

    fn on_seat(&self, op: SeatOp) {
        let held = self.held.take();
        let hinted = || rejoin_hint(self.deps.kv.as_deref());
        if op == SeatOp::Abandon {
            self.hub_gate.emit(C2S::Leave);
            if let Some(run_id) = held.and_then(|h| h.1).or_else(hinted) {
                self.delete_snapshot(&run_id);
            }
            set_rejoin_hint(self.deps.kv.as_deref(), None);
            return;
        }
        if let Some((code, run_id)) = held {
            let run_id = run_id.or_else(hinted);
            self.join_code(&code, PlayerRole::Player, run_id);
        }
    }

    /* ─── Hub ─── */

    fn bind_hub(&self) {
        let weak = self.me_weak.clone();
        let status = self.deps.hub.on_status(Rc::new(move |s, _, reason| {
            let Some(me) = weak.upgrade() else { return };
            me.hub_status.set(s);
            me.push_net_status(reason);
            if s == HubStatus::Connected {
                me.query_seat();
                me.ask_results();
            }
        }));
        // Lua shows it at the main menu; a match still mounted here has its own end.
        let weak = self.me_weak.clone();
        let result = self.deps.hub.on(
            "balatro:match:result",
            Rc::new(move |msg| {
                let (Some(me), S2C::MatchResult(d)) = (weak.upgrade(), msg) else { return };
                if me.client().is_none_or(|c| c.run_id() != d.run_id) {
                    me.deps.bridge.send(&J2L::LateResult(d.clone()));
                }
            }),
        );
        let weak = self.me_weak.clone();
        let seat = self.deps.hub.on(
            "balatro:seat",
            Rc::new(move |msg| {
                let (Some(me), S2C::Seat(d)) = (weak.upgrade(), msg) else { return };
                let Some(code) = d.code.as_deref().filter(|c| !c.is_empty()) else {
                    set_rejoin_hint(me.deps.kv.as_deref(), None);
                    return;
                };
                if me.role().and_then(|r| r.code()).as_deref() == Some(code) {
                    return;
                }
                if !d.started {
                    // Back to the waiting room.
                    me.join_code(code, PlayerRole::Player, None);
                    return;
                }
                me.held.replace(Some((code.to_owned(), d.run_id.clone())));
                me.error("seat-held");
            }),
        );
        self.offs.borrow_mut().extend([status, result, seat]);
    }
}
