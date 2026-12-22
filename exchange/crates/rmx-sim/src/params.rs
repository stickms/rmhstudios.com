//! Season parameters: drawn once per season from class distributions with the season seed.
//! Ranges are in human units (daily log-vol, jumps per day, half-lives); `draw_*` converts
//! them to per-step quantities. None of this is reachable from the public API.

use rand::{Rng, RngExt};

use crate::instruments::{Class, Sector, HIDDEN, INSTRUMENTS};

/// Simulation step: 250 ms.
pub(crate) const DT_S: f64 = 0.25;
pub(crate) const STEPS_PER_DAY: f64 = 86_400.0 / DT_S;
const STEPS_PER_HOUR: f64 = 3_600.0 / DT_S;
const STEPS_PER_MIN: f64 = 60.0 / DT_S;
/// Steps in one 6.5-hour stock session.
pub(crate) const SESSION_STEPS: f64 = 6.5 * STEPS_PER_HOUR;
/// Share of minor headlines that move the name at all.
pub(crate) const MINOR_P_MOVE: f64 = 0.6;
/// Mean minor move as a share of the name's daily idiosyncratic vol.
const MINOR_SIZE: f64 = 0.15;
/// Minor headlines per stock per session.
const STOCK_MINOR_PER_SESSION: f64 = 1.1;
/// Largest follower delay in steps (8 s).
pub(crate) const MAX_DELAY_STEPS: usize = 32;
const MIN_DELAY_STEPS: usize = 8;

type R = (f64, f64);

struct ClassDist {
    idio_vol: R,    // daily log-vol of the idiosyncratic shock
    beta_m: R,      // loading on the equity market factor
    beta_s: R,      // loading on the own sector factor (C for crypto)
    half_life_d: R, // OU half-life of the idiosyncratic deviation, days (revert regime is faster)
    revert_mult: R, // kappa multiplier in the revert regime
    jump_rate: R,   // jumps per day
    jump_p_up: R,
    jump_mean: R,   // mean absolute log jump size
    drift: R,       // anchor drift per day in the trend regime
    trend_len_h: R, // mean regime lengths, hours
    revert_len_h: R,
    vol_of_vol: R, // stationary sd of the log-variance
    vol_t_min: R,  // vol persistence, minutes
}

fn dist(class: Class) -> ClassDist {
    let base = ClassDist {
        idio_vol: (0.010, 0.015),
        beta_m: (0.9, 1.1),
        beta_s: (0.8, 1.0),
        half_life_d: (2.0, 5.0),
        revert_mult: (3.0, 6.0),
        jump_rate: (0.15, 0.40),
        jump_p_up: (0.45, 0.55),
        jump_mean: (0.008, 0.015),
        drift: (0.003, 0.008),
        trend_len_h: (6.0, 48.0),
        revert_len_h: (6.0, 48.0),
        vol_of_vol: (0.30, 0.50),
        vol_t_min: (20.0, 60.0),
    };
    match class {
        Class::BlueChip => base,
        Class::Growth => ClassDist {
            idio_vol: (0.018, 0.028),
            beta_m: (1.1, 1.4),
            beta_s: (0.9, 1.2),
            half_life_d: (1.0, 3.0),
            jump_rate: (0.30, 0.60),
            jump_mean: (0.012, 0.020),
            drift: (0.006, 0.015),
            ..base
        },
        Class::Bank => ClassDist {
            idio_vol: (0.010, 0.015),
            beta_m: (1.0, 1.3),
            beta_s: (1.0, 1.2),
            jump_mean: (0.008, 0.015),
            ..base
        },
        Class::Pharma => ClassDist {
            idio_vol: (0.014, 0.022),
            beta_m: (0.5, 0.8),
            beta_s: (0.8, 1.0),
            jump_rate: (0.20, 0.50),
            jump_p_up: (0.40, 0.50),
            jump_mean: (0.012, 0.025),
            ..base
        },
        Class::Energy => ClassDist {
            idio_vol: (0.012, 0.018),
            beta_m: (0.7, 1.0),
            beta_s: (1.0, 1.3),
            jump_mean: (0.010, 0.020),
            ..base
        },
        Class::Consumer => ClassDist {
            idio_vol: (0.008, 0.012),
            beta_m: (0.5, 0.8),
            beta_s: (0.7, 0.9),
            jump_rate: (0.10, 0.30),
            ..base
        },
        Class::Crypto => ClassDist {
            idio_vol: (0.025, 0.040),
            beta_m: (0.10, 0.25),
            beta_s: (0.9, 1.1),
            half_life_d: (0.5, 2.0),
            jump_rate: (0.5, 1.0),
            jump_mean: (0.020, 0.040),
            drift: (0.02, 0.05),
            ..base
        },
        Class::MemeCrypto => ClassDist {
            idio_vol: (0.10, 0.14),
            beta_m: (0.0, 0.10),
            beta_s: (1.2, 1.8),
            half_life_d: (0.3, 1.0),
            revert_mult: (2.0, 4.0),
            jump_rate: (2.0, 4.0),
            jump_p_up: (0.45, 0.60),
            jump_mean: (0.04, 0.07),
            drift: (0.05, 0.12),
            trend_len_h: (2.0, 12.0),
            revert_len_h: (2.0, 12.0),
            vol_of_vol: (0.50, 0.70),
            ..base
        },
    }
}

fn u(rng: &mut impl Rng, (lo, hi): R) -> f64 {
    lo + (hi - lo) * rng.random::<f64>()
}

fn per_step_vol(daily: f64) -> f64 {
    daily / STEPS_PER_DAY.sqrt()
}

fn per_step_kappa(half_life_days: f64) -> f64 {
    std::f64::consts::LN_2 / (half_life_days * STEPS_PER_DAY)
}

/// Log-form GARCH(1,1)-style (EGARCH) volatility: the log of the variance multiplier `l` follows
/// `l' = phi * l + a * (|z| - E|z|)` on the process's own shocks `z`, clamped to +-3 sd. Unlike the
/// plain GARCH(1,1) recursion at a 250 ms step, whose stationary variance is extremely heavy-tailed,
/// this gives a lognormal-like vol-of-vol whose size and persistence are set directly.
#[derive(Clone, Copy, PartialEq)]
#[cfg_attr(any(test, feature = "debug-params"), derive(Debug))]
pub(crate) struct VolParams {
    pub phi: f64,
    pub a: f64,
    /// Stationary standard deviation of `l`.
    pub sd: f64,
}

/// Mean absolute value of a standard normal, sqrt(2 / pi).
pub(crate) const MEAN_ABS_Z: f64 = 0.797_884_560_802_865_4;

impl VolParams {
    fn draw(rng: &mut impl Rng, sd: R, t_min: R) -> Self {
        let t = u(rng, t_min) * STEPS_PER_MIN;
        let sd = u(rng, sd);
        let var_abs_z = 1.0 - MEAN_ABS_Z * MEAN_ABS_Z;
        // Stationary Var(l) = a^2 Var|z| / (1 - phi^2) with 1 - phi^2 ~ 2 / t.
        VolParams {
            phi: 1.0 - 1.0 / t,
            a: sd * (2.0 / t / var_abs_z).sqrt(),
            sd,
        }
    }
}

/// Minor headlines: arrivals per eligible step (stocks: in-session steps; coins: every step) and
/// mean absolute log move when one moves the name.
#[derive(Clone, Copy, PartialEq)]
#[cfg_attr(any(test, feature = "debug-params"), derive(Debug))]
pub(crate) struct MinorParams {
    pub rate: f64,
    pub mean: f64,
}

/// Kou jump process: arrival rate and double-exponential sizes.
#[derive(Clone, Copy, PartialEq)]
#[cfg_attr(any(test, feature = "debug-params"), derive(Debug))]
pub(crate) struct JumpParams {
    pub rate: f64, // per step
    pub p_up: f64,
    pub mean_up: f64,
    pub mean_down: f64,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(any(test, feature = "debug-params"), derive(Debug))]
pub(crate) struct InstrumentParams {
    pub class: Class,
    pub base_price: f64,
    pub vol: f64, // per step
    pub beta_m: f64,
    pub beta_s: f64,
    pub kappa: f64, // per step, trend regime
    pub revert_mult: f64,
    pub drift: f64,     // per step, trend regime
    pub to_revert: f64, // regime switch rates per step
    pub to_trend: f64,
    pub jump: JumpParams,
    pub minor: MinorParams,
    pub vol_proc: VolParams,
    /// Steps by which this name sees its sector factor; 0 for the sector leader.
    pub delay: usize,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(any(test, feature = "debug-params"), derive(Debug))]
pub(crate) struct FactorParams {
    pub vol: f64,   // per step
    pub theta: f64, // per step
    pub jump: JumpParams,
    pub vol_proc: VolParams,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(any(test, feature = "debug-params"), derive(Debug))]
pub(crate) struct SeasonParams {
    pub market: FactorParams,
    /// Indexed by `Sector::index()`; the `Crypto` entry is the crypto factor C.
    pub sectors: Vec<FactorParams>,
    pub instruments: Vec<InstrumentParams>,
}

fn draw_factor(
    rng: &mut impl Rng,
    vol: R,
    vol_of_vol: R,
    half_life_d: R,
    jump_rate: R,
    jump_mean: R,
) -> FactorParams {
    let mean = u(rng, jump_mean);
    FactorParams {
        vol: per_step_vol(u(rng, vol)),
        theta: per_step_kappa(u(rng, half_life_d)),
        jump: JumpParams {
            rate: u(rng, jump_rate) / STEPS_PER_DAY,
            p_up: 0.5,
            mean_up: mean,
            mean_down: mean,
        },
        vol_proc: VolParams::draw(rng, vol_of_vol, (20.0, 60.0)),
    }
}

impl SeasonParams {
    pub(crate) fn draw(rng: &mut impl Rng) -> Self {
        // Sector factors are larger than the market factor so that names in one sector co-move
        // well beyond the market, and the leader's sector shock dominates the follower's lagged
        // cross-correlation.
        let market = draw_factor(
            rng,
            (0.007, 0.010),
            (0.8, 1.0),
            (5.0, 10.0),
            (0.03, 0.08),
            (0.015, 0.030),
        );
        let sectors = Sector::ALL
            .iter()
            .map(|&s| match s {
                Sector::Crypto => draw_factor(
                    rng,
                    (0.025, 0.035),
                    (0.8, 1.0),
                    (2.0, 5.0),
                    (0.2, 0.4),
                    (0.03, 0.06),
                ),
                _ => draw_factor(
                    rng,
                    (0.012, 0.016),
                    (0.3, 0.5),
                    (2.0, 6.0),
                    (0.05, 0.15),
                    (0.010, 0.020),
                ),
            })
            .collect();

        let mut instruments: Vec<InstrumentParams> = HIDDEN
            .iter()
            .map(|&(class, base, low_activity)| {
                let d = dist(class);
                let mut vol = u(rng, d.idio_vol);
                let mut rate = u(rng, d.jump_rate);
                let mut jump_mean = u(rng, d.jump_mean);
                if low_activity {
                    // HODL: quiet most of the time, then large rare jumps.
                    vol *= 0.3;
                    rate *= 0.1;
                    jump_mean *= 3.0;
                }
                let skew = u(rng, (0.8, 1.25));
                // Minor headlines per calendar day (stocks trade 5 of 7) and their mean move.
                let (minor_per_day, minor_rate) = match class {
                    Class::MemeCrypto => (5.0, 5.0 / STEPS_PER_DAY),
                    Class::Crypto => {
                        let d = if low_activity { 1.5 } else { 3.0 };
                        (d, d / STEPS_PER_DAY)
                    }
                    _ => (
                        STOCK_MINOR_PER_SESSION * 5.0 / 7.0,
                        STOCK_MINOR_PER_SESSION / SESSION_STEPS,
                    ),
                };
                let minor_mean = MINOR_SIZE * vol;
                let mut p = InstrumentParams {
                    class,
                    base_price: base * u(rng, (-0.2, 0.2)).exp(),
                    vol: per_step_vol(vol),
                    beta_m: u(rng, d.beta_m),
                    beta_s: u(rng, d.beta_s),
                    kappa: per_step_kappa(u(rng, d.half_life_d)),
                    revert_mult: u(rng, d.revert_mult),
                    drift: u(rng, d.drift) / STEPS_PER_DAY,
                    to_revert: 1.0 / (u(rng, d.trend_len_h) * STEPS_PER_HOUR),
                    to_trend: 1.0 / (u(rng, d.revert_len_h) * STEPS_PER_HOUR),
                    jump: JumpParams {
                        rate: rate / STEPS_PER_DAY,
                        p_up: u(rng, d.jump_p_up),
                        mean_up: jump_mean * skew,
                        mean_down: jump_mean / skew,
                    },
                    minor: MinorParams {
                        rate: minor_rate,
                        mean: minor_mean,
                    },
                    vol_proc: VolParams::draw(rng, d.vol_of_vol, d.vol_t_min),
                    delay: 0,
                };
                // Shrink the big jumps so jump + minor variance per day stays as drawn.
                let j = &mut p.jump;
                let jump_var = 2.0
                    * rate
                    * (j.p_up * j.mean_up.powi(2) + (1.0 - j.p_up) * j.mean_down.powi(2));
                let minor_var = 2.0 * minor_per_day * MINOR_P_MOVE * minor_mean * minor_mean;
                let shrink = (1.0 - minor_var / jump_var).max(0.5).sqrt();
                j.mean_up *= shrink;
                j.mean_down *= shrink;
                p
            })
            .collect();

        // One hidden leader per sector; followers see the sector factor 2-8 s late.
        for sector in Sector::ALL {
            let members: Vec<usize> = (0..INSTRUMENTS.len())
                .filter(|&i| INSTRUMENTS[i].sector == sector)
                .collect();
            if members.is_empty() {
                continue;
            }
            let leader = members[rng.random_range(0..members.len())];
            for &i in &members {
                instruments[i].delay = if i == leader {
                    0
                } else {
                    rng.random_range(MIN_DELAY_STEPS..=MAX_DELAY_STEPS)
                };
            }
        }

        SeasonParams {
            market,
            sectors,
            instruments,
        }
    }
}
