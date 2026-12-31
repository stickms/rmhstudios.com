//! The rules, as `features/keelsong/engine` has them.

pub mod config;
pub mod motion;
pub mod terrain;
pub mod view;
pub mod world;

/// `Math` as V8 has it: its own sines, and its own way to a length.
pub mod sum {
    /// In a browser the standard library's own are the same `libm`, and are there already.
    #[cfg(not(target_arch = "wasm32"))]
    pub use libm::{atan2, cos, exp, sin, sqrt};

    #[cfg(target_arch = "wasm32")]
    mod own {
        pub fn sin(x: f64) -> f64 {
            x.sin()
        }
        pub fn cos(x: f64) -> f64 {
            x.cos()
        }
        pub fn exp(x: f64) -> f64 {
            x.exp()
        }
        pub fn sqrt(x: f64) -> f64 {
            x.sqrt()
        }
        pub fn atan2(y: f64, x: f64) -> f64 {
            y.atan2(x)
        }
    }
    #[cfg(target_arch = "wasm32")]
    pub use own::{atan2, cos, exp, sin, sqrt};

    /// `Math.hypot`: scaled by the longest, and summed with what rounding lost.
    pub fn hypot(parts: &[f64]) -> f64 {
        let most = parts.iter().fold(0.0, |most: f64, part| most.max(part.abs()));
        if most == 0.0 {
            return 0.0;
        }
        let (mut sum, mut lost) = (0.0, 0.0);
        for part in parts {
            let n = part.abs() / most;
            let summand = n * n - lost;
            let before = sum + summand;
            lost = before - sum - summand;
            sum = before;
        }
        sqrt(sum) * most
    }
}
