# Rust in the browser

The site's own pages are moving to Rust: that is [the Rust web server](web-rs.md), and not this document. Four older
parts are Rust too. The exchange's matching engine (`exchange/`) is a service of its own. The other three are compiled
to WebAssembly and run in a web worker:

| Core    | Source                               | Runs                                                                  | Rebuild           |
| ------- | ------------------------------------ | --------------------------------------------------------------------- | ----------------- |
| `mjify` | `features/mjify/core`                | MJify's solver, physics and GIF writer                                | `pnpm mjify:wasm` |
| `fly`   | `lib/adaptive-intelligence/fly/core` | One time step of the fly brain, 138,639 neurons                       | `pnpm fly:wasm`   |
| `paint` | `lib/tf2-loadout/paint-core`         | The pixels of a TF2 war paint (`lib/tf2-loadout/warpaint-compose.ts`) | `pnpm paint:wasm` |

The `.wasm` is committed beside a manifest with the hash of the source it was built from, so building the site needs no
Rust. `lib/__tests__/wasm-cores.test.ts` fails when a source changed and its binary did not. A rebuild needs a Rust
toolchain with `rustup target add wasm32-unknown-unknown`; it runs the crate's own tests first.

## Adding one

1. Measure first (below). Most slow code is slow for a reason that a better algorithm fixes in TypeScript.
2. Add the crate to `scripts/wasm/cores.mjs`, a `<name>:wasm` script to `package.json`, its `target/` to `.gitignore`
   and `.dockerignore`, and its binary to `.gitattributes`.
3. Exports are plain `extern "C"` functions over numbers and pointers, with an ABI version the TypeScript side checks.
   There is no wasm-bindgen: a core exports ten or so functions, and the glue would be larger than they are.
4. Keep the loop inside the core. A call costs little, but copying an array across for each one costs more than it
   saves.
5. SIMD is in every browser the site builds for. Opt in with `target-feature` in the crate's `Cargo.toml` (`paint`), or
   for one function with `#[target_feature]` (`fly`). Time it both ways: plain Rust was only twice as fast as the
   TypeScript in both, and the rest came from how the loop was written.
6. Views of the core's memory are detached when it grows, so make them after the last call that can allocate.

## What was measured

2026-12-28, one core of a 2.1 GHz Xeon, Node 26. The TypeScript version and the replacement ran on the same input and
their output was compared: spike counts within 0.1% for the brain (sums are rounded in another order), at most 1 in 255
for the paint, equal hashes of the whole world for Altair.

| Work                                          | Before        | After   | How                                                         |
| --------------------------------------------- | ------------- | ------- | ----------------------------------------------------------- |
| Fly brain, a looming shape (per 0.1 ms step)  | 0.25 ms       | 0.08 ms | Rust. Real time needs under 0.1 ms, so it now keeps up      |
| Fly brain, background noise (per step)        | 1.5 to 1.9 ms | 0.12 ms | Rust, sweeping all neurons with SIMD when many are awake    |
| Fly brain, sugar (per step)                   | 0.04 ms       | 0.02 ms | Rust                                                        |
| War paint, 512 x 512, one move of the seed    | 240 ms        | 35 ms   | Rust, with SIMD pixels and fixed-point texture steps        |
| Altair co-op, one step of a four-player match | 0.58 ms       | 0.31 ms | TypeScript: no `Set` in the grid lookup (`spatial-hash.ts`) |

Looked at and left in TypeScript:

- **The nebula, the boiling shapes, the panorama, the souls.** Their time is in Canvas and WebGL calls.
- **Keelsong's hub.** 40 full crews at 15 steps a second are 3% of a core.
- **Evolve.** A tick takes 0.2 ms of the 10 it has.
- **Slice It's song analysis.** About 1 s for a four-minute song, once per upload, and the half that is the transform
  already runs on every core.

## Page rendering

The site's pages are moving from React to Rust, one section at a time: [the Rust web server](web-rs.md).
