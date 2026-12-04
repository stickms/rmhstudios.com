/**
 * Every number the flyover cites, frozen in Sprint 16 Wave 0 (`docs/autonomous/sprint-16/plan.md` §Constants). Each
 * carries the reference requirement (REF-Fnn / REF-Nnn in `reference/expo-mode-analysis.md`), the visual element
 * (Enn) or the owner / validation decision it comes from. Features cite these by name and never restate a value; a
 * change is an integration decision recorded in the plan.
 */

// ── The transition (REF-F10; owner O-16-4: the reference's timings, not the 360 ms cap) ──
/** The progress-driven lift and set-down, ms. */
export const TRANSITION_MS = 800;
/** The host layers' fade in when the flyover turns on, ms. */
export const FADE_IN_MS = 240;
/** The host layers' fade out when it turns off, ms. */
export const FADE_OUT_MS = 320;
/** Nothing rises during the first 35 % of the transition (280 ms), then everything rises over 520 ms. */
export const RISE_FROM = 0.35;
/** The flat chrome fades out over the first third of the transition. */
export const FADE_UNTIL = 1 / 3;

// ── The bend (REF-F14; phones gentler, Q8) ──
/** The far end of the curl stands this far up, degrees. */
export const FOLD_DEG = 80;
/** The exponential curl's sharpness: (e^(S·u) − 1) / (e^S − 1). */
export const SHARPNESS = 6.54;
export const FOLD_DEG_PHONE = 62;
export const SHARPNESS_PHONE = 5.2;
/** Ribbon floor tiles over the window. */
export const SEGMENTS = 64;
/** Planes are posed from scrollY − WINDOW_ABOVE·H to scrollY + WINDOW_BELOW·H (the reference's 5 H window). */
export const WINDOW_ABOVE = 3;
export const WINDOW_BELOW = 2;
/**
 * The curl runs over this many viewport heights behind the reading row. Was 2.6 in Wave 0; review of 02 set it to 1.0
 * (README V-32): at 2.6 the wall stood above the top of the screen for any camera that keeps the reading row legible.
 * Integration set it to 0.6 with the square reading window (READ_HALF 0.2, READ_TAPER 0.25): the window shows more of
 * the page above the reading row, so the wall must rise sooner to stand at the top of the screen (upright 0.80 at 1280
 * and 0.72 at 390 for the row at the top, scrolled; 02's rig asks 0.6).
 */
export const BEND_SPAN = 0.6;

// ── The camera (REF-F15) ──
/** Pitch on the flat page (identical to it), degrees. */
export const PITCH_FLAT = -90;
/** Pitch once settled, degrees. */
export const PITCH_SET = -30.2;
/** Field of view on the flat page and settled, degrees. */
export const FOV_FLAT = 50;
export const FOV_SET = 45;
/** Camera height, in viewport heights. */
export const CAM_HEIGHT = 1.015;
/** The focus (reading) row, in viewport heights from the top: desktop, phone (Q8). */
export const FOCUS = 0.5;
export const FOCUS_PHONE = 0.45;

// ── The reading lift (ours, 02 and 12; reshaped at integration, see docs/flyover.md "Reading comfort") ──
/**
 * The reading window: the sheet stands square to the settled camera (90° + PITCH_SET) from this many viewport heights
 * above the reading row down to it. Was a raised-cosine bump of half-width 0.22 H and 34°: a rigid plane is posed on the
 * chord between its ends, so a paragraph taller than the bump averaged the lift away (0.55 vertical scale measured).
 */
export const READ_HALF = 0.2;
/** Above the window the read part lies back into the floor over this many viewport heights, then curls into the wall. */
export const READ_TAPER = 0.25;
/** The reading window's slope, degrees: square to the settled camera (90 + PITCH_SET). */
export const READ_LIFT_DEG = 59.8;
/** Below the reading row the sheet leans back by this much more (degrees) over this many viewport heights, never toward the camera. */
export const READ_LEAN_DEG = 25;
export const READ_NEAR_SPAN = 0.5;
/** The post being read is foreshortened by no more than this (1 − 0.82 = 18 %). */
export const READ_MIN_SCALE = 0.82;
// ── Ink by distance (REF-F16: the reference's fog range, in viewport heights) ──
export const INK_NEAR = 11.3;
export const INK_FAR = 12.9;

// ── The grid floor (E2) and its pulses (E3) ──
/** Major columns across the strip width. */
export const GRID_MAJORS = 6;
/** Minor lines per major. */
export const GRID_MINORS = 10;
/** Lines closer than this on screen fade out, px. */
export const GRID_MIN_SPACING = 6;
/** Pulse speed, px/s. */
export const PULSE_SPEED = 495;
/** Pulse tail length, px. */
export const PULSE_TAIL = 300;

// ── Slabs (E6) and standing titles (E7) ──
/** A row's lift off the sheet, px; raised. */
export const SLAB_LIFT = 18;
export const SLAB_LIFT_RAISED = 34;
/** A title's lift, px, and its float above the strip, px. */
export const TITLE_LIFT = 34;
export const TITLE_FLOAT = 60;

// ── Keycaps (E8) and propped pictures (E9) ──
export const KEY_LIFT = 22;
export const KEY_TILT_DEG = 42;
export const KEY_DEPTH = 7;
/** The press spring: stiffness, and damping e^(−22 t). */
export const PRESS_STIFFNESS = 900;
export const PRESS_DAMPING = 22;
export const MEDIA_TILT_DEG = 35;
export const MEDIA_DEPTH = 14;

// ── Rulers (E11) and formulas (E14) ──
/** A ruler reading every this many document px. */
export const RULER_STEP = 500;
/** A formula every this many document px, offset from the strip by this many px. */
export const FORMULA_STEP = 700;
export const FORMULA_OFFSET = 110;

// ── Wireframe solids (E15) ──
/** One solid every this many document px. */
export const SOLID_STEP = 2000;
/** Float above the sheet and size, as fractions of the viewport height. */
export const SOLID_FLOAT = 0.11;
export const SOLID_SIZE = 0.23;

// ── Tumbling cubes (E16) ──
/** Patch size in cells, [columns, rows]. */
export const CUBE_PATCH: readonly [number, number] = [5, 4];
/** Pause between rolls, [min, max] s. */
export const CUBE_PAUSE: readonly [number, number] = [0.6, 2.4];
/** Share of odd (long) pauses. */
export const CUBE_ODD = 0.12;
/** Hover lean, degrees. */
export const CUBE_LEAN_DEG = 6;
/** Knocks per click, and their strength. */
export const CUBE_KNOCKS = 2;
export const CUBE_KNOCK = 0.35;

// ── The raise (E17; 12) ──
/**
 * How far a raised plane turns up about its base edge, degrees. Was 55 (Wave 0: the sheet lay at 0 to 34 degrees, so 55
 * stood a row up). With the reading window square to the camera (READ_LIFT_DEG) and the rest leaning back by at most
 * READ_LEAN_DEG, a row needs at most that much to face the reader; 55 turned a row in the window 45 degrees past facing,
 * shrank it to half its height and took it out from under the pointer, so the hover dropped it again and it flickered
 * (integration, `--case reading-lift`). 25 faces the rows below the reading row and tips those in the window 10 per cent
 * short of full height at most.
 */
export const RAISE_DEG = 25;
export const RAISE_MS = 350;
/** Share of a raise that settles away with scroll distance. */
export const RAISE_SETTLE = 0.9;

// ── The inspector (E18) ──
/** Hatching pitch on inspected walls, px. */
export const HATCH = 6;

// ── Wireframe models (E19) ──
/** One model every this many viewport heights, at this scale. */
export const MODEL_STEP = 1.25;
export const MODEL_SCALE = 0.65;

// ── Node graphs (E20) ──
export const GRAPH_STIFFNESS = 150;
export const GRAPH_DAMPING = 8.5;
export const GRAPH_KICK = 1.5;

// ── Glide (REF-F44) ──
/** Glide durations, s: a wheel notch, a trackpad stream, an in-page anchor. */
export const GLIDE_WHEEL_S = 0.75;
export const GLIDE_TRACKPAD_S = 0.1;
export const GLIDE_ANCHOR_S = 1.2;
/** Wheel events a second above which the input is taken for a trackpad. */
export const TRACKPAD_EVENTS_PER_S = 50;

// ── The run-out (REF-F39) ──
/** The run-out's time constant, s. */
export const RUNOUT_TAU = 0.8 / 6.93;

// ── The scheduler and measuring (REF-N05, REF-N03, REF-F08) ──
/** Frame dt is clamped to this, s. */
export const DT_MAX = 1 / 30;
/** Re-measure at most once per this while changes keep coming, ms; and otherwise, ms. */
export const REMEASURE_BUSY_MS = 80;
export const REMEASURE_IDLE_MS = 1000;
/** No first frame within this is a failure, ms. */
export const FIRST_FRAME_MS = 3000;
/** An element no taller than this many viewport heights is a plane (discovery stops descending). */
export const PLANE_MAX_H = 0.6;
/** V-1: a plane with any corner at homogeneous w ≤ NEAR_W is posed off stage. */
export const NEAR_W = 0.05;
/** ScrollDriver keyframes per plane across its window (48 when the midway error exceeds 1 px, V-1). */
export const SCROLL_SAMPLES = 24;
/** Ambient tick rate, Hz: fine pointer, and handheld or tier 1. */
export const AMBIENT_HZ: Readonly<{ fine: number; coarse: number }> = { fine: 30, coarse: 15 };
/** Ambient motion stops this long after the last input, ms (O-16-4, this design's idle timeout). */
export const AMBIENT_IDLE_MS = 20000;
/** A gesture that moved more than this swallows the following click, px. */
export const DRAG_SLOP = 8;

// ── Spine Run (REF-F40; 22) ──
export const GAME: Readonly<{
  cruise: number;
  min: number;
  max: number;
  accel: number;
  brake: number;
  steer: number;
  side: number;
  gravity: number;
  bounce: number;
  eatNode: number;
  eatWord: number;
  maxGrow: number;
  hop: number;
}> = {
  cruise: 700,
  min: 350,
  max: 1500,
  accel: 1200,
  brake: 2400,
  steer: 4000,
  side: 900,
  gravity: 6500,
  bounce: 0.6,
  eatNode: 0.05,
  eatWord: 0.035,
  maxGrow: 3.5,
  hop: 1.2,
};

// ── Browser storage (Wave 0 item 6; lines in lib/device-data/registry.ts) ──
export { FLYOVER_KEY } from './keys';
/** 01: sessionStorage, `'1'` after a failure in this tab (REF-F08). */
export const FLYOVER_FAILED_KEY = 'rmh-flyover-failed';
