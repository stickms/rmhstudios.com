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
import { DEFAULT_FONTS, FONT_CATALOGUE } from '../lib/appearance/fonts';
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
  /**
   * Keep only the faces whose file name holds one of these Fontsource subset fragments (`-arabic-`), for a face that
   * stands second in another face's stack and is wanted for one script only. `fonts:vendor` copies only those files.
   */
  only?: string[];
}

interface Group {
  /** Output file, relative to the repo root. */
  out: string;
  /** Who loads it — written into the header so the file explains itself. */
  usedBy: string;
  sources: Source[];
  /**
   * A metric-matched local stand-in for a `swap` face, appended after the faces: the family's CSS lists it second,
   * so a late swap changes the letterforms and nothing else. Numbers from scripts/gen-font-metrics.ts against Arial,
   * or against the face named in `against` (Liberation Mono for a monospaced face).
   */
  fallback?: Fallback | Fallback[];
}

interface Fallback {
  family: string;
  local: string[];
  sizeAdjust: string;
  ascent: string;
  descent: string;
  lineGap: string;
  against?: string;
  /** The stand-in's own style, for a fallback whose local faces are italic (an italic accent face). */
  style?: 'italic';
}

/**
 * The metric-matched local stand-ins gen-font-metrics.ts measured for the reader's text faces (`--choice`): one per
 * face, also read by a group below that sets the same face.
 */
const FALLBACKS = JSON.parse(readFileSync(join(ROOT, 'app/fonts/choice-fallbacks.json'), 'utf8')) as Record<
  string,
  { local: string[]; sizeAdjust: string; ascent: string; descent: string; lineGap: string }
>;

/** A reader-catalogue face's measured stand-in, for a group that sets the same face. */
function choiceFallback(id: string, family: string, against: string): Fallback {
  const m = FALLBACKS[id];
  if (!m) throw new Error(`app/fonts/choice-fallbacks.json has no ${id}: run gen-font-metrics.ts --choice`);
  return { family, ...m, against };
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
    out: 'app/fonts/adaptive-intelligence.css',
    usedBy:
      'app/routes/adaptive-intelligence.tsx (Inter for titles, running text, quotations and the bar, DM Mono for figures and labels: the whole microsite; upright Inter and both DM Mono Latin files are preloaded)',
    sources: [
      // Every title and paragraph (the keynote scheme: Inter and DM Mono, nothing else).
      { pkg: '@fontsource-variable/inter', css: ['wght.css', 'wght-italic.css'], family: 'Inter' },
      { pkg: '@fontsource/dm-mono', css: ['400.css', '500.css'], family: 'DM Mono' },
    ],
  },
  {
    out: 'app/fonts/rmh-pmc.css',
    usedBy: 'app/routes/rmh-pmc.tsx (Archivo, width axis: the whole microsite; its Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/archivo', css: ['wdth.css'], family: 'Archivo' }],
  },
  {
    out: 'app/fonts/rmhladder.css',
    usedBy:
      'app/routes/rmhladder.tsx (IBM Plex Sans for controls and body, IBM Plex Sans Condensed for the wordmark, Source Serif 4 for the paper’s voice, DM Mono for flap cells, strip fields and labels, Cinzel only for the app pages still in the older scheme: the whole microsite, one scheme; the Plex Sans, Plex Condensed and Source Serif Latin files are preloaded; the index route also preloads DM Mono 500)',
    sources: [
      { pkg: '@fontsource-variable/cinzel', css: ['wght.css'], family: 'Cinzel' },
      { pkg: '@fontsource-variable/source-serif-4', css: ['wght.css', 'wght-italic.css'], family: 'Source Serif 4' },
      { pkg: '@fontsource-variable/ibm-plex-sans', css: ['wght.css'], family: 'IBM Plex Sans' },
      { pkg: '@fontsource/ibm-plex-sans-condensed', css: ['400.css', '700.css'], family: 'IBM Plex Sans Condensed' },
      { pkg: '@fontsource/dm-mono', css: ['400.css', '500.css'], family: 'DM Mono' },
    ],
  },
  {
    out: 'app/fonts/deeplink-math.css',
    usedBy:
      'app/routes/deeplink.tsx (STIX Two Math, the one face with an OpenType MATH table: every MathML formula on the Capability folios, the Instrument, Methods and Co-scientist pages; the file is preloaded on those routes)',
    sources: [{ pkg: 'upstream/stix-two-math', css: ['400.css'], family: 'STIX Two Math' }],
  },
  {
    out: 'app/fonts/rmh-fashion.css',
    usedBy:
      'app/routes/rmh-fashion.tsx (Instrument Serif display and Newsreader text, capitals and tabular figures: the whole microsite, one scheme; the Latin Instrument Serif roman file and the Newsreader roman file are preloaded)',
    sources: [
      { pkg: '@fontsource/instrument-serif', css: ['400.css', '400-italic.css'], family: 'Instrument Serif', latinOnly: true },
      {
        pkg: '@fontsource-variable/newsreader',
        css: ['wght.css', 'wght-italic.css'],
        family: 'Newsreader',
      },
    ],
  },
  {
    out: 'app/fonts/home.css',
    usedBy:
      'app/routes/_site/index.tsx (Home: Instrument Serif italic, the one serif accent word in the hero headline; Latin only, not preloaded)',
    // optional (the FOUC contract's default): one accent word does not earn a late swap, so a slow first load keeps the
    // metric-matched serif italic below for the visit and the headline never moves.
    sources: [
      { pkg: '@fontsource/instrument-serif', css: ['400-italic.css'], family: 'Instrument Serif', latinOnly: true, display: 'optional' },
    ],
    fallback: {
      family: 'Instrument Serif Fallback',
      style: 'italic',
      local: ['Times New Roman Italic', 'TimesNewRomanPS-ItalicMT', 'Liberation Serif Italic', 'Tinos Italic'],
      sizeAdjust: '88.58%',
      ascent: '111.76%',
      descent: '34.99%',
      lineGap: '0.00%',
      against: 'Liberation Serif Italic',
    },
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
    out: 'app/fonts/rmhcalculator.css',
    usedBy:
      'app/routes/rmhcalculator.tsx (Geist Mono, the weight axis: the instrument, every figure, key and label; STIX Two Math, the one face with an OpenType MATH table: the typeset echo, the exact form and the axis letters; the Latin Geist Mono file is preloaded)',
    // swap: the answer and the keys are figures read at once. The fallback keeps the swap from moving the layout.
    sources: [
      { pkg: '@fontsource-variable/geist-mono', css: ['wght.css'], family: 'Geist Mono', display: 'swap' },
      { pkg: 'upstream/stix-two-math', css: ['400.css'], family: 'STIX Two Math', display: 'swap' },
    ],
    fallback: {
      family: 'Geist Mono Fallback',
      local: ['Courier New', 'Liberation Mono', 'Cousine'],
      sizeAdjust: '99.98%',
      ascent: '100.52%',
      descent: '29.50%',
      lineGap: '0.00%',
      against: 'Liberation Mono',
    },
  },
  {
    out: 'app/fonts/deeplink-clinic.css',
    usedBy:
      'app/routes/deeplink.tsx (the whole microsite: Geist for every word and Geist Mono for the eyebrows, figures, readouts and the rail; both Latin files are preloaded)',
    // swap, over metric-matched local stand-ins, so a late arrival changes the letterforms and nothing else.
    sources: [
      { pkg: '@fontsource-variable/geist', css: ['wght.css'], family: 'Geist', display: 'swap' },
      { pkg: '@fontsource-variable/geist-mono', css: ['wght.css'], family: 'Geist Mono', display: 'swap' },
    ],
    fallback: [
      {
        family: 'Geist Fallback',
        local: ['Arial', 'Helvetica Neue', 'Helvetica', 'Liberation Sans', 'Roboto'],
        sizeAdjust: '105.50%',
        ascent: '95.26%',
        descent: '27.96%',
        lineGap: '0.00%',
      },
      {
        family: 'Geist Mono Fallback',
        local: ['Courier New', 'Liberation Mono', 'Cousine'],
        sizeAdjust: '99.98%',
        ascent: '100.52%',
        descent: '29.50%',
        lineGap: '0.00%',
        against: 'Liberation Mono',
      },
    ],
  },
  {
    out: 'app/fonts/elections.css',
    usedBy:
      'app/routes/elections.tsx (RMH Elections, the returns edition: Libre Franklin headline and UI, PT Serif reading text, Space Mono data; the Libre Franklin Latin file is preloaded)',
    sources: [
      { pkg: '@fontsource-variable/libre-franklin', css: ['wght.css'], family: 'Libre Franklin' },
      { pkg: '@fontsource/pt-serif', css: ['400.css', '400-italic.css', '700.css'], family: 'PT Serif', latinOnly: true },
      { pkg: '@fontsource/space-mono', css: ['400.css', '700.css'], family: 'Space Mono' },
    ],
  },
  {
    out: 'app/fonts/rmh-cars.css',
    usedBy:
      'app/routes/rmh-cars.tsx (Marcellus and Marcellus SC display, Lora text, DM Mono 400 and 500 figures: the whole RMH Cars Royal Mews microsite, pages and apps, one scheme; the Marcellus SC and Lora Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource/marcellus', css: ['400.css'], family: 'Marcellus' },
      { pkg: '@fontsource/marcellus-sc', css: ['400.css'], family: 'Marcellus SC' },
      { pkg: '@fontsource-variable/lora', css: ['wght.css', 'wght-italic.css'], family: 'Lora' },
      { pkg: '@fontsource/dm-mono', css: ['400.css', '500.css'], family: 'DM Mono', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/dc-chrome.css',
    usedBy:
      'app/routes/rmh-datacenter.tsx (IBM Plex Mono 400, 400 italic and 600: the bar, the patch-panel menu and footer, and every page’s figures; the 600 Latin file is preloaded)',
    sources: [{ pkg: '@fontsource/ibm-plex-mono', css: ['400.css', '600.css', '400-italic.css'], family: 'IBM Plex Mono' }],
  },
  {
    out: 'app/fonts/dc-display.css',
    usedBy:
      'app/routes/rmh-datacenter.tsx (Anybody, weight and width axes: the one display face of the whole site, each page choosing its own width; the Latin file is preloaded)',
    sources: [{ pkg: '@fontsource-variable/anybody', css: ['wdth.css'], family: 'Anybody' }],
  },
  {
    out: 'app/fonts/dc-text.css',
    usedBy:
      'app/routes/rmh-datacenter.tsx (Atkinson Hyperlegible 400 and 700, upright and italic: the body and UI face of the whole site, Latin; the 400 Latin file is preloaded)',
    sources: [
      {
        pkg: '@fontsource/atkinson-hyperlegible',
        css: ['400.css', '700.css', '400-italic.css', '700-italic.css'],
        family: 'Atkinson Hyperlegible',
        latinOnly: true,
      },
    ],
  },
  {
    out: 'app/fonts/rmh-research.css',
    usedBy:
      'app/routes/rmh-research.tsx (the paper: Literata for every word; IBM Plex Mono 400 and 600, the typed hand, for identifiers, counts, dates, labels and the running head; Noto Naskh Arabic, second in both stacks, for Arabic; Formula, the two unmodified KaTeX faces, only for the pages not yet set on the paper; the upright Literata Latin file is preloaded)',
    // swap behind a metric-matched 'Literata Fallback': the text face is the whole page, and `optional` would set a
    // first visit in Times for the visit (design.md section 3). lib/__tests__/fouc-contract.test.ts holds the contract.
    sources: [
      { pkg: '@fontsource-variable/literata', css: ['wght.css', 'wght-italic.css'], family: 'Literata', display: 'swap' },
      // Only the elements set in var(--rr-formula) ask for it; unicode-range joins the two files as one family.
      { pkg: 'upstream/katex-formula', css: ['400.css'], family: 'Formula', display: 'swap' },
      // The typed hand: Latin, Latin Extended and Cyrillic only (the Vietnamese subset is not drawn here).
      { pkg: '@fontsource/ibm-plex-mono', css: ['400.css', '600.css'], family: 'IBM Plex Mono', display: 'swap', only: ['-latin-', '-cyrillic-'] },
      { pkg: '@fontsource-variable/noto-naskh-arabic', css: ['wght.css'], family: 'Noto Naskh Arabic', display: 'swap', only: ['-arabic-wght-'] },
    ],
    fallback: [
      // The numbers gen-font-metrics.ts --choice measured for Literata against Liberation Serif (Times New Roman).
      choiceFallback('literata', 'Literata Fallback', 'Liberation Serif'),
      // gen-font-metrics.ts --font ibm-plex-mono (Latin 400 against Liberation Mono, the metric clone of Courier New).
      {
        family: 'IBM Plex Mono Fallback',
        local: ['Courier New', 'Liberation Mono', 'Cousine'],
        sizeAdjust: '99.98%',
        ascent: '102.52%',
        descent: '27.50%',
        lineGap: '0.00%',
        against: 'Liberation Mono',
      },
    ],
  },
  {
    out: 'app/fonts/rmh-research-legacy.css',
    usedBy:
      'app/routes/rmh-research/psychology.tsx and the two reports (the folio sheet, components/rmh-research/legacy.css: Fraunces for display and text, JetBrains Mono for data; the upright Fraunces Latin file is preloaded on those three routes only)',
    sources: [
      { pkg: '@fontsource-variable/fraunces', css: ['opsz.css', 'opsz-italic.css'], family: 'Fraunces' },
      { pkg: '@fontsource-variable/jetbrains-mono', css: ['wght.css'], family: 'JetBrains Mono', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/app-wash.css',
    usedBy:
      'app/routes/rmhstudy.tsx, rmhtype.tsx, rmhbox.tsx, rmhtube.tsx and discord/rmhbox.tsx (the wash scheme, components/shared/app-wash.css: Newsreader is the title face of RMH Study and RMH Type, Fraunces of RMH Box and RMH Tube; with the site’s body and mono faces each app sets three families, and a face downloads only on the app that sets it)',
    sources: [
      { pkg: '@fontsource-variable/fraunces', css: ['opsz.css'], family: 'Fraunces' },
      { pkg: '@fontsource-variable/newsreader', css: ['wght.css'], family: 'Newsreader' },
    ],
  },
  {
    out: 'app/fonts/rebar-rutabaga.css',
    usedBy:
      'app/routes/rebar-rutabaga.tsx (Alegreya sets the reading text of the whole banquet site and Besley, a Clarendon, its display lines at a weight per page; both Latin files are preloaded; UnifrakturMaguntia is for the wordmark ampersand only)',
    sources: [
      { pkg: '@fontsource-variable/alegreya', css: ['wght.css', 'wght-italic.css'], family: 'Alegreya' },
      { pkg: '@fontsource-variable/besley', css: ['wght.css', 'wght-italic.css'], family: 'Besley', latinOnly: true },
      { pkg: '@fontsource/unifrakturmaguntia', css: ['400.css'], family: 'UnifrakturMaguntia' },
      // The maximalist redesign (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md): Bagel Fat One
      // is the chrome's shouting face; the three after it set only the error and not-found page, which renders inside
      // the shell, so their rules live here and their files download only when that page is shown.
      { pkg: '@fontsource/bagel-fat-one', css: ['400.css'], family: 'Bagel Fat One', latinOnly: true },
      { pkg: '@fontsource/bungee-spice', css: ['400.css'], family: 'Bungee Spice', latinOnly: true },
      { pkg: '@fontsource/rubik-puddles', css: ['400.css'], family: 'Rubik Puddles', latinOnly: true },
      { pkg: '@fontsource/rubik-maze', css: ['400.css'], family: 'Rubik Maze', latinOnly: true },
    ],
  },
  // RMH Research's remaining per-page faces (chunk 2 of the site scheme removes them): linked only by that page's route.
  // RMHHomes (docs/superpowers/specs/2026-12-07-homes-site-scheme.md): one site scheme. The layout sheet carries both
  // faces of the site (Familjen Grotesk for text, Sofia Sans Extra Condensed for figures); the per-page faces are gone.
  {
    out: 'app/fonts/homes.css',
    usedBy: 'app/routes/homes.tsx (Familjen Grotesk: the wordmark, headings and all text; Sofia Sans Extra Condensed: prices, lot numbers and big figures; both Latin files are preloaded)',
    sources: [
      { pkg: '@fontsource-variable/familjen-grotesk', css: ['wght.css'], family: 'Familjen Grotesk' },
      { pkg: '@fontsource-variable/sofia-sans-extra-condensed', css: ['wght.css'], family: 'Sofia Sans Extra Condensed' },
    ],
  },
  // RMH Deadlock (app/fonts/deadlock.css) sets Valve's own two faces, which are not on Fontsource: that sheet is
  // written by hand and swaps behind metric-matched fallbacks (scripts/gen-font-metrics.ts).
  // Rebar & Rutabaga, the maximalist redesign (2026-12-17): each page links its own sheet of clashing display faces.
  {
    out: 'app/fonts/rr-index.css',
    usedBy: 'app/routes/rebar-rutabaga/index.tsx only (the maximalist redesign: Bungee Shade, Rubik Wet Paint, Gloock, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/bungee-shade', css: ['400.css'], family: 'Bungee Shade', latinOnly: true },
      { pkg: '@fontsource/rubik-wet-paint', css: ['400.css'], family: 'Rubik Wet Paint', latinOnly: true },
      { pkg: '@fontsource/gloock', css: ['400.css'], family: 'Gloock', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-menu.css',
    usedBy: 'app/routes/rebar-rutabaga/menu/index.tsx only (the maximalist redesign: Shrikhand, Major Mono Display, Bodoni Moda, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/shrikhand', css: ['400.css'], family: 'Shrikhand', latinOnly: true },
      { pkg: '@fontsource/major-mono-display', css: ['400.css'], family: 'Major Mono Display', latinOnly: true },
      { pkg: '@fontsource-variable/bodoni-moda', css: ['opsz.css', 'opsz-italic.css'], family: 'Bodoni Moda', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-course.css',
    usedBy: 'app/routes/rebar-rutabaga/menu/$course.tsx only (the maximalist redesign: Rampart One, Syne Mono, Climate Crisis, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/rampart-one', css: ['400.css'], family: 'Rampart One', latinOnly: true },
      { pkg: '@fontsource/syne-mono', css: ['400.css'], family: 'Syne Mono', latinOnly: true },
      { pkg: '@fontsource-variable/climate-crisis', css: ['year.css'], family: 'Climate Crisis', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-house.css',
    usedBy: 'app/routes/rebar-rutabaga/house.tsx only (the maximalist redesign: Monoton, VT323, Abril Fatface, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/monoton', css: ['400.css'], family: 'Monoton', latinOnly: true },
      { pkg: '@fontsource/vt323', css: ['400.css'], family: 'VT323', latinOnly: true },
      { pkg: '@fontsource/abril-fatface', css: ['400.css'], family: 'Abril Fatface', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-kitchen.css',
    usedBy: 'app/routes/rebar-rutabaga/kitchen.tsx only (the maximalist redesign: Rye, Bowlby One, Courier Prime, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/rye', css: ['400.css'], family: 'Rye', latinOnly: true },
      { pkg: '@fontsource/bowlby-one', css: ['400.css'], family: 'Bowlby One', latinOnly: true },
      { pkg: '@fontsource/courier-prime', css: ['400.css', '700.css'], family: 'Courier Prime', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-rooms.css',
    usedBy: 'app/routes/rebar-rutabaga/rooms.tsx only (the maximalist redesign: Cinzel Decorative, Syncopate, Codystar, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/cinzel-decorative', css: ['400.css', '700.css', '900.css'], family: 'Cinzel Decorative', latinOnly: true },
      { pkg: '@fontsource/syncopate', css: ['400.css', '700.css'], family: 'Syncopate', latinOnly: true },
      { pkg: '@fontsource/codystar', css: ['400.css'], family: 'Codystar', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-cellar.css',
    usedBy: 'app/routes/rebar-rutabaga/cellar.tsx only (the maximalist redesign: Pirata One, Rubik Glitch, Nabla, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/pirata-one', css: ['400.css'], family: 'Pirata One', latinOnly: true },
      { pkg: '@fontsource/rubik-glitch', css: ['400.css'], family: 'Rubik Glitch', latinOnly: true },
      { pkg: '@fontsource/nabla', css: ['400.css'], family: 'Nabla', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-visit.css',
    usedBy: 'app/routes/rebar-rutabaga/visit.tsx only (the maximalist redesign: Rubik Mono One, Lobster, Limelight, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/rubik-mono-one', css: ['400.css'], family: 'Rubik Mono One', latinOnly: true },
      { pkg: '@fontsource/lobster', css: ['400.css'], family: 'Lobster', latinOnly: true },
      { pkg: '@fontsource/limelight', css: ['400.css'], family: 'Limelight', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-reservations.css',
    usedBy: 'app/routes/rebar-rutabaga/reservations.tsx only (the maximalist redesign: Ewert, Sancreek, Smokum, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/ewert', css: ['400.css'], family: 'Ewert', latinOnly: true },
      { pkg: '@fontsource/sancreek', css: ['400.css'], family: 'Sancreek', latinOnly: true },
      { pkg: '@fontsource/smokum', css: ['400.css'], family: 'Smokum', latinOnly: true },
    ],
  },
  {
    out: 'app/fonts/rr-private.css',
    usedBy: 'app/routes/rebar-rutabaga/private-dining.tsx only (the maximalist redesign: Pinyon Script, UnifrakturCook, Rubik Beastly, clashing display faces of that page; reading text stays Alegreya)',
    sources: [
      { pkg: '@fontsource/pinyon-script', css: ['400.css'], family: 'Pinyon Script', latinOnly: true },
      { pkg: '@fontsource/unifrakturcook', css: ['700.css'], family: 'UnifrakturCook', latinOnly: true },
      { pkg: '@fontsource/rubik-beastly', css: ['400.css'], family: 'Rubik Beastly', latinOnly: true },
    ],
  },
];

/** Is this `@font-face` block Fontsource's `latin` subset (not `latin-ext`)? */
const isPlainLatin = (block: string) => /-latin-(?:wght|wdth|opsz|full|year|\d+)[a-z-]*\.woff2/.test(block);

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
const CHOICE_GROUPS: Group[] = FONT_CATALOGUE.map((f) => ({
  out: `app/fonts/choice/${f.id}.css`,
  usedBy:
    f.id === DEFAULT_FONTS.main || f.id === DEFAULT_FONTS.mono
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
        if (src.only && !src.only.some((o) => b.includes(o))) continue;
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
  for (const f of [group.fallback ?? []].flat()) {
    faces.push(
      [
        `/* ${f.family}: metric-matched local fallback (scripts/gen-font-metrics.ts against ${f.against ?? 'Arial'}) */`,
        '@font-face {',
        `  font-family: '${f.family}';`,
        ...(f.style ? [`  font-style: ${f.style};`] : []),
        // A sheet whose faces are all `optional` keeps its fallback `optional` too (the FOUC contract reads every face).
        ...(group.sources.every((s) => (s.display ?? 'optional') === 'optional') ? ['  font-display: optional;'] : []),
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
      if (f.id !== DEFAULT_FONTS.mono) rules.push(`html[data-font-mono='${f.id}'] {\n  --site-font-mono: ${stack(f)};\n}`);
      continue;
    }
    if (f.id !== DEFAULT_FONTS.main) rules.push(`html[data-font-main='${f.id}'] {\n  --site-font-body: ${stack(f)};\n}`);
    // Reading names every text face, the default included: main may be another face while reading stays the default.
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
  const onlyByPkg = new Map<string, string[]>();
  for (const group of [...GROUPS, ...CHOICE_GROUPS]) {
    for (const src of group.sources) {
      if (src.latinOnly) latinOnlyPkgs.add(src.pkg);
      if (src.only) onlyByPkg.set(src.pkg, src.only);
      const set = wanted.get(src.pkg) ?? new Set<string>();
      src.css.forEach((c) => set.add(c));
      wanted.set(src.pkg, set);
    }
  }
  let files = 0;
  for (const [pkg, sheets] of wanted) {
    const from = join(ROOT, 'node_modules', pkg);
    const to = join(ROOT, VENDOR, pkg);
    // A face committed by hand (upstream/...) or vendored earlier and since uninstalled stays as it is.
    if (!existsSync(from) && (pkg.startsWith('upstream/') || existsSync(to))) continue;
    if (!existsSync(from)) throw new Error(`${pkg} is not installed: pnpm add -D ${pkg}, then re-run`);
    mkdirSync(join(to, 'files'), { recursive: true });
    for (const sheet of sheets) {
      cpSync(join(from, sheet), join(to, sheet));
      const css = readFileSync(join(from, sheet), 'utf8');
      for (const m of css.matchAll(/url\(\.\/files\/([^)]+\.woff2)\)/g)) {
        if (latinOnlyPkgs.has(pkg) && !isPlainLatin(m[0])) continue;
        if (onlyByPkg.has(pkg) && !onlyByPkg.get(pkg)!.some((o) => m[0].includes(o))) continue;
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
