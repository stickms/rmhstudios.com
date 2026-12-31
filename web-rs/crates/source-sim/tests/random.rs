//! The streams of core/random.ts run by Node.

use source_sim::random::{UniformRandomStream, hash_seed};

#[test]
fn streams_and_hashes_are_the_typescripts() {
    #[rustfmt::skip]
    let cases: [(i32, [f64; 5], i32); 6] = [
        (0, [0.41599935685098144, -8.160702184848814, 49.0, 2.0, 0.9304364947278223], 0),
        (1, [0.41599935685098144, -8.160702184848814, 49.0, 2.0, 0.9304364947278223], 824515495),
        (-5, [0.17286055263730724, 3.608188458535908, 53.0, 2.0, 0.766779174919603], 1106130275),
        (12345, [0.9231205717302489, -3.3370677536991744, 43.0, 4.0, 0.7838003895170057], 1747545881),
        (2147483647, [0.0, -1.6800128629803712, 99.0, 3.0, 0.5297001933351626], 1044953822),
        (i32::MIN, [0.41599935685098144, -8.160702184848814, 49.0, 2.0, 0.9304364947278223], 1029333365),
    ];
    for (seed, expected, hash) in cases {
        let mut g = UniformRandomStream::new(seed);
        let got = [
            g.random_float(0.0, 1.0),
            g.random_float(-10.0, 10.0),
            g.random_int(0, 99) as f64,
            g.random_int(-5, 5) as f64,
            g.random_float(0.0, 1.0),
        ];
        assert_eq!(got, expected, "seed {seed}");
        assert_eq!(hash_seed(seed), hash, "seed {seed}");
    }
}
