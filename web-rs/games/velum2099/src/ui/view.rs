//! The markup, with the React page's classes and, where it styles an element itself, its own declarations.

use kit::js::{round, short};
use kit::{Html, act, html, number, use_t};

use super::{Msg, Page, Screen, Velum, dock};
use crate::engine::online;
use crate::engine::save::Save;
use crate::engine::story::Modal;
use crate::engine::{SCREENS, STORY, ToastKind, mission_by};
use crate::sound::Station;

const CYAN: &str = "#00ffea";
const MAGENTA: &str = "#ff00aa";
const DIM: &str = "#5f7da0";
const RED: &str = "#ff5a72";

pub const HELP: &[&str] = &[
    "  ╔═══ 命令列表 / COMMANDS ═══╗",
    "  /palette <0-7>         调色板 (Classic Cyber → Bebop)",
    "  /mode <all|dark|light>  调色板模式 (循环范围)",
    "  /palettelock <on|off>  锁定调色板 (停止自动循环)",
    "  /fov <50-110>          视场角",
    "  /cam <dist> [height]   相机距离/高度",
    "  /bloom <str> [thresh]  泛光强度/阈值",
    "  /scanlines <on|off>    扫描线开关",
    "  /edges <on|off>        建筑霓虹边框",
    "  /rain <0-2>            雨量",
    "  /speed <20-80>         最大速度",
    "  /drift <0.1-1.0>       漂移横向力",
    "  /glow <#RRGGBB>        底盘氖光颜色",
    "  /emissive <0-0.5>      车身自发光",
    "  /data [mode] [interval] 数据采集模式",
    "  /volume <0-1>          电台音量",
    "  /reset                 恢复默认值",
    "  /clear                 清屏",
    "  /start  /resume        启动模拟 / 返回模拟",
    "  /export                导出设置 JSON",
    "  ESC                    返回",
];

pub fn origin() -> String {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::window().location().origin().unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

/// How long the boot takes to type, in milliseconds.
pub fn boot_ms() -> f64 {
    400.0 + SCREENS.boot.0.iter().map(line_ms).sum::<f64>() + 600.0
}

/// A wait after every third character.
fn line_ms(line: &crate::engine::tables::Boot) -> f64 {
    line.text.chars().count().div_ceil(3) as f64 * line.delay
}

/// `MM.DD.YYYY  HH:MM:SS`, here.
fn stamp(clock: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(clock));
        format!(
            "{:02}.{:02}.{}  {:02}:{:02}:{:02}",
            d.get_month() + 1,
            d.get_date(),
            d.get_full_year(),
            d.get_hours(),
            d.get_minutes(),
            d.get_seconds()
        )
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let s = (clock / 1000.0) as u64 % 86_400;
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }
}

fn hex(color: u32) -> String {
    format!("#{color:06x}")
}

fn banner() -> Html {
    html! {
        div class="ascii-art glitch" aria-hidden="true" { (SCREENS.banner) }
        div class="term-line cyan" { "        神 经 驾 驶  —  自 动 驾 驶 数 据 采 集 平 台  v2.077" }
        div class="term-line" {}
    }
}

/// The boot's lines, each with its look, as far as they are typed after `ms`.
fn typed(ms: f64) -> Vec<(String, &'static str)> {
    let mut left = ms - 400.0;
    let mut out = Vec::new();
    for line in SCREENS.boot {
        if left < 0.0 {
            break;
        }
        let shown = if line.delay > 0.0 {
            ((left / line.delay) as usize).saturating_mul(3).saturating_add(1)
        } else {
            usize::MAX
        };
        out.push((line.text.chars().take(shown).collect(), &*line.cls));
        left -= line_ms(line);
    }
    out
}

/// What the boot begins with.
pub fn cover() -> Html {
    html! { div class="velum2099-root" { div id="terminal-screen" class="vl-end" { div { (banner()) } } } }
}

/// A button of the campaign's menu and the lobby.
fn button(msg: &Msg, color: &str, label: &str, sub: &str) -> Html {
    let look = ["border-color:", color].concat();
    html! {
        button type="button" class="vl-btn" style=(look) data-do=(act(msg)) {
            (label)
            @if !sub.is_empty() { span class="vl-sub" { (sub) } }
        }
    }
}

fn heading(text: &str, color: &str) -> Html {
    html! { h2 class="vl-h" style={ "color:" (color) } { (text) } }
}

fn para(text: &str, color: &str) -> Html {
    html! { div class="vl-p" style={ "color:" (color) } { (text) } }
}

fn meter(label: &str, class: &str, value: i32) -> Html {
    html! {
        div class="vs-meter" {
            div class="lbl" { span { (label) } span { (value) "%" } }
            div class={ "vs-bar " (class) } { i style={ "width:" (value) "%" } {} }
        }
    }
}

impl Velum {
    pub(super) fn draw_view(&self) -> Html {
        html! {
            @match &self.screen {
                Screen::Boot => { (self.boot_view()) }
                Screen::Menu => { (self.menu_view()) }
                Screen::Console { over } => {
                    @if *over { canvas id="game-canvas" data-canvas data-pointer="canvas" data-key="city" aria-label="VELUM 2099" {} }
                    (self.console_view(*over))
                }
                Screen::Story(page) => { (self.story_menu(page)) }
                Screen::Lobby => { (self.lobby_view()) }
                Screen::Drive => { (self.drive_view()) }
            }
        }
    }

    fn boot_view(&self) -> Html {
        let typed = typed(self.boot);
        html! {
            div id="terminal-screen" class="vl-end" { div {
                (banner())
                // The boot is long: the way out is there while it types.
                a class="term-line dim menu-item" href="/games" { "   退出 · QUIT" }
                @for (text, look) in &typed {
                    div class={ "term-line " (look) } { (text) }
                }
            } }
        }
    }

    fn menu_view(&self) -> Html {
        html! {
            main id="terminal-screen" class="vl-end" { div {
                (banner())
                @for (text, look) in &typed(f64::INFINITY) {
                    div class={ "term-line " (look) } { (text) }
                }
                div class="term-line magenta" aria-hidden="true" { "══════════════════════════════════════════" }
                h1 class="term-line cyan" { "   快递任务 · 限时送达 · 甩开警方追捕" }
                div class="term-line dim" { "   COURIER RUNS · TIMED DROPS · POLICE CHASES" }
                div class="term-line magenta" aria-hidden="true" { "══════════════════════════════════════════" }
                div class="term-line" { "   请选择操作：" }
                div class="term-line magenta" aria-hidden="true" { "══════════════════════════════════════════" }
                div class="term-line" {}
                @for (i, item) in SCREENS.menu.0.iter().enumerate() {
                    @let look = if i == self.selected { "term-line menu-item selected" } else { "term-line menu-item" };
                    // The way out is a link, to where the React page's quit goes.
                    @if &*item.action == "quit" {
                        a class=(look) href="/games" { "   " (item.label) }
                    } @else {
                        button type="button" class=(look) data-do=(act(&Msg::Pick(i))) { "   " (item.label) }
                    }
                }
                div class="term-line" {}
                @if !self.notice.is_empty() {
                    div class="term-line yellow" role="alert" { "   " (self.notice) }
                }
                div class="term-line" aria-hidden="true" { "  > " span class="cursor" {} }
            } }
        }
    }

    fn console_view(&self, over: bool) -> Html {
        let s = &self.settings;
        let on = |b: bool| if b { "ON" } else { "OFF" };
        let name = SCREENS.palette_names.0.get(s.palette as usize).map_or("", |n| &**n);
        let rows: [(&str, Vec<(&str, String)>); 5] = [
            (
                "视觉 / Visual",
                vec![
                    ("palette ............", format!("{name} ({})", s.palette)),
                    ("paletteMode ........", s.palette_mode.clone()),
                    ("paletteLock ........", on(s.palette_lock).to_owned()),
                    ("bloomStrength ......", s.show("bloomStrength")),
                    ("bloomThreshold .....", s.show("bloomThreshold")),
                    ("scanlines ..........", on(s.scanlines).to_owned()),
                    ("chromaticAberration ", s.show("chromaticAberration")),
                    ("buildingEdges ......", on(s.building_edges).to_owned()),
                ],
            ),
            (
                "相机 / Camera",
                vec![
                    ("fov ................", s.show("fov")),
                    ("cameraDistance .....", s.show("cameraDistance")),
                    ("cameraHeight ......", s.show("cameraHeight")),
                ],
            ),
            (
                "车辆 / Vehicle",
                vec![
                    ("maxSpeed ...........", s.show("maxSpeed")),
                    ("driftKick ..........", s.show("driftKick")),
                    ("vehicleEmissive ....", s.show("vehicleEmissive")),
                    ("neonUnderglow ......", s.show("neonUnderglow")),
                ],
            ),
            (
                "数据 / Data",
                vec![
                    ("dataMode ...........", s.data_mode.clone()),
                    ("dataCaptureInterval ", format!("{}s", s.data_capture_interval)),
                ],
            ),
            (
                "天气·音频 / Weather & Audio",
                vec![
                    ("rainIntensity ......", s.show("rainIntensity")),
                    ("radioVolume ........", s.show("radioVolume")),
                ],
            ),
        ];
        html! {
            main id="terminal-screen" class={ "vl-end" @if over { " overlay-mode" } } { div {
                div class="term-line magenta" aria-hidden="true" { "╔══════════════════════════════════════════════════════╗" }
                h1 class="term-line magenta" { "║         系 统 设 置 控 制 台  /  SETTINGS           ║" }
                div class="term-line magenta" aria-hidden="true" { "╚══════════════════════════════════════════════════════╝" }
                @for (title, lines) in &rows {
                    div class="term-line cyan" { "  ▸ " (title) }
                    @for (name, value) in lines {
                        div class="term-line yellow" { "    " (name) " " (value) }
                    }
                }
                div class="term-line dim" { "──────────────────────────────────────────" }
                div class="term-line dim" { "  输入 /help 查看命令  |  " @if over { "ESC 返回模拟" } @else { "ESC 返回菜单" } }
                div class="term-line dim" { "──────────────────────────────────────────" }
                div role="log" {
                    @for (text, look) in &self.console {
                        div class={ "term-line " (look) } { (text) }
                    }
                }
                form class="term-input-line" data-submit=(act(&Msg::Run)) {
                    span class="prompt" { "> " }
                    input class="vl-console" type="text" aria-label="/help" autocomplete="off" spellcheck="false"
                        value=(self.typed) data-input=(act(&Msg::Typed("$value".to_owned())));
                }
                (button(&Msg::Back, DIM, "◂  BACK", ""))
            } }
        }
    }

    fn story_menu(&self, page: &Page) -> Html {
        let save: &Save = &self.save;
        let back = |to: Msg| button(&to, DIM, "◂  BACK", "");
        html! {
            main class="vl-overlay" {
                div class="vl-panel" data-key=[Some(format!("{page:?}"))] {
                    h1 class="vl-title" { "◆ " (STORY.title) " ◆" }
                    p class="vl-tag" { "Run the Ghost Route. Carry the package the city wants erased." }
                    @match page {
                        Page::Main => {
                            @if save.exists {
                                @let current = save.data.current_mission_id.as_deref().and_then(mission_by).unwrap_or(&STORY.missions[0]);
                                (button(&Msg::Go(Page::Briefing(current.id.to_string())), CYAN, "▶  CONTINUE ROUTE",
                                    &format!("Act {} // {}", current.act, current.title)))
                            } @else {
                                (button(&Msg::Go(Page::NewGame), CYAN, "▶  BEGIN GHOST ROUTE", "Start a new campaign"))
                            }
                            (button(&Msg::Go(Page::Chapters), CYAN, "☰  CHAPTER SELECT", ""))
                            (button(&Msg::Go(Page::Archive), MAGENTA, "▤  EVIDENCE ARCHIVE", ""))
                            @if save.exists { (button(&Msg::Go(Page::Reset), RED, "⟲  RESET STORY SAVE", "")) }
                            (button(&Msg::Back, DIM, "◂  BACK TO TERMINAL", ""))
                        }
                        Page::NewGame => {
                            (heading("BEGIN GHOST ROUTE?", MAGENTA))
                            (para("This starts a separate campaign save. Free Roam progress will not be affected.", DIM))
                            (button(&Msg::StartNew, CYAN, "✓  CONFIRM — START CAMPAIGN", ""))
                            (back(Msg::Go(Page::Main)))
                        }
                        Page::Chapters => {
                            (heading("CHAPTER SELECT", CYAN))
                            @for (i, m) in STORY.missions.0.iter().enumerate() {
                                @if i == 0 || STORY.missions[i - 1].act != m.act { (heading(act_name(m.act), MAGENTA)) }
                                @let done = save.is_completed(&m.id);
                                @let open = done || save.is_unlocked(&m.id);
                                @if open {
                                    (button(&Msg::Go(Page::Briefing(m.id.to_string())), if done { "#7dffae" } else { CYAN },
                                        &format!("{}  {}", if done { "✓" } else { "▶" }, m.title), &m.subtitle))
                                } @else {
                                    button type="button" class="vl-btn locked" disabled {
                                        "🔒  " (m.title) span class="vl-sub" { (m.subtitle) }
                                    }
                                }
                            }
                            (back(Msg::Go(Page::Main)))
                        }
                        Page::Briefing(id) => {
                            @if let Some(m) = mission_by(id) {
                                (heading(&format!("ACT {} · {}", m.act, m.title), MAGENTA))
                                (para(&m.subtitle, CYAN))
                                (para(&m.briefing, "#dcefff"))
                                (heading("OBJECTIVES", CYAN))
                                ol class="vl-list" {
                                    @for o in m.objectives { li { (o.label) } }
                                }
                                (button(&Msg::Play(id.clone()), CYAN, "▶  BEGIN ROUTE", ""))
                            }
                            (back(Msg::Go(Page::Chapters)))
                        }
                        Page::Archive => {
                            (heading("EVIDENCE ARCHIVE", MAGENTA))
                            @let found: Vec<_> = STORY.evidence.0.iter().filter(|e| save.data.evidence_fragments.iter().any(|x| *x == *e.id)).collect();
                            @if found.is_empty() {
                                (para("No evidence recovered yet. Complete story missions to unlock archive entries.", DIM))
                            }
                            @for e in &found {
                                (button(&Msg::Go(Page::Evidence(e.id.to_string())), CYAN, &format!("▤  {}", e.title), ""))
                            }
                            (back(Msg::Go(Page::Main)))
                        }
                        Page::Evidence(id) => {
                            @if let Some(e) = STORY.evidence.into_iter().find(|e| *e.id == **id) {
                                (heading(&e.title, MAGENTA))
                                (para(&e.body, "#cfe9ff"))
                            }
                            (back(Msg::Go(Page::Archive)))
                        }
                        Page::Reset => {
                            (heading("RESET STORY SAVE?", RED))
                            (para("This permanently erases your Ghost Route campaign progress. Free Roam is unaffected.", DIM))
                            (button(&Msg::ResetSave, RED, "⚠  CONFIRM — ERASE CAMPAIGN", ""))
                            (back(Msg::Go(Page::Main)))
                        }
                    }
                }
            }
        }
    }

    fn lobby_view(&self) -> Html {
        let room = &self.room;
        let me = room.lobby.iter().flat_map(|l| &l.players).find(|p| p.id == room.me);
        let host = me.is_some_and(|p| p.is_host);
        let ready = me.is_some_and(|p| p.ready);
        let all = room
            .lobby
            .as_ref()
            .is_some_and(|l| !l.players.is_empty() && l.players.iter().all(|p| p.is_host || p.ready));
        html! {
            main class="vl-overlay" {
                div class="vl-panel" {
                    h1 class="vl-title" { "◆ VELUM 2099 — 多人巡航 / MULTIPLAYER ◆" }
                    label class="vl-row" {
                        span { "驾驶员 / CALLSIGN" }
                        input class="vl-input" type="text" maxlength="16" placeholder="Driver" value=(room.name)
                            data-input=(act(&Msg::Name("$value".to_owned())));
                    }
                    @if let Some(lobby) = &room.lobby {
                        div class="vl-code" { "房间码 / CODE:  " (lobby.room_id) }
                        div class="vl-row" {
                            (button(&Msg::CopyCode, CYAN, if room.copied == "code" { "✓ 已复制 / COPIED" } else { "复制房间码 / COPY CODE" }, ""))
                            (button(&Msg::CopyLink, CYAN, if room.copied == "link" { "✓ 已复制 / COPIED" } else { "复制邀请链接 / COPY LINK" }, ""))
                        }
                        h2 class="vl-h" { "在线驾驶员 / DRIVERS" }
                        ul class="vl-players" {
                            @for p in &lobby.players {
                                li data-key=(p.id) {
                                    span class="vl-dot" aria-hidden="true" style={ "background:" (hex(online::color(p.color_index))) } {}
                                    span class="vl-name" { (p.name) @if p.id == room.me { "  (你/you)" } }
                                    span style={ "color:" (if p.is_host { MAGENTA } else if p.ready { "#66ff88" } else { "#888" }) } {
                                        @if p.is_host { "主机/HOST" } @else if p.ready { "✓ READY" } @else { "…WAIT" }
                                    }
                                }
                            }
                        }
                        div class="vl-chat" role="log" {
                            @for (name, color, text) in &room.chat {
                                div { span style={ "color:" (hex(online::color(*color))) } { (name) ": " } (text) }
                            }
                        }
                        form class="vl-row" data-submit=(act(&Msg::Said)) {
                            input class="vl-input" type="text" maxlength="200" placeholder="输入消息… / message"
                                aria-label="输入消息… / message" value=(room.draft) data-input=(act(&Msg::Say("$value".to_owned())));
                        }
                        div class="vl-row" {
                            (button(&Msg::Ready, CYAN, if ready { "✓ 已准备 / READY" } else { "准备 / READY" }, ""))
                            @if host {
                                button type="button" class="vl-btn" disabled[!all] data-do=(act(&Msg::StartCruise)) { "🏁 开始 / START" }
                            }
                        }
                        (button(&Msg::Leave, "#888", "✕  离开房间 / LEAVE", ""))
                    } @else {
                        (button(&Msg::Create, CYAN, "▶  创建房间 / CREATE LOBBY", ""))
                        form class="vl-row" data-submit=(act(&Msg::Join)) {
                            input class="vl-input vl-caps" type="text" maxlength="6" placeholder="ROOM CODE" aria-label="ROOM CODE"
                                value=(room.code) data-input=(act(&Msg::Code("$value".to_owned())));
                            button type="submit" class="vl-btn" { "加入 / JOIN" }
                        }
                        (button(&Msg::LeaveLobbyScreen, "#888", "✕  返回菜单 / BACK", ""))
                    }
                    div class="vl-status" role="status" { (room.status) }
                }
            }
        }
    }

    fn drive_view(&self) -> Html {
        let Some(sim) = &self.sim else { return html! {} };
        let hud = &sim.hud;
        let weapon = &sim.weapon;
        let pulse = (self.clock * 0.008).sin() * 0.5 + 0.5;
        let dist = hud.distance.map(round);
        let timed = hud.time_left.zip(hud.time_max.filter(|&m| m != 0.0));
        let escaping = hud.escape > hud.bust && hud.escape > 0.0;
        let story = sim.story.as_ref();
        html! {
            canvas id="game-canvas" data-canvas data-pointer="canvas" data-key="city" aria-label="VELUM 2099" {}
            style { (Html::from_already_escaped_const(SCREENS.css.0)) }
            (super::map::hex_hud(0.12 + self.hex * 0.35 * pulse, self.hex * -60.0))
            div aria-hidden="true" {
                @for p in &self.phrases {
                    div class="vl-phrase" data-key=(p.id) style={
                        "top:" (short(p.y)) "px;font-size:" (short(p.size)) "px;color:hsla(" (p.hue) ",100%,65%," (short(p.opacity))
                        ");transform:translateX(" (short(p.x)) "px)" } {
                        (SCREENS.phrases[p.which])
                    }
                }
            }
            div id="vhs-timestamp" aria-hidden="true" {
                span class="rec-dot" {} "REC  " (stamp(self.clock)) "\nPLAY  ▶"
            }
            div class="vl-fps" aria-hidden="true" { (short((self.frames.2 * 10.0).round() / 10.0)) " FPS" }
            @if self.radio.station != Station::Off {
                div class="vl-radio" {
                    @if self.radio.station == Station::Lofi { "📻 NEURODRIVE FM — ♪ lo-fi beats" }
                    @else { "📻 NEURODRIVE FM — 🎷 jazz session" }
                }
            }
            div class="nd-hud" {
                div class="nd-panel nd-obj" {
                    div class="lbl" { (hud.objective) }
                    div class="row" {
                        @if dist.is_some() {
                            span class="arrow" aria-hidden="true" style={ "transform:rotate(" (short(hud.bearing)) "rad)" } { "▲" }
                        }
                        span class="dist" {
                            @if let Some(d) = dist {
                                (d) "m"
                                @if let Some((left, _)) = timed { " · " (left.ceil() as i64) "s" }
                            } @else { "..." }
                        }
                    }
                    @if let Some((left, max)) = timed {
                        div class={ "nd-timebar" @if left < 8.0 { " warn" } } {
                            i style={ "width:" (short((left / max).clamp(0.0, 1.0) * 100.0)) "%" } {}
                        }
                    }
                }
                div class="nd-panel nd-credits" {
                    div class="amt" { "¥" (number(hud.credits as f64)) }
                    div class="best" { "BEST ¥" (number(hud.best as f64)) }
                    div class="wanted" style="color:#ff5a72" {
                        @if hud.heat > 0 { ("★".repeat(hud.heat as usize)) ("☆".repeat(5 - hud.heat.min(5) as usize)) }
                    }
                }
                div class="nd-panel nd-speed" { span class="v" { (round(hud.speed)) } span class="u" { " KM/H" } }
                div class={ "nd-panel nd-weapon" @if weapon.overheated { " over" } } {
                    div class="lbl" { @if weapon.overheated { "OVERHEAT" } @else { "LASER" } }
                    div class={ "nd-wbar" @if weapon.overheated { " over" } } {
                        i style={ "width:" (short(weapon.heat.min(1.0) * 100.0)) "%" } {}
                    }
                }
                @if hud.police > 0 {
                    div class="nd-panel nd-pursuit" {
                        div class="ttl" {
                            @if escaping { "↑ LOSING THEM — KEEP GOING" }
                            @else { "⚠ POLICE PURSUIT — " (hud.police) " UNIT" @if hud.police > 1 { "S" } }
                        }
                        div class={ "nd-pbar " (if escaping { "esc" } else { "bust" }) } {
                            i style={ "width:" (short(if escaping { hud.escape } else { hud.bust } * 100.0)) "%" } {}
                        }
                    }
                }
                div class="nd-toasts" role="status" {
                    @for t in &self.toasts {
                        div class={ "nd-toast " (t.kind.word()) } data-key=(t.id) style=[(t.life <= 0.0).then_some("opacity:0")] {
                            (t.text)
                            @if t.post {
                                button type="button" class="vl-post" data-do=(act(&Msg::Post)) {
                                    (use_t("f-async-games").s("contract-post", "Post as contract"))
                                }
                            }
                        }
                    }
                }
            }
            div class="nd-map" {
                div class="nd-map-grip" aria-hidden="true" { "⠿ MAP ⠿" }
                (super::map::minimap(sim, &self.path))
            }
            div class="vs-root" {
                @if let Some(story) = story {
                    @if let Some(m) = story.data() {
                        div class="vs-track" {
                            div class="ttl" { "GHOST ROUTE" }
                            div class="mis" { "ACT " (m.act) " · " (m.title) }
                            div class="obj" { (story.label()) }
                            (meter("VELA", "vela", sim.save.data.vela_integrity))
                            (meter("ALERT", "alert", sim.save.data.neurodrive_alert))
                            @if story.carrying { (meter("CARGO", "cargo", story.cargo_integrity)) }
                        }
                    }
                }
                div class="vs-cards" role="log" {
                    @for card in &self.cards {
                        @let speaker = STORY.speakers.into_iter().find(|s| *s.id == *card.name);
                        @let color = speaker.map_or("#00ffd5", |s| &s.color);
                        div class={ "vs-card" @if card.torn || speaker.is_some_and(|s| s.glitch) { " glitch" } } data-key=(card.id)
                            style={ "border-left-color:" (color) @if card.life <= 0.0 { ";opacity:0" } } {
                            div class="who" style={ "color:" (color) } {
                                span { (speaker.map_or(card.name.as_str(), |s| &s.name)) }
                                span class="tag" { (speaker.map_or("", |s| &s.tag)) }
                            }
                            div class="msg" { (card.text) }
                        }
                    }
                }
                (self.modal())
            }
            (self.controls())
            @if sim.story.is_none() && !self.cruising || self.cruising { (self.board_view()) }
        }
    }

    fn modal(&self) -> Html {
        let Some(sim) = &self.sim else { return html! {} };
        let Some(story) = &sim.story else { return html! {} };
        let Some(modal) = &story.modal else { return html! {} };
        let option = |msg: &Msg, label: &str, desc: &str| {
            html! {
                button type="button" class="vs-opt" data-do=(act(msg)) {
                    (label)
                    @if !desc.is_empty() { span class="od" { (desc) } }
                }
            }
        };
        let endings = |id: &str| STORY.endings.into_iter().find(|e| *e.id == *id);
        html! {
            div class="vs-modal" role="dialog" aria-modal="true" data-key={ "m" (story.obj_index) (format!("{:?}", std::mem::discriminant(modal))) } {
                @match modal {
                    Modal::Choice => {
                        @let asked = story.data().and_then(|m| m.objectives.0.get(story.obj_index));
                        h2 { "决策 · DECISION" }
                        @if let Some(o) = asked {
                            div class="sub" { (o.label) }
                            @for c in o.choices { (option(&Msg::Choose(c.id.to_string()), &c.label, &c.desc)) }
                        }
                    }
                    Modal::Endings(on_offer) => {
                        h2 { "决策 · DECISION" }
                        div class="sub" { "Choose the fate of Velum" }
                        @for e in on_offer.iter().filter_map(|id| endings(id)) {
                            (option(&Msg::Choose(e.id.to_string()), &e.title, &e.tone))
                        }
                    }
                    Modal::Ending(id) => {
                        @if let Some(e) = endings(id) {
                            h2 { (e.title) }
                            div class="sub" { (e.tone) }
                            div class="body" { (e.outcome) }
                            @for line in e.final_text { div class="body" style="color:#9ff7ff" { (line.speaker) ": " (line.text) } }
                        }
                        (option(&Msg::Proceed(false), "结束 · END ▸", ""))
                    }
                    Modal::Complete(s) => {
                        h2 { "路线完成 · ROUTE COMPLETE" }
                        div class="sub" { (story.data().map_or("", |m| &m.title)) }
                        div class="vs-stats" {
                            span { "Credits " b { "+¥" (number(s.credits as f64)) } }
                            span { "Evidence " b { (s.evidence) } }
                            span { "Vela " b { (s.vela) "%" } }
                            span { "Alert " b { (s.alert) "%" } }
                        }
                        (option(&Msg::Proceed(false), if s.last { "完成战役 · FINISH CAMPAIGN ▸" } else { "继续 · CONTINUE ▸" }, ""))
                    }
                    Modal::Fail => {
                        h2 style="color:#ff5a72" { "路线失败 · ROUTE FAILED" }
                        @let failure = story.data().map(|m| &m.failure);
                        div class="body" style="text-align:center" {
                            (failure.map(|f| &*f.fail_text).filter(|t| !t.is_empty()).unwrap_or("The route collapsed."))
                        }
                        div class="vs-row" {
                            @if failure.is_none_or(|f| f.retry_allowed) { (option(&Msg::Proceed(true), "重试 · RETRY", "")) }
                            (option(&Msg::Proceed(false), "菜单 · STORY MENU", ""))
                        }
                    }
                }
            }
        }
    }

    /// The finger's stick and buttons. The canvas hears them, so that several can be held at once.
    fn controls(&self) -> Html {
        let f = &self.fingers;
        let exit = html! { button type="button" class="vl-exit" data-do=(act(&Msg::Exit)) { "EXIT" } };
        if !f.used {
            return exit;
        }
        let on = |held: Option<i32>| if held.is_some() { " on" } else { "" };
        html! {
            div class="nd-mc vl-through" aria-hidden="true" {
                @if let Some(super::Stick { from, knob, .. }) = &f.stick {
                    div class="base" style={ "display:block;left:" (short(from.0)) "px;top:" (short(from.1)) "px" } {
                        div class="knob" style={ "left:" (short(70.0 + knob.0)) "px;top:" (short(70.0 + knob.1)) "px" } {}
                    }
                }
                div class={ "btn drift" (on(f.drift)) } { "DRIFT" }
                div class={ "btn gas" (on(f.gas)) } { "GAS" }
                div class={ "btn fire" (on(f.fire)) } { "FIRE" }
                div class="hint" { "左摇杆转向/油门 · GAS 加速 · DRIFT 漂移 · FIRE 开火" }
            }
            (exit)
        }
    }

    fn board_view(&self) -> Html {
        let t = use_t("f-async-games");
        let b = &self.board;
        html! {
            button type="button" class="vl-dock" data-do=(act(&Msg::Board(true))) {
                @if b.active.is_some() { (t.s("contract-dock-active", "Contract running")) }
                @else { (t.s("contract-dock", "Contracts")) }
            }
            @if b.open {
                div class="vl-board" role="dialog" aria-modal="true" aria-label=(t.s("contract-board", "Contract board")) {
                    h2 { (t.s("contract-board", "Contract board")) }
                    p { (t.s("contract-board-help", "Routes other couriers posted. Take one, beat the record, and the route is credited to you. Finish any plain courier run to post your own.")) }
                    @if b.failed {
                        p { (t.s("contract-load-error", "The board did not load.")) }
                    } @else if let Some(list) = &b.list {
                        @if list.is_empty() {
                            p { (t.s("contract-empty", "No contracts yet. Deliver a package and post the first.")) }
                        } @else {
                            ul { @for c in list { (self.contract_row(c)) } }
                        }
                    } @else {
                        p { (t.s("contract-loading", "Loading…")) }
                    }
                    (button(&Msg::Board(false), DIM, "✕", ""))
                }
            }
        }
    }

    fn contract_row(&self, c: &dock::Posted) -> Html {
        let t = use_t("f-async-games");
        let holder = if c.mine {
            t.s("contract-held-you", "held by you").to_owned()
        } else {
            let name = c.holder.as_ref().and_then(|h| h.username.clone().or_else(|| h.name.clone()));
            let name = name.unwrap_or_else(|| t.s("contract-unknown", "a courier").to_owned());
            t.with("contract-held-by", "held by {{name}}", &[("name", &name)]).into_owned()
        };
        let metres = c.metres();
        html! {
            li data-key=(c.id) {
                span {
                    b { (dock::time(c.best_seconds)) }
                    " " (t.with("contract-leg", "{{metres}} m leg", &[("metres", &metres)]))
                    " · " (holder) " · " (t.count("contract-runs", "{{count}} run", "{{count}} runs", c.runs))
                }
                button type="button" class="vl-btn" data-do=(act(&Msg::Take(c.id.clone()))) {
                    (t.s("contract-take", "Take it"))
                }
            }
        }
    }

    /// Whether the board may ask who the reader is: the server decides, and says 401.
    pub fn signed_in(&self) -> bool {
        self.signed_in
    }

    pub fn toasts(&self) -> impl Iterator<Item = (&str, ToastKind)> {
        self.toasts.iter().map(|t| (t.text.as_str(), t.kind))
    }
}

fn act_name(act: i32) -> &'static str {
    match act {
        1 => "ACT I — THE WRONG PACKAGE",
        2 => "ACT II — THE CITY RECORDS EVERYTHING",
        3 => "ACT III — GHOST ROUTE",
        4 => "ACT IV — BLACKBOX CITY",
        _ => "ACT V — THE LAST HUMAN DRIVER",
    }
}
