//! What is over the arena while a run is on (`ui/VoidBreakerGame.tsx`, `VoidBreakerTouchControls.tsx`).

use kit::js::short;
use kit::{Html, act, html, number, use_t};

use super::{Breaker, Msg, NS};
use crate::engine::consts::*;
use crate::engine::data::{self, ability};
use crate::engine::state::Phase;
use crate::engine::tables::{AbilityId, Rarity};

const SLOT: &str =
    "relative w-10 h-10 rounded-lg flex flex-col items-center justify-center border text-[8px] font-mono font-bold";
const SPENT: &str = "border-zinc-700/40 text-zinc-600 bg-black/40";
const READY: &str = "border-[#00f5ff]/60 text-[#00f5ff] bg-black/60";

/// One ability: its key, its name and what is left of its cooldown.
fn slot(key: &str, name: &str, look: &str, left: f64) -> Html {
    html! {
        div class={ (SLOT) " " (look) } {
            span class="text-[7px]" { (key) }
            span { (name) }
            @if left > 0.0 {
                div class="absolute inset-0 rounded-lg bg-zinc-800/40"
                    style={ "clip-path:inset(" (short(((1.0 - left) * 100.0).clamp(0.0, 100.0))) "% 0 0 0)" } {}
            }
        }
    }
}

fn pad(name: &str, label: &str, path: &str) -> Html {
    html! {
        button type="button" data-pad=(name) aria-label=(label) style="touch-action:none"
            class="w-14 h-14 select-none rounded-full flex items-center justify-center transition-colors bg-[#1a1a24]/80 border border-[#c9a227]/25 active:bg-[#252530]" {
            svg viewBox="0 0 24 24" class="w-7 h-7 text-[#d4af37]/70" fill="currentColor" aria-hidden="true" { path d=(path) {} }
        }
    }
}

impl Breaker {
    pub(super) fn hud(&self) -> Html {
        let t = use_t(NS);
        let g = &self.game;
        let p = g.player;
        let multiplier = crate::engine::jsmath::round(g.total_multiplier() * 10.0) / 10.0;
        let surge = g.surge_multiplier;
        let combo = g.combo_count;
        let boss = g.enemies.iter().find(|e| e.active && e.is_boss);
        let detonate_ready = p.shards >= DET_MIN_SHARDS && p.detonate_cooldown <= 0.0;
        let dash_ready = p.dash_cooldown <= 0.0 && !p.dash_active;
        let focus_ready = p.focus_cooldown <= 0.0 && !p.focus_active;
        let a = &g.abilities;
        let cooling = |id: AbilityId, left: f64| {
            if a.is_unlocked(id) { (left / ability(id).cooldown).max(0.0) } else { 0.0 }
        };
        let ready = |id: AbilityId, left: f64| a.is_unlocked(id) && left <= 0.0;
        let look = |active: bool, on: &'static str, ready: bool| {
            if active {
                on
            } else if ready {
                READY
            } else {
                SPENT
            }
        };
        let score = number(crate::engine::jsmath::round(g.score));
        let pad_zeros = "0".repeat(7_usize.saturating_sub(score.chars().count()));
        let phase = boss.map_or(1, |b| b.boss_phase);
        html! {
            div class="app-hud pointer-events-none flex flex-col justify-between p-2 sm:p-3" {
                div class="flex justify-between items-start" {
                    div class="mt-12 pointer-coarse:mt-14 bg-black/70 rounded px-2 py-1 sm:px-3 sm:py-1.5 border border-[#00f5ff]/20 backdrop-blur-sm" {
                        div class="vb-score text-[#00f5ff] font-mono text-xs sm:text-sm font-bold tracking-wider drop-shadow-[0_0_8px_rgba(0,245,255,0.8)]" {
                            (pad_zeros) (score)
                        }
                        div class={ "font-mono text-[10px] sm:text-xs font-bold " (if multiplier > 4.0 { "text-[#ff00cc]" } else if multiplier > 2.0 { "text-[#d4af37]" } else { "text-zinc-400" }) } {
                            (crate::engine::jsmath::fixed1(multiplier)) "x"
                            @if combo > 1 {
                                span class="vb-anim inline-block ml-1 origin-left font-black" style={
                                    "color:" (if combo >= 15 { "#ff2266" } else if combo >= 8 { "#ff00cc" } else { "#ff66cc" })
                                    ";font-size:" (short(1.0 + f64::from(combo.min(25)) * 0.02))
                                    "em;text-shadow:0 0 " (short(4.0 + f64::from(combo.min(25)) * 0.6))
                                    "px rgba(255,0,204,0.85);animation:vb-combo-bump 0.3s ease-out"
                                } { (t.with("combo", "COMBO {{combo}}", &[("combo", &combo)])) }
                            }
                        }
                        @if surge > 1.05 {
                            div class="font-mono text-[10px] font-bold animate-pulse origin-left" style={
                                "color:" (if surge >= 3.0 { "#ff2a00" } else { "#ff6644" })
                                ";transform:scale(" (short((1.0 + (surge - 1.0) * 0.18).min(1.6)))
                                ");text-shadow:0 0 " (short(6.0 + surge.min(5.0) * 2.0)) "px rgba(255,102,68,0.85)"
                            } { (t.with("surge", "⚡ SURGE {{surge}}×", &[("surge", &crate::engine::jsmath::fixed1(surge))])) }
                        }
                    }
                    div class="bg-black/70 rounded px-3 py-1 border border-[#00f5ff]/20 backdrop-blur-sm" {
                        div class="vb-wave text-[#00f5ff] font-mono text-xs sm:text-sm font-bold text-center tracking-widest" {
                            (t.with("wave", "WAVE {{wave}}", &[("wave", &g.wave)]))
                        }
                    }
                    div class="bg-black/70 rounded px-2 py-1 text-right border border-[#00f5ff]/20 backdrop-blur-sm" {
                        div class="text-[9px] font-mono text-zinc-500 mb-0.5" { (t.s("hp", "HP")) }
                        div class="text-sm sm:text-base flex items-center gap-0.5" {
                            @for i in 0..(p.max_hp.clamp(0.0, 40.0) as u32) {
                                span class=(if f64::from(i) < p.hp { "text-[#ff00cc] drop-shadow-[0_0_6px_rgba(255,0,204,0.8)]" } else { "text-zinc-800" }) { "♥" }
                            }
                            span class="vb-hp text-[10px] font-mono text-zinc-500 ml-1" { (short(p.hp)) "/" (short(p.max_hp)) }
                        }
                    }
                }
                @if let Some(boss) = boss {
                    div class="mx-auto w-52 sm:w-72" {
                        div class="flex justify-between items-center mb-0.5" {
                            div class="text-center text-[10px] text-[#ff2244] font-mono font-bold tracking-widest drop-shadow-[0_0_6px_rgba(255,34,68,0.8)]" {
                                (if g.boss_name.is_empty() { "堕落天使" } else { g.boss_name }) " "
                                @if phase > 1 { "— PHASE " (phase) }
                            }
                        }
                        div class="h-2.5 bg-zinc-900/80 rounded-full overflow-hidden border border-red-900/50" {
                            div class={ "h-full transition-colors duration-150 rounded-full " (match phase { 3 => "bg-linear-to-r from-[#ff0033] to-[#ff00cc]", 2 => "bg-linear-to-r from-red-600 to-orange-400", _ => "bg-linear-to-r from-red-700 to-red-500" }) }
                                style={ "width:" (short(if boss.max_hp > 0.0 { (boss.hp / boss.max_hp * 100.0).clamp(0.0, 100.0) } else { 0.0 })) "%" } {}
                        }
                    }
                }
                div class="flex justify-center items-end gap-3" {
                    div class="bg-black/70 rounded px-3 py-1.5 text-center border border-[#00f5ff]/20 backdrop-blur-sm" {
                        div class="text-[9px] sm:text-[10px] text-zinc-500 font-mono mb-0.5" {
                            @if detonate_ready {
                                span class="text-[#00f5ff] animate-pulse" { (t.s("void-burst-ready", "⚡ SPACE → VOID BURST")) }
                            } @else {
                                (t.with("shards", "SHARDS {{shards}}/{{max}}", &[("shards", &p.shards), ("max", &DET_MIN_SHARDS)]))
                            }
                        }
                        div class="w-28 sm:w-36 h-1.5 bg-zinc-800/80 rounded-full overflow-hidden relative" {
                            div class={ "h-full rounded-full transition-colors duration-150 " (if detonate_ready { "bg-[#00f5ff] shadow-[0_0_8px_rgba(0,245,255,0.8)]" } else { "bg-zinc-600" }) }
                                style={ "width:" (short((f64::from(p.shards) / f64::from(MAX_SHARDS) * 100.0).min(100.0))) "%" } {}
                        }
                    }
                    (slot(t.s("key-shift", "SHIFT"), t.s("ability-dash", "DASH"), if dash_ready { READY } else { SPENT },
                        if dash_ready { 0.0 } else { (p.dash_cooldown / DASH_COOLDOWN).max(0.0) }))
                    (slot(t.s("key-f", "F KEY"), t.s("ability-focus", "FOCUS"),
                        look(p.focus_active, "border-[#44ddff] text-[#44ddff] bg-[#00f5ff]/10 animate-pulse", focus_ready),
                        if focus_ready || p.focus_active { 0.0 } else { (p.focus_cooldown / FOCUS_COOLDOWN).max(0.0) }))
                    (slot(t.s("key-q", "Q"), t.s("ability-pulse", "PULSE"),
                        if ready(AbilityId::VoidPulse, a.void_pulse_cooldown) { READY } else { SPENT },
                        cooling(AbilityId::VoidPulse, a.void_pulse_cooldown)))
                    (slot(t.s("key-e", "E"), t.s("ability-phase", "PHASE"),
                        look(a.phase_shift_active, "border-white text-white bg-white/10 animate-pulse",
                            ready(AbilityId::PhaseShift, a.phase_shift_cooldown)),
                        if a.phase_shift_active { 0.0 } else { cooling(AbilityId::PhaseShift, a.phase_shift_cooldown) }))
                    (slot(t.s("key-r", "R"), t.s("ability-shield", "SHIELD"),
                        look(a.reflect_shield_active, "border-[#00ffcc] text-[#00ffcc] bg-[#00ffcc]/10 animate-pulse",
                            ready(AbilityId::ReflectShield, a.reflect_shield_cooldown)),
                        if a.reflect_shield_active { 0.0 } else { cooling(AbilityId::ReflectShield, a.reflect_shield_cooldown) }))
                    @if g.ally.active {
                        (slot(t.s("key-t", "T"), t.s("ability-ally", "ALLY"),
                            if a.ally_synergy_active { "border-[#00ff88] text-[#00ff88] bg-[#00ff88]/10 animate-pulse" }
                            else if ready(AbilityId::AllySynergy, a.ally_synergy_cooldown) { "border-[#00ff88]/60 text-[#00ff88] bg-black/60" }
                            else { SPENT },
                            if a.ally_synergy_active { 0.0 } else { cooling(AbilityId::AllySynergy, a.ally_synergy_cooldown) }))
                    }
                }
            }
            @if g.ally.active {
                @let downed = g.ally.state == crate::engine::ally::AllyState::Downed;
                div class="absolute top-[calc(3.5rem+var(--safe-top))] right-[calc(0.5rem+var(--safe-right))] sm:right-[calc(0.75rem+var(--safe-right))] pointer-events-none" {
                    div class="bg-black/70 border border-[#00ff88]/30 rounded px-2 py-1 backdrop-blur-sm min-w-[80px]" {
                        div class="text-[9px] font-mono text-[#00ff88]/70 mb-0.5" {
                            "LIN " @if downed { (t.s("ally-down", "— DOWN")) }
                        }
                        div class="w-20 h-1.5 bg-zinc-800 rounded-full overflow-hidden" {
                            div class={ "h-full rounded-full transition-colors " (if downed { "bg-zinc-600 animate-pulse" } else { "bg-[#00ff88]" }) }
                                style={ "width:" (short((g.ally.hp / g.ally.max_hp * 100.0).clamp(0.0, 100.0))) "%" } {}
                        }
                    }
                }
            }
            @if let Some(unlock) = self.unlock {
                div data-key={ "unlock" (self.unlock_count) } class="absolute top-20 left-1/2 -translate-x-1/2 pointer-events-none z-30" role="status" {
                    div class="bg-black/90 border border-[#00f5ff]/50 rounded-lg px-4 py-2 text-center backdrop-blur-md" style="box-shadow:0 0 30px rgba(0,245,255,0.3)" {
                        div class="text-[9px] text-zinc-400 font-mono uppercase tracking-widest" { (t.s("ability-unlocked", "ABILITY UNLOCKED")) }
                        div class="text-[#00f5ff] font-bold font-mono text-sm mt-0.5" { (unlock.name) }
                        div class="text-zinc-400 text-[10px] mt-0.5" { (unlock.description) }
                        div class="text-[#d4af37] text-[9px] font-mono mt-1" { "[" (unlock.keybind) "]" }
                    }
                }
            }
            @if let Some((name, at_phase)) = self.intro {
                div data-key={ "boss" (self.intro_count) } class="absolute top-16 left-1/2 -translate-x-1/2 pointer-events-none z-30" role="status" {
                    div class="vb-anim relative px-6 py-3 rounded-lg border border-[#ff2244]/50 bg-black/80 backdrop-blur-md text-center overflow-hidden"
                        style="animation:vb-boss-in 0.6s cubic-bezier(0.22,1.2,0.36,1) both;box-shadow:0 0 40px rgba(255,34,68,0.35)" {
                        div class="vb-anim absolute inset-0 bg-linear-to-r from-transparent via-[#ff2244]/15 to-transparent" style="animation:vb-sheen 1.2s ease-in-out 0.25s both" {}
                        div class="relative" {
                            div class="text-[9px] font-mono tracking-[0.4em] text-[#ff2244]/70 uppercase" { (t.s("boss-warning", "⚠ FALLEN ANGEL")) }
                            div class="text-2xl font-black text-[#ff3355] tracking-widest drop-shadow-[0_0_18px_rgba(255,34,68,0.7)] mt-0.5" {
                                (if name.is_empty() { "堕落天使" } else { name })
                            }
                            div class="flex items-center justify-center gap-1.5 mt-1.5" {
                                @for n in 1..=3u8 {
                                    span class="h-1.5 rounded-full transition-[width,background,box-shadow] duration-300" style={
                                        "width:" (if n == at_phase { "18px" } else { "8px" })
                                        ";background:" (if n <= at_phase { "#ff2244" } else { "#3a1a22" })
                                        ";box-shadow:" (if n == at_phase { "0 0 8px rgba(255,34,68,0.8)" } else { "none" })
                                    } {}
                                }
                            }
                        }
                    }
                }
            }
            @if g.controls_inverted {
                div class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 pointer-events-none z-20" role="status" {
                    div class="text-[#0066ff] font-black text-lg font-mono tracking-widest animate-pulse opacity-70" {
                        (t.s("reality-fractured", "⚠ REALITY FRACTURED ⚠"))
                    }
                }
            }
            @if g.awaiting_continue() {
                div class="absolute inset-x-0 top-[calc(4.5rem+var(--safe-top))] z-30 flex justify-center px-4 pointer-events-none" {
                    button type="button" data-do=(act(&Msg::AssistContinue)) class="pointer-events-auto rounded-lg border border-[#00f5ff]/40 bg-black/80 px-4 py-2 font-mono text-xs text-[#00f5ff]" {
                        (use_t("game-assists").s("continue-hint", "Continue (Enter)"))
                    }
                }
            }
            @if let Some(line) = g.dialogue.active {
                div class="absolute bottom-[calc(6rem+var(--safe-bottom))] left-1/2 -translate-x-1/2 pointer-events-none max-w-sm w-full px-4" {
                    div class="bg-black/85 border border-[#00f5ff]/30 rounded-lg px-4 py-3 backdrop-blur-md" style="box-shadow:0 0 20px rgba(0,245,255,0.15)" {
                        div class="text-[#ff00cc] font-mono text-[10px] font-bold uppercase tracking-widest mb-1" { (line.line.speaker) }
                        div class="text-zinc-200 text-sm leading-relaxed font-light" {
                            (g.dialogue.text())
                            span class="animate-pulse text-[#00f5ff]" { "▮" }
                        }
                        div class="mt-2 h-0.5 bg-zinc-800 rounded-full" {
                            div class="h-full bg-[#00f5ff]/40 w-full origin-left transition-transform"
                                style={ "transform:scaleX(" (short((line.timer / line.line.duration).clamp(0.0, 1.0))) ")" } {}
                        }
                    }
                }
            }
            @if g.state == Phase::Countdown && g.countdown_timer > 0.0 {
                div class="absolute inset-0 flex items-center justify-center pointer-events-none" {
                    div class="vb-count text-7xl sm:text-8xl font-black text-[#00f5ff] drop-shadow-[0_0_40px_rgba(0,245,255,0.6)] animate-pulse" {
                        (g.countdown_timer.ceil() as u32)
                    }
                }
            }
            @if let (Phase::WaveBreak, Some(since)) = (g.state, self.break_since) {
                @let k = ((self.now - since) / 600.0).clamp(0.0, 1.0);
                @let counted = (f64::from(g.wave) * (1.0 - (1.0 - k).powi(3))).round() as i32;
                div class="absolute inset-0 flex items-center justify-center pointer-events-none" {
                    div class="vb-anim relative px-8 py-4 rounded-2xl border border-[#d4af37]/40 bg-black/40 backdrop-blur-sm text-center overflow-hidden"
                        style="animation:vb-banner-pop 0.5s cubic-bezier(0.22,1.2,0.36,1) both;box-shadow:0 0 44px rgba(212,175,55,0.25)" {
                        div class="vb-anim absolute inset-0 bg-linear-to-r from-transparent via-[#d4af37]/25 to-transparent" style="animation:vb-sheen 1.1s ease-in-out 0.2s both" {}
                        div class="relative" {
                            div class="text-[10px] font-mono tracking-[0.4em] text-[#d4af37]/70 uppercase" { (t.s("wave-clear", "WAVE CLEAR")) }
                            div class="text-4xl font-black text-[#d4af37] tracking-widest drop-shadow-[0_0_22px_rgba(212,175,55,0.6)]" {
                                (t.with("wave", "WAVE {{wave}}", &[("wave", &counted)]))
                            }
                        }
                    }
                }
            }
            @if g.state == Phase::Upgrade {
                (self.upgrades())
            }
            @if self.paused {
                div data-key="pause" role="dialog" aria-modal="true" aria-label=(t.s("paused", "PAUSED"))
                    class="vb-anim app-safe-pad absolute inset-0 flex items-center-safe justify-center-safe overflow-y-auto overscroll-contain bg-black/85 backdrop-blur-md z-50 pointer-events-auto"
                    style="animation:vb-fade-in 0.22s ease-out both" {
                    div class="vb-anim text-center space-y-4 bg-black/40 border border-[#00f5ff]/20 rounded-xl p-8 max-w-xs w-full mx-4"
                        style="box-shadow:0 0 40px rgba(0,245,255,0.1);animation:vb-scale-in 0.3s cubic-bezier(0.22,1.2,0.36,1) both" {
                        div class="text-3xl font-black text-[#00f5ff] tracking-widest drop-shadow-[0_0_20px_rgba(0,245,255,0.5)]" { (t.s("paused", "PAUSED")) }
                        div class="text-xs text-zinc-500 font-mono" { (t.with("wave", "WAVE {{wave}}", &[("wave", &g.wave)])) }
                        div class="space-y-2 pt-2" {
                            button type="button" data-do=(act(&Msg::Resume)) class="w-full py-3 px-6 rounded-lg bg-[#00f5ff]/10 hover:bg-[#00f5ff]/20 border border-[#00f5ff]/40 text-[#00f5ff] font-bold font-mono tracking-wider transition-colors duration-200 hover:shadow-[0_0_20px_rgba(0,245,255,0.3)]" {
                                (t.s("resume", "▶ RESUME"))
                            }
                            button type="button" data-do=(act(&Msg::SaveQuit)) class="w-full py-3 px-6 rounded-lg bg-[#ff00cc]/10 hover:bg-[#ff00cc]/20 border border-[#ff00cc]/40 text-[#ff00cc] font-bold font-mono tracking-wider transition-colors duration-200 hover:shadow-[0_0_20px_rgba(255,0,204,0.3)]" {
                                (t.s("save-and-quit", "💾 SAVE & QUIT"))
                            }
                        }
                        div class="text-[10px] text-zinc-600 font-mono pt-1" { (t.s("esc-to-resume", "ESC or tap to resume")) }
                    }
                }
            }
            @if p.focus_active {
                div class="absolute inset-0 pointer-events-none border-2 border-[#00f5ff]/30 rounded" style="box-shadow:inset 0 0 60px rgba(0,245,255,0.12)" {}
            }
            @if self.touch {
                (self.controls())
            }
        }
    }

    fn upgrades(&self) -> Html {
        let t = use_t(NS);
        let g = &self.game;
        let boss = g.upgrade_is_boss_reward;
        html! {
            div data-key="cards" class="vb-anim vb-cards absolute inset-0 flex flex-col items-center-safe justify-center-safe overflow-y-auto overscroll-contain bg-black/80 backdrop-blur-md z-50 pointer-events-auto px-3"
                style="animation:vb-fade-in 0.25s ease-out both" {
                div class="vb-anim text-center mb-5" style="animation:vb-scale-in 0.35s cubic-bezier(0.22,1.2,0.36,1) both" {
                    div class={ "text-[10px] font-mono tracking-[0.3em] uppercase mb-1 " (if boss { "text-[#ffd700]" } else { "text-zinc-500" }) } {
                        (if boss { t.s("boss-reward", "BOSS REWARD") } else { t.s("choose-upgrade", "CHOOSE AN UPGRADE") })
                    }
                    div class="text-3xl font-black tracking-widest text-[#00f5ff] drop-shadow-[0_0_25px_rgba(0,245,255,0.6)]" { (t.s("level-up", "LEVEL UP")) }
                }
                div class="flex flex-wrap gap-3 justify-center max-w-2xl" {
                    @for (i, choice) in g.pending_upgrades.iter().enumerate() {
                        @let u = data::upgrade(choice.id);
                        @let rare = u.rarity == Rarity::Rare;
                        @let color = u.color.0;
                        @let delay = i * 90;
                        button type="button" data-key={ (u.id.word()) (g.wave) } data-do=(act(&Msg::Pick(u.id)))
                            class="vb-anim vb-card group relative w-40 sm:w-44 rounded-xl border bg-black/70 px-4 pt-5 pb-4 text-center transition-transform duration-150 hover:-translate-y-1 hover:bg-black/90"
                            style={
                                "border-color:" (if boss { "#ffd700" } else { color }) (if rare { "cc" } else if boss { "88" } else { "66" })
                                ";box-shadow:"
                                @if boss { "0 0 26px rgba(255,215,0,0.4), inset 0 0 20px rgba(255,215,0,0.14)" }
                                @else { "0 0 " (if rare { "26" } else { "14" }) "px " (color) (if rare { "55" } else { "33" }) ", inset 0 0 18px " (color) "14" }
                                ";animation:vb-card-in " (if boss { "0.5" } else { "0.42" }) "s cubic-bezier(0.22,1.2,0.36,1) " (delay) "ms backwards"
                                @if boss { ", vb-gold-pulse 2.4s ease-in-out " (delay + 500) "ms infinite" }
                            } {
                            div class="absolute top-0 left-0 right-0 h-1 rounded-t-xl" style={ "background:" (color) } {}
                            div class="text-3xl mb-1.5 drop-shadow-[0_0_10px] leading-none" style={ "color:" (color) } { (u.icon) }
                            div class="font-bold font-mono text-sm tracking-wide mb-1" style={ "color:" (color) } { (u.name) }
                            div class="text-[11px] text-zinc-300 leading-snug min-h-[32px]" { (u.description) }
                            div class="flex items-center justify-center gap-2 mt-2" {
                                span class="text-[8px] font-mono uppercase tracking-widest px-1.5 py-0.5 rounded"
                                    style=(if rare { "color:#ffd700;background:rgba(255,215,0,0.12)" } else { "color:#9ca3af;background:rgba(255,255,255,0.05)" }) {
                                    (if rare { t.s("rarity-rare", "RARE") } else { t.s("rarity-common", "COMMON") })
                                }
                                @if choice.owned > 0 {
                                    span class="text-[8px] font-mono text-zinc-400 px-1.5 py-0.5 rounded bg-white/5" {
                                        (t.with("upgrade-level", "LV {{lvl}}", &[("lvl", &(choice.owned + 1))]))
                                    }
                                }
                            }
                            div class="absolute -top-2 -left-2 w-6 h-6 rounded-md border bg-black flex items-center justify-center text-[11px] font-mono font-bold"
                                style={ "border-color:" (color) "88;color:" (color) } { (i + 1) }
                        }
                    }
                }
                div class="text-[10px] text-zinc-600 font-mono mt-5 tracking-widest" { (t.s("pick-hint", "CLICK OR PRESS 1–3")) }
            }
        }
    }

    /// The d-pad and the three buttons of a touch screen.
    fn controls(&self) -> Html {
        let t = use_t(NS);
        let round = "select-none rounded-full flex items-center justify-center transition-colors";
        html! {
            button type="button" aria-label=(t.s("pause", "Pause")) data-down=(act(&Msg::PauseButton)) style="touch-action:none"
                class={ "vb-pause fixed top-[calc(3.5rem+var(--safe-top))] right-[calc(0.75rem+var(--safe-right))] z-40 w-11 h-11 " (round) " bg-[#1a1a24] border border-[#c9a227]/30 active:bg-[#252530]" } {
                svg viewBox="0 0 24 24" class="w-5 h-5 text-[#d4af37]/70" fill="currentColor" aria-hidden="true" { path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z" {} }
            }
            div class="app-hud-fixed z-30 pointer-events-none" style="touch-action:none" {
                div class="absolute inset-x-0 bottom-0 flex justify-between items-end px-4 pb-4 portrait:pb-[4.5rem]" {
                    div class="pointer-events-auto grid grid-cols-3 gap-1" {
                        div {}
                        (pad("up", t.s("move-up", "Move up"), "M7.41 15.41L12 10.83l4.59 4.58L18 14l-6-6-6 6z"))
                        div {}
                        (pad("left", t.s("move-left", "Move left"), "M15.41 7.41L14 6l-6 6 6 6 1.41-1.41L10.83 12z"))
                        div {}
                        (pad("right", t.s("move-right", "Move right"), "M10 6L8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6z"))
                        div {}
                        (pad("down", t.s("move-down", "Move down"), "M7.41 8.59L12 13.17l4.59-4.58L18 10l-6 6-6-6z"))
                        div {}
                    }
                    div class="pointer-events-auto flex flex-col gap-2 items-center" {
                        button type="button" data-pad="focus" style="touch-action:none" class={ "w-12 h-12 " (round) " bg-[#1a1a24]/80 border border-[#c9a227]/40 active:bg-[#252530]" } {
                            span class="text-[#d4af37]/80 font-black text-[8px] tracking-wider" { (t.s("focus", "FOCUS")) }
                        }
                        button type="button" data-pad="dash" style="touch-action:none" class={ "w-14 h-14 " (round) " bg-[#1a1a24]/80 border border-[#c9a227]/40 active:bg-[#252530]" } {
                            span class="text-[#d4af37]/80 font-black text-[9px] tracking-wider" { (t.s("shift", "SHIFT")) }
                        }
                        button type="button" data-pad="detonate" style="touch-action:none" class={ "w-18 h-18 " (round) " bg-[#1a1a24]/80 border-2 border-[#c9a227]/50 active:bg-[#252530]" } {
                            span class="text-[#d4af37]/80 font-black text-[9px] tracking-wider leading-tight text-center" {
                                (t.s("void-burst-line1", "VOID")) br; (t.s("void-burst-line2", "BURST"))
                            }
                        }
                    }
                }
            }
        }
    }
}
