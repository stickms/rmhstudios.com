//! `math::js::sin` and `cos` give Node's bits. The recording is made by tests/record-trig.mjs.

use source_formats::math::js;

fn arguments() -> impl FnMut(usize) -> f64 {
    let mut state: u32 = 0x2545_f491;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    move |kind| {
        let unit = f64::from(next()) / 4_294_967_296.0;
        match kind {
            0 => (unit - 0.5) * 7.0,
            1 => (unit - 0.5) * 1440.0 * (std::f64::consts::PI / 180.0),
            2 => (unit - 0.5) * 2e6,
            3 => js::round((unit - 0.5) * 4000.0) * (std::f64::consts::PI / 2.0),
            4 => (unit - 0.5) * 2e-7,
            _ => {
                let hi = next();
                let lo = next();
                let x = f64::from_bits((u64::from(hi) << 32) | u64::from(lo));
                if x.is_finite() { x } else { unit }
            }
        }
    }
}

#[test]
fn sin_and_cos_are_nodes() {
    let recorded = include_str!("trig.txt");
    let mut argument = arguments();
    let mut lines = recorded.lines();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let (kept, last) = {
        let all: Vec<&str> = lines.by_ref().collect();
        (all[..all.len() - 1].to_vec(), all[all.len() - 1])
    };
    let mut fields = last.split(' ').skip(1);
    let count: usize = fields.next().unwrap().parse().unwrap();
    let expected = u64::from_str_radix(fields.next().unwrap(), 16).unwrap();
    for i in 0..count {
        let x = argument(i % 6);
        let (s, c) = (js::sin(x), js::cos(x));
        for v in [s, c] {
            hash = (hash ^ v.to_bits()).wrapping_mul(0x100_0000_01b3);
        }
        if let Some(line) = kept.get(i) {
            let got = format!("{:016x} {:016x} {:016x}", x.to_bits(), s.to_bits(), c.to_bits());
            assert_eq!(&got, line, "argument {x:e} (number {i})");
        }
    }
    assert_eq!(hash, expected, "one of the {count} arguments differs from Node's");
}
