# Harmonic — architecture

How Harmonic sits on the engine. Facts about the engine below were checked against
the code on 2026-10-31 (file:line references are to that base; re-check if they drift).

## 1. Pipeline

```
lib/harmonic-game/levels/h1_whiteout.ts   (LevelSource: brushes, entities, materials — TypeScript)
        │  compileLevel()                  lib/harmonic-game/compiler/
        ▼
in-memory BspFile + MapManifest-shaped material table + procedural textures
        │
        ├─► SpWorld.create({ game: 'hl2', bsp, assets: harmonicAssets })   (simulation, unchanged)
        │       └─ MapCollision(bsp)                                       (traces, unchanged)
        ├─► WorldRenderer({ bsp, manifest, textures: proceduralCache })    (drawing, unchanged)
        └─► EntityRenderer({ models: proceduralModelLibrary })             (entities, unchanged)
                 ▲
lib/harmonic-game/client/harmonic-client.ts   (loadLevel = sp-client.ts's, minus the HTTP package)
components/harmonic-game/HarmonicPlayPage.tsx → components/tf2-game/GameCanvas.tsx
app/routes/harmonic.tsx
```

## 2. Module map (`lib/harmonic-game/`)

| Path         | What                                                                                                                                 | WP          |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------ | ----------- |
| `CLAUDE.md`  | Agent guide for this directory: points at this plan, the conventions below.                                                          | H0.1        |
| `index.ts`   | Public entry: `HARMONIC_LEVELS`, `compileLevel`, `createHarmonicClient` (re-exports).                                                | H0.1        |
| `levels/`    | One `LevelSource` per chapter + `dev_box.ts`; `index.ts` lists them in order with chapter keys.                                      | H0.4, H4.\* |
| `compiler/`  | `types.ts` (LevelSource DSL), `brush.ts` (planes → convex polygons), `bsp-build.ts` (BspFile), `kd.ts`.                              | H0.2        |
| `assets/`    | `textures.ts` (procedural canvas textures), `materials.ts`, `models/` (procedural three.js models), `harmonic-assets.ts` (SpAssets). | H0.3, H2.4  |
| `sim/`       | Harmonic-only entities and services: weapons, damage, cold, phase layers, enemies, the Tuner.                                        | H1._, H2._  |
| `narrative/` | Dialogue/subtitle runner, radio, chapter flags (Sana helped, Voss spared), endings.                                                  | H3.\*       |
| `audio/`     | WebAudio synthesis: SFX bank, ambient beds, the music layers.                                                                        | H3.3        |
| `client/`    | `harmonic-client.ts`, view model renderer, HUD state adapter, save slots.                                                            | H0.4, H1.4  |

React lives in `components/harmonic-game/`; strings in `locales/en/harmonic.json`.

## 3. The level compiler (H0.2)

### 3.1 Source DSL (`compiler/types.ts`)

```ts
type Vec3 = { x: number; y: number; z: number };        // Source units (inches), Z up
interface Face { material: string; uScale?: number; vScale?: number; uShift?: number; vShift?: number; rotation?: number }
interface BrushSource {
  /** Either an AABB or ≥4 half-space planes (normal·p ≤ dist) for a convex solid. */
  box?: { min: Vec3; max: Vec3 };
  planes?: { normal: Vec3; dist: number }[];
  material: string;                     // default face material
  faces?: Partial<Record<'top'|'bottom'|'north'|'south'|'east'|'west', Face>>; // box overrides
  contents?: 'solid' | 'playerclip' | 'water' | 'window' | 'ladder'; // → CONTENTS_*
  layer?: 'both' | 'past' | 'present';  // phase layers (H2.1); 'both' default
}
interface EntitySource { classname: string; origin?: Vec3; angles?: Vec3; keys?: Record<string, string>;
  /** Brushes owned by this entity (func_door, func_brush, trigger_*): compiled to models[n], key model="*n". */
  brushes?: BrushSource[]; outputs?: string[] /* Source I/O "OnTrigger target,Input,param,delay,times" */ }
interface LevelSource { id: string; title: string; sky?: string; fog?: {...}; world: BrushSource[]; entities: EntitySource[] }
```

Helpers in `compiler/shapes.ts`: `box`, `room` (hollow box with wall thickness and door
gaps), `stairs`, `ramp`, `cylinderish` (n-sided prism), `wedge`. Levels compose these.

### 3.2 What the compiler emits (from the engine recon)

- **Collision** (`MapCollision` constructor, `map-collision.ts:266-412` reads only these):
  `planes`, `nodes`, `leafs` (`firstLeafBrush`/`numLeafBrushes`), `leafBrushes`, `brushes`
  (`firstSide`, `numSides`, `contents`), `brushSides` (`planeNum`, `texInfo`, `bevel`),
  `texInfo[].flags` + `texData[].name`, `models[]` (`headNode`, mins/maxs), `entities`,
  `dispInfos: []`. Add the six axial **bevel** planes to every brush (Source's
  `AddBrushBevels`) so box traces are exact at edges.
- **Tree:** a kd-tree over brush AABBs (leaf ≤ 8 brushes, brush listed in every leaf it
  overlaps — traces dedupe via `brushCheck`). Children encode leaves as `-(leaf+1)`;
  `headNode = -1` is a valid single-leaf world for tiny levels and tests. Each brush
  entity's model gets its own subtree (`placeBrushEntities`, `map-collision.ts:416-428`).
- **Render faces** (`world-geometry.ts:265-510`): for every brush side that is not
  `nodraw`, clip the plane against the brush's other planes into a polygon; emit
  `vertexes`, `edges`, `surfEdges`, `faces` (`planeNum`, `side`, `firstEdge`, `numEdges`,
  `texInfo`, `lightOfs = -1`), `texInfo` (`textureVecs` from the face's u/v axes and
  scale), `texData` (`name`, `reflectivity`, `width`, `height`), `models[n].firstFace/
numFaces`, `leafFaces` + `leafs.firstLeafFace/numLeafFaces`, `leafs.cluster = 0`,
  `leafs.area = 0`. Hidden faces are removed (H5.2, §3.3); without a `vis` block the compiler keeps
  `visibility: null`, `cluster 0`.
- **Empty**: `lighting`, `lightingHdr` (empty `Uint8Array`: fullbright via the white-luxel
  path, `lightmap.ts:205,233-281`), `visibility: null` (all visible), `overlays`,
  `staticProps: null`, `cubemaps`, `gameLumps`, `pakfile`.
- **Entities**: `BspEntity[]` built like `formats/keyvalues.ts` builds them
  (`brushModelIndex` from `model "*N"`), plus `entityText` serialised for anything that
  reads the raw lump. Always emit `worldspawn` first.

`compileLevel(src, opts?: { materials?: MaterialLookup }) → { bsp: BspFile; manifest: MapManifest;
materials: Map<string, MaterialInfo>; stats: { brushes, faces, leaves, ms } }` (H0.2 as built; there is no
`ProceduralTextureSet` — textures come from the H0.3 lookup via `MaterialInfo.texture`).
Determinism: same source → byte-identical arrays (tests compare hashes; `stats.ms` excluded).

### 3.3 Face culling and PVS-lite (H5.2, `compiler/cull.ts`, `compiler/vis.ts`)

**Hidden-face removal.** A world brush side buried against or inside another _opaque_ brush (solid contents,
no translucent/sky side) is never drawn: floor tops under walls, wall ends inside walls, a pillar's bottom on the
floor. Polygon minus brush, per candidate side; `CompileOptions.cull`: `off` (keep all), `covered` (drop fully
hidden sides), `trim` (**default**: also replace a partly hidden side by its single visible piece), `split`
(up to 4 pieces; more faces, less area). Window, water, playerclip, ladder, trigger and all brush-entity /
phase-layer brushes keep their faces and never hide anything; coplanar same-facing duplicates both stay.
Only render faces change: planes, nodes, leaves' brush lists and brushes are byte-identical (tested).
`stats.facesBefore` / `stats.faces` report the effect (h1_whiteout 886 -> 681). The lightmap bake runs on the
surviving faces only.

**PVS-lite.** `LevelSource.vis?: VisSource | 'all'`:
`{ zones: {name,min,max}[]; portals: {a,b,min,max}[]; hops?: number; outside?: string }`.
Zones are axis-aligned boxes (rooms, an outdoor lane segment); a portal is the opening between two zones and must
touch both boxes. The compiler cuts kd leaves at every zone plane (collision unchanged, more leaves), gives each
leaf the cluster of its zone set (first declared containing zone wins, so list rooms before big outdoor zones;
space in no zone is the implicit zone `outside`), and writes the visibility lump (PVS = PAS rows, Source RLE):
a cluster sees its own zones plus every zone within `hops` portals (default 2). That is conservative except for
long sightlines through more than `hops` portals; raise `hops` or add a portal. Absent or `'all'` keeps
`visibility: null`, every `cluster` 0 (the debug fallback). `leafs.area` stays 0: the renderer treats the
`sky_camera` leaf's area as skybox geometry, so per-room areas would be wrong. Brush-entity model leaves keep
cluster 0 (the renderer only reads the world model's clusters). `stats.clusters` reports the count.

Corrections found while building it (all implemented in `compiler/`):

- **Planes** are created in pairs (`i^1` = negated; axial pairs list the +axis plane first). Node planes are
  +axis planes; brush sides and faces use the side's outward plane (`face.side = 0`).
- **Bevels:** axial bevel planes are added only where a side does not already supply that axis (so an AABB gets
  none), plus Source's edge bevels for non-axial edges; bevel sides come after the real sides and carry the
  brush's first texinfo.
- **Faces** are emitted for every non-bevel side except `nodraw`/`sky` materials, `playerclip`/`ladder`
  contents and `trigger_*` entities; they are wound clockwise about the outward normal (the renderer reverses
  to three.js). `styles` is `[255,255,255,255]`, `dispInfo -1`. Faces of one model are contiguous (world first).
- **kd-tree:** a brush straddles a split only if it strictly crosses it (touching goes to one side); `Uint16`
  fields (`planeNum`, `leafBrushes`, `firstLeafBrush`, leaf-face lists, vertexes/edges) cap a level at 65,535 of
  each — `compileLevel` throws a "level too large" error beyond that. Water/slime brushes force cell splits on
  their bounds so `leafs.contents` (read by the renderer for underwater fog) is exact; other leaf contents are
  the OR of brushes that fully contain the cell. The world always has a real node 0 (`headNode 0`).
- **Manifest:** `textures` is keyed by `MaterialInfo.texture.id`; `materials[name].base` is that id; `bsp` is
  `maps/<64-hex digest>.bsp` (non-cryptographic digest of the geometry); `sky` is `null` unless `src.sky`.
- **Entities:** `fog` becomes an `env_fog_controller` (color 0–255); brush entities get `model "*N"` in order;
  `origin` on a brush entity offsets the whole model (brushes are authored in world coordinates).
- **DSL additions:** `PlaneSource.face` (per-plane material), `FogSource`, helpers `waterBox`, `wedge`, `ramp`,
  `prism`/`cylinderish`; `uShift`/`vShift` are in texels, `uScale`/`vScale` multiply `unitsPerRepeat`.

## 4. Assets (H0.3, H2.4)

- **Textures:** `assets/textures.ts` draws each material's texture on an `OffscreenCanvas`
  (noise, rust, paint, ice, snow, steel plate, rivets, grating, signage glyphs) from a
  seeded generator; `toBlob('image/webp')` → `blob:` URL. A `TextureCache` whose `url()`
  maps the manifest's `tex/<40hex>.webp` names to those blob URLs (`texture-cache.ts:135-160`
  fetches then `createImageBitmap`) is handed to `WorldRenderer`. The 40-hex id is the
  SHA-1 of the generator recipe JSON, so a recipe change is a new texture.
- **Materials:** `manifest.materials[normalizeMaterialName(name)] = { shader, color, base }`
  (`map-manifest.ts:35-83`). A material with only `color` draws flat, which is the
  phase-0 fallback while canvases generate.
- **Models:** procedural three.js `Object3D` builders in `assets/models/` (characters as
  jointed capsules with a named bone hierarchy, weapons, props). They reach
  `EntityRenderer` through a `ModelLibrary` constructed with an in-memory `index` and a
  stub `loader.loadAsync()` returning `{ scene, animations, parser: { getDependencies } }`
  (`model-asset.ts:303-362`). Animations are `AnimationClip`s built in code.
  As built (H2.4): `assets/models/info.ts` is the pure half (`MODEL_SPECS`, `HARMONIC_MODEL_INFO`,
  `harmonicModelInfo(path)` — what `SpAssets.model()` serves; no three); `catalog.ts` is
  `HARMONIC_MODELS` (path → builder + info); `library.ts` is `createHarmonicModelLibrary()`, injected
  through the optional `SpContent.createModels(core)` seam. Models are authored in Source units on the
  renderer's three axes (+X left, +Y up, +Z forward), scaled to metres, with `source.clipFrame` set so the
  model frame is the identity. Paths `models/harmonic/<name>.mdl`: characters `meridian_trooper`
  `meridian_shield` `unstrung_drifter` `ines` `lind_old` (clips `idle walk run aim fire reload die hurt`,
  activities `ACT_IDLE ACT_WALK ACT_RUN ACT_IDLE_ANGRY ACT_RANGE_ATTACK1 ACT_RELOAD ACT_DIESIMPLE
ACT_FLINCH_CHEST`; attachments `muzzle` (armed), `eyes`); world guns `w_prybar w_pulse_pistol
w_coil_rifle w_tuner`; view models `v_<same>` (clips `draw idle fire reload`, activities `ACT_VM_*`);
  props `crate locker heater antenna_mast lamp_post oil_drum laser_segment`. Compiled levels carry a flat per-leaf ambient
  cube (`bsp-build.ts`) so models are lit when a level is not baked (H5.1 replaces it with real leaf ambient cubes
  from `compiler/light/` when the level has lights); without it they draw black.
  Check with `scripts/harmonic/model-gallery.ts` (contact sheets) and `models-smoke.ts` (in-game, via
  the bare `models-harness/`).
- **SpAssets:** `harmonic-assets.ts` implements `SpAssets` (`lib/sp-game/assets.ts:67`):
  `model()` returns code-authored `SpModelInfo` (box hulls, sequences by name), `material()`
  maps material names to surface props (`metal`, `ice`, `snow`, `wood`, `glass`).

## 5. Simulation additions (H1, H2)

All in `lib/harmonic-game/sim/`, registered with `registerSp(ctor, classname)`
(`lib/sp-game/entities/base.ts:27`). The engine's existing entities do the scripting:
`trigger_*`, `func_door*`, `func_brush`, `logic_relay/auto/timer/case/branch`,
`math_counter`, `point_template`, `env_fade/shake`, `game_text`, `ambient_generic` —
all available today and driven by `outputs` in the level source.

- **Combat (H1.1–H1.3):** `HarmonicCombat` service attached to the world: hitscan via
  `world.mapCollision.traceLine` + entity hit tests, `DamageInfo` from
  `tf2-game/sim/damage`, `SpPlayer.takeDamage` for the player. Weapons are `harmonic_weapon_*`
  entities the player picks up; inventory + switching read `cmd.weaponSelect` (present on
  the command, unused by SP today).
- **Cold (H1.2):** player exposure meter; drains outdoors (`trigger_harmonic_exposure`
  volumes mark shelter/outdoor), refills in shelters and near heaters; at zero it ticks
  health.
- **Phase layers (H2.1):** every entity and brush entity has a `layer`; the world has a
  `currentLayer` for the player. Brushes of the other layer are `func_brush` models
  toggled non-solid and drawn as a translucent ghost when the player "listens". Shifting
  a tagged object flips its layer. Enemies out of layer ignore damage. As built: the compiler
  (`compiler/layers.ts`) moves layered world brushes into ONE auto `func_brush` per layer
  (`harmonic_layer_past` / `_present`; per-room models wait for H5.2 culling), copies an entity's
  brush layer onto the entity, writes a `layer` key (absent = `both`) and adds a
  `harmonic_phase_controller` (`harmonic_phase`) whose spawn attaches `PhaseService`
  (`sim/phase.ts`, `getPhase(world)`); no tick hook. `client/phase-view.ts` drives
  `WorldRenderer.setModelVisibility` from the service's events via `SpContent.onLevelReady`.
- **AI (H2.2–H2.3):** a small state-machine brain per enemy (`idle → alert → engage →
search`), line-of-sight with traceLine, movement with the engine's `SpPlayer`-style
  ground movement or straight-line steering on authored `path_corner` / `info_node`
  graphs (A\* over `info_node` links; `lib/sp-game/ai/actor.ts` is the base).
- **Hooks into SpWorld:** if a needed hook does not exist, add an **optional, additive**
  hook to `SpWorld` (e.g. `onTick?: (w) => void` in `SpWorldInit`) in the WP that needs it,
  documented in `docs/tf2-game.md`, with a test proving HL2/Portal behaviour is unchanged.

## 6. Narrative (H3)

- `narrative/types.ts` + `scripts/ch<N>.ts`: chapter scripts as data — `{ id, lines: [{ speaker, key,
defaultValue, durationMs?, channel? }], then?: string[] (output names), once? }`, started by a
  `harmonic_dialogue` point entity's `Start` input so levels drive them with plain I/O (no
  `trigger` field: the level's I/O is the trigger). Runner, radio and hints: work-packages H3.1.
- Subtitles render in the HUD. Every line is `t('harmonic:ch4.workshop.03', { defaultValue })`;
  keys are stable forever (changing a shipped English line = new key, repo `CLAUDE.md` §5a).
- Chapter flags (`sanaHelped`, `vossSpared`, `ending`) live in the save; endings read them.

## 7. Client and UI (H0.4, H1.4, H6)

- `client/harmonic-client.ts` does **not** copy `sp-client.ts`: H0.4 added an optional
  `content: SpContent` seam to `createSpClient` (levels, `SpAssets`, texture cache, level list and
  `features` switches for the sound channel, suit HUD and saves; defaults keep HL2/Portal
  identical — `docs/tf2-game.md`, "Injected content"). Harmonic's content compiles the level with
  `compileLevel`, serves the procedural `TextureCache` and `createHarmonicAssets()`, and
  turns every channel feature off. Later WPs add their Harmonic HUD state and `ModelLibrary`
  through the same seam (extend `SpContent`, additively). It mounts through
  `components/tf2-game/GameCanvas.tsx` with `game="hl2"` and `remoteAssets={false}` (the pause menu
  and Options then fetch no HL2 menu channel).
- **Audio (H3.3):** `SpContent.createAudio?(ctx)` injects an `SpAudioBackend` (the sp-client forwards
  every `SpEvent`, the listener pose and the volume settings). `lib/harmonic-game/audio/` is the
  implementation: `recipes.ts` (the sound bank as pure seeded data) → `dsp.ts` (a deterministic PCM
  renderer — chosen over per-sound `OfflineAudioContext` graphs because Web Audio's filters differ
  between engines and a graph cannot be unit-tested or exported to WAV under Node) → `synth.ts`
  (`AudioBuffer` cache; `renderOffline` pushes a buffer through a real `OfflineAudioContext` for the
  smoke) → `player.ts` (voices, engine distance curve + PannerNode, bed crossfade, generative music).
  `event-map.ts` maps the engine's sound names (the surface props' `stepleft`/`bulletimpact` already name
  bank sounds) onto the bank, with a soft default; `events.ts` is the typed `HarmonicSoundEvent` bus
  (`harmonicSounds.sfx(...)`, `{type:'area'}`, `{type:'music'}`) other WPs emit to. Dev hook:
  `window.__harmonicAudio.debug()`. Smoke: `scripts/harmonic/audio-smoke.ts`; WAV export:
  `scripts/harmonic/audio-export.ts`.
- `components/harmonic-game/HarmonicPlayPage.tsx`: title screen (Continue when a save exists,
  New game, asking before it replaces one); later Chapters, Credits. `AppShell` + `--app-*`
  tokens; one primary button per view.
- **HUD (H1.4).** `client/hud-state.ts` defines `HarmonicHudState` (health, cold, weapon, tuner,
  layer, hint, subtitles, dead — each optional slice is filled by its own WP, the file header says
  who) and the pure `readHudState(snap)`. `harmonicContent().hud` returns it each 20 Hz tick;
  `SpClient` publishes it as `HudState.ext` through the shared HUD store. `GameCanvas hudComponent`
  mounts `components/harmonic-game/HarmonicGameUi.tsx` instead of the HL2 `GameHud`: it draws
  `HarmonicHud` (cold whites on a scrim, amber only for "in phase"), owns the pause menu (Resume,
  Options, Quit to title) and Options (sensitivity, FOV, volume, invert Y, subtitles, subtitle
  size). Settings are the shared `GameSettings`; the subtitle size is `client/prefs.ts`
  (`harmonic:prefs`). To add a HUD field: extend `HarmonicHudState`, fill it in `readHudState`
  (or merge in `harmonicContent().hud`), draw it in `HarmonicHud`.
- Saves: `client/save.ts`, `harmonic:save` = `{ v: 1, level, flags, savedAt }`, written by
  `loadLevel` at every level start (flags of the run in progress are kept; New game clears the
  slot first). Narrative/flag WPs write flags with `writeHarmonicSave`.
- Browser check: `scripts/harmonic/hud-smoke.ts` (HUD health follows the pit, pause → Options →
  FOV → resume, Continue round-trip; screenshots, including the light app appearance).
- Touch (H5.3): `HarmonicGameUi` mounts the shared `TouchOverlay` (touch-first devices, or Options →
  Touch controls: Auto / On / Off) with Harmonic's own button set from `client/touch-layout.ts`
  (pure: `touchButtons(activeSlot, ownedSlots)`, `touchSlots`, `weaponControls`). `HarmonicHudState.loadout`
  (`{ slots, active }`, from `weapons.weaponContext()`) tells it which weapon is in hand. The meters move
  to the top under `[data-touch]` in `harmonic.css`; subtitles and the hint ride above the thumb cluster.

## 8. Tests

- Suite: `pnpm test:tf2` — `vitest.tf2.config.ts` gets `'lib/harmonic-game/**/*.test.ts'` (H0.1).
- Headless worlds: `SpWorld.create({ game: 'hl2', mapName, bsp, assets })` runs in Node
  (Rapier compat inlines its wasm); drive it with `Driver` from
  `lib/sp-game/sp-driver.test-support.ts`. Every level gets a smoke test: compiles,
  player spawns on ground, scripted path is walkable (`Driver.walkTo`), no stuck spots at
  spawns, every output target exists.
- The compiler gets exact tests: a box room's planes/brushes/sides; trace hits at known
  fractions; `pointContents`; brush entity models; determinism hash.
- Browser checks (not in CI): `scripts/harmonic/play-smoke.ts` (H0.4) — Playwright opens
  `/harmonic`, starts the dev level, screenshots.
  Run it against `vite dev` (port 7005): `pnpm exec tsx scripts/harmonic/play-smoke.ts <out-dir>`, with
  `CHROMIUM_PATH` pointing at a Chromium when Playwright's pinned build is not installed. It drives the
  game through `window.__rmhGame` (dev builds): `sv_cheats 1` + `setpos`/`setang` give the tour of the level,
  and it asserts the pit hurts and death respawns at the start. Pages render only with a database and auth
  env (`DATABASE_URL`, `BETTER_AUTH_SECRET`, `BETTER_AUTH_URL`, `.env.example.minimum`): a throwaway local
  Postgres is enough. `pnpm db:push` refuses to run for an agent (its `--accept-data-loss`), so load the
  schema with `prisma migrate diff --from-empty --to-schema prisma/schema.prisma --script | psql`.

## 9. Realism (Phase 7, decision D10)

Harmonic must look like a real Source-engine game. Two halves: **content** that looks real
(photographic materials, real skies, real props) and **renderer features** that make Source look like
Source. Engine facts checked 2026-11-29: the world shader is base texture × lightmap (+ self-illum);
bumped faces fall back to their flat lightmap (`render/lightmap.ts` `faceStyle0Offset`); no normal maps,
env reflections, detail textures, tone mapping or bloom in the world path; models already shade like
VertexLitGeneric (ambient cube + sun + 2 local lights, half-Lambert, Phong, rim — `entities/model-material.ts`);
fog, 2D/3D skybox (`render/sky.ts`), particles (`lib/tf2-loadout/particles/simulation.ts`) and an effects
module exist; texture caps 1024 desktop / 512 phone (`client/quality.ts`).

### 9.1 Content pipeline (H7.1)

```
lib/harmonic-game/assets/photo/sources.json   (committed: asset id, source URL, SHA-256, licence, recipe)
        │  scripts/harmonic/build-assets.ts       (Node: download → verify hash → sharp → WebP / normal maps /
        │                                          sky cube faces / decimated GLB)
        ▼
<storage>/harmonic-game/tex/<sha>.webp, sky/<sha>.webp, mdl/<sha>.glb, photo/index.json
        │  app/routes/api/harmonic-game/assets/$.ts   (thin route, like HL2's)
        ▼
client: fetch photo/index.json → material table overrides (base, normal, rough/spec, detail) → TextureCache
        over HTTP (same class HL2 uses); missing index → the procedural set (today's look), never an error
```

Sources are CC0 only (Poly Haven, ambientCG), pinned by URL + SHA-256 so a build is reproducible, and
credited in `lib/harmonic-game/assets/photo/CREDITS.md`. Nothing binary is committed. CI publishes with
the existing `scripts/tf2-assets/publish.ts`; locally the converter writes to `LOCAL_STORAGE_DIR` and the
DB-free harness serves it.

**As built (H7.1).** `lib/harmonic-game/assets/photo/` holds `sources.json` (12 CC0 sets, each file pinned by
URL + SHA-256; every material = a set + a recipe: tint/saturation/contrast/brightness, AO strength, normal
strength, `sizeMetres` → `unitsPerRepeat = metres × 39.37`, wrap offset, optional composite of an `under` set
through a mask measured on a third set), `schema.ts` (zod for sources and for the index), `convert.server.ts`
(Node: recipe → 1024 px WebP base = albedo × AO, 1024 px lossy (q90) OpenGL normal, 512 px roughness, each
named `tex/<sha1 of the file>.webp`) and `index.ts` (client-safe: `harmonicAssetUrl`, `photoMaterialLookup`).
`scripts/harmonic/build-assets.ts` downloads into `.cache/harmonic-assets/`, verifies hashes (failure is fatal),
writes `<out>/tex/*`, `<out>/photo/index.json`, `wanted.json`; `--only`, `--publish` (publish.ts, prefix
`harmonic-game/`), `--pin` (fill zeroed SHA-256s when adding a source). The route
`/api/harmonic-game/assets/$` is HL2's route with `AssetGame = GameId | 'harmonic'` (`photo` is a new asset
kind). `client/photo.ts` fetches `photo/index.json` once per page (`fetchGameJson`), validates it, and
`harmonicContent.loadLevel` compiles with the overlay lookup; `createProceduralTextureCache({ remote })`
serves the photo ids over HTTP and keeps generating every other id. No index → byte-for-byte today's
behaviour. The harness serves a local build with `HARMONIC_ASSETS_DIR=<out>`. `paint_white_2030` is
`Metal062A` (painted steel sheet, H7.1b) over `rusty_metal_05` through the rust mask of ambientCG `PaintedMetal010`.
H7.1b: normals are lossy WebP q90 (not near-lossless), recipes gained `seams` (panel grooves), whole set 3.9 MB.

### 9.2 Renderer features (H7.2, H7.5) — all opt-in, default off

| Feature                         | How                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Normal maps + bumped lightmaps  | **As built (H7.2).** The compiler sets `SURF_BUMPLIGHT` on faces of materials with `MaterialInfo.normal` (only when baking) and bakes Source's layout — flat + 3 basis lightmaps per face from the same traces (basis `g_localBumpBasis` in the face's texture space, `tf2-game/render/bump.ts`; cosines scaled by `BUMP_LIGHT_GAIN` and capped so a flat normal keeps the flat level). `WorldRenderer({ bumpLighting: true })` (via `SpContent.bumpLighting`) builds three extra atlas pages; materials whose manifest entry has `bump` sample the normal map (OpenGL convention, uploaded linear) and light with Σ wᵢ·lightmapᵢ, wᵢ = saturate(n·basisᵢ)² normalised. No tangent attribute: the basis is baked in texture space. HL2's bumped faces keep today's flat path. Procedural normal maps are derived from the generated pixels (`normalMapFromPixels`). |
| Tone mapping + bloom            | **As built (H7.2).** `SpContent.post(map)` → `PostFx` (`render/post.ts`): half-float scene target (MSAA per tier), threshold + mip-chain bloom (5 levels desktop, 4 laptop, none on phones), exposure × ACES (Narkowicz) × sRGB. Exposure per level through `LevelSource.grade`. Lightmaps need no format change: the LDR encoding already reaches ~4.6×.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Env cubemaps                    | `env_cubemap` points rendered once at level load (three.js `CubeCamera`) and applied to materials with an env mask (metal, ice, glass, wet floors).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Detail textures                 | Source `$detail`: a high-frequency tile blended at close range to hide repetition.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Particles, decals, blob shadows | Snow/blizzard volumes, breath, muzzle flash, impact dust/sparks, bullet decals per surface, and contact shadows under characters and props.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
