//! The chat (`CBaseHudChat`, TF2's `CHudChat`): lines in the chat's own scheme, from the top of its panel down and on
//! from there once it is full. Each stays for a while and fades. To open the entry shows them all again, over a dark
//! plate. The entry is the page's, and is placed by [`Layout`].

use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::{is_space, round};
use tf2_hud::language::Tokens;
use tf2_hud::layout::{Rect, place};
use tf2_hud::props::Props;
use tf2_hud::scene::{Face, Panel};
use tf2_hud::scheme::Rgba;

use super::brush::{color, fill};
use super::elements::{Element, Env, layout_block, node, text_at, whole};
use super::files::block;
use super::words::say;
use crate::hud::state::ChatLine;

pub const FILE: &str = "resource/ui/basechat.res";
pub const SCHEME: &str = "resource/chatscheme.res";

/// `hud_saytext_time`, and the times and the opacity of the history.
const SECONDS: f64 = 12.0;
const LINE_FADE: f64 = 2.5;
const PLATE_FADE: f64 = 0.25;
const PLATE_ALPHA: f64 = 127.0;

// For a HUD without the file.
const PANEL: [(&str, &str); 4] = [("xpos", "10"), ("ypos", "275"), ("wide", "280"), ("tall", "120")];
const HISTORY: [(&str, &str); 4] = [("xpos", "10"), ("ypos", "17"), ("wide", "260"), ("tall", "75")];
const INPUT: [(&str, &str); 4] = [("xpos", "10"), ("ypos", "395"), ("wide", "260"), ("tall", "2")];

pub struct Layout {
    pub panel: Rect,
    pub history: Rect,
    pub input: Rect,
    pub face: Face,
}

/// As `CBaseHudChat::OnTick` has it: the entry at the foot, and what was said above it.
pub fn layout(env: &Env) -> Layout {
    let source = env.live.source;
    let has_file = (source.read)(FILE).is_some();
    let of = |name: &str, usual: &[(&'static str, &'static str)], parent: Rect| {
        let own = block(source, FILE, name).unwrap_or_else(|| Props::from_pairs(usual.iter().copied()));
        place(&own, parent, env.live.screen.scale(), None)
    };
    let panel = if has_file {
        of("hudchat", &PANEL, whole(env.live.screen))
    } else {
        layout_block(&env.live, "HudChat", &PANEL).1
    };
    let history = of("hudchathistory", &HISTORY, panel);
    let input = of("chatinputline", &INPUT, panel);
    let line = round(env.face(env.chat_scheme, "Default").px) + 2.0;
    let high = (panel.h - line * 2.25).trunc() - (history.y - panel.y);
    Layout {
        panel,
        history: Rect { h: high.max(line), ..history },
        input: Rect { y: panel.y + (panel.h - line * 1.75).trunc(), h: line, ..input },
        face: env.face(env.chat_scheme, "ChatFont"),
    }
}

/// A piece of a line, and whether it is the name.
type Run = (String, bool);

/// Text with the game's marks in it: 3 begins the name's colour, and any other ends it.
fn runs(format: &str, name: &str, text: &str) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut is_name = false;
    let mut part = String::new();
    let mut flush = |part: &mut String, is_name: bool| {
        if part.is_empty() {
            return;
        }
        let mut words = String::new();
        let mut rest = part.as_str();
        while let Some((before, after)) = rest.split_once("%s") {
            words.push_str(before);
            (words, rest) = match (after.strip_prefix('1'), after.strip_prefix('2')) {
                (Some(after), _) => (words + name, after),
                (_, Some(after)) => (words + text, after),
                _ => (words + "%s", after),
            };
        }
        out.push((words + rest, is_name));
        part.clear();
    };
    for c in format.chars() {
        if c > '\u{8}' {
            part.push(c);
        } else {
            flush(&mut part, is_name);
            is_name = c == '\u{3}';
        }
    }
    flush(&mut part, is_name);
    out
}

pub fn line_runs(line: &ChatLine, strings: &Tokens) -> Vec<Run> {
    if line.system {
        return vec![(line.text.clone(), false)];
    }
    if let Some(voice) = line.voice.as_deref().filter(|voice| !voice.is_empty()) {
        let word = strings.get("voice").map_or("Voice", String::as_str);
        let words = [": ", &say(strings, voice, &line.text, &[])].concat();
        return vec![(["(", word, ") ", &line.name].concat(), true), (words, false)];
    }
    let watches = line.team < 2;
    let (token, format) = match (line.team_only, watches, line.dead) {
        (false, false, false) => ("tf_chat_all", "\u{3}%s1\u{1} :  %s2"),
        (false, false, true) => ("tf_chat_alldead", "\u{1}*DEAD* \u{3}%s1\u{1} :  %s2"),
        (false, true, _) => ("tf_chat_allspec", "\u{1}*SPEC* \u{3}%s1\u{1} :  %s2"),
        (true, false, false) => ("tf_chat_team", "\u{1}(TEAM) \u{3}%s1\u{1} :  %s2"),
        (true, false, true) => ("tf_chat_team_dead", "\u{1}*DEAD*(TEAM) \u{3}%s1\u{1} :  %s2"),
        (true, true, _) => ("tf_chat_spec", "\u{1}(Spectator) \u{3}%s1\u{1} :  %s2"),
    };
    // One that lost its marks would have one colour. Ours keeps the name's.
    let own = strings.get(token).filter(|own| own.contains('\u{3}'));
    runs(own.map_or(format, String::as_str), &line.name, &line.text)
}

/// Rows that are no wider than `width`, broken at spaces where there are any.
pub fn wrap(runs: &[Run], width: f64, measure: impl Fn(&str) -> f64) -> Vec<Vec<Run>> {
    fn put(rows: &mut [Vec<Run>], text: &str, is_name: bool) {
        let Some(row) = rows.last_mut() else { return };
        match row.last_mut().filter(|last| last.1 == is_name) {
            Some(last) => last.0.push_str(text),
            None => row.push((text.to_owned(), is_name)),
        }
    }
    let mut rows = vec![Vec::new()];
    let mut x = 0.0;
    for (text, is_name) in runs {
        for piece in pieces(text) {
            if piece == "\n" {
                rows.push(Vec::new());
                x = 0.0;
                continue;
            }
            let wide = measure(piece);
            let is_blank = piece.chars().all(is_space);
            if x + wide > width && x > 0.0 && !is_blank {
                rows.push(Vec::new());
                x = 0.0;
            }
            if wide <= width || is_blank {
                put(&mut rows, piece, *is_name);
                x += wide;
                continue;
            }
            // A word that is wider than the panel is broken where it stops to fit.
            let mut part = String::new();
            for c in piece.chars() {
                let before = part.len();
                part.push(c);
                if before > 0 && measure(&part) > width {
                    part.truncate(before);
                    put(&mut rows, &part, *is_name);
                    rows.push(Vec::new());
                    part.clear();
                    part.push(c);
                }
            }
            put(&mut rows, &part, *is_name);
            x = measure(&part);
        }
    }
    rows
}

/// Words, the spaces between them, and the ends of lines.
fn pieces(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let end = if first == '\n' {
            1
        } else {
            let blank = is_space(first);
            rest.find(|c| is_space(c) != blank).unwrap_or(rest.len())
        };
        let (piece, after) = rest.split_at(end);
        out.push(piece);
        rest = after;
    }
    out
}

/// Whole for its time, and then gone. To close the entry gives the old ones a last look.
fn line_alpha(env: &Env, line: &ChatLine) -> f64 {
    let now = env.live.state.now;
    let mut end = line.at + SECONDS;
    if env.times.chat_closed > end {
        end = env.times.chat_closed + PLATE_FADE;
    }
    if env.page.chat || now <= end {
        1.0
    } else if env.live.still {
        0.0
    } else {
        (((1.0 - (now - end) / LINE_FADE) * 16.0).ceil() / 16.0).max(0.0)
    }
}

pub fn element<'a>(env: Env<'a>) -> Option<Element<'a>> {
    let state = env.live.state;
    let open = env.page.chat;
    let since = if open { env.times.chat_opened } else { env.times.chat_closed };
    let turn = ((state.now - since) / PLATE_FADE).clamp(0.0, 1.0);
    let turn = if env.live.still { 1.0 } else { (turn * 8.0).ceil() / 8.0 };
    let plate = round(PLATE_ALPHA * if open { turn } else { 1.0 - turn });
    let alphas: Vec<f64> = state.chat.iter().map(|line| line_alpha(&env, line)).collect();
    if plate == 0.0 && !alphas.iter().any(|alpha| *alpha > 0.0) {
        return None;
    }
    let mut key = format!("{}|{plate}", env.size());
    for (line, alpha) in state.chat.iter().zip(&alphas) {
        key.push_str(&format!("|{}:{alpha}", line.id));
    }
    Some(Element::new("HudChat", -30.0, key, move || build(&env, plate, &alphas)))
}

fn build(env: &Env, plate: f64, alphas: &[f64]) -> Vec<Panel> {
    let own = layout(env);
    let scheme = env.chat_scheme;
    let of = |name: &str, otherwise: Rgba| scheme.color(Some(name)).unwrap_or(otherwise);
    let mut out = Vec::new();
    if plate != 0.0 {
        let white = of("DullWhite", color(142, 142, 142));
        // The corners of `Panel::DrawBox`.
        let radius = ((8.0 * env.live.screen.scale()).trunc() / 2.0).trunc().max(8.0);
        let ops = vec![
            fill(own.panel, Rgba { a: plate, ..white }, radius),
            fill(own.history, Rgba { a: plate, ..color(0, 0, 0) }, 0.0),
        ];
        out.push(node("HudChat/plate", own.panel, ops));
    }
    let normal = of("TFColors.ChatTextYellow", color(251, 235, 202));
    let red = of("TFColors.ChatTextRed", color(255, 63, 63));
    let blue = of("TFColors.ChatTextBlue", color(153, 204, 255));
    let (left, top) = (env.units(3.0), env.units(1.0));
    let step = round(own.face.px) + top;
    let fits = ((own.history.h - top) / step).floor().max(1.0);
    let fits = if fits.is_finite() { fits.min(1000.0) as usize } else { 1 };
    let measure = |text: &str| (env.width)(text, &own.face);
    // Only what can still be on the panel is broken into rows: the newest, faded or not.
    let mut rows = Vec::new();
    for (line, alpha) in env.live.state.chat.iter().zip(alphas).rev() {
        if rows.len() >= fits {
            break;
        }
        let made = wrap(&line_runs(line, env.live.source.strings), own.history.w - left, measure);
        rows.extend(made.into_iter().rev().map(|runs| (runs, *alpha, line.team)));
    }
    rows.truncate(fits);
    for (at, (runs, alpha, team)) in rows.into_iter().rev().enumerate() {
        if alpha <= 0.0 {
            continue;
        }
        let y = own.history.y + top + at as f64 * step;
        let mut x = own.history.x + left;
        let name = match team {
            TF_TEAM_RED => red,
            TF_TEAM_BLUE => blue,
            _ => color(204, 204, 204),
        };
        let mut ops = Vec::new();
        for (text, is_name) in &runs {
            let wide = measure(text);
            ops.push(text_at(x, y, wide, text, &own.face, if *is_name { name } else { normal }));
            x += wide;
        }
        let rect = Rect { x: own.history.x, y, w: own.history.w + 4.0, h: own.face.px.ceil() + 4.0 };
        let id = ["HudChat/", &at.to_string()].concat();
        out.push(Panel { alpha: (alpha < 1.0).then_some(alpha), ..node(&id, rect, ops) });
    }
    out
}
