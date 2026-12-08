# Adaptive Intelligence: one site scheme, "the recording" (SR1 record)

The owner, 2026-12-07: "ensure each venture/service that we touched has a consistent design scheme overall but
distinct from the others". This replaces the premise of
[the page-identities spec](2026-12-07-adaptive-intelligence-page-identities-design.md), where every page had its own
palette and display face (fourteen families). That spec keeps each page's **concept, layout grammar and metaphor**; its
per-page palettes, faces and accents are superseded by this file.

Adaptive Intelligence is a laboratory that records neurons. Every page is either a sheet of instrument chart paper with
a printed grid, or the screen of the instrument that draws on it, written in the same two pens.

## 1. Programme v2 row for this site

| Site | Ground (G1; others) | Accent | Display | Text | Mono | Material | Mark / ornament | Image recipe | Motion signature |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Adaptive Intelligence | chart paper `#dbe9de` with printed grid (green); scope screen `#08100c` | verdigris `#0b5e50` / phosphor `#7be3b0`; second pen indigo `#3b3a98` / periwinkle `#b3b4ff` | Fraunces (axes per page) | Literata | DM Mono | chart paper grid and scope screen | spike rule, scale ticks | verdigris-black print in a scale-tick frame, no mat, DM Mono labels | "the spike fires": a pulse runs along a rule already drawn |

Decisions that bind this site (programme v2, section 2):

- **Paper `#dbe9de`**, greener than before, 7.0 CIEDE2000 from Elections' newsprint (it was 4.5). Neither site may add the other's grid or green.
- **Second pen indigo**, not magenta (magenta was 6.9 from Fashion's rose). Periwinkle only on the screen, always with a word or a dash pattern.
- **Face**: Fraunces, Literata and DM Mono only. Datacenter owns IBM Plex Mono (dropped here, vendor folder kept). Fashion drops DM Mono, so the two no longer share a mono.
- **Image recipe**: greyscale levelled to two colours, verdigris-black `#0d2e27` to sheet `#f5f7f3`, no mat, scale ticks on two edges, a DM Mono "FIG. n" label above and one DM Mono source line below. Research keeps "greyscale duotone in a vellum mat with an italic caption"; Ladder uses an oxford-blue spot print. The one exception here is the Atkins cyanotype, at its own colour in the same frame.
- **Motion**: the spike rule is drawn at rest (it is in the server HTML) and one action potential runs along it once per navigation, 560ms. Research's rule draws in; Ladder's rung lights. The old route wipe is deleted.
- **Cross-site guard**: no gilt, cream, oxblood, amber, orange, salmon, rose, violet or lapis anywhere on the site.

## 2. The scheme

### Grounds and inks (every text pair, WCAG 2.x)

| Token | Hex | Role |
| --- | --- | --- |
| `--ai-paper` | `#dbe9de` | G1, chart paper, carries the grid |
| `--ai-sheet` | `#f5f7f3` | G2, a plain sheet laid on the paper, always with a 1px rule at its edge |
| `--ai-screen` | `#08100c` | G3, the scope screen: bar, Index, footer, dark pages |
| `--ai-screen-2` | `#122019` | raised panel on screen only |

| Ink | on paper | on sheet | Use |
| --- | --- | --- | --- |
| ink `#0f1a15` | 14.18 | 16.52 | text, axes, the main trace in print |
| ink-2 `#3a4a42` | 7.47 | 8.70 | secondary text |
| meta `#4c5e56` | 5.50 | 6.40 | labels, ticks (floor for light text) |
| verdigris `#0b5e50` | 6.12 | 7.13 | pen 1, links, the button |
| indigo `#3b3a98` | 7.45 | 8.68 | pen 2, "differs / altered / selected", never an action |
| control edge `#6c8076` | 3.35 | 3.91 | borders (3:1), never text |

On screen: text `#e4efe7` 16.33, muted `#9fb5a8` 8.85, phosphor `#7be3b0` 12.35, periwinkle `#b3b4ff` 9.99, control edge
`#56786a` 3.94. On the darkest pixel the grid can make (`#c2d8cd`): ink 11.87, ink-2 6.25, meta 4.60, verdigris 5.13,
indigo 6.24. `components/rmhtech/__tests__/palette.test.ts` computes these.

### Type

Fraunces (opsz and wght axes, varied per page: odometer 900, datasheet 650 opsz 72, listing none, ledger 400 italic,
models 800 caps) for the wordmark, titles and section heads; Literata 17/1.6 for reading text; DM Mono 400/500 for
labels (12px, caps, +0.08em), readouts, part numbers and listings. Arabic keeps IBM Plex Sans Arabic as script coverage.

### Chrome (identical on every page)

56px screen bar, the mark and the italic Fraunces wordmark, ten numbered DM Mono items, an Index button, and a 3px
phosphor rule under it. The Index lists the fourteen pages in Fraunces 600 with a glyph of their ground (a grid square
for paper, a filled square for the screen) and their figure type in DM Mono. The footer is the screen. 404 and error:
the resting trace in phosphor.

### Material and ornament

Paper carries a CSS grid, painted once (minor 8px at 4%, major 40px at 8% verdigris), off in print, for
`prefers-contrast: more` and under forced colours. Sheets have a 1px meta rule and one shadow. Screens are flat; graticules live inside
figures. No glass, glow, gradients or grain. Ornament: the mark in the chrome, the spike rule under every title, scale
ticks. Banned: gilt, filigree, gears, cartouches, drop caps.

### What a page may vary

Layout grammar, its metaphor, its figure types, its ground (paper, sheet or screen, with at most one band of another),
the Fraunces axes of its title. Not: grounds, inks, faces, chrome, the head recipe, the button, the focus ring, the
picture recipe. A model, study or problem is told apart by its number and name, not a colour.

## 3. References (SR1): what each gave, what was left

- **Esterline Angus and Rustrak strip-chart recorders** (period instrument catalogues; paper charts with printed grids and two pens). Taken: the idea of a printed grid as the texture, two pens in two inks, the margin annotation. Left: the red grid and the grey housing of the old emulator page.
- **Tektronix analogue oscilloscope screens** (the phosphor graticule). Taken: the screen as a flat ground with a graticule only inside the figure, one phosphor colour. Left: glow, which the scheme bans.
- **Awwwards: D2C Life Science** (Site of the Day, 2026-02-22; palette `#E6F7ED` / `#879186`, `get_site_details`). Taken: the proof that a pale green ground with a grey-green ink reads as a considered scientific brand, not a startup template. Left: the 3D cube, the pill morph, anything animated at rest.
- **Awwwards: Shelter Dog Wait Times** (data-led scrolling piece found with `search_sites` tags Data Visualization). Taken: figures as the content, one real number per scroll step. Left: its illustration style.
- **Scientific plate printing** (Atkins' cyanotypes, Cajal's drawings). Taken: a picture is a plate with a figure number, a scale and a source line. Left: mats, captions in italic.

## 4. Chunk plan and ledger

Chunk 1 (this commit): `shell.css` (tokens, grounds, grid, head recipe, spike rule, ticks, framed figure, buttons, bar,
Index, footer), `Shell.tsx`, `Layout.tsx`, `registry.ts` (no `accent` or `face`; `ground` is `paper | sheet | screen`
and `figure` names the instrument), `SpikeRule.tsx` (rule and `PlateFigure`), the 404, and the pages Index, Models,
Model (x5), Simulations, Simulation (x5), Emulator, Ledger and Compute. DM Mono joins `app/fonts/fraunces.css`; IBM
Plex Mono leaves the sheet (its vendor folder stays for Datacenter). Eight route font sheets and eight vendored
families (Piazzolla, Teko, Funnel Display, Overpass Mono, Sorts Mill Goudy, PT Mono, Radley, Syncopate) are deleted
after `git grep` found no other importer. `cajal-purkinje.webp` is re-made through the `ai-print` recipe
(`public/images/adaptive-intelligence/images.recipes.json`). The Atkins plate is re-taken at its own colour (crop,
resize and levels only), the stated exception.

Chunk 2: Method, Neuromorphic, Ethics, Open problems, Careers, Contact and the remaining six font entries and families.
