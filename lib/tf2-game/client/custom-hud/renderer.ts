/**
 * Draws a custom HUD over the game with the HUD editor's own painter
 * (lib/tf2-hud/scene/paint.ts), fed by the live game.
 *
 *   const prepared = await prepareHud(loaded);        // files, fonts, textures, animations — all async
 *   const r = new CustomHudRenderer(canvas);
 *   r.setHud(prepared);                               // swaps only once everything is ready
 *   r.resize(cssW, cssH);                              // on resize only (never per frame)
 *   r.setPlacement(safeInsets, touchButtons);           // phones: inside the safe area, clear of the thumbs
 *   store.subscribe(() => r.update(store.getSnapshot()));   // the HUD store's ≤30 Hz publishes
 *
 * Per update it adapts the state (adapter.ts), starts the HUD animation events
 * the change implies (events.ts) and advances them, rebuilds only the panel
 * files whose inputs changed (scene.ts), and repaints only the screen areas
 * those files cover. No timers and no frame loop of its own: it runs inside
 * the store's publish, which the game's one frame loop drives.
 */

import { ensureBundledFonts, fontCss } from '@/lib/tf2-hud/assets/fonts';
import { ensureItemIcons } from './item-icons';
import { syncCustomFonts } from '@/lib/tf2-hud/assets/font-sync';
import { ImageStore, materialsChanged } from '@/lib/tf2-hud/assets/images';
import { animEnvFor, panelProps } from '@/lib/tf2-hud/anim/base';
import { AnimController } from '@/lib/tf2-hud/anim/controller';
import { manifestFiles, mergeScripts, parseAnimScript, type AnimScript } from '@/lib/tf2-hud/anim/parse';
import { animStyle, EMPTY_SNAPSHOT, snapshotOf, type AnimSnapshot, type StyleFor } from '@/lib/tf2-hud/anim/style';
import { DEFAULT_TEST_STATE, type TestState } from '@/lib/tf2-hud/fixtures';
import type { Rect, Screen } from '@/lib/tf2-hud/layout/geometry';
import { DEFAULT_LANGUAGE, languageFilePath, languageForSite, layeredTokens } from '@/lib/tf2-hud/localisation';
import { contentBytes } from '@/lib/tf2-hud/project/model';
import { baseCache } from '@/lib/tf2-hud/project/base-cache';
import { baseClosure, buildScene, embeddedFilesOf, HUD_LAYOUT_FILE } from '@/lib/tf2-hud/scene/build';
import { paintScene } from '@/lib/tf2-hud/scene/paint';
import type { Scene } from '@/lib/tf2-hud/scene/types';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { EMPTY_SCHEME, parseScheme, pickFont, type Scheme } from '@/lib/tf2-hud/scheme/scheme';
import { gameSurfaceDpr } from '@/lib/display-scale';
import { motionStill } from '@/lib/core/motion-still';
import type { HudState } from '../hud-state';
import { liveVars, toTestState } from './adapter';
import { ALL_INGAME_FILES, bindingsFor, EMBEDDED_INGAME_FILES, inGameFiles } from './bindings';
import { hudAnimEvents, hudAnimStops } from './events';
import { LIVE_FILES } from '../flow/live-files';
import { NO_TIMES, NO_UI, type ElementEnv, type HudUi, type HudUiTimes } from './elements';
import { ELEMENT_FILES, hudElements, CHAT_SCHEME_FILE } from './hud-elements';
import { MENU_FILES, MENU_SOURCE_FILES, readMenuText, SPECTATOR_FILE, type HudMenuKind } from './menus';
import { MOD_TEXTURES_FILE, modTextures, type HudIcon } from './mod-textures';
import { InGameScene, type SceneSource } from './scene';
import { HudMoments } from './moments';
import { roundElements } from './round';
import { HudFiles, type LoadedHud } from './source';

const SCHEME_FILE = 'resource/clientscheme.res';
const CORE_FILES = [SCHEME_FILE, 'resource/sourcescheme.res', HUD_LAYOUT_FILE] as const;
const ANIM_MANIFEST = 'scripts/hudanimations_manifest.txt';
/** Longest a HUD switch waits for textures before swapping anyway (missing ones draw the checkerboard). */
const PRELOAD_TIMEOUT_MS = 6000;

/** Safe-area insets in CSS px. */
export interface Insets {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

const NO_INSETS: Insets = {
  top: 0,
  right: 0,
  bottom: 0,
  left: 0,
};

/** A HUD with everything it draws already loaded. */
export interface PreparedHud {
  hud: LoadedHud;
  files: HudFiles;
  source: SceneSource;
  script: AnimScript | null;
  images: ImageStore;
  /** Called when a texture arrives after the swap (the renderer repaints). */
  onImage: (() => void) | null;
  /** Whose `onImage` the texture store calls: the newest of the versions sharing it (see `prepareHud`). */
  imageOwner: { current: PreparedHud | null };
  /** Others painting this HUD's textures (the HUD-driven menus): told when one arrives. */
  imageListeners: Set<() => void>;
  /** The menus drawn from the HUD's files: all of them, once their files are there (its own or the game's). */
  menus: ReadonlySet<HudMenuKind>;
  /** The spectator GUI's file is there. */
  drawsSpectator: boolean;
  /** The Engineer's building panels are drawn from their files. */
  drawsBuildings: boolean;
  /** `scripts/mod_textures.txt`: the kill feed's icons. */
  icons: ReadonlyMap<string, HudIcon>;
  /** `resource/chatscheme.res`: the chat's fonts and colours. */
  chatScheme: Scheme;
  /** TF2 language the `#Token`s read (`tf_<language>.txt`): the site's when the game ships it, else English. */
  language: string;
}

/** The site's locale, as the page declares it (`<html lang>`, set before paint). */
const siteLocale = (): string => (typeof document === 'undefined' ? 'en' : document.documentElement.lang || 'en');

/**
 * The HUD's `#Token` strings: its own `resource/*_<language>.txt`, then the game's localisation
 * (`resource/tf_<language>.txt`, then English) from the HUD base channel. The game's built-in
 * stand-ins go underneath (`CustomHudRenderer.setFallbackTokens`).
 */
export function hudStrings(hud: LoadedHud, language: string): Map<string, string> {
  const readHud = (p: string) => {
    const c = hud.overlay.get(p);
    return c ? contentBytes(c) : undefined;
  };
  const hudPaths = [...hud.overlay].filter(([, c]) => c).map(([p]) => p);
  return layeredTokens({
    language,
    readGame: (p) => baseCache.getBytes(p),
    readHud,
    hudPaths,
  });
}

const withTimeout = <T>(p: Promise<T>, ms: number): Promise<T | undefined> =>
  Promise.race([p, new Promise<undefined>((r) => setTimeout(() => r(undefined), ms))]);

/** A sample state per team, to find the textures a HUD can draw before it is shown. */
function sampleTests(): TestState[] {
  return [
    {
      ...DEFAULT_TEST_STATE,
      team: 'red',
    },
    {
      ...DEFAULT_TEST_STATE,
      team: 'blue',
    },
  ];
}

/** Whether a language file of the HUD's own (`resource/*.txt`) differs between two versions of it. */
export function stringsChanged(a: LoadedHud['overlay'], b: LoadedHud['overlay']): boolean {
  if (a === b) return false;
  const isText = (p: string) => /^resource\/[^/]+\.txt$/i.test(p);
  for (const [p, v] of b) if (isText(p) && a.get(p) !== v) return true;
  for (const p of a.keys()) if (isText(p) && !b.has(p)) return true;
  return false;
}

/** The files the panel files load in turn: `#base` files, and files the game loads into a panel. */
async function ensureLinked(files: HudFiles, from: readonly string[]): Promise<void> {
  const seen = new Set(from);
  for (let depth = 0; depth < 5; depth++) {
    const linked = new Set(baseClosure([...seen], files.readText));
    for (const f of seen) {
      const text = files.readText(f);
      if (text !== undefined) for (const e of embeddedFilesOf(text, PC_ENV)) linked.add(e);
    }
    const missing = [...linked].filter((f) => !seen.has(f));
    if (!missing.length) return;
    await files.ensure(missing);
    for (const f of missing) seen.add(f);
  }
}

/**
 * Load everything a HUD draws in game: its panel files, scheme, fonts, animations and textures. `previous`
 * is an earlier version of the same HUD (an edit a moment ago): what the edit did not touch — decoded
 * textures, the language files — carries over, so a keystroke is on screen in a few ms.
 */
export async function prepareHud(
  hud: LoadedHud,
  opts: {
    locale?: string;
    previous?: PreparedHud | null;
  } = {},
): Promise<PreparedHud> {
  const files = new HudFiles(hud.overlay);
  await baseCache.loadIndex();
  const language = languageForSite(opts.locale ?? siteLocale(), (p) => baseCache.has(p));
  // The game's language files come from the base whatever the HUD ships (its own only add to them).
  await baseCache.ensure([languageFilePath(DEFAULT_LANGUAGE), languageFilePath(language)]);
  await files.ensure([
    ...CORE_FILES,
    ...ALL_INGAME_FILES,
    ...EMBEDDED_INGAME_FILES,
    ...MENU_SOURCE_FILES,
    ...LIVE_FILES,
    ...ELEMENT_FILES,
    ANIM_MANIFEST,
  ]);
  await ensureLinked(files, [...ALL_INGAME_FILES, ...EMBEDDED_INGAME_FILES, ...MENU_SOURCE_FILES, ...LIVE_FILES]);
  const previous = opts.previous?.language === language ? opts.previous : null;
  const scripts = manifestFiles(files.readText(ANIM_MANIFEST));
  await files.ensure(scripts);

  const schemeText = files.readText(SCHEME_FILE);
  const scheme: Scheme = schemeText === undefined ? EMPTY_SCHEME : parseScheme(schemeText, PC_ENV);
  const source: SceneSource = {
    readText: readMenuText(files.readText),
    scheme,
    env: PC_ENV,
    minmode: false,
    strings:
      previous && !stringsChanged(previous.hud.overlay, hud.overlay)
        ? previous.source.strings
        : hudStrings(hud, language),
  };
  const parsed = scripts.map((f) => files.readText(f)).filter((t): t is string => t !== undefined);
  const script = parsed.length ? mergeScripts(parsed.map(parseAnimScript)) : null;

  const shared = previous && !materialsChanged(previous.hud.overlay, hud.overlay) ? previous : null;
  const imageListeners = shared?.imageListeners ?? new Set<() => void>();
  const imageOwner = shared?.imageOwner ?? { current: null };
  const prepared: PreparedHud = {
    hud,
    files,
    source,
    script,
    images: null as unknown as ImageStore,
    onImage: null,
    imageOwner,
    imageListeners,
    // A HUD that ships no copy of a file has the game's, exactly as in TF2.
    menus: new Set((Object.keys(MENU_FILES) as HudMenuKind[]).filter((k) => files.readText(MENU_FILES[k]) !== undefined)),
    drawsSpectator: files.readText(SPECTATOR_FILE) !== undefined,
    drawsBuildings: true,
    icons: modTextures(files.readText(MOD_TEXTURES_FILE)),
    chatScheme: parseScheme(files.readText(CHAT_SCHEME_FILE) ?? '', PC_ENV),
    language,
  };
  const images =
    shared?.images ??
    new ImageStore(
      files.readBytes,
      () => {
        imageOwner.current?.onImage?.();
        for (const l of imageListeners) l();
      },
      async (paths) => baseCache.ensure(await ensureItemIcons(paths)),
    );
  images.setLookup(files.readBytes);
  prepared.images = images;
  imageOwner.current = prepared;

  // Fonts first (the textures' decode does not need them), then every texture the HUD's in-game files name.
  await ensureBundledFonts();
  await syncCustomFonts(files.fontFiles(), scheme).catch(() => false);
  // The kill feed's sheets too: its first row has its icon.
  const paths = new Set<string>(['skull_tf', 'leaderboard_dominated'].flatMap((n) => [prepared.icons.get(`d_${n}`), prepared.icons.get(`dneg_${n}`), prepared.icons.get(n)].flatMap((i) => (i ? [i.path] : []))));
  for (const test of sampleTests()) {
    const scene = buildScene(
      {
        readText: files.readText,
        scheme,
        env: PC_ENV,
        screen: {
          w: 1920,
          h: 1080,
        },
        minmode: false,
        showHidden: true,
        forceShown: new Set(),
        forceHidden: new Set(),
        vars: new Map(),
        strings: source.strings,
        progress: 1,
        player: {
          playerClass: test.playerClass,
          team: test.team,
        },
      },
      ALL_INGAME_FILES,
    );
    for (const p of scene.images) paths.add(p);
  }
  const loading = images.preload([...paths]);
  // An edit shows at once; a texture it newly names paints when it arrives.
  if (!shared) await withTimeout(loading, PRELOAD_TIMEOUT_MS);
  return prepared;
}

/** Whether the HUD can be drawn at all: the files every panel needs came (the game's own, when it ships none). */
export const canDraw = (p: PreparedHud): boolean => CORE_FILES.every((f) => f === 'resource/sourcescheme.res' || p.files.readText(f) !== undefined);

/** `source` with the game's built-in stand-ins under its strings (the HUD's and the game's files win). */
export function withFallbackTokens(source: SceneSource, fallback: ReadonlyMap<string, string>): SceneSource {
  if (fallback.size === 0) return source;
  const strings = new Map(fallback);
  for (const [k, v] of source.strings) strings.set(k, v);
  return {
    ...source,
    strings,
  };
}

export interface RendererStats {
  updates: number;
  /** Updates that rebuilt at least one file / repainted something. */
  rebuilds: number;
  repaints: number;
  /** Files rebuilt in total. */
  filesRebuilt: number;
  /** Exponential moving averages and worst cases, ms. */
  buildMs: number;
  paintMs: number;
  worstBuildMs: number;
  worstPaintMs: number;
}

const ema = (prev: number, next: number) => (prev === 0 ? next : prev * 0.9 + next * 0.1);

const intersects = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

/** Merge overlapping rectangles (few: one or two per changed file). */
function mergeRects(rects: Rect[]): Rect[] {
  const out: Rect[] = [];
  for (const r of rects) {
    let cur = {
      ...r,
    };
    let merged = true;
    while (merged) {
      merged = false;
      for (let i = 0; i < out.length; i++) {
        if (intersects(out[i], cur)) {
          const o = out.splice(i, 1)[0];
          const x = Math.min(o.x, cur.x);
          const y = Math.min(o.y, cur.y);
          cur = {
            x,
            y,
            w: Math.max(o.x + o.w, cur.x + cur.w) - x,
            h: Math.max(o.y + o.h, cur.y + cur.h) - y,
          };
          merged = true;
          break;
        }
      }
    }
    out.push(cur);
  }
  return out;
}

export class CustomHudRenderer {
  private prepared: PreparedHud | null = null;
  private scene: InGameScene | null = null;
  private current: Scene | null = null;
  /** The canvas in CSS px. */
  private full: Screen = {
    w: 0,
    h: 0,
  };
  /** Where the HUD's virtual screen sits on the canvas: the safe area (notch, home indicator). */
  private insets: Insets = NO_INSETS;
  /** The touch controls' buttons on the canvas (CSS px), or none. */
  private reserve: readonly Rect[] | null = null;
  /** The HUD's screen: the canvas inside the insets. */
  private screen: Screen = {
    w: 0,
    h: 0,
  };
  private dpr = 1;
  private lastState: HudState | null = null;
  private prev: {
    state: HudState;
    test: TestState;
  } | null = null;
  private anim: AnimController | null = null;
  private snapshot: AnimSnapshot = EMPTY_SNAPSHOT;
  private styleFor: StyleFor | undefined;
  private fullPaint = true;
  readonly stats: RendererStats = {
    updates: 0,
    rebuilds: 0,
    repaints: 0,
    filesRebuilt: 0,
    buildMs: 0,
    paintMs: 0,
    worstBuildMs: 0,
    worstPaintMs: 0,
  };

  constructor(private readonly canvas: HTMLCanvasElement) {}

  get hud(): PreparedHud | null {
    return this.prepared;
  }

  /** What is on the canvas now and where its corner is (client/custom-hud/drawn.ts). */
  get drawn(): { scene: Scene; x: number; y: number } | null {
    return this.current && { scene: this.current, x: this.insets.left, y: this.insets.top };
  }

  private fallbackTokens: ReadonlyMap<string, string> = new Map();
  private ui: HudUi = NO_UI;
  private uiAt: HudUiTimes = NO_TIMES;
  /** When things happened; a change of HUD keeps them. */
  private readonly moments = new HudMoments();

  /** The Still motion setting, read as it is now. */
  private get still(): boolean {
    return motionStill();
  }

  /** What the page has open over the game. */
  setUi(ui: HudUi): void {
    const now = this.lastState?.now ?? 0;
    const was = this.ui;
    const at = { ...this.uiAt };
    if (!was.chat !== !ui.chat) at[ui.chat ? 'chatOpened' : 'chatClosed'] = now;
    if (was.menu && !ui.menu) {
      at.menuClosed = now;
      at.lastMenu = was.menu;
    }
    this.uiAt = at;
    this.ui = ui;
    if (this.lastState) this.update(this.lastState);
  }

  /**
   * The game's built-in stand-ins (in the player's language) for `#tokens` no language file defines —
   * the HUD's own files and the game's localisation (`hudStrings`) win over them.
   */
  setFallbackTokens(tokens: ReadonlyMap<string, string>): void {
    this.fallbackTokens = tokens;
    if (this.prepared && this.scene) {
      this.scene.setSource(this.sourceOf(this.prepared));
      this.fullPaint = true;
      if (this.lastState) this.update(this.lastState, true);
    }
  }

  /** The strings the HUD's labels and the game's run-time texts (bindings) read. */
  private strings: ReadonlyMap<string, string> = new Map();

  private sourceOf(prepared: PreparedHud): SceneSource {
    const source = withFallbackTokens(prepared.source, this.fallbackTokens);
    this.strings = source.strings;
    return source;
  }

  setHud(prepared: PreparedHud | null): void {
    if (this.prepared && this.prepared !== prepared) this.prepared.onImage = null;
    this.prepared = prepared;
    this.scene = prepared ? new InGameScene(this.sourceOf(prepared)) : null;
    this.prev = null;
    this.snapshot = EMPTY_SNAPSHOT;
    this.styleFor = undefined;
    this.anim = null;
    if (prepared?.script) {
      const env = animEnvFor(
        panelProps(ALL_INGAME_FILES, prepared.files.readText, PC_ENV, false),
        prepared.source.scheme,
      );
      this.anim = new AnimController(prepared.script, env);
    }
    if (prepared) prepared.onImage = () => this.repaintAll();
    this.fullPaint = true;
    if (this.lastState) this.update(this.lastState, true);
    else this.clear();
  }

  /** The game area changed size (CSS pixels). Reallocates the canvas only on a real change. */
  resize(cssW: number, cssH: number): void {
    const w = Math.max(1, Math.round(cssW));
    const h = Math.max(1, Math.round(cssH));
    const dpr = typeof window === 'undefined' ? 1 : gameSurfaceDpr(window);
    if (w === this.full.w && h === this.full.h && dpr === this.dpr) return;
    this.full = {
      w,
      h,
    };
    this.dpr = dpr;
    this.canvas.width = Math.round(w * dpr);
    this.canvas.height = Math.round(h * dpr);
    this.relayout();
  }

  /**
   * Phones: lay the HUD out inside the safe-area `insets` (as the game's own panels are), and move
   * panel files that would sit under a touch button (`reserve`, canvas CSS px) up above it. Re-lays
   * out only on a change.
   */
  setPlacement(insets: Insets, reserve: readonly Rect[] | null): void {
    const key = (r: readonly Rect[] | null) => (r ? r.map((x) => `${x.x},${x.y},${x.w},${x.h}`).join(';') : '');
    const same =
      insets.top === this.insets.top &&
      insets.right === this.insets.right &&
      insets.bottom === this.insets.bottom &&
      insets.left === this.insets.left &&
      key(reserve) === key(this.reserve);
    if (same) return;
    this.insets = {
      ...insets,
    };
    this.reserve = reserve
      ? reserve.map((r) => ({
          ...r,
        }))
      : null;
    this.relayout();
  }

  private relayout(): void {
    const { w, h } = this.full;
    const i = this.insets;
    this.screen = {
      w: Math.max(1, w - i.left - i.right),
      h: Math.max(1, h - i.top - i.bottom),
    };
    this.scene?.invalidate();
    this.fullPaint = true;
    if (this.lastState) this.update(this.lastState, true);
  }

  /** Repaint everything (a texture or font arrived). */
  repaintAll(): void {
    this.fullPaint = true;
    if (this.current) this.paint(this.current, null);
  }

  /** A new HUD snapshot from the store. Cheap when nothing the HUD shows changed. */
  update(state: HudState, force = false): void {
    this.lastState = state;
    const prepared = this.prepared;
    const scene = this.scene;
    if (!prepared || !scene || this.screen.w <= 1) return;
    const t0 = performance.now();
    this.stats.updates++;
    this.moments.observe(state);

    const test = toTestState(state);
    const now = t0 / 1000;
    const anim = this.anim;
    if (anim) {
      const next = {
        state,
        test,
      };
      for (const name of hudAnimStops(this.prev, next)) anim.stop(name);
      for (const name of hudAnimEvents(this.prev, next)) anim.fire(name, now);
      this.prev = next;
      if (anim.advance(now)) {
        this.snapshot = snapshotOf(anim);
        this.styleFor = animStyle(this.snapshot);
      }
    } else {
      this.prev = {
        state,
        test,
      };
    }

    // The scoreboard locks every other HUD element out (`LockRenderGroup`).
    const scores = this.ui.scores;
    const env: ElementEnv = {
      state,
      ui: this.ui,
      uiAt: this.uiAt,
      source: { ...prepared.source, strings: this.strings },
      chatScheme: prepared.chatScheme,
      icons: prepared.icons,
      screen: this.screen,
      textWidth: this.textWidth,
      images: prepared.images,
      anim: this.snapshot,
      still: this.still,
    };
    const bindings = bindingsFor(state, test, this.strings, {
      source: prepared.source,
      measure: this.measure,
      screen: this.screen,
      still: this.still,
      moments: this.moments,
      keys: this.ui.keys,
      pda: this.ui.pda,
    });
    const result = scene.build({
      files: scores
        ? []
        : inGameFiles(state, test, {
            buildings: prepared.drawsBuildings,
            spectator: prepared.drawsSpectator,
            moments: this.moments,
            pda: this.ui.pda,
          }),
      elements: scores ? [] : [...roundElements(env, this.moments), ...hudElements(env)],
      test,
      vars: liveVars(state, test),
      bindings,
      screen: this.screen,
      styleFor: this.styleFor,
      anim: this.snapshot,
      reserve: this.reserve
        ? this.reserve.map((r) => ({
            ...r,
            x: r.x - this.insets.left,
            y: r.y - this.insets.top,
          }))
        : null,
    });
    const t1 = performance.now();
    if (result.rebuilt > 0) {
      this.stats.rebuilds++;
      this.stats.filesRebuilt += result.rebuilt;
      this.stats.buildMs = ema(this.stats.buildMs, t1 - t0);
      this.stats.worstBuildMs = Math.max(this.stats.worstBuildMs, t1 - t0);
    }
    this.current = result.scene;
    if (this.fullPaint || force) this.paint(result.scene, null);
    else if (result.dirty.length) this.paint(result.scene, result.dirty);
  }

  private readonly advances = new Map<string, number>();

  /** A text's width in screen pixels, letter by letter in whole pixels as the painter sets it. */
  private textWidth: ElementEnv['textWidth'] = (text, f) => {
    const g = this.canvas.getContext('2d');
    if (!g) return Math.ceil(text.length * f.px * 0.5);
    const css = fontCss(f.fontName, f.px, f.weight, f.italic);
    let w = 0;
    let set = false;
    for (const ch of text) {
      const key = `${css}\u0001${ch}`;
      let a = this.advances.get(key);
      if (a === undefined) {
        if (!set) {
          g.save();
          g.font = css;
          g.fontKerning = 'none';
          set = true;
        }
        a = Math.round(g.measureText(ch).width);
        if (this.advances.size > 4000) this.advances.clear();
        this.advances.set(key, a);
      }
      w += a + (f.outline ? 2 : 0);
    }
    if (set) g.restore();
    return w;
  };

  /** A text's width in virtual units, in one of the HUD's scheme fonts. */
  private measure = (text: string, font: string | undefined): number => {
    const scheme = this.prepared?.source.scheme;
    const f = scheme && pickFont(scheme, font, 480);
    const g = f && this.canvas.getContext('2d');
    if (!f || !g) return text.length * 5;
    g.save();
    // Ten times the size, so whole-pixel rounding does not show.
    g.font = fontCss(f.def.name, f.px * 10, f.def.weight, false);
    const w = g.measureText(text).width / 10;
    g.restore();
    return w;
  };

  private clear(): void {
    const g = this.canvas.getContext('2d');
    g?.setTransform(1, 0, 0, 1, 0, 0);
    g?.clearRect(0, 0, this.canvas.width, this.canvas.height);
  }

  /** Paint `scene`, everywhere (`dirty` null) or only inside the changed areas. */
  private paint(scene: Scene, dirty: Rect[] | null): void {
    const prepared = this.prepared;
    const g = this.canvas.getContext('2d');
    if (!g || !prepared) return;
    const t0 = performance.now();
    const k = this.dpr;
    // The scene is in safe-area coordinates; the canvas is the whole game area.
    const ox = k * this.insets.left;
    const oy = k * this.insets.top;
    // Run-time content (3D models, avatars, lists) has no stand-in box in game: the editor's dashed placeholders stay out.
    const opts = {
      images: prepared.images,
      skipDynamic: () => true,
      hideMissing: true,
    };
    if (!dirty) {
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.clearRect(0, 0, this.canvas.width, this.canvas.height);
      g.setTransform(k, 0, 0, k, ox, oy);
      paintScene(g, scene, opts);
      this.fullPaint = false;
    } else {
      for (const r of mergeRects(dirty)) {
        // Whole device pixels, one pixel of margin for anti-aliased edges.
        const x0 = Math.max(0, Math.floor(r.x - 1));
        const y0 = Math.max(0, Math.floor(r.y - 1));
        const area: Rect = {
          x: x0,
          y: y0,
          w: Math.ceil(r.x + r.w + 1) - x0,
          h: Math.ceil(r.y + r.h + 1) - y0,
        };
        g.save();
        g.setTransform(k, 0, 0, k, ox, oy);
        g.beginPath();
        g.rect(area.x, area.y, area.w, area.h);
        g.clip();
        g.clearRect(area.x, area.y, area.w, area.h);
        paintScene(
          g,
          {
            ...scene,
            nodes: scene.nodes.filter((n) => n.shown && intersects(n.rect, area)),
          },
          opts,
        );
        g.restore();
      }
    }
    const ms = performance.now() - t0;
    this.stats.repaints++;
    this.stats.paintMs = ema(this.stats.paintMs, ms);
    this.stats.worstPaintMs = Math.max(this.stats.worstPaintMs, ms);
  }

  dispose(): void {
    if (this.prepared) this.prepared.onImage = null;
    this.prepared = null;
    this.scene = null;
    this.current = null;
  }
}
