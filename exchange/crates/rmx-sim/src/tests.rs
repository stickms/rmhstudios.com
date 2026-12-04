//! Stylized-fact tests on generated value series. Run in release (`cargo test --release`);
//! `-- --nocapture` prints the measured statistics.

use std::collections::HashSet;

use crate::instruments::{Class, Kind, Sector, INSTRUMENTS, STOCK_COUNT};
use crate::params::STEPS_PER_DAY;
use crate::sim::{Simulator, RMH20_BASE};

const SEED: u64 = 0x5EA5_0001;
const MIN: u64 = 240; // steps per minute
const DAY: u64 = STEPS_PER_DAY as u64;

/// Log values sampled every `every` steps: `[instrument][sample]`, plus the news count.
fn sample(
    seed: u64,
    steps: u64,
    every: u64,
    mut check: impl FnMut(&crate::StepOutput),
) -> (Vec<Vec<f64>>, usize, Simulator) {
    let mut sim = Simulator::new(seed, 0);
    let mut series = vec![Vec::with_capacity((steps / every) as usize + 1); INSTRUMENTS.len()];
    let mut news = 0;
    for n in 1..=steps {
        let out = sim.step();
        check(&out);
        news += out.news.iter().filter(|n| !n.minor).count();
        if n % every == 0 {
            for (s, v) in series.iter_mut().zip(&out.values) {
                s.push(v.ln());
            }
        }
    }
    (series, news, sim)
}

fn diffs(x: &[f64]) -> Vec<f64> {
    x.windows(2).map(|w| w[1] - w[0]).collect()
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

fn corr_lag(a: &[f64], b: &[f64], lag: isize) -> f64 {
    // corr(a_t, b_{t+lag})
    let (a, b) = if lag >= 0 {
        (&a[..a.len() - lag as usize], &b[lag as usize..])
    } else {
        (&a[(-lag) as usize..], &b[..b.len() - (-lag) as usize])
    };
    let (ma, mb) = (mean(a), mean(b));
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma) * (x - ma);
        sbb += (y - mb) * (y - mb);
    }
    sab / (saa * sbb).sqrt()
}

fn excess_kurtosis(r: &[f64]) -> f64 {
    let m = mean(r);
    let m2 = r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / r.len() as f64;
    let m4 = r.iter().map(|x| (x - m).powi(4)).sum::<f64>() / r.len() as f64;
    m4 / (m2 * m2) - 3.0
}

fn stdev(r: &[f64]) -> f64 {
    let m = mean(r);
    (r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (r.len() - 1) as f64).sqrt()
}

#[test]
fn deterministic_under_seed() {
    let run = |seed| {
        let mut sim = Simulator::new(seed, 1_700_000_000_000);
        (0..20_000).map(|_| sim.step()).collect::<Vec<_>>()
    };
    assert!(run(7) == run(7), "same seed must give an identical series");
    assert!(run(7) != run(8));
    let (a, b) = (Simulator::new(7, 0), Simulator::new(8, 0));
    assert!(a.params() == Simulator::new(7, 0).params());
    assert!(a.params() != b.params());
    let differ = a
        .params()
        .instruments
        .iter()
        .zip(&b.params().instruments)
        .filter(|(x, y)| x != y)
        .count();
    assert_eq!(
        differ,
        INSTRUMENTS.len(),
        "every instrument's params are redrawn"
    );
}

/// Pairs (a[m], b[m + lag]) whose minutes carry no news for the instruments in `skip`.
fn without_news(
    a: &[f64],
    b: &[f64],
    lag: usize,
    skip: &[&HashSet<usize>],
) -> (Vec<f64>, Vec<f64>) {
    (0..a.len() - lag)
        .filter(|&m| {
            skip.iter()
                .all(|s| !s.contains(&m) && !s.contains(&(m + lag)))
        })
        .map(|m| (a[m], b[m + lag]))
        .unzip()
}

/// 1-minute stylized facts over 5 simulated days. Every statistic is computed twice: on the raw
/// returns, and without the minutes that carry news (jumps) for the instruments involved. One
/// 50-sigma jump minute (or a market-wide jump hitting all 20 stocks at once) can dominate a
/// 5-day sample; the ex-news figures isolate the diffusive structure and are what is asserted.
fn stylized_facts(seed: u64) {
    // Minute-return index of every news item per instrument. Return m spans steps
    // (m+1)*MIN+1 ..= (m+2)*MIN, and ts = step * 250 with start_ts 0.
    let mut news_minutes = vec![HashSet::new(); INSTRUMENTS.len()];
    let mut market_news = 0;
    let (series, _, _) = sample(seed, 5 * DAY, MIN, |out| {
        for item in &out.news {
            market_news += usize::from(item.symbols.len() == STOCK_COUNT);
            let n = (out.ts / 250) as u64;
            if n > MIN {
                for sym in &item.symbols {
                    let i = INSTRUMENTS.iter().position(|x| x.symbol == *sym).unwrap();
                    news_minutes[i].insert(((n - 1) / MIN - 1) as usize);
                }
            }
        }
    });
    let rets: Vec<Vec<f64>> = series.iter().map(|s| diffs(s)).collect();
    eprintln!("== seed {seed:#x}: market-wide jumps in window: {market_news}");

    let (mut raw_pass, mut raw_acfs, mut ex_acfs, mut kurts) =
        (0, Vec::new(), Vec::new(), Vec::new());
    for (i, r) in rets.iter().enumerate() {
        let abs: Vec<f64> = r.iter().map(|x| x.abs()).collect();
        let (k, a, a1) = (
            excess_kurtosis(r),
            corr_lag(&abs, &abs, 1),
            corr_lag(r, r, 1),
        );
        let (x, y) = without_news(&abs, &abs, 1, &[&news_minutes[i]]);
        let a_ex = corr_lag(&x, &y, 0);
        eprintln!(
            "{:6} kurt {:8.2}  acf|r|(1) {:.3}  ex-news {:.3} ({} news min)  acf r(1) {:+.3}",
            INSTRUMENTS[i].symbol,
            k,
            a,
            a_ex,
            news_minutes[i].len(),
            a1
        );
        assert!(k > 1.0, "{} excess kurtosis {k}", INSTRUMENTS[i].symbol);
        assert!(
            a_ex > 0.1,
            "{} acf|r| ex-news {a_ex}",
            INSTRUMENTS[i].symbol
        );
        assert!(a1.abs() < 0.1, "{} acf r {a1}", INSTRUMENTS[i].symbol);
        raw_pass += usize::from(a > 0.1);
        raw_acfs.push(a);
        ex_acfs.push(a_ex);
        kurts.push(k);
    }
    let median = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    eprintln!(
        "kurt min {:.2} median {:.2}; acf|r|(1) ex-news min {:.3} median {:.3}; raw > 0.1 for {raw_pass}/23, median {:.3}",
        kurts.iter().cloned().fold(f64::MAX, f64::min),
        median(&mut kurts),
        ex_acfs.iter().cloned().fold(f64::MAX, f64::min),
        median(&mut ex_acfs),
        median(&mut raw_acfs)
    );

    let mut groups = [
        (Vec::new(), Vec::new()),
        (Vec::new(), Vec::new()),
        (Vec::new(), Vec::new()),
    ];
    for i in 0..INSTRUMENTS.len() {
        for j in i + 1..INSTRUMENTS.len() {
            let g = match (INSTRUMENTS[i].kind, INSTRUMENTS[j].kind) {
                (Kind::Stock, Kind::Stock) if INSTRUMENTS[i].sector == INSTRUMENTS[j].sector => 0,
                (Kind::Stock, Kind::Stock) => 1,
                (Kind::Stock, Kind::Crypto) | (Kind::Crypto, Kind::Stock) => 2,
                _ => continue,
            };
            let (x, y) = without_news(&rets[i], &rets[j], 0, &[&news_minutes[i], &news_minutes[j]]);
            groups[g].0.push(corr_lag(&rets[i], &rets[j], 0));
            groups[g].1.push(corr_lag(&x, &y, 0));
        }
    }
    let max_abs = |v: &[f64]| v.iter().fold(0.0f64, |m, c| m.max(c.abs()));
    let [(w_raw, w), (x_raw, x), (c_raw, c)] = &groups;
    eprintln!(
        "1m corr ex-news (raw): within-sector {:.3} ({:.3}), cross-sector {:.3} ({:.3}), crypto-equity mean {:.3} ({:.3}) max|.| {:.3} ({:.3})",
        mean(w), mean(w_raw), mean(x), mean(x_raw), mean(c), mean(c_raw), max_abs(c), max_abs(c_raw)
    );
    assert!(
        mean(w) > mean(x) + 0.2,
        "within {} vs across {}",
        mean(w),
        mean(x)
    );
    assert!(
        mean(c).abs() < 0.1 && max_abs(c) < 0.25,
        "crypto-equity {} max {}",
        mean(c),
        max_abs(c)
    );
}

#[test]
fn stylized_facts_five_days() {
    for seed in [SEED, 1, 2, 3] {
        stylized_facts(seed);
    }
}

#[test]
fn followers_lag_sector_leader() {
    let steps = DAY / 2;
    let (series, _, sim) = sample(SEED, steps, 1, |_| {});
    let p = &sim.params().instruments;
    for sector in Sector::ALL {
        let members: Vec<usize> = (0..INSTRUMENTS.len())
            .filter(|&i| INSTRUMENTS[i].sector == sector)
            .collect();
        if members.len() < 2 {
            continue;
        }
        let leader = *members.iter().find(|&&i| p[i].delay == 0).unwrap();
        let lr = diffs(&series[leader]);
        for &f in members.iter().filter(|&&i| i != leader) {
            let fr = diffs(&series[f]);
            let (best, peak) = (-40..=40isize)
                .map(|l| (l, corr_lag(&lr, &fr, l)))
                .fold((0, f64::MIN), |b, c| if c.1 > b.1 { c } else { b });
            let secs = best as f64 * 0.25;
            eprintln!(
                "{:5} leads {:5}: xcorr peak {peak:.3} at {secs:+.2} s (hidden delay {:.2} s, lag 0 {:.3})",
                INSTRUMENTS[leader].symbol,
                INSTRUMENTS[f].symbol,
                p[f].delay as f64 * 0.25,
                corr_lag(&lr, &fr, 0)
            );
            assert!(
                (2.0..=8.0).contains(&secs),
                "{} peak at {secs} s",
                INSTRUMENTS[f].symbol
            );
            assert_eq!(best as usize, p[f].delay);
        }
    }
}

#[test]
fn month_positive_finite_vol_ranking_and_jumps() {
    let steps = 30 * DAY;
    let mut bad = 0u64;
    let (series, news, sim) = sample(SEED, steps, MIN, |out| {
        if !out.rmh20.is_finite()
            || out.rmh20 <= 0.0
            || out.values.iter().any(|v| !v.is_finite() || *v <= 0.0)
        {
            bad += 1;
        }
    });
    assert_eq!(bad, 0, "values must stay positive and finite");

    let p = sim.params();
    let vols: Vec<f64> = series
        .iter()
        .map(|s| stdev(&diffs(s)) * (DAY as f64 / MIN as f64).sqrt())
        .collect();
    for (i, v) in vols.iter().enumerate() {
        let (lo, hi) = series[i]
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        eprintln!(
            "{:6} {:?}: realised daily vol {:.4}, value range {:.4}..{:.4}",
            INSTRUMENTS[i].symbol,
            p.instruments[i].class,
            v,
            lo.exp(),
            hi.exp()
        );
    }
    let meme = (0..INSTRUMENTS.len())
        .find(|&i| p.instruments[i].class == Class::MemeCrypto)
        .unwrap();
    assert!(
        vols.iter()
            .enumerate()
            .all(|(i, v)| i == meme || *v < vols[meme]),
        "meme-crypto must be most volatile"
    );

    // Jumps: counts match the Poisson rates, and each jump made exactly one news item.
    let (inst, market, sectors) = sim.jump_counts();
    let total = inst.iter().sum::<u64>() + market + sectors.iter().sum::<u64>();
    assert_eq!(news as u64, total, "one (non-minor) news item per jump");
    let mut expected_total = 0.0;
    for (i, &k) in inst.iter().enumerate() {
        let expected = p.instruments[i].jump.rate * steps as f64;
        expected_total += expected;
        let z = (k as f64 - expected) / expected.sqrt();
        eprintln!(
            "{:6} jumps {k:4} expected {expected:7.1} (z {z:+.2})",
            INSTRUMENTS[i].symbol
        );
        assert!(
            z.abs() < 4.0,
            "{} jump count {k} vs {expected}",
            INSTRUMENTS[i].symbol
        );
    }
    let factor_expected: f64 =
        (p.market.jump.rate + p.sectors.iter().map(|s| s.jump.rate).sum::<f64>()) * steps as f64;
    let factor_count = market + sectors.iter().sum::<u64>();
    let inst_total = inst.iter().sum::<u64>() as f64;
    eprintln!(
        "instrument jumps {inst_total} expected {expected_total:.1}; factor jumps {factor_count} expected {factor_expected:.1}; news {news}"
    );
    assert!(((inst_total - expected_total) / expected_total.sqrt()).abs() < 4.0);
    assert!(((factor_count as f64 - factor_expected) / factor_expected.sqrt()).abs() < 4.0);
}

#[test]
fn rmh20_is_equal_weighted_from_1000() {
    let mut sim = Simulator::new(SEED, 0);
    let base: Vec<f64> = sim.params().instruments[..STOCK_COUNT]
        .iter()
        .map(|p| p.base_price)
        .collect();
    let out = sim.step();
    let expected = RMH20_BASE
        * (0..STOCK_COUNT)
            .map(|i| out.values[i] / base[i])
            .sum::<f64>()
        / STOCK_COUNT as f64;
    assert!((out.rmh20 - expected).abs() < 1e-9);
    assert!(
        (out.rmh20 - RMH20_BASE).abs() < 1.0,
        "starts at ~1000, got {}",
        out.rmh20
    );
    assert_eq!(out.ts, 250);
}

#[test]
fn news_names_affected_symbols_and_direction() {
    let mut sim = Simulator::new(SEED, 0);
    let mut seen = 0;
    for _ in 0..2 * DAY {
        for n in sim.step().news {
            seen += 1;
            assert!(!n.symbols.is_empty() && !n.headline.is_empty());
            assert!(
                !n.headline.contains('{'),
                "unfilled template: {}",
                n.headline
            );
            if n.symbols.len() == 1 {
                let inst = INSTRUMENTS
                    .iter()
                    .find(|i| i.symbol == n.symbols[0])
                    .unwrap();
                // One-name sectors (auto, media) also get sector headlines with a single symbol.
                let alone = INSTRUMENTS
                    .iter()
                    .filter(|i| i.sector == inst.sector)
                    .count()
                    == 1;
                assert!(alone || n.headline.contains(inst.name), "{}", n.headline);
            }
        }
    }
    assert!(seen > 10, "{seen} news items in 2 days");
}

/// Monday 2026-12-07 00:00 New York.
const MONDAY: i64 = 1_796_619_600_000;

#[test]
fn fast_forward_continues_the_path_without_its_news() {
    let mut a = Simulator::new(SEED, MONDAY);
    let mut b = Simulator::new(SEED, MONDAY);
    let resume = MONDAY + 86_400_000 + 123;
    let mut earlier = Vec::new();
    while a.ts() + 250 <= resume {
        earlier.extend(a.step().news);
    }
    assert!(!earlier.is_empty());
    let last = b.fast_forward(resume).expect("stepped");
    assert_eq!(last.ts, a.ts());
    for _ in 0..DAY / 4 {
        let (x, y) = (a.step(), b.step());
        assert_eq!(x, y, "a resumed simulator continues the same path and news");
        for n in &y.news {
            assert!(n.ts > resume);
        }
    }
}

#[test]
fn news_is_plentiful_varied_and_never_repeats_within_a_day() {
    let mut sim = Simulator::new(SEED, MONDAY);
    let mut per_day: std::collections::BTreeMap<i64, (usize, usize)> = Default::default();
    let mut seen = HashSet::new();
    for _ in 0..7 * DAY {
        for n in sim.step().news {
            let day = n.ts.div_euclid(86_400_000);
            assert!(!n.headline.contains('{'), "unfilled template: {}", n.headline);
            assert!(seen.insert((day, n.headline.clone())), "repeat today: {}", n.headline);
            let e = per_day.entry(day).or_default();
            e.0 += 1;
            e.1 += usize::from(n.minor);
        }
    }
    eprintln!("news per UTC day (total, minor): {per_day:?}");
    // Weekdays (UTC days 1-5 of the run: each holds one full New York session).
    let weekdays: Vec<usize> = per_day.values().skip(1).take(4).map(|e| e.0).collect();
    let mean = weekdays.iter().sum::<usize>() as f64 / weekdays.len() as f64;
    assert!((30.0..=60.0).contains(&mean), "weekday news per day {mean}");
    assert!(per_day.values().all(|e| e.1 > 0), "minor news every day");
}
