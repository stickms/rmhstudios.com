//! Single-thread throughput of submit/cancel on one symbol.
//! Run: `cargo run --release -p rmx-core --example bench`

use std::time::Instant;

use rmx_core::*;

/// xorshift64*: deterministic, dependency-free.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn main() {
    const OPS: usize = 2_000_000;
    let t0: Ts = 1_796_310_000_000;
    let rmhc = symbol_id("RMHC").unwrap();
    let mut e = Engine::new(FeeSchedule::default(), t0);
    let accounts: Vec<AccountId> = (1..=8).collect();
    for &a in &accounts {
        e.open_account(a, 1_000_000_000_000, a == 1);
        e.set_position(a, rmhc, 1_000_000_000_000).unwrap();
    }
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut live: Vec<(AccountId, OrderId)> = Vec::new();
    let (mut submits, mut cancels, mut trades) = (0u64, 0u64, 0u64);
    let mid: Price = 10_000;

    let start = Instant::now();
    for i in 0..OPS {
        let now = t0 + (i as Ts) / 100; // 100k ops per simulated second
        if !live.is_empty() && rng.below(100) < 45 {
            let k = rng.below(live.len() as u64) as usize;
            let (a, id) = live.swap_remove(k);
            if e.cancel(a, id, now).is_ok() {
                cancels += 1;
            }
        } else {
            let a = accounts[rng.below(accounts.len() as u64) as usize];
            let side = if rng.below(2) == 0 {
                Side::Buy
            } else {
                Side::Sell
            };
            // Mostly passive quotes around mid; ~10% marketable.
            let off = rng.below(20) as Price + 1;
            let price = match (side, rng.below(10) == 0) {
                (Side::Buy, false) => mid - off,
                (Side::Sell, false) => mid + off,
                (Side::Buy, true) => mid + off,
                (Side::Sell, true) => mid - off,
            };
            let o = NewOrder {
                account: a,
                symbol: rmhc,
                side,
                ty: OrderType::Limit { price },
                qty: (rng.below(50) as Qty + 1) * 1_000,
                tif: TimeInForce::Gtc,
                post_only: false,
                client_order_id: None,
            };
            if let Ok(id) = e.submit(o, now) {
                submits += 1;
                if e.order(id).is_some() {
                    live.push((a, id));
                }
            }
        }
        if i % 1024 == 0 {
            trades += e
                .drain_events()
                .iter()
                .filter(|(_, ev)| matches!(ev, Event::Trade { .. }))
                .count() as u64;
        }
    }
    let secs = start.elapsed().as_secs_f64();
    e.check_invariants().expect("invariants");
    println!(
        "{OPS} ops in {secs:.3}s = {:.0} ops/s ({submits} submits, {cancels} cancels, ~{trades} trades)",
        OPS as f64 / secs
    );
}
