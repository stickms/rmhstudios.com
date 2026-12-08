/**
 * Generate `app/fonts/*.css` — the self-hosted `@font-face` rules for every
 * display family the site uses, with `font-display: optional`.
 *
 *   pnpm fonts:generate   # write
 *   pnpm fonts:check      # fail if stale (the commit gate runs this)
 *
 * ## Why these are not Fontsource's own stylesheets
 *
 * Fontsource ships `@font-face` rules pinned to `font-display: swap`, and
 * `font-display` is a DESCRIPTOR — nothing outside the rule can change it. `swap`
 * is right for Geist, which is the body text and has a metric-matched fallback
 * (`globals.css` §OPT-17). It is wrong for a DISPLAY face: the heading paints in
 * Georgia, the face lands, and the heading changes shape and width in front of
 * the reader. That was every decorative family on the site, loaded from Google
 * Fonts after first paint by design, so the swap was guaranteed rather than
 * merely possible (docs/archive/2026/fouc-audit-2026-10-06.md §10).
 *
 * `optional` is the one value that cannot swap: the browser gives the face a
 * ~100ms window, and if it misses, the fallback stays for the rest of that page
 * view while the file finishes into the cache for the next one. Paired with a
 * `<link rel=preload>` on the routes whose first screen is set in the face, it
 * lands inside that window on any ordinary connection.
 *
 * So this reads Fontsource's CSS, keeps its subsetting (`unicode-range`, so a
 * Latin-script visitor never downloads Cyrillic), and rewrites three things:
 * `font-display`, the family name (Fontsource calls variable faces
 * "X Variable"; the site's stylesheets ask for "X"), and the file URLs, which
 * become relative paths into `node_modules` so Vite fingerprints and serves
 * them same-origin. Only `woff2` is kept — every browser the site supports reads
 * it, and the `woff` fallback is dead weight in every rule.
 */
/* eslint-disable no-console -- CLI generator: stdout reports what it wrote */
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
/** Where the Fontsource files live in the repo. Nothing reads `node_modules`: see `--vendor` below. */
const VENDOR = 'app/fonts/vendor';
import { FONT_CATALOGUE } from '../lib/appearance/fonts';
import { CHOICE_SOURCES } from './font-choice-sources';

interface Source {
  /** The Fontsource package. */
  pkg: string;
  /** Stylesheets inside it, e.g. `wght.css`, `400.css`, `wght-italic.css`. */
  css: string[];
  /** The `font-family` the site's CSS asks for. */
  family: string;
  /** `font-display`; default `optional` (see the header). The reader's text faces use `swap`. */
  display?: 'optional' | 'swap';
  /** Keep only Fontsource's plain `latin` subset (U+0000-00FF and punctuation): a route-scoped display face. */
  latinOnly?: boolean;
  /** Fontsource weight → the `font-weight` descriptor to write instead (scripts/font-choice-sources.ts). */
  weights?: Record<string, string>;
  /**
   * Fontsource file-name fragments to leave out, for subsets so small (under Vite's 4 kB inline limit) that the SSR
   * build inlines them as data URIs while the client build links them: the two builds then hash the sheet differently
   * and the page's `<link>` points at a file that does not exist. A face with no such subset needs nothing here.
   */
  omit?: string[];
}

interface Group {
  /** Output file, relative to the repo root. */
  out: string;
  /** Who loads it — written into the header so the file explains itself. */
  usedBy: string;
  sources: Source[];
  /**
   * A metric-matched local stand-in for a `swap` face, appended after the faces: the family's CSS lists it second,
   * so a late swap changes the letterforms and nothing else. Numbers from scripts/gen-font-metrics.ts against Arial.
   */
  fallback?: { family: string; local: string[]; sizeAdjust: string; ascent: string; descent: string; lineGap: string };
}

const GROUPS: Group[] = [
  {
    out: 'app/fonts/dream-rift.css',
    usedBy: 'app/routes/dream-rift.tsx (Cinzel caps + Playfair body: the game’s Touhou-style lettering, also drawn on its canvas HUD)',
    sources: [
      { pkg: '@fontsource-variable/cinzel', css: ['wght.css'], family: 'Cinzel' },
      {
        pkg: '@fontsource-variable/playfair-display',
        css: ['wght.css', 'wght-italic.css'],
        family: 'Playfair Display',
      },
    ],
  },
  {
    out: 'app/fonts/press-start-2p.css',
    usedBy: 'app/routes/kowloon-knockout.tsx',
    sources: [{ pkg: '@fontsource/press-start-2p', css: ['400.css'], family: 'Press Start 2P' }],
  },
  {
    out: 'app/fonts/eb-garamond.css',
    usedBy: 'app/routes/versecraft.tsx (EB Garamond, Cinzel and Playfair Display for its lettering, plus the Patrick Hand handwriting face only versecraft uses)',
    sources: [
      { pkg: '@fontsource-variable/eb-garamond', css: ['wght.css'], family: 'EB Garamond' },
      { pkg: '@fontsource-variable/cinzel', css: ['wght.css'], family: 'Cinzel' },
      {
        pkg: '@fontsource-variable/playfair-display',
        css: ['wght.css'],
        family: 'Playfair Display',
      },
      { pkg: '@fontsource/patrick-hand', css: ['400.css'], family: 'Patrick Hand' },
    ],
  },
  {
    out: 'app/fonts/spectral.css',
    usedBy: 'app/routes/rmh-capital.tsx',
    sources: [
      {
        pkg: '@fontsource/spectral',
        css: ['300.css', '400.css', '500.css', '600.css', '400-italic.css', '500-italic.css'],
        family: 'Spectral',
      },
    ],
  },
  {
    out: 'app/fonts/covid.css',
    usedBy: 'app/routes/covid.tsx (Playfair Display, upright and italic, plus Great Vibes)',
    sources: [
      {
        pkg: '@fontsource-variable/playfair-display',
        css: ['wght.css', 'wght-italic.css'],
        family: 'Playfair Display',
      },
      { pkg: '@fontsource/great-vibes', css: ['400.css'], family: 'Great Vibes' },
    ],
  },
  {
    out: 'app/fonts/fraunces.css',
    usedBy: 'app/routes/adaptive-intelligence.tsx',
    sources: [
      {
        pkg: '@fontsource-variable/fraunces',
        css: ['opsz.css', 'opsz-italic.css'],
        family: 'Fraunces',
      },
      { pkg: '@fontsource/ibm-plex-mono', css: ['400.css'], family: 'IBM Plex Mono' },
    ],
  },
  {
    out: 'app/fonts/ai-index.css',
    usedBy:
      'app/routes/adaptive-intelligence/index.tsx (Piazzolla, the odometer and headlines; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/piazzolla', css: ['wght.css', 'wght-italic.css'], family: 'Piazzolla' }],
  },
  {
    out: 'app/fonts/ai-models.css',
    usedBy:
      'app/routes/adaptive-intelligence/models/index.tsx (Teko, the rack channel names; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/teko', css: ['wght.css'], family: 'Teko' }],
  },
  {
    out: 'app/fonts/ai-model.css',
    usedBy:
      'app/routes/adaptive-intelligence/models/$model.tsx (Funnel Display, the datasheet part numbers and headings; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/funnel-display', css: ['wght.css'], family: 'Funnel Display' }],
  },
  {
    out: 'app/fonts/ai-simulations.css',
    usedBy:
      'app/routes/adaptive-intelligence/simulations/index.tsx (Sorts Mill Goudy, roman and italic: the plate title and study names; the Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource/sorts-mill-goudy', css: ['400.css', '400-italic.css'], family: 'Sorts Mill Goudy', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/ai-simulation.css',
    usedBy:
      'app/routes/adaptive-intelligence/simulations/$simulation.tsx (PT Mono, the line-printer listing; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/pt-mono', css: ['400.css'], family: 'PT Mono', latinOnly: true }],
  },
  {
    out: 'app/fonts/ai-emulator.css',
    usedBy:
      'app/routes/adaptive-intelligence/emulator.tsx (Overpass Mono, the chart recorder annotations and the typed Ledger line; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/overpass-mono', css: ['wght.css'], family: 'Overpass Mono', latinOnly: true }],
  },
  {
    out: 'app/fonts/ai-ledger.css',
    usedBy:
      'app/routes/adaptive-intelligence/ledger.tsx (Radley, roman and italic: the title and the entries; the Latin files are preloaded)',
    sources: [{ pkg: '@fontsource/radley', css: ['400.css', '400-italic.css'], family: 'Radley', latinOnly: true }],
  },
  {
    out: 'app/fonts/ai-compute.css',
    usedBy:
      'app/routes/adaptive-intelligence/compute.tsx (Syncopate 400 and 700: the title and key labels; the Latin 700 file is preloaded)',
    sources: [{ pkg: '@fontsource/syncopate', css: ['400.css', '700.css'], family: 'Syncopate', latinOnly: true }],
  },
  {
    out: 'app/fonts/ai-method.css',
    usedBy:
      'app/routes/adaptive-intelligence/method.tsx (Hanken Grotesk, the lowercase verdict word and numbered heads; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/hanken-grotesk', css: ['wght.css'], family: 'Hanken Grotesk', latinOnly: true }],
  },
  {
    out: 'app/fonts/ai-neuromorphic.css',
    usedBy:
      'app/routes/adaptive-intelligence/neuromorphic.tsx (Krona One, the chip names; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/krona-one', css: ['400.css'], family: 'Krona One', latinOnly: true }],
  },
  {
    out: 'app/fonts/ai-ethics.css',
    usedBy:
      'app/routes/adaptive-intelligence/ethics.tsx (Faustina, light italic statements and the upright rewrite; the Latin files are preloaded)',
    sources: [
      {
        pkg: '@fontsource-variable/faustina',
        css: ['wght.css', 'wght-italic.css'],
        family: 'Faustina',
        latinOnly: true,
      },
    ],
  },
  {
    out: 'app/fonts/ai-open-problems.css',
    usedBy:
      'app/routes/adaptive-intelligence/open-problems.tsx (Chonburi, the outlined numerals and the title; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/chonburi', css: ['400.css'], family: 'Chonburi', latinOnly: true }],
  },
  {
    out: 'app/fonts/ai-careers.css',
    usedBy:
      'app/routes/adaptive-intelligence/careers.tsx (Red Hat Display, the title and the terminal labels; its Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/red-hat-display', css: ['wght.css'], family: 'Red Hat Display', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/ai-contact.css',
    usedBy:
      'app/routes/adaptive-intelligence/contact.tsx (Xanh Mono, roman and italic: the typed slip and the envelope window; the Latin files are preloaded)',
    sources: [{ pkg: '@fontsource/xanh-mono', css: ['400.css', '400-italic.css'], family: 'Xanh Mono', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmh-pmc.css',
    usedBy: 'app/routes/rmh-pmc.tsx (Archivo, width axis: the whole microsite; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/archivo', css: ['wdth.css'], family: 'Archivo' }],
  },
  {
    out: 'app/fonts/rmhladder.css',
    usedBy:
      'app/routes/rmhladder.tsx (IBM Plex Sans for controls and body, IBM Plex Sans Condensed for the wordmark, Source Serif 4 for reading text, Cinzel only for the app pages still in the older scheme: the whole microsite; the Plex Sans, Plex Condensed and Source Serif Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource-variable/cinzel', css: ['wght.css'], family: 'Cinzel' },
      { pkg: '@fontsource-variable/source-serif-4', css: ['wght.css', 'wght-italic.css'], family: 'Source Serif 4' },
      { pkg: '@fontsource-variable/ibm-plex-sans', css: ['wght.css'], family: 'IBM Plex Sans' },
      { pkg: '@fontsource/ibm-plex-sans-condensed', css: ['400.css', '700.css'], family: 'IBM Plex Sans Condensed' },
    ],
  },
  // RMH Ladder's four front pages each carry their own display face, linked only by that page's route head().
  {
    out: 'app/fonts/rmhladder-index.css',
    usedBy: 'app/routes/rmhladder/index.tsx (Fjalla One caps for the board headline and flap numerals, DM Mono for board cells and labels; the Fjalla and DM Mono 500 Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource/fjalla-one', css: ['400.css'], family: 'Fjalla One' },
      { pkg: '@fontsource/dm-mono', css: ['400.css', '500.css'], family: 'DM Mono' },
    ],
  },
  {
    out: 'app/fonts/rmhladder-how.css',
    usedBy: 'app/routes/rmhladder/$page.tsx, how-it-works only (Bona Nova, roman, bold and italic: the specimen sheet headings; the 400 Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/bona-nova', css: ['400.css', '700.css', '400-italic.css'], family: 'Bona Nova' }],
  },
  {
    out: 'app/fonts/rmhladder-rungs.css',
    usedBy: 'app/routes/rmhladder/$page.tsx, rungs only (Smooch Sans, weight axis: the tall station numerals and pitch titles; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/smooch-sans', css: ['wght.css'], family: 'Smooch Sans' }],
  },
  {
    out: 'app/fonts/rmhladder-faq.css',
    usedBy: 'app/routes/rmhladder/$page.tsx, faq only (Libre Baskerville, weight axis: the exam paper; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/libre-baskerville', css: ['wght.css'], family: 'Libre Baskerville' }],
  },
  // Chunk 2 of the ladder: the jobs ledger, the job's travel document, the pipeline rack, the offers poster and the
  // referral frame each link their own face from their route head(), Latin subset only.
  {
    out: 'app/fonts/rmhladder-jobs.css',
    usedBy: 'app/routes/rmhladder/jobs/index.tsx (Frank Ruhl Libre, weight axis: the newsprint masthead and company names; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/frank-ruhl-libre', css: ['wght.css'], family: 'Frank Ruhl Libre', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmhladder-job.css',
    usedBy: 'app/routes/rmhladder/jobs/$jobId.tsx (Source Sans 3, weight axis: the travel document’s field labels and bio data; Cousine for the machine-readable zone; the Source Sans Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/source-sans-3', css: ['wght.css'], family: 'Source Sans 3', latinOnly: true },
      { pkg: '@fontsource/cousine', css: ['400.css', '700.css'], family: 'Cousine', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rmhladder-pipeline.css',
    usedBy: 'app/routes/rmhladder/pipeline.tsx (Sometype Mono, weight axis: the strips and shelf names; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/sometype-mono', css: ['wght.css'], family: 'Sometype Mono', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmhladder-offers.css',
    usedBy: 'app/routes/rmhladder/offers.tsx (Schibsted Grotesk, weight axis: the poster numerals and names; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/schibsted-grotesk', css: ['wght.css'], family: 'Schibsted Grotesk', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmhladder-referrals.css',
    usedBy: 'app/routes/rmhladder/referrals.tsx (Vollkorn, weight axis, roman and italic: the pigeonhole labels and slips; its Latin roman file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/vollkorn', css: ['wght.css', 'wght-italic.css'], family: 'Vollkorn', latinOnly: true }],
  },
  {
    out: 'app/fonts/deeplink.css',
    usedBy:
      'app/routes/deeplink.tsx (EB Garamond for text and the wordmark, JetBrains Mono for data: the chrome of the whole microsite; the Latin EB Garamond file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/eb-garamond', css: ['wght.css', 'wght-italic.css'], family: 'EB Garamond' },
      { pkg: '@fontsource-variable/jetbrains-mono', css: ['wght.css'], family: 'JetBrains Mono' },
    ],
  },
  {
    out: 'app/fonts/deeplink-legacy.css',
    usedBy:
      'app/routes/deeplink.$page.tsx, deeplink/atlas/$region.tsx and deeplink/capabilities/$id.tsx (IM Fell English and its small capitals: the pages not yet redesigned; deleted with the last of them)',
    sources: [
      { pkg: '@fontsource/im-fell-english', css: ['400.css', '400-italic.css'], family: 'IM Fell English' },
      { pkg: '@fontsource/im-fell-english-sc', css: ['400.css'], family: 'IM Fell English SC' },
    ],
  },
  {
    out: 'app/fonts/deeplink-index.css',
    usedBy: 'app/routes/deeplink/index.tsx (DM Serif Display, roman and italic: the poster headline; the Latin files are preloaded)',
    sources: [{ pkg: '@fontsource/dm-serif-display', css: ['400.css', '400-italic.css'], family: 'DM Serif Display' }],
  },
  {
    out: 'app/fonts/deeplink-bibliography.css',
    usedBy: 'app/routes/deeplink/bibliography.tsx (STIX Two Text, roman and italic: journal text, real small caps)',
    sources: [
      { pkg: '@fontsource-variable/stix-two-text', css: ['wght.css', 'wght-italic.css'], family: 'STIX Two Text' },
    ],
  },
  {
    out: 'app/fonts/deeplink-glossary.css',
    usedBy: 'app/routes/deeplink/glossary.tsx (Brygada 1918, roman and italic: dictionary headwords)',
    sources: [
      { pkg: '@fontsource-variable/brygada-1918', css: ['wght.css', 'wght-italic.css'], family: 'Brygada 1918' },
    ],
  },
  {
    out: 'app/fonts/deeplink-atlas.css',
    usedBy: 'app/routes/deeplink/atlas/index.tsx (Cardo, roman, italic and bold: chart lettering; the Latin roman and italic files are preloaded)',
    sources: [
      { pkg: '@fontsource/cardo', css: ['400.css', '400-italic.css', '700.css'], family: 'Cardo', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/deeplink-region.css',
    usedBy: 'app/routes/deeplink/atlas/$region.tsx (Old Standard TT: nineteenth-century plate captions; the Latin roman file is preloaded)',
    sources: [
      {
        pkg: '@fontsource/old-standard-tt',
        css: ['400.css', '400-italic.css', '700.css'],
        family: 'Old Standard TT',
        latinOnly: true,
      },
    ],
  },
  {
    out: 'app/fonts/deeplink-capabilities.css',
    usedBy: 'app/routes/deeplink/capabilities/index.tsx (Antonio silkscreen caps and Chivo Mono labels; the Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource-variable/antonio', css: ['wght.css'], family: 'Antonio', latinOnly: true },
      { pkg: '@fontsource-variable/chivo-mono', css: ['wght.css'], family: 'Chivo Mono', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/deeplink-capability.css',
    usedBy: 'app/routes/deeplink/capabilities/$id.tsx (Fira Sans: protocol titles, step numerals and tabular figures; the Latin 700 file is preloaded)',
    sources: [
      {
        pkg: '@fontsource/fira-sans',
        css: ['400.css', '400-italic.css', '600.css', '700.css'],
        family: 'Fira Sans',
        latinOnly: true,
      },
    ],
  },
  {
    out: 'app/fonts/deeplink-cosci.css',
    usedBy: 'app/routes/deeplink/co-scientist.tsx (Zilla Slab: notebook heads; the Latin 700 file is preloaded)',
    sources: [
      { pkg: '@fontsource/zilla-slab', css: ['500.css', '700.css'], family: 'Zilla Slab', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/deeplink-charter.css',
    usedBy: 'app/routes/deeplink/charter.tsx (Bellefair: inscriptional capitals; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/bellefair', css: ['400.css'], family: 'Bellefair' }],
  },
  {
    out: 'app/fonts/rmh-fashion.css',
    usedBy: 'app/routes/rmh-fashion.tsx (Italiana display, Great Vibes script, Newsreader text: the whole microsite; Italiana’s Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource/italiana', css: ['400.css'], family: 'Italiana' },
      { pkg: '@fontsource/great-vibes', css: ['400.css'], family: 'Great Vibes', omit: ['-greek-ext-'] },
      {
        pkg: '@fontsource-variable/newsreader',
        css: ['wght.css', 'wght-italic.css'],
        family: 'Newsreader',
      },
    ],
  },
  // RMH Fashion, one display face per page (programme face registry): each sheet is linked by its own route only.
  {
    out: 'app/fonts/rmh-fashion-index.css',
    usedBy: 'app/routes/rmh-fashion/index.tsx (Instrument Serif, the poster headline; its Latin files are preloaded)',
    sources: [{ pkg: '@fontsource/instrument-serif', css: ['400.css', '400-italic.css'], family: 'Instrument Serif' }],
  },
  {
    out: 'app/fonts/rmh-fashion-plan.css',
    usedBy: 'app/routes/rmh-fashion/collections/index.tsx (Tenor Sans, the plan’s engraved lettering)',
    sources: [{ pkg: '@fontsource/tenor-sans', css: ['400.css'], family: 'Tenor Sans' }],
  },
  {
    out: 'app/fonts/rmh-fashion-album.css',
    usedBy: 'app/routes/rmh-fashion/collections/$id.tsx (Prata, the album sheet’s look names)',
    sources: [{ pkg: '@fontsource/prata', css: ['400.css'], family: 'Prata' }],
  },
  {
    out: 'app/fonts/rmh-fashion-maison.css',
    usedBy: 'app/routes/rmh-fashion/maison.tsx (Yeseva One, the house paper’s fat-face headline; Great Vibes for the founder’s signature)',
    sources: [
      { pkg: '@fontsource/yeseva-one', css: ['400.css'], family: 'Yeseva One' },
      { pkg: '@fontsource/great-vibes', css: ['400.css'], family: 'Great Vibes', omit: ['-greek-ext-'] },
    ],
  },
  {
    out: 'app/fonts/rmh-fashion-lookbook.css',
    usedBy: 'app/routes/rmh-fashion/lookbook.tsx (Archivo, narrow and heavy: the contact sheet’s frame numerals and title; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/archivo', css: ['wdth.css'], family: 'Archivo' }],
  },
  {
    out: 'app/fonts/rmh-fashion-atelier.css',
    usedBy: 'app/routes/rmh-fashion/atelier.tsx (Rufina, the cutting mat’s step titles; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/rufina', css: ['400.css', '700.css'], family: 'Rufina', omit: ['-latin-ext-'] }],
  },
  {
    out: 'app/fonts/rmh-fashion-appointments.css',
    usedBy: 'app/routes/rmh-fashion/appointments.tsx (Urbanist, the salon clocks’ cards and the slot table; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/urbanist', css: ['wght.css'], family: 'Urbanist' }],
  },
  {
    out: 'app/fonts/rmh-fashion-studio.css',
    usedBy: 'app/routes/rmh-fashion/studio.tsx (Lustria, the fitting viewport’s look names; Latin only, so its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/lustria', css: ['400.css'], family: 'Lustria' }],
  },
  {
    out: 'app/fonts/rmh-capital.css',
    usedBy: 'app/routes/rmh-capital.tsx (Mona Sans, weight and width axes: the whole microsite in one family at three widths; its Latin file is preloaded)',
    // swap, not optional: on a slow first load `optional` gave up on the face for the whole visit and the owner saw
    // the system font. The fallback below keeps the swap from moving the layout.
    sources: [{ pkg: '@fontsource-variable/mona-sans', css: ['wdth.css'], family: 'Mona Sans', display: 'swap' }],
    fallback: {
      family: 'Mona Sans Fallback',
      local: ['Arial', 'Helvetica Neue', 'Helvetica', 'Liberation Sans', 'Roboto'],
      sizeAdjust: '102.45%',
      ascent: '106.40%',
      descent: '31.24%',
      lineGap: '0.00%',
    },
  },
  {
    out: 'app/fonts/elections.css',
    usedBy: 'app/routes/elections.tsx (RMH Elections chrome and body: Space Grotesk and Space Mono; every page loads its own display face)',
    sources: [
      { pkg: '@fontsource-variable/space-grotesk', css: ['wght.css'], family: 'Space Grotesk' },
      { pkg: '@fontsource/space-mono', css: ['400.css', '700.css'], family: 'Space Mono' },
    ],
  },
  {
    out: 'app/fonts/elections-overview.css',
    usedBy: 'app/routes/elections/index.tsx (RMH Elections overview: Alumni Sans scoreboard display; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/alumni-sans', css: ['wght.css'], family: 'Alumni Sans' }],
  },
  {
    out: 'app/fonts/elections-map.css',
    usedBy: 'app/routes/elections/$section.tsx, map only (RMH Elections map: Epilogue for tile codes and the plate title; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/epilogue', css: ['wght.css'], family: 'Epilogue' }],
  },
  {
    out: 'app/fonts/elections-races.css',
    usedBy: 'app/routes/elections/$section.tsx, races only (RMH Elections returns table: Domine newspaper serif; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/domine', css: ['wght.css'], family: 'Domine' }],
  },
  {
    out: 'app/fonts/elections-calendar.css',
    usedBy: 'app/routes/elections/$section.tsx, calendar only (RMH Elections poll closings: Overpass, the Highway Gothic descendant; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/overpass', css: ['wght.css'], family: 'Overpass' }],
  },
  {
    out: 'app/fonts/elections-ballot.css',
    usedBy: 'app/routes/elections/$section.tsx, ballot only (RMH Elections optical-scan ballot: Libre Franklin caps for contest headers, Inconsolata for the typed entries; the Libre Franklin Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/libre-franklin', css: ['wght.css'], family: 'Libre Franklin' },
      { pkg: '@fontsource-variable/inconsolata', css: ['wght.css'], family: 'Inconsolata' },
    ],
  },
  {
    out: 'app/fonts/elections-forecast.css',
    usedBy: 'app/routes/elections/$section.tsx, forecast only (RMH Elections campaign poster: Alfa Slab One; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/alfa-slab-one', css: ['400.css'], family: 'Alfa Slab One' }],
  },
  {
    out: 'app/fonts/elections-leagues.css',
    usedBy: 'app/routes/elections/$section.tsx, leagues only (RMH Elections match programme: Podkova slab; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/podkova', css: ['wght.css'], family: 'Podkova' }],
  },
  {
    out: 'app/fonts/elections-newswire.css',
    usedBy: 'app/routes/elections/$section.tsx, newswire only (RMH Elections wire-service roll: Inconsolata; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/inconsolata', css: ['wght.css'], family: 'Inconsolata' }],
  },
  {
    out: 'app/fonts/elections-watch.css',
    usedBy: 'app/routes/elections/$section.tsx, watch only (RMH Elections control-room wall: Oswald lower thirds; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/oswald', css: ['wght.css'], family: 'Oswald' }],
  },
  {
    out: 'app/fonts/elections-methodology.css',
    usedBy: 'app/routes/elections/$section.tsx, methodology only (RMH Elections evidence envelope: Noticia Text display and PT Serif reading text; the Noticia Text Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource/noticia-text', css: ['400.css', '700.css', '700-italic.css'], family: 'Noticia Text', latinOnly: true },
      { pkg: '@fontsource/pt-serif', css: ['400.css', '400-italic.css', '700.css'], family: 'PT Serif', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rmh-cars.css',
    usedBy:
      'app/routes/rmh-cars.tsx (Marcellus and Marcellus SC display, Lora text: the RMH Cars Royal Mews microsite; the Marcellus and Lora Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource/marcellus', css: ['400.css'], family: 'Marcellus' },
      { pkg: '@fontsource/marcellus-sc', css: ['400.css'], family: 'Marcellus SC' },
      { pkg: '@fontsource-variable/lora', css: ['wght.css', 'wght-italic.css'], family: 'Lora' },
    ],
  },
  {
    out: 'app/fonts/rmh-cars-index.css',
    usedBy: 'app/routes/rmh-cars/index.tsx (Cormorant, upright and italic: the Mews wall title; the Latin files are preloaded)',
    sources: [{ pkg: '@fontsource-variable/cormorant', css: ['wght.css', 'wght-italic.css'], family: 'Cormorant' }],
  },
  {
    out: 'app/fonts/rmh-cars-models.css',
    usedBy: 'app/routes/rmh-cars/models/index.tsx (Pathway Extreme, width axis: the drawing office sheet)',
    sources: [{ pkg: '@fontsource-variable/pathway-extreme', css: ['wdth.css'], family: 'Pathway Extreme' }],
  },
  {
    out: 'app/fonts/rmh-cars-model.css',
    usedBy: 'app/routes/rmh-cars/models/$model.tsx (Abril Fatface: the motor-show poster name)',
    sources: [{ pkg: '@fontsource/abril-fatface', css: ['400.css'], family: 'Abril Fatface' }],
  },
  {
    out: 'app/fonts/rmh-cars-fares.css',
    usedBy: 'app/routes/rmh-cars/$page.tsx, fares only (Cutive Mono: the tariff receipt)',
    sources: [{ pkg: '@fontsource/cutive-mono', css: ['400.css'], family: 'Cutive Mono' }],
  },
  {
    out: 'app/fonts/rmh-cars-heritage.css',
    usedBy: 'app/routes/rmh-cars/$page.tsx, heritage only (Besley, upright and italic, Latin: the long road of the lineage)',
    sources: [{ pkg: '@fontsource-variable/besley', css: ['wght.css', 'wght-italic.css'], family: 'Besley' }],
  },
  {
    out: 'app/fonts/rmh-cars-ownership.css',
    usedBy: 'app/routes/rmh-cars/$page.tsx, ownership only (Bevan, upright and italic, Latin: the service book)',
    sources: [{ pkg: '@fontsource/bevan', css: ['400.css', '400-italic.css'], family: 'Bevan' }],
  },
  {
    out: 'app/fonts/rmh-cars-safety.css',
    usedBy: 'app/routes/rmh-cars/$page.tsx, safety only (Atkinson Hyperlegible 400 and 700, Latin: the gantry signs)',
    sources: [{ pkg: '@fontsource/atkinson-hyperlegible', css: ['400.css', '700.css'], family: 'Atkinson Hyperlegible' }],
  },
  {
    out: 'app/fonts/rmh-cars-rideshare.css',
    usedBy: 'app/routes/rmh-cars/$page.tsx, rideshare only (Saira Extra Condensed 800, Latin: the cab rank markings, one weight so the preload covers every use)',
    sources: [{ pkg: '@fontsource/saira-extra-condensed', css: ['800.css'], family: 'Saira Extra Condensed' }],
  },
  {
    out: 'app/fonts/rmh-cars-ride.css',
    usedBy: 'app/routes/rmh-cars/ride.tsx (DM Sans for the sheet, DM Mono 500 for the fare and readouts, Latin: the rider app; the DM Mono Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/dm-sans', css: ['wght.css'], family: 'DM Sans' },
      { pkg: '@fontsource/dm-mono', css: ['500.css'], family: 'DM Mono' },
    ],
  },
  {
    out: 'app/fonts/rmh-cars-drive.css',
    usedBy: 'app/routes/rmh-cars/drive.tsx (B612 Mono 700, Latin: the cockpit readouts, one weight so the preload covers every use)',
    sources: [{ pkg: '@fontsource/b612-mono', css: ['700.css'], family: 'B612 Mono', latinOnly: true }],
  },
  {
    out: 'app/fonts/dc-chrome.css',
    usedBy:
      'app/routes/rmh-datacenter.tsx (IBM Plex Mono 400 and 600: the bar, the patch-panel menu and footer, and every page’s figures; the 600 Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/ibm-plex-mono', css: ['400.css', '600.css'], family: 'IBM Plex Mono' }],
  },
  {
    out: 'app/fonts/dc-index.css',
    usedBy: 'app/routes/rmh-datacenter/index.tsx (Unbounded: the night-side globe’s headline numeral; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/unbounded', css: ['wght.css'], family: 'Unbounded' }],
  },
  {
    out: 'app/fonts/dc-facilities.css',
    usedBy:
      'app/routes/rmh-datacenter/facilities/index.tsx (Asap Condensed: the plan-sheet titles; the 600 Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/asap-condensed', css: ['500.css', '600.css', '700.css'], family: 'Asap Condensed' }],
  },
  {
    out: 'app/fonts/dc-campus.css',
    usedBy:
      'app/routes/rmh-datacenter/facilities/$campus.tsx (Anybody: the campus code, its width axis set from the hall’s aspect; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/anybody', css: ['wdth.css'], family: 'Anybody' }],
  },
  {
    out: 'app/fonts/dc-power.css',
    usedBy:
      'app/routes/rmh-datacenter/power.tsx (Big Shoulders Display: the one-line drawing’s station titles; its Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/big-shoulders-display', css: ['wght.css'], family: 'Big Shoulders Display' },
    ],
  },
  {
    out: 'app/fonts/dc-sla.css',
    usedBy:
      'app/routes/rmh-datacenter/sla.tsx (Ibarra Real Nova, upright and italic: the part titles and the headline of the triplicate form; the upright Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/ibarra-real-nova', css: ['wght.css', 'wght-italic.css'], family: 'Ibarra Real Nova' }],
  },
  {
    out: 'app/fonts/dc-network.css',
    usedBy:
      'app/routes/rmh-datacenter/network.tsx (Instrument Sans, width axis: the station names and the trip planner of the transit diagram; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/instrument-sans', css: ['wdth.css'], family: 'Instrument Sans' }],
  },
  {
    out: 'app/fonts/dc-platform.css',
    usedBy:
      'app/routes/rmh-datacenter/platform.tsx (Geologica: the product names of the slab stack; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/geologica', css: ['wght.css'], family: 'Geologica' }],
  },
  {
    out: 'app/fonts/dc-sustainability.css',
    usedBy:
      'app/routes/rmh-datacenter/sustainability.tsx (Young Serif: the chapter heads and pull-quotes of the long-read; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/young-serif', css: ['400.css'], family: 'Young Serif' }],
  },
  {
    out: 'app/fonts/dc-cooling.css',
    usedBy:
      'app/routes/rmh-datacenter/cooling.tsx (Martian Mono, width and weight axes: the thermal camera’s on-screen display; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/martian-mono', css: ['wdth.css'], family: 'Martian Mono' }],
  },
  {
    out: 'app/fonts/dc-tour.css',
    usedBy:
      'app/routes/rmh-datacenter/tour.tsx (Lexend Giga: the door titles of the access sequence; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/lexend-giga', css: ['wght.css'], family: 'Lexend Giga' }],
  },
  {
    out: 'app/fonts/dc-contact.css',
    usedBy:
      'app/routes/rmh-datacenter/contact.tsx (Recursive Mono, weight and MONO axes: the headline, the switchboard labels and the operator’s log-book line; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/recursive', css: ['mono.css'], family: 'Recursive' }],
  },
  {
    out: 'app/fonts/rmh-research.css',
    usedBy: 'app/routes/rmh-research.tsx (Playfair Display for display and Spectral for text: the whole academy microsite; the upright Playfair Latin file is preloaded)',
    sources: [
      {
        pkg: '@fontsource-variable/playfair-display',
        css: ['wght.css', 'wght-italic.css'],
        family: 'Playfair Display',
      },
      {
        pkg: '@fontsource/spectral',
        css: ['400.css', '600.css', '400-italic.css'],
        family: 'Spectral',
      },
    ],
  },
  {
    out: 'app/fonts/rebar-rutabaga.css',
    usedBy:
      'app/routes/rebar-rutabaga.tsx (Alegreya sets the whole banquet site, its Latin file is preloaded; UnifrakturMaguntia is for initials and accents only)',
    sources: [
      { pkg: '@fontsource-variable/alegreya', css: ['wght.css', 'wght-italic.css'], family: 'Alegreya' },
      { pkg: '@fontsource/unifrakturmaguntia', css: ['400.css'], family: 'UnifrakturMaguntia' },
    ],
  },
  // RMH Research page faces (docs/superpowers/specs/2026-12-07-research-page-identities-design.md): one sheet per page,
  // linked only by that page's route, so no visitor downloads a face for a page they never open.
  {
    out: 'app/fonts/rmh-research-index.css',
    usedBy: 'app/routes/rmh-research/index.tsx (Petrona, roman and italic: the star-chart poster title and essay; the Latin files are preloaded)',
    sources: [{ pkg: '@fontsource-variable/petrona', css: ['wght.css', 'wght-italic.css'], family: 'Petrona' }],
  },
  {
    out: 'app/fonts/rmh-research-archive.css',
    usedBy: 'app/routes/rmh-research/archive.tsx (Courier Prime: the typed catalogue cards; the 400 Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/courier-prime', css: ['400.css', '700.css'], family: 'Courier Prime' }],
  },
  {
    out: 'app/fonts/rmh-research-paper.css',
    usedBy: 'app/routes/rmh-research/paper/$paperId.tsx (Crimson Pro, roman and italic: the journal article; the roman Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/crimson-pro', css: ['wght.css', 'wght-italic.css'], family: 'Crimson Pro' }],
  },
  {
    out: 'app/fonts/rmh-research-authors.css',
    usedBy: 'app/routes/rmh-research/authors/index.tsx (Six Caps: the cropped WHO MATTERS poster title; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/six-caps', css: ['400.css'], family: 'Six Caps' }],
  },
  // RMHHomes (docs/superpowers/specs/2026-12-07-homes-page-identities-design.md): the chrome sheet carries the wordmark
  // face only; each page links its own display face from its route.
  {
    out: 'app/fonts/homes.css',
    usedBy: 'app/routes/homes.tsx (Familjen Grotesk: the RMHHomes wordmark, menu names and 404; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/familjen-grotesk', css: ['wght.css'], family: 'Familjen Grotesk' }],
  },
  {
    out: 'app/fonts/homes-index.css',
    usedBy: 'app/routes/homes/index.tsx (Sofia Sans Extra Condensed: lot numbers, pin prices and the title-block count; the Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/sofia-sans-extra-condensed', css: ['wght.css'], family: 'Sofia Sans Extra Condensed' },
    ],
  },
  {
    out: 'app/fonts/homes-listing.css',
    usedBy: 'app/routes/homes/listing.$id.tsx (Gelasio, roman and italic: the title, the lining price and the neighbourhood line; the roman Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/gelasio', css: ['wght.css', 'wght-italic.css'], family: 'Gelasio' }],
  },
  {
    out: 'app/fonts/homes-compare.css',
    usedBy: 'app/routes/homes/compare.tsx (Spline Sans Mono for the cells, Spline Sans for the home titles; both Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource-variable/spline-sans-mono', css: ['wght.css'], family: 'Spline Sans Mono' },
      { pkg: '@fontsource-variable/spline-sans', css: ['wght.css'], family: 'Spline Sans' },
    ],
  },
  {
    out: 'app/fonts/homes-rent-split.css',
    usedBy: 'app/routes/homes/rent-split.tsx (Kumbh Sans: the title block and the dimension lines; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/kumbh-sans', css: ['wght.css'], family: 'Kumbh Sans' }],
  },
  {
    out: 'app/fonts/homes-submit.css',
    usedBy: 'app/routes/homes/submit.tsx (Bowlby One: the yard sign\'s headline, price and lines; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/bowlby-one', css: ['400.css'], family: 'Bowlby One', latinOnly: true }],
  },
  {
    out: 'app/fonts/homes-manage.css',
    usedBy: 'app/routes/homes/manage.tsx (Hepta Slab: the key tags and the cabinet\'s labels; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/hepta-slab', css: ['wght.css'], family: 'Hepta Slab', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmh-research-author.css',
    usedBy: 'app/routes/rmh-research/authors/$authorId.tsx (Syne: the nameplate, family name outlined; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/syne', css: ['wght.css'], family: 'Syne' }],
  },
  {
    out: 'app/fonts/rmh-research-fields.css',
    usedBy: 'app/routes/rmh-research/fields/index.tsx (Encode Sans, width axis: the treemap\'s tile-fit labels; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/encode-sans', css: ['standard.css'], family: 'Encode Sans' }],
  },
  {
    out: 'app/fonts/rmh-research-field.css',
    usedBy: 'app/routes/rmh-research/fields/$fieldId.tsx (Rokkitt: the survey-header slab of the core strip; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/rokkitt', css: ['wght.css'], family: 'Rokkitt' }],
  },
  {
    out: 'app/fonts/rmh-research-cabinet.css',
    usedBy: 'app/routes/rmh-research/$section/route.tsx, cabinet only (Forum: Roman inscription capitals for the brass plates; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/forum', css: ['400.css'], family: 'Forum' }],
  },
  {
    out: 'app/fonts/rmh-research-plate.css',
    usedBy: 'app/routes/rmh-research/cabinet/$fieldId.tsx (Libre Caslon Display: the engraver\'s captions; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/libre-caslon-display', css: ['400.css'], family: 'Libre Caslon Display' }],
  },
  // Rebar & Rutabaga: one display face per page, Latin subset only, linked by that page's route head() and nowhere else.
  {
    out: 'app/fonts/rebar-index.css',
    usedBy:
      'app/routes/rebar-rutabaga/index.tsx (Noto Serif Display, the front page poster: width axis 62.5-100 for the condensed title; the italic is the ampersand and numerals)',
    sources: [
      { pkg: '@fontsource-variable/noto-serif-display', css: ['wdth.css'], family: 'Noto Serif Display', latinOnly: true },
      { pkg: '@fontsource-variable/noto-serif-display', css: ['wght-italic.css'], family: 'Noto Serif Display', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rebar-menu.css',
    usedBy: 'app/routes/rebar-rutabaga/menu/index.tsx (Kode Mono: the calibration plate numerals and the ledger)',
    sources: [{ pkg: '@fontsource-variable/kode-mono', css: ['wght.css'], family: 'Kode Mono', latinOnly: true }],
  },
  {
    out: 'app/fonts/rebar-course.css',
    usedBy:
      'app/routes/rebar-rutabaga/menu/$course.tsx (Bricolage Grotesque: its width axis is the sphere diameter and its weight the serving temperature)',
    sources: [{ pkg: '@fontsource-variable/bricolage-grotesque', css: ['wdth.css'], family: 'Bricolage Grotesque', latinOnly: true }],
  },
  {
    out: 'app/fonts/rebar-reservations.css',
    usedBy: 'app/routes/rebar-rutabaga/reservations.tsx (Bitter: the dates and the tally in the reservation book)',
    sources: [{ pkg: '@fontsource-variable/bitter', css: ['wght.css'], family: 'Bitter', latinOnly: true }],
  },
  // RMH Research chunk 3: one display face per page, Latin subset only, linked by that page's route head() and nowhere else.
  {
    out: 'app/fonts/rmh-research-rindex.css',
    usedBy: 'app/routes/rmh-research/r-index.tsx (Sono, MONO axis 1: the formula block and the sieve labels; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/sono', css: ['full.css'], family: 'Sono', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmh-research-methods.css',
    usedBy: 'app/routes/rmh-research/$section/route.tsx, methods only (Saira Stencil One: the stamps and the title of the routing slip; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/saira-stencil-one', css: ['400.css'], family: 'Saira Stencil One', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmh-research-colophon.css',
    usedBy: 'app/routes/rmh-research/$section/route.tsx, colophon only (Roboto Flex, weight and width axes: the axis specimen; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/roboto-flex', css: ['wdth.css'], family: 'Roboto Flex', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmh-research-psychology.css',
    usedBy: 'app/routes/rmh-research/psychology.tsx (Gloock: the title and the card headings; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/gloock', css: ['400.css'], family: 'Gloock', latinOnly: true }],
  },
  {
    out: 'app/fonts/rmh-research-academy.css',
    usedBy: 'app/routes/rmh-research/$section/route.tsx, academy only (Charis SIL, already vendored: the chronicle serif; the Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource/charis-sil', css: ['400.css', '700.css', '400-italic.css'], family: 'Charis SIL', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rebar-kitchen.css',
    usedBy: 'app/routes/rebar-rutabaga/kitchen.tsx (Anonymous Pro: the docket printer mono, dockets on the steel ticket rail)',
    sources: [{ pkg: '@fontsource/anonymous-pro', css: ['400.css', '700.css'], family: 'Anonymous Pro', latinOnly: true }],
  },
  {
    out: 'app/fonts/rebar-cellar.css',
    usedBy: 'app/routes/rebar-rutabaga/cellar.tsx (Gilda Display: the wine names and the depth numerals down the cellar wall)',
    sources: [{ pkg: '@fontsource/gilda-display', css: ['400.css'], family: 'Gilda Display', latinOnly: true }],
  },
  {
    out: 'app/fonts/rebar-house.css',
    usedBy: 'app/routes/rebar-rutabaga/house.tsx (Gabarito: the years hung from the crane, 24vw)',
    sources: [{ pkg: '@fontsource-variable/gabarito', css: ['wght.css'], family: 'Gabarito', latinOnly: true }],
  },
  {
    out: 'app/fonts/rebar-rooms.css',
    usedBy: 'app/routes/rebar-rutabaga/rooms.tsx (Josefin Sans: drafting capitals on the cyanotype drawing sheet)',
    sources: [{ pkg: '@fontsource-variable/josefin-sans', css: ['wght.css'], family: 'Josefin Sans', latinOnly: true }],
  },
  {
    out: 'app/fonts/rebar-private.css',
    usedBy: 'app/routes/rebar-rutabaga/private-dining.tsx (Baskervville: the linen letter and the total in kronor)',
    sources: [
      { pkg: '@fontsource-variable/baskervville', css: ['wght.css', 'wght-italic.css'], family: 'Baskervville', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rebar-visit.css',
    usedBy: 'app/routes/rebar-rutabaga/visit.tsx (Barlow Condensed 700: the road-sign panels, address and status sign)',
    sources: [{ pkg: '@fontsource/barlow-condensed', css: ['700.css'], family: 'Barlow Condensed', latinOnly: true }],
  },
];

/** Is this `@font-face` block Fontsource's `latin` subset (not `latin-ext`)? */
const isPlainLatin = (block: string) => /-latin-(?:wght|wdth|opsz|full|\d+)[a-z-]*\.woff2/.test(block);

const FACE = /\/\*[^*]*\*\/\s*@font-face\s*\{[^}]*\}|@font-face\s*\{[^}]*\}/g;

function rewriteFace(block: string, src: Source, outDir: string): string {
  const comment = block.match(/^\/\*[^*]*\*\//)?.[0] ?? '';
  const body = block.slice(block.indexOf('@font-face'));
  const woff2 = body.match(/url\(\.\/files\/([^)]+\.woff2)\)\s*format\('([^']+)'\)/);
  if (!woff2) throw new Error(`${src.pkg}: a face with no woff2 source:\n${block}`);
  const fileUrl = relative(
    outDir,
    join(ROOT, VENDOR, src.pkg, 'files', woff2[1]),
  ).replaceAll('\\', '/');
  const descriptor = (name: string) => body.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1].trim();
  const lines = [
    `font-family: '${src.family}';`,
    `font-style: ${descriptor('font-style') ?? 'normal'};`,
    `font-display: ${src.display ?? 'optional'};`,
    `font-weight: ${(() => {
      const w = descriptor('font-weight') ?? '400';
      return src.weights?.[w] ?? w;
    })()};`,
  ];
  const stretch = descriptor('font-stretch');
  if (stretch) lines.push(`font-stretch: ${stretch};`);
  lines.push(`src: url('${fileUrl}') format('${woff2[2]}');`);
  const range = descriptor('unicode-range');
  if (range) lines.push(`unicode-range: ${range};`);
  return `${comment ? `${comment}\n` : ''}@font-face {\n${lines.map((l) => `  ${l}`).join('\n')}\n}`;
}

/** The reader's font catalogue (lib/appearance/fonts.ts): one sheet per face, linked only when chosen. */
const FALLBACKS = JSON.parse(readFileSync(join(ROOT, 'app/fonts/choice-fallbacks.json'), 'utf8')) as Record<
  string,
  { local: string[]; sizeAdjust: string; ascent: string; descent: string; lineGap: string }
>;
const CHOICE_GROUPS: Group[] = FONT_CATALOGUE.map((f) => ({
  out: `app/fonts/choice/${f.id}.css`,
  usedBy:
    f.id === 'dm-sans' || f.id === 'dm-mono'
      ? 'app/globals.css (@import): the default face, in the site sheet'
      : 'app/routes/__root.tsx head() through lib/appearance/font-assets.gen.ts, only when a reader has chosen it',
  sources: [
    {
      ...CHOICE_SOURCES[f.id],
      family: f.family,
      display: f.kind === 'mono' ? 'optional' : 'swap',
    },
  ],
}));

const LATIN_RANGE =
  'U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,' +
  'U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD,U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,' +
  'U+1D00-1DBF,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C0,U+2113,U+2C60-2C7F,U+A720-A7FF';

/** The metric-matched local stand-in a text face swaps from (OPT-17; scripts/gen-font-metrics.ts --choice). */
function fallbackFace(id: string, family: string): string {
  const m = FALLBACKS[id];
  if (!m) throw new Error(`app/fonts/choice-fallbacks.json has no ${id}: run gen-font-metrics.ts --choice`);
  return [
    `/* ${id}: metric-matched local fallback */`,
    '@font-face {',
    `  font-family: '${family} Fallback';`,
    `  src: ${m.local.map((l) => `local('${l}')`).join(', ')};`,
    `  size-adjust: ${m.sizeAdjust};`,
    `  ascent-override: ${m.ascent};`,
    `  descent-override: ${m.descent};`,
    `  line-gap-override: ${m.lineGap};`,
    // Latin and Latin Extended only (Fontsource's two Latin subsets): the metrics are the Latin face's, so other
    // scripts (Arabic, Cyrillic, CJK, …) skip the stand-in and take the OS face at its own size.
    `  unicode-range: ${LATIN_RANGE};`,
    '}',
  ].join('\n');
}

/** Latin files per face, repo-relative (for the preload and the asset module). */
const LATIN: Record<string, string> = {};

function render(group: Group): string {
  const outDir = dirname(join(ROOT, group.out));
  const faces: string[] = [];
  for (const src of group.sources) {
    for (const css of src.css) {
      const text = readFileSync(join(ROOT, VENDOR, src.pkg, css), 'utf8');
      const blocks = text.match(FACE)?.filter((b) => !src.latinOnly || isPlainLatin(b));
      if (!blocks?.length) throw new Error(`${src.pkg}/${css}: no @font-face rules`);
      for (const b of blocks) {
        if (src.omit?.some((o) => b.includes(o))) continue;
        faces.push(rewriteFace(b, src, outDir));
        const latin = b.match(/url\(\.\/files\/([^)]+-latin-(?:wght|400)-normal\.woff2)\)/)?.[1];
        if (latin && group.out.startsWith('app/fonts/choice/')) {
          LATIN[group.out] ??= `${VENDOR}/${src.pkg}/files/${latin}`;
        }
      }
    }
    const choice = FONT_CATALOGUE.find((f) => group.out === `app/fonts/choice/${f.id}.css`);
    if (choice && choice.kind !== 'mono') faces.push(fallbackFace(choice.id, choice.family));
  }
  if (group.fallback) {
    const f = group.fallback;
    faces.push(
      [
        `/* ${f.family}: metric-matched local fallback (scripts/gen-font-metrics.ts against Arial) */`,
        '@font-face {',
        `  font-family: '${f.family}';`,
        `  src: ${f.local.map((l) => `local('${l}')`).join(', ')};`,
        `  size-adjust: ${f.sizeAdjust};`,
        `  ascent-override: ${f.ascent};`,
        `  descent-override: ${f.descent};`,
        `  line-gap-override: ${f.lineGap};`,
        `  unicode-range: ${LATIN_RANGE};`,
        '}',
      ].join('\n'),
    );
  }
  const display = group.sources.some((x) => x.display === 'swap') ? 'swap' : 'optional';
  return [
    '/* GENERATED by scripts/gen-self-hosted-fonts.ts — do not edit; re-run it.',
    `   font-display: ${display} — see that script for why these are not Fontsource’s`,
    `   own stylesheets. Loaded by: ${group.usedBy}. */`,
    '',
    faces.join('\n\n'),
    '',
  ].join('\n');
}

/** `html[data-font-<slot>='<id>']` → the slot's variable. Defaults need no rule; no `@font-face` here. */
function renderRules(): string {
  const stack = (f: (typeof FONT_CATALOGUE)[number]) =>
    f.kind === 'mono'
      ? `'${f.family}', ui-monospace, SFMono-Regular, Menlo, monospace`
      : `'${f.family}', '${f.family} Fallback', system-ui, ${f.kind === 'serif' ? 'serif' : 'sans-serif'}`;
  const rules: string[] = [];
  for (const f of FONT_CATALOGUE) {
    if (f.kind === 'mono') {
      if (f.id !== 'dm-mono') rules.push(`html[data-font-mono='${f.id}'] {\n  --site-font-mono: ${stack(f)};\n}`);
      continue;
    }
    if (f.id !== 'dm-sans') rules.push(`html[data-font-main='${f.id}'] {\n  --site-font-body: ${stack(f)};\n}`);
    // Reading names every text face, the default included: main may be another face while reading stays DM Sans.
    rules.push(`html[data-font-reading='${f.id}'] {\n  --site-font-reading: ${stack(f)};\n}`);
  }
  return [
    '/* GENERATED by scripts/gen-self-hosted-fonts.ts — do not edit; re-run it.',
    '   The reader’s chosen faces (lib/appearance/fonts.ts) as variable values, selected by the',
    '   data-font-* attributes the root renders on <html>. Faces live in app/fonts/choice/<id>.css. */',
    '',
    rules.join('\n\n'),
    '',
  ].join('\n');
}

/** Paths for tests and tools, and Vite `?url` imports for the root head (sheet + Latin preload per face). */
function renderAssets(): string {
  const lines = [
    '/* GENERATED by scripts/gen-self-hosted-fonts.ts — do not edit; re-run it. */',
    "import type { FontId } from '@/lib/appearance/fonts';",
  ];
  const paths: string[] = [];
  const urls: string[] = [];
  FONT_CATALOGUE.forEach((f, i) => {
    const sheet = `app/fonts/choice/${f.id}.css`;
    const latin = LATIN[sheet];
    if (!latin) throw new Error(`${f.id}: no Latin woff2 found`);
    lines.push(`import sheet${i} from '@/${sheet}?url';`);
    lines.push(`import latin${i} from '@/${latin}?url';`);
    paths.push(`  '${f.id}': { sheet: '${sheet}', latin: '${latin}' },`);
    urls.push(`  '${f.id}': { sheet: sheet${i}, latin: latin${i} },`);
  });
  return [
    ...lines,
    '',
    '/** Repo-relative sources, for tests and tools. */',
    'export const FONT_ASSET_PATHS: Record<FontId, { sheet: string; latin: string }> = {',
    ...paths,
    '};',
    '',
    '/** Built URLs: the face’s stylesheet and its Latin file (the one worth preloading). */',
    'export const FONT_ASSETS: Record<FontId, { sheet: string; latin: string }> = {',
    ...urls,
    '};',
    '',
  ].join('\n');
}

/**
 * `--vendor`: copy what the stylesheets above read out of the installed Fontsource packages into `app/fonts/vendor/`
 * (the CSS files, the woff2 files they name, the licence, and a record of the version). The vendored copy is what is
 * committed and what everything else reads, so the site does not depend on the packages at install or build time.
 * To add or update a face: `pnpm add -D <pkg>`, `pnpm fonts:vendor`, `pnpm fonts:generate`, then remove the package.
 */
function vendor() {
  const wanted = new Map<string, Set<string>>();
  const latinOnlyPkgs = new Set<string>();
  for (const group of [...GROUPS, ...CHOICE_GROUPS]) {
    for (const src of group.sources) {
      if (src.latinOnly) latinOnlyPkgs.add(src.pkg);
      const set = wanted.get(src.pkg) ?? new Set<string>();
      src.css.forEach((c) => set.add(c));
      wanted.set(src.pkg, set);
    }
  }
  let files = 0;
  for (const [pkg, sheets] of wanted) {
    const from = join(ROOT, 'node_modules', pkg);
    const to = join(ROOT, VENDOR, pkg);
    if (!existsSync(from)) throw new Error(`${pkg} is not installed: pnpm add -D ${pkg}, then re-run`);
    mkdirSync(join(to, 'files'), { recursive: true });
    for (const sheet of sheets) {
      cpSync(join(from, sheet), join(to, sheet));
      const css = readFileSync(join(from, sheet), 'utf8');
      for (const m of css.matchAll(/url\(\.\/files\/([^)]+\.woff2)\)/g)) {
        if (latinOnlyPkgs.has(pkg) && !isPlainLatin(m[0])) continue;
        cpSync(join(from, 'files', m[1]), join(to, 'files', m[1]));
        files++;
      }
    }
    for (const name of ['LICENSE', 'LICENSE.md', 'OFL.txt']) {
      if (existsSync(join(from, name))) cpSync(join(from, name), join(to, name));
    }
    const version = (JSON.parse(readFileSync(join(from, 'package.json'), 'utf8')) as { version: string }).version;
    writeFileSync(join(to, 'VERSION'), `${pkg}@${version}\n`);
  }
  console.log(`vendored ${wanted.size} packages, ${files} woff2 references into ${VENDOR}`);
}
if (process.argv.includes('--vendor')) {
  vendor();
  process.exit(0);
}

const check = process.argv.includes('--check');
let stale = 0;
const OUTPUTS: Array<{ out: string; render: () => string }> = [
  ...[...GROUPS, ...CHOICE_GROUPS].map((g) => ({ out: g.out, render: () => render(g) })),
  { out: 'app/fonts/choice-rules.css', render: renderRules },
  { out: 'lib/appearance/font-assets.gen.ts', render: renderAssets },
];
for (const group of OUTPUTS) {
  const path = join(ROOT, group.out);
  const next = group.render();
  let current = '';
  try {
    current = readFileSync(path, 'utf8').replaceAll('\r\n', '\n');
  } catch {
    // Missing counts as stale.
  }
  if (current === next) continue;
  if (check) {
    stale++;
    console.error(`stale: ${group.out}`);
    continue;
  }
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, next);
  console.log(`wrote ${group.out}`);
}
if (check && stale) {
  console.error('\nRun `pnpm fonts:generate` and commit the result.');
  process.exit(1);
}
