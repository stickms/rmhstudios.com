//! Minesweeper (`MinesweeperApp.tsx`): three levels and a field of one's own, a safe first press, flags and question
//! marks, chords and best times. Settings and statistics are kept under `dunesday:minesweeper`.

pub mod rules;

use kit::{Html, Key, T};
use maud::html;
use serde::{Deserialize, Serialize};

use crate::apps::cards::chrome::{self, Line, Room};
use crate::engine::value::Object;
use crate::ui::app::{App, At, Ctx};
use crate::ui::icons::icon;
use crate::ui::msg::Drag;
use crate::ui::sfx::Sfx;

use rules::{Cell, CellState, Dims, Field, Heard, LEVELS, Record, Status, max_mines, valid_dims};

const KEY: &str = "dunesday:minesweeper";
const LONG_PRESS_MS: f64 = 450.0;
/// The menu bar and the status bar, about, and the host's padding.
const BARS: f64 = 63.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A press of a pointer on a tile: only the first button says it.
    Press(usize, Drag),
    /// Any button going down on a tile.
    Down(usize),
    Click(usize),
    /// The other button, or a long press.
    Context(usize),
    Long(u32),
    GridKey(String),
    Key(String),
    FlagMode,
    Menu(usize),
    MenuClose,
    MenuKey(String),
    New,
    Level(String),
    OpenCustom,
    Rows(String),
    Cols(String),
    Mines(String),
    Custom,
    Stats,
    ResetStats,
    Marks,
    About,
    Exit,
    CloseDialog,
    Tick(u32),
    Measure,
}

#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    Lost,
    Won,
    Custom,
    Stats,
    About,
}

struct Press {
    cell: usize,
    from: (f64, f64),
    wait: u32,
    touch: bool,
}

pub struct Minesweeper {
    pub field: Field,
    saved: Object,
    custom: Dims,
    dialog: Option<Dialog>,
    menu: Option<usize>,
    menu_at: usize,
    focus: usize,
    flag_mode: bool,
    said: String,
    draft: [String; 3],
    draft_error: String,
    press: Option<Press>,
    presses: u32,
    /// A long press flagged: the click that follows is its own.
    fired: bool,
    /// A key has answered for this tile: a click the browser makes of it is not another move.
    swallow: Option<usize>,
    touched: bool,
    chorded_at: f64,
    room: Room,
    /// Numbers the games, whose clocks a new one stops.
    game: u32,
    ticking: bool,
}

fn level_name(t: T, level: &str) -> &'static str {
    match level {
        "beginner" => t.s("ms-level-beginner", "Beginner"),
        "intermediate" => t.s("ms-level-intermediate", "Intermediate"),
        "expert" => t.s("ms-level-expert", "Expert"),
        _ => t.s("ms-level-custom-name", "Custom"),
    }
}

fn read_saved(saved: &Object) -> (String, Dims, bool, Record) {
    let level = saved.get::<String>("level");
    let level = level.filter(|l| l == "custom" || LEVELS.iter().any(|known| known.0 == l));
    let custom = saved.object("custom");
    let number = |key| custom.get::<f64>(key).unwrap_or(f64::NAN);
    let custom = valid_dims(number("rows"), number("cols"), number("mines"))
        .unwrap_or(Dims { rows: 9, cols: 9, mines: 10 });
    let marks = saved.get::<bool>("marks").unwrap_or(true);
    let record = Record { best: saved.record("best"), played: saved.record("played"), won: saved.record("won") };
    (level.unwrap_or_else(|| "beginner".to_owned()), custom, marks, record)
}

impl Minesweeper {
    fn keep(&mut self, ctx: &mut Ctx<Msg>) {
        self.saved.set("level", &self.field.level);
        self.saved.set("custom", &self.custom);
        self.saved.set("marks", &self.field.marks);
        self.saved.set("best", &self.field.record.best);
        self.saved.set("played", &self.field.record.played);
        self.saved.set("won", &self.field.record.won);
        ctx.store(KEY, self.saved.text());
    }

    fn fresh(&mut self, ctx: &mut Ctx<Msg>, dims: Dims) {
        self.field.game = rules::Game::empty(dims);
        self.field.elapsed = 0.0;
        (self.dialog, self.press, self.ticking) = (None, None, false);
        self.said.clear();
        self.focus = self.focus.min(dims.rows * dims.cols - 1);
        self.game += 1;
        ctx.sfx(Sfx::Chime);
    }

    fn again(&mut self, ctx: &mut Ctx<Msg>) {
        let g = &self.field.game;
        let dims = Dims { rows: g.rows, cols: g.cols, mines: g.mines };
        self.fresh(ctx, dims);
    }

    fn choose(&mut self, ctx: &mut Ctx<Msg>, level: &str, custom: Dims) {
        self.field.level = level.to_owned();
        self.custom = custom;
        self.keep(ctx);
        let dims = LEVELS.iter().find(|l| l.0 == level).map_or(custom, |l| l.1);
        self.focus = 0;
        self.fresh(ctx, dims);
    }

    /// What a move is heard as, and what follows a game's end.
    fn heard(&mut self, ctx: &mut Ctx<Msg>, heard: Option<Heard>) {
        let Some(heard) = heard else { return };
        let t = ctx.desk.words();
        match heard {
            Heard::Tick => ctx.sfx(Sfx::Tick),
            Heard::Pop => ctx.sfx(Sfx::Pop),
            Heard::Bloop => ctx.sfx(Sfx::Bloop),
            Heard::Undo => ctx.sfx(Sfx::Undo),
            Heard::Lost => {
                self.keep(ctx);
                self.said = t.s("ms-announce-lost", "You hit a mine. Game lost.").to_owned();
                self.dialog = Some(Dialog::Lost);
                ctx.sfx(Sfx::Pop);
                ctx.focus(".ds-os-win--active .ds-ms [data-autofocus]");
            }
            Heard::Won => {
                self.keep(ctx);
                let time = kit::js::short(self.field.last.time);
                self.said = t.with("ms-announce-won", "You won in {{time}} seconds!", &[("time", &time)]).into_owned();
                self.dialog = Some(Dialog::Won);
                ctx.sfx(Sfx::Fanfare);
                ctx.focus(".ds-os-win--active .ds-ms [data-autofocus]");
            }
        }
        if self.field.game.status == Status::Playing && !self.ticking {
            self.ticking = true;
            ctx.later(250.0, Msg::Tick(self.game));
        }
    }

    fn reveal(&mut self, ctx: &mut Ctx<Msg>, i: usize) {
        let now = ctx.desk.now;
        let heard = self.field.reveal(i, now, &mut || ctx.cx.random());
        self.heard(ctx, heard);
    }

    fn chord(&mut self, ctx: &mut Ctx<Msg>, i: usize) {
        let heard = self.field.chord(i, ctx.desk.now);
        self.heard(ctx, heard);
    }

    fn flag(&mut self, ctx: &mut Ctx<Msg>, i: usize) {
        let heard = self.field.flag(i);
        self.heard(ctx, heard);
    }

    fn press(&mut self, ctx: &mut Ctx<Msg>, i: usize, drag: &Drag) {
        match drag.phase.as_str() {
            "down" => {
                (self.focus, self.touched, self.swallow) = (i, drag.touch, None);
                if drag.touch {
                    self.fired = false;
                    self.presses += 1;
                    self.press = Some(Press { cell: i, from: (drag.x(), drag.y()), wait: self.presses, touch: true });
                    ctx.later(LONG_PRESS_MS, Msg::Long(self.presses));
                }
            }
            "move" => {
                let far = self.press.as_ref().is_some_and(|p| (drag.x() - p.from.0).hypot(drag.y() - p.from.1) > 10.0);
                if far {
                    self.press = None;
                }
            }
            _ => self.press = None,
        }
    }

    fn grid_key(&mut self, ctx: &mut Ctx<Msg>, key: &str) {
        let g = &self.field.game;
        let (rows, cols) = (g.rows, g.cols);
        let (r, c) = (self.focus / cols, self.focus % cols);
        let next = match key {
            "arrowup" => r.saturating_sub(1) * cols + c,
            "arrowdown" => (r + 1).min(rows - 1) * cols + c,
            "arrowleft" => r * cols + c.saturating_sub(1),
            "arrowright" => r * cols + (c + 1).min(cols - 1),
            "home" => r * cols,
            "ctrl+home" => 0,
            "end" => r * cols + cols - 1,
            "ctrl+end" => rows * cols - 1,
            "enter" | "space" => {
                self.swallow = Some(self.focus);
                return self.reveal(ctx, self.focus);
            }
            "shift+enter" => {
                self.swallow = Some(self.focus);
                return self.flag(ctx, self.focus);
            }
            "f" => return self.flag(ctx, self.focus),
            _ => return,
        };
        self.focus = next;
        ctx.focus(".ds-os-win--active .ds-ms__cell[tabindex=\"0\"]");
    }

    fn close_dialog(&mut self, ctx: &mut Ctx<Msg>) {
        self.dialog = None;
        ctx.focus(".ds-os-win--active .ds-ms__cell[tabindex=\"0\"]");
    }

    fn submit(&mut self, ctx: &mut Ctx<Msg>) {
        let [rows, cols, mines] = [0, 1, 2].map(|i| number(&self.draft[i]));
        if let Some(dims) = valid_dims(rows, cols, mines) {
            return self.choose(ctx, "custom", dims);
        }
        let whole = |n: f64| n.is_finite() && n.fract() == 0.0;
        let max = if whole(rows) && whole(cols) {
            max_mines(rows.clamp(9.0, 24.0) as usize, cols.clamp(9.0, 30.0) as usize)
        } else {
            668
        };
        let text = "Height must be 9–24, width 9–30, and mines 10–{{max}}.";
        self.draft_error = ctx.desk.words().with("ms-custom-error", text, &[("max", &max)]).into_owned();
    }
}

/// `Number(text)` of a number field: nothing typed is 0.
fn number(text: &str) -> f64 {
    let text = text.trim();
    if text.is_empty() { 0.0 } else { kit::json::read(text).unwrap_or(f64::NAN) }
}

impl App for Minesweeper {
    type Msg = Msg;
    const KEYS: &'static [&'static str] = &[KEY];

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let saved = ctx.read(KEY).map(Object::read).unwrap_or_default();
        let (level, custom, marks, record) = read_saved(&saved);
        #[cfg(target_arch = "wasm32")]
        buttons::watch();
        ctx.later(0.0, Msg::Measure);
        Self {
            field: Field::new(&level, custom, marks, record),
            saved,
            custom,
            dialog: None,
            menu: None,
            menu_at: 0,
            focus: 0,
            flag_mode: false,
            said: String::new(),
            draft: ["9".to_owned(), "9".to_owned(), "10".to_owned()],
            draft_error: String::new(),
            press: None,
            presses: 0,
            fired: false,
            swallow: None,
            touched: false,
            chorded_at: 0.0,
            room: Room::default(),
            game: 0,
            ticking: false,
        }
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        self.room.measure(ctx.desk, ctx.win, BARS, ".ds-ms__host");
        if !matches!(msg, Msg::Menu(_) | Msg::MenuKey(_) | Msg::Tick(_) | Msg::Long(_) | Msg::Measure) {
            self.menu = None;
        }
        match msg {
            Msg::Press(i, drag) => self.press(ctx, i, &drag),
            // Both buttons, or the middle one.
            Msg::Down(i) => {
                let held = buttons_held();
                if held & 4 != 0 || held & 3 == 3 {
                    self.chorded_at = ctx.desk.now;
                    self.chord(ctx, i);
                }
            }
            Msg::Click(i) => {
                if ctx.desk.now - self.chorded_at < 400.0 || self.swallow.take() == Some(i) {
                    return;
                }
                if std::mem::take(&mut self.fired) {
                    return;
                }
                self.focus = i;
                let open = self.field.game.cells.get(i).is_some_and(|c| c.state == CellState::Open);
                if self.flag_mode && !open {
                    self.flag(ctx, i);
                } else {
                    self.reveal(ctx, i);
                }
            }
            Msg::Context(i) => {
                if buttons_held() & 3 == 3 {
                    self.chorded_at = ctx.desk.now;
                    self.chord(ctx, i);
                } else if !self.touched && ctx.desk.now - self.chorded_at >= 400.0 {
                    // A finger's long press has flagged already.
                    self.flag(ctx, i);
                }
            }
            Msg::Long(wait) => {
                if let Some(press) = self.press.take_if(|p| p.wait == wait && p.touch) {
                    self.fired = true;
                    self.flag(ctx, press.cell);
                }
            }
            Msg::GridKey(key) => self.grid_key(ctx, &key),
            Msg::Key(key) => match key.as_str() {
                "f2" => self.again(ctx),
                "escape" if self.dialog.is_some() => self.close_dialog(ctx),
                _ => {}
            },
            Msg::FlagMode => self.flag_mode = !self.flag_mode,
            Msg::Menu(i) => {
                self.menu = (self.menu != Some(i)).then_some(i);
                if self.menu.is_some() {
                    self.menu_at = chrome::step(&self.lines(ctx.desk.words(), i, |_| String::new()), 0, "home");
                    ctx.focus(".ds-os-win--active .ds-menu7-item[tabindex=\"0\"]");
                }
            }
            Msg::MenuClose | Msg::Measure => {}
            Msg::MenuKey(key) => match (key.as_str(), self.menu) {
                ("escape" | "tab", _) => {
                    self.menu = None;
                    ctx.focus(".ds-os-win--active .ds-ms__menubtn");
                }
                (key, Some(i)) => {
                    let lines = self.lines(ctx.desk.words(), i, |_| String::new());
                    self.menu_at = chrome::step(&lines, self.menu_at, key);
                    ctx.focus(".ds-os-win--active .ds-menu7-item[tabindex=\"0\"]");
                }
                _ => {}
            },
            Msg::New => self.again(ctx),
            Msg::Level(level) => self.choose(ctx, &level, self.custom),
            Msg::OpenCustom => {
                let d = self.custom;
                self.draft = [d.rows.to_string(), d.cols.to_string(), d.mines.to_string()];
                self.draft_error.clear();
                self.dialog = Some(Dialog::Custom);
            }
            Msg::Rows(v) => self.draft[0] = v,
            Msg::Cols(v) => self.draft[1] = v,
            Msg::Mines(v) => self.draft[2] = v,
            Msg::Custom => self.submit(ctx),
            Msg::Stats => self.dialog = Some(Dialog::Stats),
            Msg::ResetStats => {
                self.field.record = Record::default();
                self.keep(ctx);
            }
            Msg::Marks => {
                self.field.marks = !self.field.marks;
                self.keep(ctx);
            }
            Msg::About => self.dialog = Some(Dialog::About),
            Msg::Exit => ctx.close(),
            Msg::CloseDialog => self.close_dialog(ctx),
            Msg::Tick(game) => {
                if game != self.game {
                    return;
                }
                self.ticking = self.field.game.status == Status::Playing;
                if self.ticking {
                    let secs = ((ctx.desk.now - self.field.started_at) / 1000.0).floor() + 1.0;
                    self.field.elapsed = secs.min(999.0);
                    ctx.later(250.0, Msg::Tick(game));
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let name = key.key.to_lowercase();
        (name == "f2" || name == "escape" && self.dialog.is_some()).then_some(Msg::Key(name))
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let g = &self.field.game;
        let (w, h) = self.room.size(at.desk, at.win, BARS);
        let fit = |room: f64, n: usize| (room - (n as f64 - 1.0)) / n as f64;
        let size = fit(w - 20.0, g.cols).min(fit(h - 20.0, g.rows)).floor().clamp(18.0, 34.0);
        let flags = g.cells.iter().filter(|c| c.state == CellState::Flag).count();
        let left = g.mines as i64 - flags as i64;
        let level = level_name(t, &self.field.level);
        let board = match g.status {
            Status::Ready => "ds-ms__board ds-ms__board--ready",
            Status::Playing => "ds-ms__board ds-ms__board--playing",
            Status::Won => "ds-ms__board ds-ms__board--won",
            Status::Lost => "ds-ms__board ds-ms__board--lost",
        };
        let label = t.with(
            "ms-board",
            "Minefield, {{level}}: {{rows}} rows by {{cols}} columns",
            &[("level", &level), ("rows", &g.rows), ("cols", &g.cols)],
        );
        let menus = [t.s("ms-menu-game", "Game"), t.s("ms-menu-help", "Help")];
        let elapsed = kit::js::short(self.field.elapsed);
        html! {
            div class="ds-ms" data-listen="f2 escape" data-keydown=(at.act(Msg::Key("$key".into()))) {
                div class="ds-ms__menubar" role="toolbar" aria-label=(t.s("ms-menubar", "Minesweeper menu"))
                    style=[self.menu.map(|_| "position:relative;z-index:2600")] {
                    @for (i, name) in menus.iter().enumerate() {
                        span style="position:relative;display:inline-flex" {
                            button type="button" class="ds-ms__menubtn" aria-haspopup="menu"
                                aria-expanded=(if self.menu == Some(i) { "true" } else { "false" })
                                data-do=(at.act(Msg::Menu(i))) { (name) }
                            @if self.menu == Some(i) {
                                (chrome::menu(
                                    name,
                                    &self.lines(t, i, |msg| at.act(msg)),
                                    self.menu_at,
                                    at.act(Msg::MenuKey("$key".into())),
                                ))
                            }
                        }
                    }
                    span class="ds-ms__spacer" {}
                    button type="button"
                        class={ (if self.flag_mode { "ds-btn7 ds-ms__flagmode ds-ms__flagmode--on" } else { "ds-btn7 ds-ms__flagmode" }) }
                        aria-pressed=(if self.flag_mode { "true" } else { "false" }) data-do=(at.act(Msg::FlagMode))
                        title=(t.s("ms-flagmode-hint", "When on, tapping a tile flags it")) {
                        (lucide(FLAG, 14, ""))
                        span { (t.s("ms-flagmode", "Flag mode")) }
                    }
                }
                @if self.menu.is_some() { (chrome::backdrop(at.act(Msg::MenuClose))) }
                div class="ds-ms__host" {
                    div class=(board) role="grid" aria-label=(label) aria-rowcount=(g.rows) aria-colcount=(g.cols)
                        style={ "--ms-cell:" (kit::js::short(size)) "px;--ms-cols:" (g.cols) }
                        data-listen="arrowup arrowdown arrowleft arrowright home end ctrl+home ctrl+end enter shift+enter space f"
                        data-keydown=(at.act(Msg::GridKey("$key".into()))) {
                        @for (r, row) in g.cells.chunks(g.cols).enumerate() {
                            div role="row" class="ds-ms__row" data-key={ "r" (r) } aria-rowindex=(r + 1) {
                                @for (c, cell) in row.iter().enumerate() {
                                    (self.cell(at, r * g.cols + c, *cell, r, c))
                                }
                            }
                        }
                    }
                }
                div class="ds-ms__status" {
                    span class="ds-ms__counter" title=(t.s("ms-time", "Time")) {
                        (lucide(CLOCK, 16, ""))
                        span class="ds-ms__counter-value" {
                            span class="ds-ms__sr" { (t.s("ms-time", "Time")) ": " }
                            (elapsed)
                        }
                    }
                    span class="ds-ms__level" { (level) }
                    span class="ds-ms__counter" title=(t.s("ms-mines-left", "Mines left")) {
                        span class="ds-ms__counter-value" {
                            span class="ds-ms__sr" { (t.s("ms-mines-left", "Mines left")) ": " }
                            (left)
                        }
                        (lucide(BOMB, 16, ""))
                    }
                }
                div class="ds-ms__sr" role="status" aria-live="polite" { (self.said) }
                @if let Some(dialog) = self.dialog { (self.dialog_view(at, dialog)) }
            }
        }
    }
}

impl Minesweeper {
    fn lines(&self, t: T, i: usize, act: impl Fn(Msg) -> String) -> Vec<Line> {
        if i == 1 {
            return vec![Line::new(t.s("ms-menu-about", "About Minesweeper"), act(Msg::About))];
        }
        let now = self.field.level.as_str();
        let level = |key, english, level: &str| {
            let checked = Some(now == level);
            Line { checked, ..Line::new(t.s(key, english), act(Msg::Level(level.to_owned()))) }
        };
        vec![
            Line { hint: "F2", bold: true, ..Line::new(t.s("ms-menu-new", "New game"), act(Msg::New)) },
            Line::separator(),
            level("ms-level-beginner", "Beginner", "beginner"),
            level("ms-level-intermediate", "Intermediate", "intermediate"),
            level("ms-level-expert", "Expert", "expert"),
            Line {
                checked: Some(now == "custom"),
                ..Line::new(t.s("ms-level-custom", "Custom…"), act(Msg::OpenCustom))
            },
            Line::separator(),
            Line::new(t.s("ms-menu-stats", "Statistics"), act(Msg::Stats)),
            Line {
                checked: Some(self.field.marks),
                ..Line::new(t.s("ms-menu-marks", "Allow question marks"), act(Msg::Marks))
            },
            Line::separator(),
            Line::new(t.s("ms-menu-exit", "Exit"), act(Msg::Exit)),
        ]
    }

    fn cell(&self, at: &At<Msg>, i: usize, cell: Cell, r: usize, c: usize) -> Html {
        let t = at.t;
        let g = &self.field.game;
        let open = cell.state == CellState::Open;
        let wrong = g.status == Status::Lost && cell.state == CellState::Flag && !cell.mine;
        let boom = i as i32 == g.exploded;
        let mut class =
            String::from(if open { "ds-ms__cell ds-ms__cell--open" } else { "ds-ms__cell ds-ms__cell--closed" });
        if open && !cell.mine && cell.adj > 0 {
            class.push_str(" ds-ms__cell--n");
            class.push_str(&cell.adj.to_string());
        }
        let flags =
            [(open && cell.mine, " ds-ms__cell--mine"), (boom, " ds-ms__cell--boom"), (wrong, " ds-ms__cell--wrong")];
        flags.iter().filter(|f| f.0).for_each(|f| class.push_str(f.1));
        let state = match cell.state {
            CellState::Flag if wrong => t.s("ms-state-wrong-flag", "flagged, no mine").to_owned(),
            CellState::Flag => t.s("ms-state-flag", "flagged").to_owned(),
            CellState::Question => t.s("ms-state-question", "question mark").to_owned(),
            CellState::Hidden => t.s("ms-state-hidden", "unrevealed").to_owned(),
            CellState::Open if cell.mine && boom => t.s("ms-state-exploded", "mine, exploded").to_owned(),
            CellState::Open if cell.mine => t.s("ms-state-mine", "mine").to_owned(),
            CellState::Open if cell.adj == 0 => t.s("ms-state-empty", "no mines nearby").to_owned(),
            CellState::Open if cell.adj == 1 => t.s("ms-state-one", "1 mine nearby").to_owned(),
            CellState::Open => {
                let adj = i64::from(cell.adj);
                let many = t.count("ms-state-many", "{{n}} mine nearby", "{{n}} mines nearby", adj);
                many.replace("{{n}}", &adj.to_string())
            }
        };
        let label = t.with(
            "ms-cell",
            "Row {{row}}, column {{col}}, {{state}}",
            &[("row", &(r + 1)), ("col", &(c + 1)), ("state", &state)],
        );
        html! {
            button type="button" role="gridcell" data-i=(i) aria-colindex=(c + 1)
                tabindex=(if i == self.focus { "0" } else { "-1" }) class=(class) aria-label=(label)
                data-do=(at.act(Msg::Click(i))) data-down=(at.act(Msg::Down(i))) data-context=(at.act(Msg::Context(i)))
                data-drag=(at.act(Msg::Press(i, Drag::default()))) data-drag-all {
                @match cell.state {
                    CellState::Flag => span class="ds-ms__glyph ds-ms__flag" aria-hidden="true" {
                        (lucide(FLAG, 24, ""))
                        @if wrong { (lucide(CROSS, 24, "ds-ms__cross")) }
                    },
                    CellState::Question => span class="ds-ms__glyph ds-ms__q" aria-hidden="true" { "?" },
                    CellState::Open if cell.mine => span class="ds-ms__glyph" aria-hidden="true" { (lucide(BOMB, 24, "")) },
                    CellState::Open if cell.adj > 0 => span class="ds-ms__glyph" aria-hidden="true" { (cell.adj) },
                    _ => {},
                }
            }
        }
    }

    fn dialog_view(&self, at: &At<Msg>, dialog: Dialog) -> Html {
        let t = at.t;
        let heading = [&at.win.id.to_string(), "-ms-dlg"].concat();
        let role = if matches!(dialog, Dialog::Lost | Dialog::Won) { "alertdialog" } else { "dialog" };
        let button = |label: &str, msg: Msg, first: bool| {
            html! {
                button type="button" class="ds-btn7" data-autofocus[first] data-do=(at.act(msg)) { (label) }
            }
        };
        let title = |text: &str| html! { h2 id=(heading) class="ds-ms__dlg-title" { (text) } };
        let seconds = |n: f64| t.with("ms-seconds", "{{n}} s", &[("n", &kit::js::short(n))]).into_owned();
        let none = || t.s("ms-none", "—").to_owned();
        let body = match dialog {
            Dialog::Lost | Dialog::Won => {
                let last = self.field.last;
                let text = match dialog {
                    Dialog::Lost => t.s("ms-lost-body", "Sorry, you lost this game. Better luck next time!"),
                    _ if last.is_best => {
                        t.s("ms-won-best", "Congratulations — that is your best time on this level!")
                    }
                    _ => t.s("ms-won-body", "Congratulations, you cleared the minefield."),
                };
                let name = if dialog == Dialog::Lost {
                    t.s("ms-lost-title", "Game lost")
                } else {
                    t.s("ms-won-title", "You won!")
                };
                html! {
                    (title(name))
                    p class="ds-ms__dlg-text" { (text) }
                    dl class="ds-ms__dl" {
                        dt { (t.s("ms-time", "Time")) }
                        dd { (seconds(last.time)) }
                        dt { (t.s("ms-best", "Best time")) }
                        dd { (last.best.map_or_else(none, seconds)) }
                    }
                    div class="ds-ms__dlg-actions" {
                        (button(t.s("ms-play-again", "Play again"), Msg::New, true))
                        (button(t.s("ms-exit", "Exit"), Msg::Exit, false))
                    }
                }
            }
            Dialog::Custom => {
                let field = |label: &str, least: u32, most: u32, value: &str, msg: Msg| {
                    html! {
                        label class="ds-ms__field" {
                            span { (label) }
                            input type="number" inputmode="numeric" min=(least) max=(most) value=(value)
                                data-input=(at.act(msg));
                        }
                    }
                };
                let value = || "$value".to_owned();
                html! {
                    form data-submit=(at.act(Msg::Custom)) {
                        (title(t.s("ms-custom-title", "Custom field")))
                        div class="ds-ms__fields" {
                            (field(t.s("ms-custom-rows", "Height (9–24):"), 9, 24, &self.draft[0], Msg::Rows(value())))
                            (field(t.s("ms-custom-cols", "Width (9–30):"), 9, 30, &self.draft[1], Msg::Cols(value())))
                            (field(t.s("ms-custom-mines", "Mines (10–668):"), 10, 668, &self.draft[2], Msg::Mines(value())))
                        }
                        @if !self.draft_error.is_empty() { p class="ds-ms__error" role="alert" { (self.draft_error) } }
                        div class="ds-ms__dlg-actions" {
                            button type="submit" class="ds-btn7" { (t.s("ms-ok", "OK")) }
                            (button(t.s("ms-cancel", "Cancel"), Msg::CloseDialog, false))
                        }
                    }
                }
            }
            Dialog::Stats => {
                let record = &self.field.record;
                html! {
                    (title(t.s("ms-stats-title", "Minesweeper statistics")))
                    table class="ds-ms__stats" {
                        thead {
                            tr {
                                th scope="col" { (t.s("ms-stats-level", "Level")) }
                                th scope="col" { (t.s("ms-stats-played", "Played")) }
                                th scope="col" { (t.s("ms-stats-won", "Won")) }
                                th scope="col" { (t.s("ms-best", "Best time")) }
                            }
                        }
                        tbody {
                            @for (level, _) in LEVELS {
                                tr data-key=(level) {
                                    th scope="row" { (level_name(t, level)) }
                                    td { (kit::js::short(record.played.get(level).copied().unwrap_or(0.0))) }
                                    td { (kit::js::short(record.won.get(level).copied().unwrap_or(0.0))) }
                                    td { (record.best.get(level).copied().map_or_else(none, seconds)) }
                                }
                            }
                        }
                    }
                    div class="ds-ms__dlg-actions" {
                        (button(t.s("ms-stats-reset", "Reset"), Msg::ResetStats, false))
                        (button(t.s("ms-close", "Close"), Msg::CloseDialog, true))
                    }
                }
            }
            Dialog::About => html! {
                h2 id=(heading) class="ds-ms__dlg-title" {
                    (icon("minesweeper", 16))
                    span { (t.s("ms-about-title", "About Minesweeper")) }
                }
                p class="ds-ms__dlg-text" { (t.s("ms-about-body", "Clear the minefield without detonating a mine. Numbers tell you how many mines touch that tile. Right-click or long-press to flag; click a satisfied number to clear its neighbours.")) }
                div class="ds-ms__dlg-actions" { (button(t.s("ms-ok", "OK"), Msg::CloseDialog, true)) }
            },
        };
        html! {
            div class="ds-ms__scrim" data-key="scrim" {
                div class="ds-ms__dialog" role=(role) aria-modal="true" aria-labelledby=(heading) { (body) }
            }
        }
    }
}

// The `lucide` drawings the React app imports (ISC, as `lucide-react` ships them).
const FLAG: &str = r#"<path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z"></path><line x1="4" x2="4" y1="22" y2="15"></line>"#;
const BOMB: &str = r#"<circle cx="11" cy="13" r="9"></circle><path d="M14.35 4.65 16.3 2.7a2.41 2.41 0 0 1 3.4 0l1.6 1.6a2.4 2.4 0 0 1 0 3.4l-1.95 1.95"></path><path d="m22 2-1.5 1.5"></path>"#;
const CLOCK: &str = r#"<circle cx="12" cy="12" r="10"></circle><polyline points="12 6 12 12 16 14"></polyline>"#;
const CROSS: &str = r#"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"#;

fn lucide(body: &'static str, size: u32, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width=(size) height=(size) viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=[(!class.is_empty()).then_some(class)]
            aria-hidden="true" { (Html::from_already_escaped(body.to_owned())) }
    }
}

/// `MouseEvent.buttons` of the last press. A test has none.
fn buttons_held() -> u16 {
    #[cfg(target_arch = "wasm32")]
    return buttons::held();
    #[cfg(not(target_arch = "wasm32"))]
    0
}

/// Which buttons of the mouse are down, which the kit's messages do not say: heard before them, on the way down.
#[cfg(target_arch = "wasm32")]
mod buttons {
    use std::cell::Cell;

    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;
    use web_sys::{Element, Event, PointerEvent};

    thread_local! {
        static HELD: Cell<u16> = const { Cell::new(0) };
        static WATCHING: Cell<bool> = const { Cell::new(false) };
    }

    pub fn held() -> u16 {
        HELD.get()
    }

    pub fn watch() {
        if WATCHING.replace(true) {
            return;
        }
        for kind in ["pointerdown", "mousedown"] {
            let heard = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                // A pointer's event says the buttons as a mouse's does.
                let mouse: &PointerEvent = event.unchecked_ref();
                HELD.set(mouse.buttons());
                // The middle button would start the page scrolling.
                let on = event.target().and_then(|t| t.dyn_into::<Element>().ok());
                if mouse.button() == 1 && on.is_some_and(|el| el.closest(".ds-ms__cell").ok().flatten().is_some()) {
                    event.prevent_default();
                }
            });
            let heard = heard.into_js_value();
            let _ = kit::browser::window()
                .add_event_listener_with_callback_and_bool(kind, heard.unchecked_ref(), true);
        }
    }
}
