//! `components/rmhbox/minigames/minimalist-masterpiece`.
//!
//! The strokes are the React page's SVG. Over the drawing surface lies a `canvas data-canvas`, which hears the pointer
//! and shows the line being placed.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use maud::{Html, html};
use rmhbox_rules::constants::MM_COLOR_PALETTE;
use rmhbox_rules::games::minimalist_masterpiece::{Drawing, Point, Prompt, Ranking, Score, Stroke, is_hex_color};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act};
use crate::icons::icon;

const BACKGROUNDS: [&str; 7] = ["#ffffff", "#f5f5dc", "#ffe4e1", "#e0f7fa", "#f0e68c", "#e8e8e8", "#1a1a2e"];
const SIZE: f64 = 300.0;
/// Screen pixels a pointer must travel before a press counts as a drag.
const DRAG_THRESHOLD: f64 = 6.0;

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    PromptReveal,
    Drawing,
    Gallery,
    Auction,
    Results,
}

impl Phase {
    fn read(name: &str) -> Option<Self> {
        Some(match name {
            "PROMPT_REVEAL" => Phase::PromptReveal,
            "DRAWING" => Phase::Drawing,
            "GALLERY" => Phase::Gallery,
            "AUCTION" => Phase::Auction,
            "RESULTS" => Phase::Results,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
struct Count {
    #[serde(default)]
    submitted: u32,
    #[serde(default)]
    total: u32,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Mine {
    strokes: Option<Vec<Stroke>>,
    background_color: Option<String>,
    submitted: bool,
}

/// Everything an action or a snapshot of this game may carry.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Wire {
    #[serde(rename = "type")]
    kind: String,
    phase: String,
    prompt: Option<Prompt>,
    max_strokes: Option<f64>,
    color_palette: Option<Vec<String>>,
    strokes: Option<Vec<Stroke>>,
    background_color: Option<String>,
    submitted: Option<u32>,
    total: Option<u32>,
    reason: String,
    drawings: Option<Vec<Drawing>>,
    currency: Option<f64>,
    bid_increment: Option<f64>,
    drawing_id: String,
    my_bid_amount: Option<f64>,
    current_bid_total: Option<f64>,
    rankings: Option<Vec<Ranking>>,
    score_breakdowns: Option<Vec<Score>>,
    my_drawing: Option<Mine>,
    drawing_submit_status: Option<Count>,
    bids_submitted: Option<bool>,
    bid_submit_status: Option<Count>,
    time_remaining: Option<f64>,
    payload: Option<Box<Wire>>,
}

pub struct State {
    phase: Phase,
    prompt: String,
    max_strokes: usize,
    palette: Vec<String>,
    color: String,
    width: f64,
    background: String,
    strokes: Vec<Stroke>,
    history: Vec<Vec<Stroke>>,
    gallery: Vec<Drawing>,
    auction: Vec<Drawing>,
    currency: f64,
    increment: f64,
    rankings: Vec<Ranking>,
    scores: Vec<Score>,
    bid_submitted: bool,
    bid_status: Option<Count>,
    drawing_submitted: bool,
    drawing_status: Option<Count>,
    /// The first end of a line placed with two taps, in the drawing's own units.
    pending: Option<(f64, f64)>,
    /// Where the press that is held began: in the drawing, and on the screen.
    press: Option<((f64, f64), (f64, f64))>,
    dragging: bool,
    preview: Option<(f64, f64)>,
    hovering: bool,
    /// The drawing surface's width in CSS pixels.
    surface: f64,
    can_draw: bool,
    saves: u32,
    /// What was refused, and how many times something was.
    refusal: Option<(&'static str, &'static str)>,
    refusals: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            phase: Phase::default(),
            prompt: String::new(),
            max_strokes: 5,
            palette: MM_COLOR_PALETTE.iter().map(|c| (*c).to_owned()).collect(),
            color: MM_COLOR_PALETTE.first().copied().unwrap_or("#000000").to_owned(),
            width: 4.0,
            background: "#ffffff".to_owned(),
            strokes: Vec::new(),
            history: Vec::new(),
            gallery: Vec::new(),
            auction: Vec::new(),
            currency: 1000.0,
            increment: 50.0,
            rankings: Vec::new(),
            scores: Vec::new(),
            bid_submitted: false,
            bid_status: None,
            drawing_submitted: false,
            drawing_status: None,
            pending: None,
            press: None,
            dragging: false,
            preview: None,
            hovering: false,
            surface: 284.0,
            can_draw: false,
            saves: 0,
            refusal: None,
            refusals: 0,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Down,
    Placed,
    Up,
    Released,
    Over,
    Cancel,
    Undo,
    Color(String),
    Background(String),
    Width(String),
    SubmitDrawing,
    Bid(String, f64),
    SubmitBids,
    Save(u32),
    Quiet(u32),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Picture<'a> {
    strokes: &'a [Stroke],
    background_color: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bid<'a> {
    drawing_id: &'a str,
    amount: u64,
}

#[derive(Serialize)]
struct Nothing {}

/// Light enough that dark reads on it.
fn light(hex: &str) -> bool {
    let channel = |at: usize| hex.get(at..at + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
    let luma = 0.299 * f64::from(channel(1)) + 0.587 * f64::from(channel(3)) + 0.114 * f64::from(channel(5));
    luma / 255.0 > 0.5
}

/// `readableInk` of `lib/hsv-color.ts`.
fn ink(hex: &str) -> &'static str {
    let channel = |at: usize| {
        let c = f64::from(hex.get(at..at + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0)) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let luminance = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
    if luminance > 0.179 { "#000000" } else { "#ffffff" }
}

impl State {
    fn refuse(&mut self, key: &'static str, english: &'static str, out: &mut Out) {
        self.refusal = Some((key, english));
        self.refusals += 1;
        out.later(4000.0, Msg::Quiet(self.refusals));
    }

    /// The drawing is saved half a second after it last changed.
    fn changed(&mut self, out: &mut Out) {
        self.saves += 1;
        out.later(500.0, Msg::Save(self.saves));
    }

    fn reset_drawing(&mut self) {
        self.strokes.clear();
        self.history.clear();
        self.background = "#ffffff".to_owned();
        self.color = self.palette.first().cloned().unwrap_or_else(|| "#000000".to_owned());
        self.width = 4.0;
        self.drawing_submitted = false;
        self.drawing_status = None;
        (self.pending, self.press, self.preview, self.dragging, self.hovering) = (None, None, None, false, false);
    }

    /// The pointer in the drawing's units, and on the screen.
    fn pointer(&self, out: &Out) -> Option<((f64, f64), (f64, f64))> {
        let at = out.hands().at?;
        let scale = SIZE / self.surface.max(1.0);
        let within = |v: f64| (v * scale).clamp(0.0, SIZE);
        Some(((within(at.0), within(at.1)), at))
    }

    fn may_draw(&self) -> bool {
        !self.drawing_submitted && self.strokes.len() < self.max_strokes
    }

    fn place(&mut self, from: (f64, f64), to: (f64, f64), out: &mut Out) {
        let point = |p: (f64, f64)| Point { x: p.0, y: p.1, pressure: 0.5 };
        let now = out.clock();
        let tail = (out.random() * 1_679_616.0) as u32;
        self.history.push(self.strokes.clone());
        self.strokes.push(Stroke {
            id: format!("stroke-{now}-{tail}"),
            points: vec![point(from), point(to)],
            color: self.color.clone(),
            width: self.width,
            timestamp: now,
        });
        self.changed(out);
    }

    fn actions(&mut self, data: Wire, out: &mut Out) {
        match data.kind.as_str() {
            "MM_PROMPT" => {
                self.prompt = data.prompt.map(|p| p.text).unwrap_or_default();
                if let Some(max) = data.max_strokes {
                    self.max_strokes = max as usize;
                }
                if let Some(palette) = data.color_palette {
                    self.palette = palette;
                }
                self.reset_drawing();
                self.phase = Phase::PromptReveal;
                out.sfx("goFanfare");
            }
            "MM_DRAWING_START" => {
                if let Some(max) = data.max_strokes {
                    self.max_strokes = max as usize;
                }
                if let Some(palette) = data.color_palette {
                    self.palette = palette;
                }
                self.phase = Phase::Drawing;
            }
            "MM_DRAWING_SAVED" => {
                if let Some(strokes) = data.strokes {
                    self.strokes = strokes;
                }
                if let Some(background) = data.background_color {
                    self.background = background;
                }
            }
            "MM_DRAWING_SUBMITTED" => {
                self.drawing_submitted = true;
                (self.pending, self.press, self.preview, self.hovering) = (None, None, None, false);
                out.sfx("click");
            }
            "MM_DRAWING_SUBMIT_STATUS" => {
                let (submitted, total) = (data.submitted.unwrap_or(0), data.total.unwrap_or(0));
                self.drawing_status = Some(Count { submitted, total });
            }
            "MM_DRAWING_REJECTED" => {
                if data.reason == "too_many_strokes" {
                    let english = "Too many strokes. Undo some and submit again.";
                    self.refuse("mm-drawing-rejected-strokes", english, out);
                } else {
                    let english = "Your drawing could not be submitted. Try again.";
                    self.refuse("mm-drawing-rejected", english, out);
                }
            }
            "MM_BID_REJECTED" => {
                let (key, english) = match data.reason.as_str() {
                    "insufficient_currency" => ("mm-bid-rejected-funds", "Not enough coins for that bid."),
                    "self_bid" => ("mm-bid-rejected-self", "You cannot bid on your own drawing."),
                    "invalid_increment" => ("mm-bid-rejected-increment", "That bid is not a whole bid step."),
                    _ => ("mm-bid-rejected", "That bid was not accepted."),
                };
                self.refuse(key, english, out);
            }
            "MM_GALLERY_START" => {
                self.gallery = data.drawings.unwrap_or_default();
                self.phase = Phase::Gallery;
                out.sfx("swoosh");
            }
            "MM_AUCTION_START" => {
                self.auction = data.drawings.unwrap_or_default();
                self.currency = data.currency.unwrap_or(0.0);
                if let Some(step) = data.bid_increment.filter(|s| *s > 0.0) {
                    self.increment = step;
                }
                self.bid_submitted = false;
                self.bid_status = None;
                self.phase = Phase::Auction;
                out.sfx("goFanfare");
            }
            "MM_BID_ACCEPTED" => {
                self.currency = data.currency.unwrap_or(self.currency);
                for drawing in self.auction.iter_mut().filter(|d| d.drawing_id == data.drawing_id) {
                    drawing.my_bid_amount = data.my_bid_amount;
                }
                out.sfx("click");
            }
            "MM_BID_UPDATE" => {
                for drawing in self.auction.iter_mut().filter(|d| d.drawing_id == data.drawing_id) {
                    drawing.current_bid_total = data.current_bid_total;
                }
            }
            "MM_BID_SUBMITTED" => {
                self.bid_submitted = true;
                out.sfx("click");
            }
            "MM_BID_SUBMIT_STATUS" => {
                let (submitted, total) = (data.submitted.unwrap_or(0), data.total.unwrap_or(0));
                self.bid_status = Some(Count { submitted, total });
            }
            "MM_RESULTS" => {
                self.rankings = data.rankings.unwrap_or_default();
                if let Some(scores) = data.score_breakdowns {
                    self.scores = scores;
                }
                self.phase = Phase::Results;
                out.sfx("victoryFanfare");
            }
            "TIMER_TICK" => {
                let time = data.payload.and_then(|p| p.time_remaining).or(data.time_remaining);
                if time.is_some_and(|t| t > 0.0 && t <= 5.0) {
                    out.sfx("countdownBeep");
                }
            }
            _ => {}
        }
    }

    fn snapshot(&mut self, data: Wire) {
        let phase = Phase::read(&data.phase);
        if let Some(phase) = phase {
            self.phase = phase;
        }
        if let Some(prompt) = data.prompt {
            self.prompt = prompt.text;
        }
        if let Some(max) = data.max_strokes.filter(|m| *m > 0.0) {
            self.max_strokes = max as usize;
        }
        if let Some(palette) = data.color_palette {
            if let Some(first) = palette.first() {
                self.color = first.clone();
            }
            self.palette = palette;
        }
        if let Some(mine) = data.my_drawing {
            if let Some(strokes) = mine.strokes {
                self.strokes = strokes;
            }
            if let Some(background) = mine.background_color.filter(|b| !b.is_empty()) {
                self.background = background;
            }
            self.drawing_submitted = mine.submitted;
        }
        if data.drawing_submit_status.is_some() {
            self.drawing_status = data.drawing_submit_status;
        }
        if let Some(drawings) = data.drawings {
            match phase {
                Some(Phase::Gallery) => self.gallery = drawings,
                Some(Phase::Auction) => self.auction = drawings,
                _ => {}
            }
        }
        if let Some(currency) = data.currency {
            self.currency = currency;
        }
        if let Some(step) = data.bid_increment.filter(|s| *s > 0.0) {
            self.increment = step;
        }
        if let Some(submitted) = data.bids_submitted {
            self.bid_submitted = submitted;
        }
        if data.bid_submit_status.is_some() {
            self.bid_status = data.bid_submit_status;
        }
        if let Some(rankings) = data.rankings {
            self.rankings = rankings;
        }
        if let Some(scores) = data.score_breakdowns {
            self.scores = scores;
        }
    }

    fn swatches(
        &self,
        seen: &Seen,
        colors: &[&str],
        chosen: &str,
        size: &str,
        label: &str,
        pick: fn(String) -> Msg,
    ) -> Html {
        let custom = !colors.contains(&chosen);
        let swatch =
            ["hit-slop relative flex shrink-0 items-center justify-center rounded-full border ", size].concat();
        let marked = |on: bool| {
            [swatch.as_str(), if on { " border-2 border-site-text" } else { " border-site-border" }].concat()
        };
        let picker = seen.t.s("custom-color-picker", "Custom color picker");
        html! {
            div class="flex items-center gap-2 flex-wrap justify-center" {
                span class="text-xs text-app-text-muted" { (label) }
                @for &color in colors {
                    button type="button" class=(marked(color == chosen)) aria-pressed=(color == chosen)
                        style=(format!("background-color:{color}"))
                        aria-label=(seen.t.with("select-color", "Select color {{color}}", &[("color", &color)]))
                        data-do=(act(pick(color.to_owned()))) {
                        @if color == chosen {
                            span class="flex" style=(format!("color:{}", ink(color))) { (icon("check", "h-3.5 w-3.5")) }
                        }
                    }
                }
                div class="relative inline-flex items-center" {
                    label class=(marked(custom)) style=(format!("background-color:{chosen}"))
                        title=(seen.t.s("custom-color", "Custom color")) {
                        span class="flex" style=(format!("color:{}", ink(chosen))) { (icon("pipette", "h-3.5 w-3.5")) }
                        input type="color" class="sr-only" value=(chosen) aria-label=(picker)
                            data-input=(act(pick("$value".to_owned())));
                    }
                }
            }
        }
    }

    fn canvas_view(&self, seen: &Seen) -> Html {
        let can = self.may_draw();
        let frame = if can { "border-app-accent cursor-crosshair" } else { "border-app-border cursor-not-allowed" };
        let undo = seen.t.s("undo-last-stroke", "Undo last stroke");
        html! {
            div class="relative" tabindex="0" role="application"
                aria-label=(seen.t.s("drawing-canvas-label", "Drawing canvas — place straight lines")) {
                div class="relative" {
                    svg data-jelly-zone="playfield" viewBox="0 0 300 300"
                        class=(format!("block w-72 h-72 rounded-app-sm border-2 touch-none outline-none {frame}"))
                        style=(format!("background-color:{}", self.background)) {
                        @for stroke in &self.strokes {
                            @if let Some(a) = stroke.points.first() {
                                @let b = stroke.points.get(1).unwrap_or(a);
                                line x1=(a.x) y1=(a.y) x2=(b.x) y2=(b.y) stroke=(stroke.color)
                                    stroke-width=(stroke.width) stroke-linecap="round" {}
                            }
                        }
                    }
                    canvas data-canvas data-key="mm-surface" aria-hidden="true"
                        class="absolute inset-0 m-[2px] h-[calc(100%-4px)] w-[calc(100%-4px)] touch-none"
                        data-down=(act(Msg::Down)) data-up=(act(Msg::Up)) data-over=(act(Msg::Over)) {}
                }
                @if !self.strokes.is_empty() && !self.drawing_submitted {
                    button type="button" title=(undo) aria-label=(undo) data-do=(act(Msg::Undo))
                        class="surface-card absolute top-2 right-2 w-8 h-8 flex items-center justify-center rounded-full text-app-text hover:bg-app-border transition-colors" {
                        (icon("undo-2", "h-4 w-4"))
                    }
                }
                @if self.pending.is_some() {
                    span class="absolute bottom-2 left-2 text-xs text-app-text-muted bg-app-surface/80 px-2 py-0.5 rounded pointer-events-none select-none" {
                        (seen.t.s("click-to-place-endpoint", "Click to place endpoint (Esc to cancel)"))
                    }
                }
            }
        }
    }

    fn drawing_view(&self, seen: &Seen) -> Html {
        let palette: Vec<&str> = self.palette.iter().map(String::as_str).collect();
        let scaled = self.width * (288.0 / 300.0);
        let (back, text) = if light(&self.color) { ("#333", "#eee") } else { ("#eee", "#333") };
        let seconds = seen.timer.map_or(0, |t| t.0.max(0));
        let left = self.max_strokes as i64 - self.strokes.len() as i64;
        let share = if self.max_strokes > 0 { self.strokes.len() as f64 / self.max_strokes as f64 } else { 0.0 };
        let fill = if left <= 1 { "var(--app-danger)" } else { "var(--app-accent)" };
        let count =
            if left <= 1 { "text-sm font-mono text-app-danger" } else { "text-sm font-mono text-app-text-muted" };
        let button = if self.drawing_submitted {
            "mt-1 rounded-app-sm px-6 py-2 text-sm font-semibold transition-colors bg-app-border text-app-text-muted cursor-not-allowed"
        } else {
            "mt-1 rounded-app-sm px-6 py-2 text-sm font-semibold transition-colors bg-app-accent text-app-accent-fg hover:opacity-90"
        };
        html! {
            div class="flex flex-col items-center gap-3 p-4" data-key="mm-drawing" {
                p class="text-lg font-semibold text-app-text" { "\"" (self.prompt) "\"" }
                (self.canvas_view(seen))
                (self.swatches(seen, &palette, &self.color, "w-8 h-8", seen.t.s("color-label", "Color:"), Msg::Color))
                div class="flex items-center gap-2 w-full max-w-72" {
                    span class="text-xs text-app-text-muted" { (seen.t.s("width-label", "Width:")) }
                    input type="range" min="1" max="150" step="1" value=(self.width) class="flex-1 accent-app-accent"
                        aria-label=(seen.t.s("stroke-width-aria", "Stroke width"))
                        data-input=(act(Msg::Width("$value".to_owned())));
                    span class="flex items-center justify-center rounded-full border border-app-border"
                        style=(format!("width:40px;height:40px;background-color:{back}"))
                        title=(seen.t.with("width-value-title", "Width: {{width}}", &[("width", &self.width)])) {
                        @if scaled > 36.0 {
                            span class="text-xs font-bold" style=(format!("color:{text}")) { (self.width) }
                        } @else {
                            span class="rounded-full"
                                style=(format!("width:{scaled}px;height:{scaled}px;background-color:{}", self.color)) {}
                        }
                    }
                }
                (self.swatches(seen, &BACKGROUNDS, &self.background, "w-6 h-6", seen.t.s("background-label", "Background:"), Msg::Background))
                div class="flex items-center gap-4" {
                    div class="flex items-center gap-2" {
                        div class="w-24 h-2 rounded-full bg-app-border overflow-hidden" {
                            div class="h-full w-full origin-left transition-[transform,background-color] duration-200"
                                style=(format!("transform:scaleX({share});background-color:{fill}")) {}
                        }
                        span class=(count) { (self.strokes.len()) "/" (self.max_strokes) }
                    }
                    span class="text-xs text-app-text-muted" {
                        (seen.t.with("auto-saving-timer", "Auto-saving • {{seconds}}s", &[("seconds", &seconds)]))
                        @if let Some(status) = self.drawing_status {
                            span class="ml-2" {
                                (seen.t.with("drawing-submit-status", "• {{submitted}}/{{total}} submitted",
                                    &[("submitted", &status.submitted), ("total", &status.total)]))
                            }
                        }
                    }
                }
                @if !seen.spectator() {
                    button type="button" class=(button) disabled[self.drawing_submitted] data-do=(act(Msg::SubmitDrawing)) {
                        @if self.drawing_submitted {
                            (seen.t.s("drawing-submitted", "Drawing Submitted ✓"))
                        } @else {
                            (seen.t.s("submit-drawing", "Submit Drawing"))
                        }
                    }
                }
            }
        }
    }

    fn auction_view(&self, seen: &Seen) -> Html {
        let seconds = seen.timer.map_or(0, |t| t.0.max(0));
        let step = if self.increment > 0.0 { self.increment } else { 50.0 };
        let locked = self.bid_submitted || seen.spectator();
        let button = if self.bid_submitted {
            "mt-2 rounded-app-sm px-6 py-2 text-sm font-semibold transition-colors bg-app-border text-app-text-muted cursor-not-allowed"
        } else {
            "mt-2 rounded-app-sm px-6 py-2 text-sm font-semibold transition-colors bg-app-accent text-app-accent-fg hover:opacity-90"
        };
        html! {
            div class="flex flex-col items-center gap-4 p-4" data-key="mm-auction" {
                h2 class="text-xl font-bold text-app-text" { (seen.t.s("auction-phase", "Auction Phase")) }
                p class="text-sm text-app-text-muted" {
                    (seen.t.with("auction-remaining", "Remaining: {{currency}} coins • Time: {{seconds}}s",
                        &[("currency", &self.currency), ("seconds", &seconds)]))
                    @if let Some(status) = self.bid_status {
                        span class="ml-2" {
                            (seen.t.with("bid-submit-status", "• {{submitted}}/{{total}} submitted",
                                &[("submitted", &status.submitted), ("total", &status.total)]))
                        }
                    }
                }
                @if self.auction.is_empty() {
                    p class="text-sm text-app-text-muted" {
                        (seen.t.s("no-drawings-available", "No drawings available."))
                    }
                } @else {
                    div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4 max-w-3xl" {
                        @for drawing in &self.auction {
                            @let mine = drawing.is_mine == Some(true);
                            @let bid = drawing.my_bid_amount.unwrap_or(0.0);
                            div data-key=(drawing.drawing_id) class=(if mine {
                                "flex flex-col items-center gap-2 p-3 rounded-app-sm border border-app-text-muted opacity-60"
                            } else {
                                "flex flex-col items-center gap-2 p-3 rounded-app-sm border border-app-border"
                            }) {
                                (card(&drawing.strokes, &drawing.background_color, Some(&drawing.label), ""))
                                @if mine {
                                    span class="text-xs text-app-text-muted italic" {
                                        (seen.t.s("your-drawing", "Your drawing"))
                                    }
                                } @else {
                                    div class="flex items-center gap-2" {
                                        button type="button"
                                            class="w-8 h-8 rounded-full bg-app-border text-app-text font-bold disabled:opacity-40"
                                            disabled[locked || bid < step]
                                            aria-label=(seen.t.s("decrease-bid", "Decrease bid"))
                                            data-do=(act(Msg::Bid(drawing.drawing_id.clone(), bid - step))) { "−" }
                                        span class="w-16 text-center text-sm font-mono text-app-text" { (bid) }
                                        button type="button"
                                            class="w-8 h-8 rounded-full bg-app-accent text-app-accent-fg font-bold disabled:opacity-40"
                                            disabled[locked || self.currency < step]
                                            aria-label=(seen.t.s("increase-bid", "Increase bid"))
                                            data-do=(act(Msg::Bid(drawing.drawing_id.clone(), bid + step))) { "+" }
                                    }
                                }
                            }
                        }
                    }
                }
                @if !seen.spectator() {
                    button type="button" class=(button) disabled[self.bid_submitted] data-do=(act(Msg::SubmitBids)) {
                        @if self.bid_submitted {
                            (seen.t.s("bids-submitted", "Bids Submitted ✓"))
                        } @else {
                            (seen.t.s("submit-bids", "Submit Bids"))
                        }
                    }
                }
            }
        }
    }

    fn results_view(&self, seen: &Seen) -> Html {
        let mut scores: Vec<&Score> = self.scores.iter().collect();
        scores.sort_by(|a, b| b.total_score.total_cmp(&a.total_score));
        html! {
            div class="flex flex-col items-center gap-6 p-4" data-key="mm-results" {
                h2 class="text-xl font-bold text-app-text" { (seen.t.s("market-results", "Market Results")) }
                p class="text-sm text-app-text-muted" {
                    (seen.t.s("prompt-label-market-results-screen", "Prompt:")) " \"" (self.prompt) "\""
                }
                div class="w-full max-w-md space-y-3" {
                    @for r in &self.rankings {
                        div data-key=(r.drawing_id) class="flex items-center gap-3 p-3 rounded-app-sm border border-app-border" {
                            span class="text-2xl font-bold text-app-accent w-8 text-center" { "#" (r.rank) }
                            (card(&r.strokes, &r.background_color, None, "w-16 shrink-0"))
                            div class="flex-1 min-w-0" {
                                p class="font-semibold text-app-text truncate" { (r.artist_user_name) }
                                p class="text-xs text-app-text-muted" {
                                    (seen.t.with("market-value", "Market value: {{value}}", &[("value", &r.market_value)]))
                                }
                                @if r.winner_id.is_some() {
                                    p class="text-xs text-app-text-muted" {
                                        (seen.t.with("won-by", "Won by {{winner}} for {{paid}}", &[
                                            ("winner", &r.winner_name.as_deref().unwrap_or("")),
                                            ("paid", &r.winner_paid.unwrap_or(0.0)),
                                        ]))
                                    }
                                } @else if r.market_value == 0.0 {
                                    p class="text-xs text-app-text-muted italic" { (seen.t.s("no-bids", "No bids")) }
                                }
                            }
                        }
                    }
                }
                @if !scores.is_empty() {
                    div class="w-full max-w-md" {
                        h3 class="text-sm font-semibold text-app-text mb-2" {
                            (seen.t.s("score-breakdown", "Score Breakdown"))
                        }
                        div class="space-y-2" {
                            @for sb in scores {
                                div data-key=(sb.user_id) class="surface-card flex justify-between items-center text-sm px-3 py-2 rounded-app-sm" {
                                    span class="font-medium text-app-text" { (sb.user_name) }
                                    div class="flex items-center gap-3 text-xs" {
                                        @if sb.painted_value > 0.0 {
                                            span class="text-app-text-muted" {
                                                (seen.t.with("painted-value", "Painted: {{value}}", &[("value", &sb.painted_value)]))
                                            }
                                        }
                                        @if sb.owned_value > 0.0 {
                                            span class="text-app-text-muted" {
                                                (seen.t.with("owned-value", "Owned: {{value}}", &[("value", &sb.owned_value)]))
                                            }
                                        }
                                        @if sb.overbid_penalty > 0.0 {
                                            span class="text-app-danger" {
                                                (seen.t.with("penalty-value", "Penalty: -{{value}}", &[("value", &sb.overbid_penalty)]))
                                            }
                                        }
                                        span class="font-bold text-app-accent" { (pts(seen, "total-score-pts", sb.total_score)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// "{{score}} pt(s)".
fn pts(seen: &Seen, key: &str, score: f64) -> String {
    let text = seen.t.count(key, "{{score}} pt", "{{score}} pts", score as i64);
    text.replace("{{score}}", &score.to_string())
}

/// `DrawingCard`.
fn card(strokes: &[Stroke], background: &str, label: Option<&str>, class: &str) -> Html {
    let background = if is_hex_color(background) { background } else { "#ffffff" };
    html! {
        div class=(format!("flex flex-col items-center gap-1 {class}")) {
            div class="aspect-square rounded-app-sm border border-app-border overflow-hidden max-w-48" {
                svg viewBox="0 0 300 300" class="w-full h-full" preserveAspectRatio="xMidYMid meet"
                    style=(format!("background-color:{background}")) {
                    @for stroke in strokes {
                        @let d: String = stroke.points.iter().enumerate()
                            .map(|(i, p)| format!("{} {} {} ", if i == 0 { "M" } else { "L" }, p.x, p.y)).collect();
                        path d=(d.trim_end()) stroke=(stroke.color) stroke-width=(stroke.width) stroke-linecap="round"
                            stroke-linejoin="round" fill="none" {}
                    }
                }
            }
            @if let Some(label) = label {
                span class="text-xs text-app-text-muted" { (label) }
            }
        }
    }
}

// ─── The past game ───────────────────────────────────────────────

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Logged {
    artist_user_id: String,
    artist_user_name: String,
    strokes: Vec<Stroke>,
    background_color: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Placed {
    artist_user_name: String,
    market_value: f64,
    rank: u32,
    winner_name: Option<String>,
    winner_paid: Option<f64>,
    overbid_penalty: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Payload {
    round: u32,
    prompt_text: String,
    rankings: Vec<Placed>,
    score_breakdowns: Vec<Score>,
    drawings: Vec<Logged>,
}

#[derive(Default, Deserialize)]
struct Action {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    payload: Option<Raw>,
}

#[derive(Default, Deserialize)]
struct Named {
    #[serde(rename = "userId", default)]
    user_id: String,
    #[serde(rename = "userName", default)]
    user_name: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    game_log: Option<Box<Log>>,
    players: Vec<Named>,
    actions: Vec<Action>,
    cumulative_scores: BTreeMap<String, f64>,
}

fn past(data: &Raw, seen: &Seen) -> Html {
    let Some(mut log) = json::read::<Log>(&data.0) else { return html! {} };
    if let Some(inner) = log.game_log.take() {
        log = *inner;
    }
    let of = |kind: &str| -> Vec<Payload> {
        let these = log.actions.iter().filter(|a| a.kind == kind);
        these.filter_map(|a| json::read(&a.payload.as_ref()?.0)).collect()
    };
    let starts = of("round_start");
    let ends = of("round_end");
    let name = |id: &str| -> String {
        let found = log.players.iter().find(|p| p.user_id == id).map(|p| p.user_name.as_str());
        found.unwrap_or_else(|| seen.name(id)).to_owned()
    };
    let mut totals: Vec<(&String, f64)> = log.cumulative_scores.iter().map(|(k, v)| (k, *v)).collect();
    totals.sort_by(|a, b| b.1.total_cmp(&a.1));
    let heading = "text-xs font-semibold text-app-text-muted uppercase tracking-wide";
    html! {
        div class="space-y-6" {
            div class="text-sm text-app-text-muted" {
                (seen.t.count("rounds-played", "{{count}} round played", "{{count}} rounds played", starts.len() as i64))
            }
            @for (i, start) in starts.iter().enumerate() {
                @let round = if start.round > 0 { start.round } else { i as u32 + 1 };
                @let end = ends.iter().find(|e| e.round == round);
                div class="rounded-app-sm border border-app-border p-4 space-y-3" {
                    div class="flex items-center justify-between" {
                        span class="text-sm font-semibold text-app-text" {
                            (seen.t.with("round-number-minimalist-masterpiece-history-detail", "Round {{round}}", &[("round", &round)]))
                        }
                        span class="text-xs text-app-text-muted" {
                            (seen.t.count("drawings-count", "{{count}} drawing", "{{count}} drawings", end.map_or(0, |e| e.drawings.len()) as i64))
                        }
                    }
                    div class="text-sm text-app-accent" { "\"" (start.prompt_text) "\"" }
                    @if let Some(end) = end {
                        @if !end.drawings.is_empty() {
                            div class="grid grid-cols-2 gap-3 sm:grid-cols-3" {
                                @for d in &end.drawings {
                                    @let artist = if d.artist_user_name.is_empty() { name(&d.artist_user_id) } else { d.artist_user_name.clone() };
                                    (card(&d.strokes, &d.background_color, Some(&artist), ""))
                                }
                            }
                        }
                        @if !end.rankings.is_empty() {
                            div class="space-y-1" {
                                h5 class=(heading) { (seen.t.s("market-values", "Market Values")) }
                                @for r in &end.rankings {
                                    div class="flex items-center justify-between rounded-app-sm bg-app-surface px-3 py-1.5 text-sm" {
                                        div class="flex flex-col" {
                                            span class="text-app-text" { "#" (r.rank) " " (r.artist_user_name) }
                                            @if let Some(winner) = &r.winner_name {
                                                span class="text-xs text-app-text-muted" {
                                                    (seen.t.with("won-by-minimalist-masterpiece-history-detail", "Won by {{name}} for {{paid}} coins",
                                                        &[("name", winner), ("paid", &r.winner_paid.unwrap_or(0.0))]))
                                                    @if r.overbid_penalty > 0.0 {
                                                        span class="text-app-danger ml-1" {
                                                            (seen.t.with("overbid-penalty", "(penalty: -{{penalty}})", &[("penalty", &r.overbid_penalty)]))
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        span class="font-medium text-app-accent" {
                                            (seen.t.with("market-value-coins", "{{value}} coins", &[("value", &r.market_value)]))
                                        }
                                    }
                                }
                            }
                        }
                        @if !end.score_breakdowns.is_empty() {
                            div class="space-y-1" {
                                h5 class=(heading) { (seen.t.s("round-scores", "Round Scores")) }
                                @for sb in &end.score_breakdowns {
                                    div class="flex items-center justify-between rounded-app-sm bg-app-surface px-3 py-1 text-xs" {
                                        span class="text-app-text" { (sb.user_name) }
                                        div class="flex gap-3 text-app-text-muted" {
                                            span { (seen.t.with("painted-value", "Painted: {{value}}", &[("value", &sb.painted_value)])) }
                                            span { (seen.t.with("owned-value", "Owned: {{value}}", &[("value", &sb.owned_value)])) }
                                            @if sb.overbid_penalty > 0.0 {
                                                span class="text-app-danger" {
                                                    (seen.t.with("score-penalty", "Penalty: -{{value}}", &[("value", &sb.overbid_penalty)]))
                                                }
                                            }
                                            span class="font-medium text-app-accent" {
                                                (seen.t.with("total-score-minimalist-masterpiece-history-detail", "Total: {{value}}", &[("value", &sb.total_score)]))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            @if !totals.is_empty() && starts.len() > 1 {
                div class="space-y-2" {
                    h4 class="text-sm font-semibold text-app-text" { (seen.t.s("cumulative-scores", "Cumulative Scores")) }
                    div class="space-y-1" {
                        @for (i, (id, score)) in totals.iter().enumerate() {
                            div class="flex items-center justify-between rounded-app-sm bg-app-surface px-3 py-1.5 text-sm" {
                                span class="text-app-text" { "#" (i + 1) " " (name(id)) }
                                span class="font-medium text-app-accent" { (pts(seen, "score-pts", *score)) }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Screen for State {
    type Msg = Msg;

    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
        let was = self.phase;
        match heard {
            Heard::Snapshot(data) => {
                if let Some(data) = json::read::<Wire>(data) {
                    self.snapshot(data);
                }
            }
            Heard::Action(data) => {
                if let Some(data) = json::read::<Wire>(data) {
                    self.actions(data, out);
                }
            }
        }
        if was != self.phase {
            (self.pending, self.press, self.preview, self.dragging, self.hovering) = (None, None, None, false, false);
            self.refusal = None;
        }
        self.can_draw = self.phase == Phase::Drawing && !seen.spectator() && self.may_draw();
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        let drawing = self.phase == Phase::Drawing && !seen.spectator() && !self.drawing_submitted;
        match msg {
            // The window hears where the pointer is after the canvas heard the press.
            Msg::Down => out.later(0.0, Msg::Placed),
            Msg::Up => out.later(0.0, Msg::Released),
            Msg::Over => self.hovering = drawing,
            Msg::Placed => {
                let Some((point, screen)) = self.pointer(out) else { return };
                if !drawing || !self.may_draw() {
                    return;
                }
                if let Some(from) = self.pending.take() {
                    self.preview = None;
                    self.place(from, point, out);
                } else {
                    self.press = Some((point, screen));
                    self.dragging = false;
                    self.preview = Some(point);
                }
            }
            Msg::Released => {
                let (Some((from, start)), Some((point, screen))) = (self.press.take(), self.pointer(out)) else {
                    return;
                };
                if !drawing || !self.may_draw() {
                    self.preview = None;
                } else if self.dragging || (screen.0 - start.0).hypot(screen.1 - start.1) > DRAG_THRESHOLD {
                    self.preview = None;
                    self.place(from, point, out);
                } else {
                    // A tap: the next one places the other end.
                    self.pending = Some(from);
                    self.preview = Some(point);
                }
                self.dragging = false;
            }
            Msg::Cancel => (self.pending, self.press, self.preview) = (None, None, None),
            Msg::Undo => {
                if drawing && let Some(before) = self.history.pop() {
                    self.strokes = before;
                    self.changed(out);
                }
            }
            Msg::Color(color) => {
                if is_hex_color(&color) {
                    self.color = color;
                }
            }
            Msg::Background(color) => {
                if is_hex_color(&color) && drawing {
                    self.background = color;
                    self.changed(out);
                }
            }
            Msg::Width(width) => {
                if let Ok(width) = width.parse::<f64>() {
                    self.width = width.clamp(1.0, 150.0);
                }
            }
            Msg::SubmitDrawing => {
                if !seen.spectator() && !self.drawing_submitted {
                    out.input("SUBMIT_DRAWING", Picture { strokes: &self.strokes, background_color: &self.background });
                }
            }
            Msg::Bid(id, amount) => {
                if !seen.spectator() && amount >= 0.0 {
                    out.input("PLACE_BID", Bid { drawing_id: &id, amount: amount as u64 });
                }
            }
            Msg::SubmitBids => {
                if !seen.spectator() && !self.bid_submitted {
                    out.input("SUBMIT_BIDS", Nothing {});
                }
            }
            Msg::Save(n) => {
                if n == self.saves && drawing {
                    out.input("SAVE_DRAWING", Picture { strokes: &self.strokes, background_color: &self.background });
                }
            }
            Msg::Quiet(n) => {
                if n == self.refusals {
                    self.refusal = None;
                }
            }
        }
        self.can_draw = self.phase == Phase::Drawing && !seen.spectator() && self.may_draw();
    }

    fn view(&self, seen: &Seen) -> Html {
        let body = match self.phase {
            Phase::PromptReveal => html! {
                div class="flex flex-col items-center justify-center gap-4 p-8 text-center" data-key="mm-prompt" {
                    h2 class="text-2xl font-bold text-app-text" { (seen.t.s("draw-label", "Draw:")) }
                    p class="text-xl text-app-accent" {
                        @if self.prompt.is_empty() { (seen.t.s("get-ready", "Get ready...")) } @else { (self.prompt) }
                    }
                }
            },
            Phase::Drawing => self.drawing_view(seen),
            Phase::Gallery => html! {
                div class="flex flex-col items-center gap-4 p-4" data-key="mm-gallery" {
                    h2 class="text-xl font-bold text-app-text" { (seen.t.s("gallery-walk", "Gallery Walk")) }
                    p class="text-sm text-app-text-muted" {
                        (seen.t.s("prompt-label-market-results-screen", "Prompt:")) " \"" (self.prompt) "\""
                    }
                    @if self.gallery.is_empty() {
                        p class="text-sm text-app-text-muted" {
                            (seen.t.s("no-drawings-to-display", "No drawings to display."))
                        }
                    } @else {
                        div class="grid grid-cols-2 sm:grid-cols-3 gap-4 max-w-lg" {
                            @for drawing in &self.gallery {
                                (card(&drawing.strokes, &drawing.background_color, Some(&drawing.label), ""))
                            }
                        }
                    }
                }
            },
            Phase::Auction => self.auction_view(seen),
            Phase::Results => self.results_view(seen),
        };
        html! {
            @if let Some((key, english)) = self.refusal {
                p role="alert" class="px-4 pt-2 text-center text-sm text-app-danger" data-key="mm-refusal" {
                    (seen.t.s(key, english))
                }
            }
            (body)
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        past(data, seen)
    }

    fn key(&self, key: &kit::Key) -> Option<Msg> {
        (key.key == "Escape" && self.pending.is_some()).then_some(Msg::Cancel)
    }

    fn moving(&self) -> bool {
        self.can_draw && (self.press.is_some() || self.pending.is_some() || self.hovering)
    }

    /// Follows the pointer for the line being placed.
    fn frame(&mut self, out: &mut Out) {
        let Some((point, screen)) = self.pointer(out) else { return };
        if let Some((_, start)) = self.press {
            self.dragging |= (screen.0 - start.0).hypot(screen.1 - start.1) > DRAG_THRESHOLD;
            if self.dragging {
                self.preview = Some(point);
            }
        } else {
            let inside = |v: f64| (0.0..=self.surface).contains(&v);
            self.hovering = inside(screen.0) && inside(screen.1);
            self.preview = self.hovering.then_some(point);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.surface = on.width;
        let Some(to) = on.flat() else { return };
        let Some(end) = self.preview.filter(|_| self.can_draw) else { return };
        let scale = on.width / SIZE;
        to.set_line_width(self.width * scale);
        to.set_line_cap("round");
        to.set_stroke_style_str(&self.color);
        to.set_fill_style_str(&self.color);
        to.begin_path();
        if let Some(from) = self.pending.or(self.press.map(|p| p.0)) {
            to.set_global_alpha(0.5);
            to.move_to(from.0 * scale, from.1 * scale);
            to.line_to(end.0 * scale, end.1 * scale);
            to.stroke();
        } else {
            to.set_global_alpha(0.4);
            let _ = to.arc(end.0 * scale, end.1 * scale, self.width * scale / 2.0, 0.0, std::f64::consts::TAU);
            to.fill();
        }
    }
}
