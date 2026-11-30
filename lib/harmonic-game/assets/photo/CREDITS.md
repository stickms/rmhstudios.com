# Photographic material credits

Harmonic's photographic materials (H7.1) are built at deploy time from **CC0 1.0 (public domain)**
sources and served from object storage; nothing binary is in this repository. Each source file is
pinned by URL and SHA-256 in [`sources.json`](sources.json), so a build is reproducible and a changed
or replaced upstream file fails loudly.

Licence evidence: Poly Haven publishes every asset under CC0 ([polyhaven.com/license](https://polyhaven.com/license));
ambientCG publishes every asset under CC0 ([docs.ambientcg.com/license](https://docs.ambientcg.com/license/)).
Neither API has a per-asset licence field, so the claim rests on those blanket statements and on the
asset pages below. CC0 does not require attribution; the credit is given anyway. No Valve, Half-Life or
other franchise asset is used anywhere.

| Material                                           | Source (provider: id)                                                                         | Author                                                      | Licence |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------- | ----------------------------------------------------------- | ------- |
| `harmonic/concrete`                                | [Poly Haven: concrete_floor_worn_001](https://polyhaven.com/a/concrete_floor_worn_001)         | Dimitrios Savva, Rico Cilliers                              | CC0-1.0 |
| `harmonic/steel_plate` | [ambientCG: MetalPlates004](https://ambientcg.com/view?id=MetalPlates004) | ambientCG | CC0-1.0 |
| `harmonic/steel_rust`                              | [Poly Haven: rusty_metal_05](https://polyhaven.com/a/rusty_metal_05)                           | Amal Kumar                                                  | CC0-1.0 |
| `harmonic/paint_white_1971` | [ambientCG: Metal062A](https://ambientcg.com/view?id=Metal062A) (painted steel sheet, panel seams added by recipe) | ambientCG | CC0-1.0 |
| `harmonic/paint_white_2030` | (composite) Metal062A over Poly Haven rusty_metal_05, peeling mask from [ambientCG: PaintedMetal010](https://ambientcg.com/view?id=PaintedMetal010) | ambientCG; Amal Kumar | CC0-1.0 |
| `harmonic/ice` | (composite) [ambientCG: Ice004](https://ambientcg.com/view?id=Ice004) cracks over [ambientCG: Snow006](https://ambientcg.com/view?id=Snow006) frost | ambientCG | CC0-1.0 |
| `harmonic/snow` | [ambientCG: Snow006](https://ambientcg.com/view?id=Snow006) | ambientCG | CC0-1.0 |
| `harmonic/grating`                                 | [ambientCG: MetalWalkway014](https://ambientcg.com/view?id=MetalWalkway014)                    | ambientCG                                                   | CC0-1.0 |
| `harmonic/wood_deck`                               | [Poly Haven: wood_floor_deck](https://polyhaven.com/a/wood_floor_deck)                         | Dimitrios Savva                                             | CC0-1.0 |
| `harmonic/hazard_stripe` | (composite) [ambientCG: PaintedMetal016](https://ambientcg.com/view?id=PaintedMetal016) worn through to Poly Haven rusty_metal_05 (mask: PaintedMetal010) | ambientCG; Amal Kumar | CC0-1.0 |
| `harmonic/enamel_green_1971`                      | [Poly Haven: green_metal_rust](https://polyhaven.com/a/green_metal_rust)                       | Rob Tuytel                                                  | CC0-1.0 |
| `harmonic/enamel_green_2030` (composite)          | green_metal_rust over rusty_metal_05, peeling mask from ambientCG PaintedMetal010              | as above                                                    | CC0-1.0 |
| `harmonic/linoleum_1971`                          | [Poly Haven: linoleum_brown](https://polyhaven.com/a/linoleum_brown)                           | Rob Tuytel                                                  | CC0-1.0 |
| `harmonic/linoleum_2030` (composite)              | linoleum_brown worn through to concrete_floor_worn_001, mask from ambientCG PaintedMetal010    | as above                                                    | CC0-1.0 |

`harmonic/glass`, `lamp_warm`/`lamp_cold` (unlit), `nodraw` and `sky` stay procedural. The colour grade, AO multiply, blend and size of
every material is its recipe in `sources.json`; the converted files are derivative works of the CC0
sources and are themselves offered under the same terms.
