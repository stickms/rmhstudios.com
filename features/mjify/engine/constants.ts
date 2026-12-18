/**
 * Every tunable number of MJify (design: docs/superpowers/specs/2026-12-06-mjify-design.md). A CONTRACT file: the
 * values are the architect's; change one only with the design. Numbers the Rust core needs are repeated in
 * features/mjify/core/src/consts.rs and marked [core] here.
 */

// ── Grid and solver ────────────────────────────────────────────────────────────────────────────────────────────
export const SIDE_MIN = 64;
export const SIDE_MAX = 256;
export const SIDE_DEFAULT = 128;
export const PROXIMITY_MIN = 0;
export const PROXIMITY_MAX = 50;
export const PROXIMITY_DEFAULT = 13;
/** PRNG seed of every solve (obamify's). */
export const SOLVER_SEED = 12345;
/** Swap attempts per generation per pixel. obamify uses 128; see the design, section 3. */
export const APP_SWAPS_PER_PIXEL = 32;
export const IDLE_SWAPS_PER_PIXEL = 12;
export const REFERENCE_SWAPS_PER_PIXEL = 128;
/** Generations (fast) or rows (optimal) per worker slice before it yields to its event loop. */
export const SOLVE_SLICE_FAST = 1;
export const SOLVE_SLICE_OPTIMAL = 1;
/** At most this many preview images per second are posted while solving. */
export const PREVIEW_MAX_PER_SECOND = 20;

// ── Images ─────────────────────────────────────────────────────────────────────────────────────────────────────
/** A picked image larger than this on either side is scaled down to fit (obamify's ensure_reasonable_size). */
export const MAX_SOURCE_SIDE = 512;
export const PREVIEW_SIDE = 128;
export const OVERLAP_SIDE = 64;
export const OVERLAP_BLUR_SIGMA = 1.5;
export const OVERLAP_BLEND = 0.5;
export const CROP_ZOOM_MIN = 1;
export const CROP_ZOOM_MAX = 5;
/** A default preset name is cut to this many characters (obamify's). */
export const NAME_MAX_CHARS = 20;
/** The name field's maxLength. */
export const NAME_INPUT_MAX = 32;
export const ACCEPTED_IMAGE_EXTENSIONS = '.png,.jpg,.jpeg,.webp';

// ── Sim [core] ─────────────────────────────────────────────────────────────────────────────────────────────────
/** Side of the sim's coordinate square on screen (obamify's web resolution; its force constants assume it). */
export const SIM_SPACE = 1024;
export const APP_DST_FORCE = 0.13;
export const SIM_STEP_MS = 1000 / 60;
/** A frame that arrives late runs at most this many catch-up steps. */
export const SIM_MAX_STEPS_PER_FRAME = 4;
/** The frame loop stops once the rest metric has been under this for SIM_REST_FRAMES frames... */
export const SIM_REST_EPSILON = 0.5;
export const SIM_REST_FRAMES = 10;
/** ...or after this long, whatever the metric says (animations always end). */
export const SIM_MAX_SECONDS = 45;

// ── Renderer ───────────────────────────────────────────────────────────────────────────────────────────────────
export const CONE_SEGMENTS = 12;
/** Cone radius in cells: a pixel further than this from every seed is left clear. */
export const CONE_RADIUS_CELLS = 4;
/** The canvas backing store is css size x min(devicePixelRatio, 2), capped at this many pixels a side. */
export const STAGE_MAX_BACKING = 1280;
export const STAGE_MAX_CSS = 640;

// ── GIF [core] ─────────────────────────────────────────────────────────────────────────────────────────────────
export const GIF_SIZE = 400;
export const GIF_FPS = 8;
export const GIF_MAX_FRAMES = 140;
/** A size-capped recording still runs to this many frames (obamify's GIF_MIN_FRAMES). */
export const GIF_MIN_FRAMES = 100;
export const GIF_MAX_BYTES = 10 * 1024 * 1024;
export const GIF_WARMUP_STEPS = 20;
export const GIF_STEPS_PER_FRAME = 7;
export const GIF_DELAY_CS = 8;
/** Frames encoded per worker slice. */
export const GIF_SLICE_FRAMES = 4;

// ── Drawing mode ───────────────────────────────────────────────────────────────────────────────────────────────
export const DRAW_SIDE = 128;
/** [core] Swap attempts per generation per pixel and the swap range of the drawing solver (obamify's). */
export const DRAW_SWAPS_PER_PIXEL = 128;
export const DRAW_RANGE = 32;
/** Brush colors, keys 1 to 5 (obamify's). */
export const DRAW_COLORS = [0x000000, 0x86d9e3, 0x383232, 0xd49976, 0x793025] as const;
export const DRAW_ALPHA = 0.5;
/** Brush reach in sim units at SIM_SPACE = 1024 (obamify's 30 / 50 / 10 at its native 2048). */
export const DRAW_BRUSH_BLACK = 15;
export const DRAW_BRUSH_COLOR = 25;
export const DRAW_BRUSH_FEATHER = 5;
/** dst_force of a painted cell: DRAW_FORCE_BASE + sqrt(strokeId * DRAW_FORCE_PER_STROKE). */
export const DRAW_FORCE_BASE = 0.05;
export const DRAW_FORCE_PER_STROKE = 0.004;
/** The blank canvas color (obamify's blank.png is white). */
export const DRAW_BLANK = 0xffffff;

// ── Idle takeover ──────────────────────────────────────────────────────────────────────────────────────────────
export const IDLE_PREP_AT_MS = 8000;
export const IDLE_START_AT_MS = 10_000;
export const IDLE_SIDE = 128;
export const IDLE_PROXIMITY = 13;
export const IDLE_DST_FORCE = 0.2;
export const IDLE_SOLVE_DEADLINE_MS = 2000;
export const IDLE_FADE_IN_MS = 250;
export const IDLE_FADE_OUT_MS = 150;
export const IDLE_RETURN_K = 0.22;
export const IDLE_RETURN_MAX_STEPS = 30;
/** Fragment-to-flat blend: mix = smoothstep(IDLE_MIX_START, IDLE_MIX_END, progress). */
export const IDLE_MIX_START = 0.15;
export const IDLE_MIX_END = 0.7;
/**
 * Datamosh (spec 8.4). Scrolling during a takeover does not end it: the overlay is a stale frame that the page's own
 * changes are encoded against. Each macroblock of IDLE_MOSH_BLOCK_CSS CSS pixels is compared, at one luma sample every
 * IDLE_MOSH_SAMPLE_CSS pixels, between where the page was and where it is under that block: under
 * IDLE_MOSH_SKIP_LUMA (mean absolute luma change, 0 to 255) the block keeps what it shows; otherwise its change is
 * added to the block's damage and it carries the picture along the scroll with the change drawn over it, until its
 * damage passes IDLE_MOSH_RESET_LUMA (times a fixed IDLE_MOSH_JITTER_MIN to IDLE_MOSH_JITTER_MIN + IDLE_MOSH_JITTER_SPAN
 * per block, so the reveal is ragged) and it resets to the live page. A block whose page the encoder has not seen (the
 * scroll brought it in from beyond the capture) is dragged along without a change drawn, wearing
 * IDLE_MOSH_DRAG_LUMA_PER_CSS of damage per CSS pixel scrolled: the smear runs on past the capture's edge.
 */
export const IDLE_MOSH_BLOCK_CSS = 16;
export const IDLE_MOSH_SAMPLE_CSS = 2;
export const IDLE_MOSH_SKIP_LUMA = 1.5;
/**
 * The skip threshold applies in full to a step of this many CSS pixels or more, and in proportion below: a 120 Hz
 * screen scrolls in half the steps of a 60 Hz one, and its smaller changes must not all fall under the threshold.
 */
export const IDLE_MOSH_SKIP_FULL_CSS = 8;
export const IDLE_MOSH_RESET_LUMA = 240;
export const IDLE_MOSH_JITTER_MIN = 0.5;
export const IDLE_MOSH_JITTER_SPAN = 1;
export const IDLE_MOSH_DRAG_LUMA_PER_CSS = 0.5;
/** How much of the page's change a carried block takes on per step (1: all of it). */
export const IDLE_MOSH_RESIDUAL_GAIN = 1;
/**
 * The mosh frame's side in device pixels: the capture's, at most IDLE_MOSH_DENSITY pixels per CSS pixel and at most
 * IDLE_MOSH_MAX_BACKING. Every scroll frame is two passes over it, so its area is the mosh's GPU cost: a glitch made of
 * 16-pixel blocks gives up nothing visible at 1.5 pixels per CSS pixel, and a 3x phone does a quarter of the work.
 */
export const IDLE_MOSH_DENSITY = 1.5;
export const IDLE_MOSH_MAX_BACKING = 1024;
/**
 * The page is captured again once scrolling has been still this long, so the next scroll knows the page below. A
 * capture is main-thread work (spec 8.2), so it waits for a real pause, and then for an idle moment.
 */
export const IDLE_MOSH_RECAPTURE_MS = 1000;
/** ...but only once the view has moved this share of the square's side since the capture it holds. */
export const IDLE_MOSH_RECAPTURE_SHIFT = 0.125;
export const IDLE_MIN_VIEWPORT = 320;
export const IDLE_MAX_FAILURES = 2;
export const IDLE_PREF_KEY = 'rmh-idle-mjify';
/**
 * Pages outside the site shell that are documents at rest: the games and apps catalog, every site the Ventures and
 * Services hubs link to, and a few standalone pages. Prefix match on the pathname.
 */
export const IDLE_STILL_SECTIONS = [
  '/games',
  '/rmh-capital',
  '/rmh-cars',
  '/homes',
  '/rmh-datacenter',
  '/rmh-research',
  '/rmh-pmc',
  '/adaptive-intelligence',
  '/deeplink',
  '/elections',
  '/rmh-fashion',
  '/rebar-rutabaga',
  '/rmhladder',
  '/med',
  '/design',
  '/black-lives-matter',
  '/rmhcode',
  '/rmexchange',
] as const;
/**
 * Pages that never take part: MJify itself, and pages that are a game, a live tool or a sign-in step even though a
 * still section or the shell contains them. Prefix match on the pathname.
 */
export const IDLE_SUPPRESSED_PATHS = [
  '/mjify',
  '/canvas',
  '/lights-out/b',
  '/lights-out/new',
  '/rmh-cars/drive',
  '/rmh-cars/ride',
  '/rmh-fashion/studio',
  '/med/ask',
  '/med/live',
  '/med/practice',
  '/rmhcode/auth',
  // A live order book: the exchange's front pages are documents, a trade screen is a tool.
  '/rmexchange/trade',
] as const;
export const CAPTURE_MAX_NODES = 1500;
/** The clone yields to the event loop after this many elements. */
export const CAPTURE_YIELD_EVERY = 20;
/** modern-screenshot's wait for unloaded <img>/<video> in the live page. */
export const CAPTURE_MEDIA_TIMEOUT_MS = 1500;
/**
 * A capture that has not finished by now gives up. The library waits without a limit for a `<video>` it reloads to
 * seek, and a video with nothing to reload (a stream) never does.
 */
export const CAPTURE_DEADLINE_MS = 15_000;
/**
 * A browser applies a font embedded in an SVG image a task after the image first needs it, so the first draw of a
 * capture is in the fallback font. Each capture is drawn again this long after its first draw.
 */
export const CAPTURE_REDRAW_MS = 20;
/** Images from other origins are redrawn from the site's image proxy: at most this many per capture, largest first. */
export const CAPTURE_PROXY_MAX = 12;
/** How long a capture waits for its proxied images, counted from its start. Later ones stay blank. */
export const CAPTURE_PROXY_TIMEOUT_MS = 1200;
/** Proxied images kept as data URLs for the next capture on the same page load. */
export const CAPTURE_PROXY_CACHE_MAX = 24;
/** The overlay's z-index (declared in app/globals/tokens-themes.css). */
export const IDLE_Z_INDEX = 'var(--z-idle-takeover)';
export const CAPTURE_MAX_LAYERS = 8;
/** Elements the capture's discovery pass will read before it declines the page. */
export const CAPTURE_MAX_SCAN = 20_000;
/** Boxes outside the square one capture looks through for a box that is in it, before it declines the page. */
export const CAPTURE_MAX_REACH = 40_000;
/** The SVG definitions (gradients, patterns, filters) one capture copies in from outside the subtree it clones. */
export const CAPTURE_MAX_DEFINITIONS = 64;
/** The boxes whose `::first-letter` one capture reproduces. */
export const CAPTURE_MAX_FIRST_LETTERS = 64;
/** The form fields whose placeholder or file button one capture reproduces. */
export const CAPTURE_MAX_CONTROL_PARTS = 64;
/**
 * The capture is drawn at the screen's own pixel ratio, where a copy laid out at that zoom lands on the pixels the page
 * does; these two bound its cost on a very dense or very large screen, where it is drawn coarser instead.
 */
export const CAPTURE_MAX_SIDE = 2304;
export const CAPTURE_MAX_SCALE = 3;

// ── Storage ────────────────────────────────────────────────────────────────────────────────────────────────────
export const IDB_STORE = 'presets';
export const HAS_MJIFIED_KEY = 'rmh-mjify-once';
export const FILE_PREFIX_FORWARD = 'mjify_';
export const FILE_PREFIX_REVERSE = 'unmjify_';
