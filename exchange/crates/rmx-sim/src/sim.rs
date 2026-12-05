//! The hidden value process. Per instrument i, log-value relative to its base price:
//!
//!   x_i = beta_m * M + beta_s * S_k(t - delay_i) + y_i
//!
//! M (equity market) and S_k (one per sector; the crypto "sector" is the crypto factor C) are
//! mean-zero OU factors; y_i mean-reverts (OU) toward an anchor mu_i that drifts in the hidden
//! trend regime. Every shock is scaled by a bounded log-GARCH (EGARCH-style) variance multiplier on
//! that process's own shocks, times the shared multiplier of M (stocks) or C (crypto) so that
//! volatility clusters market-wide; every process has Kou (double-exponential) jumps, each of which emits one
//! news item and sets that process's volatility to its cap (news-driven volatility).

use rand::{Rng, RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rand_distr::{Exp1, StandardNormal};

use crate::instruments::{Kind, Sector, INSTRUMENTS, STOCK_COUNT};
use crate::news::{Headlines, NewsItem};
use crate::params::{
    FactorParams, JumpParams, SeasonParams, VolParams, MAX_DELAY_STEPS, MEAN_ABS_Z, MINOR_P_MOVE,
};

/// Wall-clock length of one [`Simulator::step`], in milliseconds.
pub const STEP_MS: i64 = 250;
/// Base level of the RMH20 index at season start.
pub const RMH20_BASE: f64 = 1000.0;

const RING: usize = MAX_DELAY_STEPS + 1;
/// Calm breaks: while a name's own volatility is below its median, an unannounced jump arrives at
/// this rate (per day of calm time), sized as a share of the name's daily idiosyncratic vol, and
/// lifts its volatility to `CALM_BREAK_VOL` sds. Half lands at once, the rest follows over about
/// 25 s. No headline: resting quotes get run over.
const CALM_BREAK_PER_DAY: f64 = 72.0;
const CALM_BREAK_SIZE: f64 = 0.2;
const CALM_BREAK_VOL: f64 = 3.0;
const CALM_BREAK_STEPS: f64 = 100.0;
/// Market-wide macro blurbs (no move): about 3 per stock session.
const MACRO_PER_SESSION_STEP: f64 = 3.0 / crate::params::SESSION_STEPS;

#[derive(Clone, Debug, PartialEq)]
pub struct StepOutput {
    /// Unix milliseconds at the end of this step.
    pub ts: i64,
    /// Hidden value in RMHUSD per instrument, in [`INSTRUMENTS`] order.
    pub values: Vec<f64>,
    /// Equal-weighted index of the 20 stocks' values, 1000 at season start.
    pub rmh20: f64,
    pub news: Vec<NewsItem>,
}

/// Log variance multiplier of one process (see [`VolParams`]).
#[derive(Clone, Copy)]
struct Vol {
    l: f64,
}

impl Vol {
    /// Variance multiplier, mean ~1.
    fn var(self, p: VolParams) -> f64 {
        (self.l - 0.5 * p.sd * p.sd).exp()
    }

    fn update(&mut self, p: VolParams, z: f64) {
        self.l = (p.phi * self.l + p.a * (z.abs() - MEAN_ABS_Z)).clamp(-3.0 * p.sd, 3.0 * p.sd);
    }

    /// News: volatility jumps to its cap and decays from there.
    fn spike(&mut self, p: VolParams) {
        self.l = 3.0 * p.sd;
    }
}

/// Steps until the next Poisson arrival (at least 1).
fn wait(rng: &mut impl Rng, rate_per_step: f64) -> u64 {
    let e: f64 = rng.sample(Exp1);
    ((e / rate_per_step).ceil() as u64).max(1) // f64 -> u64 saturates, so rate 0 never fires
}

fn kou(rng: &mut impl Rng, j: &JumpParams) -> f64 {
    let e: f64 = rng.sample(Exp1);
    if rng.random_bool(j.p_up) {
        e * j.mean_up
    } else {
        -e * j.mean_down
    }
}

struct FactorState {
    x: f64,
    vol: Vol,
    next_jump: u64,
    jumps: u64,
}

struct NameState {
    y: f64,
    mu: f64,
    /// 0 in the revert regime, +1 / -1 for the trend direction.
    trend: f64,
    next_switch: u64,
    vol: Vol,
    next_jump: u64,
    jumps: u64,
    /// Remainder of a calm break still to arrive; a 1/`CALM_BREAK_STEPS` share lands each step.
    break_rest: f64,
    /// Eligible steps (stocks: in session) until the next minor headline.
    minor_left: u64,
}

pub struct Simulator {
    params: SeasonParams,
    rng: ChaCha8Rng,
    market: FactorState,
    sectors: Vec<FactorState>,
    /// Recent sector factor values, a ring indexed by step, for delayed followers.
    history: Vec<[f64; RING]>,
    names: Vec<NameState>,
    /// Calm breaks draw from their own stream so the rest of the value path is unchanged by them.
    calm_rng: ChaCha8Rng,
    /// Headline wording and minor news draw from their own stream too.
    news_rng: ChaCha8Rng,
    headlines: Headlines,
    /// In-session steps until the next macro blurb.
    macro_left: u64,
    step: u64,
    ts: i64,
}

impl Simulator {
    /// A new season. All hidden parameters and the whole value path are a pure function of
    /// `season_seed`; `start_ts` (unix ms) only labels output.
    pub fn new(season_seed: u64, start_ts: i64) -> Self {
        let mut param_rng = ChaCha8Rng::seed_from_u64(season_seed);
        let params = SeasonParams::draw(&mut param_rng);
        let mut rng = ChaCha8Rng::seed_from_u64(param_rng.next_u64());
        let calm_rng = ChaCha8Rng::seed_from_u64(param_rng.next_u64());
        let mut news_rng = ChaCha8Rng::seed_from_u64(param_rng.next_u64());

        let factor = |rng: &mut ChaCha8Rng, rate: f64| FactorState {
            x: 0.0,
            vol: Vol { l: 0.0 },
            next_jump: wait(rng, rate),
            jumps: 0,
        };
        let market = factor(&mut rng, params.market.jump.rate);
        let sectors = params
            .sectors
            .iter()
            .map(|p| factor(&mut rng, p.jump.rate))
            .collect();
        let names = params
            .instruments
            .iter()
            .map(|p| {
                let trend_share = p.to_trend / (p.to_trend + p.to_revert);
                let (trend, rate) = if rng.random_bool(trend_share) {
                    (if rng.random_bool(0.5) { 1.0 } else { -1.0 }, p.to_revert)
                } else {
                    (0.0, p.to_trend)
                };
                NameState {
                    y: 0.0,
                    mu: 0.0,
                    trend,
                    next_switch: wait(&mut rng, rate),
                    vol: Vol { l: 0.0 },
                    next_jump: wait(&mut rng, p.jump.rate),
                    jumps: 0,
                    break_rest: 0.0,
                    minor_left: wait(&mut news_rng, p.minor.rate),
                }
            })
            .collect();

        Simulator {
            history: vec![[0.0; RING]; params.sectors.len()],
            params,
            rng,
            market,
            sectors,
            names,
            calm_rng,
            macro_left: wait(&mut news_rng, MACRO_PER_SESSION_STEP),
            news_rng,
            headlines: Headlines::new(),
            step: 0,
            ts: start_ts,
        }
    }

    /// Advance the value model by one [`STEP_MS`] step. Call it once per 250 ms of wall time,
    /// in and out of trading sessions; to catch up after a stall, call it repeatedly.
    pub fn step(&mut self) -> StepOutput {
        self.step += 1;
        self.ts += STEP_MS;
        let (n, ts) = (self.step, self.ts);
        let rng = &mut self.rng;
        let mut news = Vec::new();

        if let Some(up) = step_factor(rng, &mut self.market, &self.params.market, n, 1.0) {
            let symbols = INSTRUMENTS[..STOCK_COUNT]
                .iter()
                .map(|i| i.symbol)
                .collect();
            news.push(NewsItem {
                ts,
                symbols,
                headline: self.headlines.market(ts, &mut self.news_rng, up),
                up,
                minor: false,
            });
        }
        let market_var = self.market.vol.var(self.params.market.vol_proc);
        let slot = n as usize % RING;
        for (k, (state, p)) in self
            .sectors
            .iter_mut()
            .zip(&self.params.sectors)
            .enumerate()
        {
            let sector = Sector::ALL[k];
            let common = if sector == Sector::Crypto {
                1.0
            } else {
                market_var
            };
            if let Some(up) = step_factor(rng, state, p, n, common) {
                let symbols = INSTRUMENTS
                    .iter()
                    .filter(|i| i.sector == sector)
                    .map(|i| i.symbol)
                    .collect();
                news.push(NewsItem {
                    ts,
                    symbols,
                    headline: self.headlines.sector(ts, &mut self.news_rng, sector, up),
                    up,
                    minor: false,
                });
            }
            self.history[k][slot] = state.x;
        }

        let stock_open = rmx_core::session::is_open(rmx_core::Kind::Stock, ts);
        if stock_open {
            self.macro_left -= 1;
            if self.macro_left == 0 {
                self.macro_left = wait(&mut self.news_rng, MACRO_PER_SESSION_STEP);
                let up = self.news_rng.random_bool(0.5);
                news.push(NewsItem {
                    ts,
                    symbols: INSTRUMENTS[..STOCK_COUNT].iter().map(|i| i.symbol).collect(),
                    headline: self.headlines.macro_blurb(ts, &mut self.news_rng, up),
                    up,
                    minor: true,
                });
            }
        }

        let c = Sector::Crypto.index();
        let crypto_var = self.sectors[c].vol.var(self.params.sectors[c].vol_proc);
        let mut values = Vec::with_capacity(INSTRUMENTS.len());
        for (i, (s, p)) in self
            .names
            .iter_mut()
            .zip(&self.params.instruments)
            .enumerate()
        {
            let inst = &INSTRUMENTS[i];

            if n >= s.next_switch {
                let rate = if s.trend == 0.0 {
                    s.trend = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
                    p.to_revert
                } else {
                    s.trend = 0.0;
                    p.to_trend
                };
                s.next_switch = n + wait(rng, rate);
            }
            let kappa = if s.trend == 0.0 {
                p.kappa * p.revert_mult
            } else {
                p.kappa
            };
            s.mu += s.trend * p.drift;
            let z: f64 = rng.sample(StandardNormal);
            let common = if inst.sector == Sector::Crypto {
                crypto_var
            } else {
                market_var
            };
            s.y += kappa * (s.mu - s.y) + p.vol * (s.vol.var(p.vol_proc) * common).sqrt() * z;
            s.vol.update(p.vol_proc, z);

            if n >= s.next_jump {
                let j = kou(rng, &p.jump);
                s.y += j;
                s.vol.spike(p.vol_proc);
                s.jumps += 1;
                s.next_jump = n + wait(rng, p.jump.rate);
                news.push(NewsItem {
                    ts,
                    symbols: vec![inst.symbol],
                    headline: self.headlines.company(ts, &mut self.news_rng, i, j > 0.0),
                    up: j > 0.0,
                    minor: false,
                });
            }

            // Minor headlines: stocks only in session, coins any time. Most move the name a little.
            if inst.kind == Kind::Crypto || stock_open {
                s.minor_left -= 1;
                if s.minor_left == 0 {
                    let nr = &mut self.news_rng;
                    s.minor_left = wait(nr, p.minor.rate);
                    let up = nr.random_bool(0.5);
                    if nr.random_bool(MINOR_P_MOVE) {
                        let e: f64 = nr.sample(Exp1);
                        s.y += if up { e } else { -e } * p.minor.mean;
                    }
                    news.push(NewsItem {
                        ts,
                        symbols: vec![inst.symbol],
                        headline: self.headlines.minor(ts, nr, i, up),
                        up,
                        minor: true,
                    });
                }
            }

            let follow = s.break_rest / CALM_BREAK_STEPS;
            s.y += follow;
            s.break_rest -= follow;
            if s.vol.l < 0.0
                && self
                    .calm_rng
                    .random_bool(CALM_BREAK_PER_DAY / crate::params::STEPS_PER_DAY)
            {
                let e: f64 = self.calm_rng.sample(Exp1);
                let sign = if self.calm_rng.random_bool(0.5) {
                    1.0
                } else {
                    -1.0
                };
                let j = sign * e * CALM_BREAK_SIZE * p.vol * crate::params::STEPS_PER_DAY.sqrt();
                s.y += 0.5 * j;
                s.break_rest += 0.5 * j;
                s.vol.l = CALM_BREAK_VOL * p.vol_proc.sd;
            }

            let k = inst.sector.index();
            let sector_x = self.history[k][(n as usize + RING - p.delay) % RING];
            let x = p.beta_m * self.market.x + p.beta_s * sector_x + s.y;
            values.push(p.base_price * x.exp());
        }

        let rmh20 = RMH20_BASE
            * (0..STOCK_COUNT)
                .map(|i| values[i] / self.params.instruments[i].base_price)
                .sum::<f64>()
            / STOCK_COUNT as f64;
        StepOutput {
            ts,
            values,
            rmh20,
            news,
        }
    }

    /// Steps silently while a whole step fits before `until` (unix ms), dropping the news; returns
    /// the last step's output, if any step ran. A restart continues the season's path this way.
    pub fn fast_forward(&mut self, until: i64) -> Option<StepOutput> {
        let mut last = None;
        while self.ts + STEP_MS <= until {
            last = Some(self.step());
        }
        last
    }

    /// Unix ms of the last step (or `start_ts` before the first).
    pub fn ts(&self) -> i64 {
        self.ts
    }

    /// Text dump of the hidden season parameters. Debug builds only; never serve it.
    #[cfg(feature = "debug-params")]
    pub fn debug_params(&self) -> String {
        format!("{:#?}", self.params)
    }

    #[cfg(test)]
    pub(crate) fn params(&self) -> &SeasonParams {
        &self.params
    }

    /// Season opening value of each instrument (RMHUSD), before the first step.
    pub(crate) fn opening_values(&self) -> Vec<f64> {
        self.params
            .instruments
            .iter()
            .map(|p| p.base_price)
            .collect()
    }

    /// Whether instrument `i` is its sector's hidden leader (receives sector shocks with no delay).
    pub(crate) fn is_leader(&self, i: usize) -> bool {
        self.params.instruments[i].delay == 0
    }

    /// Daily idiosyncratic log-vol of instrument `i` (agent configuration, e.g. Optiverse's names).
    pub(crate) fn idio_daily_vol(&self, i: usize) -> f64 {
        self.params.instruments[i].vol * crate::params::STEPS_PER_DAY.sqrt()
    }

    /// Mean log move of instrument `i` on a news jump, signed: company news (`scope` 1), sector news
    /// (scope below the stock count) or market news. The firms' prior for a headline's size.
    pub(crate) fn mean_jump(&self, i: usize, scope: usize, up: bool) -> f64 {
        let p = &self.params.instruments[i];
        let pick = |j: &crate::params::JumpParams| if up { j.mean_up } else { j.mean_down };
        let m = if scope <= 1 {
            pick(&p.jump)
        } else if scope < STOCK_COUNT {
            pick(&self.params.sectors[INSTRUMENTS[i].sector.index()].jump) * p.beta_s
        } else {
            pick(&self.params.market.jump) * p.beta_m
        };
        if up {
            m
        } else {
            -m
        }
    }

    /// Expected signed log move of instrument `i` on a minor headline (most move it a little).
    pub(crate) fn mean_minor(&self, i: usize, up: bool) -> f64 {
        let m = crate::params::MINOR_P_MOVE * self.params.instruments[i].minor.mean;
        if up {
            m
        } else {
            -m
        }
    }

    /// Jumps so far: (per instrument, market, per sector factor).
    #[cfg(test)]
    pub(crate) fn jump_counts(&self) -> (Vec<u64>, u64, Vec<u64>) {
        (
            self.names.iter().map(|s| s.jumps).collect(),
            self.market.jumps,
            self.sectors.iter().map(|s| s.jumps).collect(),
        )
    }
}

/// One OU step of a mean-zero factor; returns the jump direction if it jumped.
fn step_factor(
    rng: &mut ChaCha8Rng,
    s: &mut FactorState,
    p: &FactorParams,
    n: u64,
    common_var: f64,
) -> Option<bool> {
    let z: f64 = rng.sample(StandardNormal);
    s.x += -p.theta * s.x + p.vol * (s.vol.var(p.vol_proc) * common_var).sqrt() * z;
    s.vol.update(p.vol_proc, z);
    if n < s.next_jump {
        return None;
    }
    let j = kou(rng, &p.jump);
    s.x += j;
    s.vol.spike(p.vol_proc);
    s.jumps += 1;
    s.next_jump = n + wait(rng, p.jump.rate);
    Some(j > 0.0)
}
