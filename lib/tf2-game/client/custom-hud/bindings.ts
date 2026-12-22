/**
 * What the game decides about a custom HUD's panels, frame by frame: which
 * panel files are on screen, which panels inside them are visible, how full
 * each bar is, and the text the game writes into labels at run time.
 *
 * The HUD editor already answers the first three for its preview
 * (`gateFor` / `progressFor` in lib/tf2-hud/game-state.ts, from a TestState);
 * the in-game HUD starts from exactly those answers and only adds what the
 * live game knows and the editor's fixtures cannot (the ammo panel's clip vs.
 * no-clip labels, the round's clocks and win panel in round.ts …). `.res` values are only ever read as data.
 */

import { gateFor, progressFor } from '@/lib/tf2-hud/game-state';
import { FILL_KEY, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import type { TestState } from '@/lib/tf2-hud/fixtures';
import type { HudState } from '../hud-state';
import { SPECTATOR_FILE, SPECTATOR_TARGET_FILE } from './menus';
import { deathBindings } from './death-panels';
import type { HudMoments } from './moments';
import { ROUND_EMBEDDED_FILES, ROUND_FILES, roundHud } from './round';
import { mvmBindings, MVM_CURRENCY_FILE, MVM_EMBEDDED_FILES, MVM_STATUS_FILE } from './mvm';
import { fileProps, meterBindings, METER_FILES, meterPanels } from './item-meter-panels';
import { buildingBindings, SAPPER_FILE } from './building-panels';
import { bonusImage, DISGUISE_FILE, healthPanel, MEDIC_FILE, playerBindings, showsCharge } from './player-panels';
import { HEAD_FILE, TARGET2_FILE, TARGET_FILE, targetBindings } from './target-panels';
import { iconDrawing, iconOverride } from './icon-panels';
import { PDA_FILES, pdaBindings, pdaFile } from './pda-menus';
import type { HudPda } from './elements';
import type { Drawing } from './draw';
import type { SceneSource } from './scene';

const ui = (name: string) => `resource/ui/${name}.res`;

/** Files every class shows while alive and on a team. */
export const PLAYER_FILES = [ui('hudplayerclass'), ui('hudplayerhealth'), ui('hudammoweapons')] as const;
export const ENGINEER_FILES = [
  ui('hudaccountpanel'),
  ui('hud_obj_sentrygun'),
  ui('hud_obj_dispenser'),
  ui('hud_obj_tele_entrance'),
  ui('hud_obj_tele_exit'),
] as const;
/**
 * The freeze cam's card. Its `FreezePanelHealth` (`CTFFreezePanelHealth`) loads
 * `freezepanelkillerhealth.res` into itself at run time; the scene builder nests it there
 * (`embeddedFileFor` in lib/tf2-hud/scene/build.ts), in game and in the editor alike.
 */
export const FREEZE_FILES = [ui('freezepanel_basic')] as const;
/** Panel files other panels load into themselves (fetched with the HUD, never drawn on their own). */
export const EMBEDDED_INGAME_FILES: readonly string[] = [
  ui('freezepanelkillerhealth'),
  ui('spectatorguihealth'),
  ...MVM_EMBEDDED_FILES,
  ...PDA_FILES.slice(3),
  ...ROUND_EMBEDDED_FILES,
];

/** Every file the in-game HUD can draw (the loader fetches these up front, so switching class never waits). */
export const ALL_INGAME_FILES: readonly string[] = [
  ...PLAYER_FILES,
  ...ENGINEER_FILES,
  MEDIC_FILE,
  DISGUISE_FILE,
  SAPPER_FILE,
  ...METER_FILES,
  ...ROUND_FILES,
  ...FREEZE_FILES,
  TARGET_FILE,
  TARGET2_FILE,
  HEAD_FILE,
  MVM_STATUS_FILE,
  MVM_CURRENCY_FILE,
  ...PDA_FILES.slice(0, 3),
];

/**
 * The panel files on screen for this state, in the order they paint (the
 * editor's "Gameplay HUD" page order, then objectives, then round panels).
 */
/** Which optional groups the canvas draws (the rest stay the game's own panels). */
export interface InGameOptions {
  /**
   * The Engineer's building panels (`hud_obj_*.res`). The base pack lacks most of their textures, so
   * they are drawn from the HUD only when it customises them; otherwise the game's own status panel
   * stays (placed by the HUD's `BuildingStatus_Engineer`).
   */
  buildings?: boolean;
  /**
   * The spectator GUI (`spectator.res`, and the watched player's target ID) while dead or spectating.
   * Drawn only for a HUD that customises `spectator.res`; otherwise the game's own respawn text stays.
   */
  spectator?: boolean;
  /** When things happened, for the panels that stay a while. */
  moments?: HudMoments;
  /** The PDA menu that is up. */
  pda?: HudPda | null;
}

export function inGameFiles(
  state: HudState,
  test: TestState,
  opts: InGameOptions = {
    buildings: true,
  },
): string[] {
  const out: string[] = [];
  const local = state.local;
  const playing = !!local && local.team >= 2 && local.cls > 0;
  if (playing && local) {
    if (local.alive) {
      out.push(...PLAYER_FILES);
      if (test.playerClass === 'engineer') {
        out.push(ENGINEER_FILES[0]);
        if (opts.buildings) out.push(...ENGINEER_FILES.slice(1));
      }
      if (showsCharge(local)) out.push(MEDIC_FILE);
      // The disguise panel is up while disguised (the editor shows it for any Spy).
      if (test.playerClass === 'spy' && local.conditions.disguised) out.push(DISGUISE_FILE);
      if (opts.buildings && local.sapper) out.push(SAPPER_FILE);
      out.push(...meterPanels(local).files);
    }
  }
  // Both leave the freeze cam's picture alone; the credits stay up while dead.
  if (state.mvm && !state.freezecam) {
    if (playing) out.push(MVM_CURRENCY_FILE);
    out.push(MVM_STATUS_FILE);
  }
  if (local?.alive || (local && local.team < 2)) out.push(...targetBindings(state, NO_STRINGS, undefined).files);
  out.push(...roundHud(state, { moments: opts.moments }).files);
  if (playing && local && !local.alive && state.freezecam) out.push(...FREEZE_FILES);
  // CTFSpectatorGUI: while dead (after the freeze cam) or watching as a spectator.
  if (opts.spectator && local && (!local.alive || local.team < 2) && !(playing && state.freezecam)) {
    out.push(SPECTATOR_FILE);
    if (local.spectating) out.push(SPECTATOR_TARGET_FILE);
  }
  const menu = pdaFile(state, opts.pda);
  if (menu) out.push(menu);
  return [...new Set(out)];
}

const baseOf = (file: string): string =>
  file
    .slice(file.lastIndexOf('/') + 1)
    .replace(/\.res$/i, '')
    .toLowerCase();

const NO_STRINGS: ReadonlyMap<string, string> = new Map();
const METER_BASES: ReadonlySet<string> = new Set(METER_FILES.map(baseOf));

export interface Bindings {
  /** `host`: the file `file` is loaded into, when it is a panel's own (a health cross). */
  gate: (file: string, name: string, host?: string) => boolean | undefined;
  progressFor: (file: string, name: string) => number | undefined;
  /**
   * What the game sets on a panel at run time (by its key path in its file): a label's text, the image
   * its code draws (the health cross and its fill). Undefined keeps the file's own keys.
   */
  overridesFor: (file: string, keyPath: readonly string[], host?: string) => Readonly<Record<string, string>> | undefined;
  /** Panel files the game loads into a panel (the wave's robot icons, the tanks). */
  embeds?: (file: string, name: string) => readonly SceneEmbed[] | undefined;
  /** `%variables%` on top of the live ones. */
  vars?: ReadonlyMap<string, string>;
  /** One file's own variables (its panel's dialog variables), over all others. */
  varsFor?: (file: string) => ReadonlyMap<string, string> | undefined;
  /** The `if_…` blocks that apply. */
  conditions?: ReadonlySet<string>;
  /** Those of one file only. */
  conditionsFor?: (file: string) => readonly string[] | undefined;
  /** What the game's code paints over a panel of a file (draw.ts). */
  draw?: (file: string, name: string) => Drawing | undefined;
}

/** What the layouts the code computes read: the HUD's files, and how wide a text is in virtual units. */
export interface BindingsSource {
  source: SceneSource;
  measure?: (text: string, font: string | undefined) => number;
  /** The canvas, for the places the code computes in real pixels. */
  screen?: { w: number; h: number };
  /** Still motion: nothing flashes. */
  still?: boolean;
  /** When things happened (moments.ts). */
  moments?: HudMoments;
  /** The key bound to each action, as the HUD names it; null on touch. */
  keys?: ReadonlyMap<string, string> | null;
  /** The PDA menu that is up. */
  pda?: HudPda | null;
}

const frac = (n: number, d: number) => (d > 0 ? Math.max(0, Math.min(1, n / d)) : 0);

export function bindingsFor(
  state: HudState,
  test: TestState,
  strings: ReadonlyMap<string, string> = new Map(),
  src?: BindingsSource,
): Bindings {
  const mvm = src ? mvmBindings(state, src.source, undefined, src) : null;
  const round = roundHud(state, { ...src, strings });
  const meters = meterBindings(state, src?.source);
  const buildings = buildingBindings(state, src?.source, src?.screen, src?.still);
  const player = playerBindings(state, src?.source, src?.screen, src?.still);
  const targets = targetBindings(state, strings, src);
  const death = deathBindings(state, strings, src);
  const pda = pdaBindings(state, src?.pda, src?.keys);
  const gate = gateFor(test);
  const progress = progressFor(test);
  const local = state.local;
  const ammoKind = local?.ammo.kind ?? 'none';

  return {
    embeds: (file, name) =>
      mvm?.embeds(file, name) ?? round.embeds(file, name.toLowerCase()) ?? pda.embeds(file, name.toLowerCase()),
    vars: new Map([...(mvm?.vars ?? []), ...round.vars]),
    varsFor: (file) => meters.vars(file) ?? buildings.vars(file) ?? player.vars(file) ?? pda.vars(file),
    draw: (file, name) => buildings.draw(file, name) ?? mvm?.draw(file, name) ?? round.draw(file, name) ?? iconDrawing(src?.source, file, name),
    conditions: new Set([...(mvm ? ['if_mvm'] : []), ...round.conditions]),
    conditionsFor: round.conditionsFor,
    gate(file, rawName, host = file) {
      const base = baseOf(file);
      const n = rawName.toLowerCase();
      const own = mvm?.gate(file, rawName);
      if (own !== undefined) return own;
      const objective = round.gate(file, n);
      if (objective !== undefined) return objective;
      if (METER_BASES.has(base)) return meters.gate(file, n);
      const part =
        pda.gate(file, n) ??
        buildings.gate(file, n) ?? targets.gate(file, n) ?? healthGate(host, n) ?? player.gate(file, n, host) ?? death.gate(file, n);
      if (part !== undefined) return part;
      if (base === 'hudcurrencyaccount' && n === 'currencystatuspanel') return !!mvm;
      if (base === 'hudammoweapons') {
        // CTFHudWeaponAmmo: a clip weapon shows clip + reserve, a reserve-only weapon one number, melee nothing.
        if (ammoKind === 'none') return false;
        if (n.startsWith('ammoinclip') || n.startsWith('ammoinreserve')) return ammoKind === 'clip';
        if (n.startsWith('ammonoclip')) return ammoKind === 'reserve-only';
      }
      if (base === 'freezepanelkillerhealth') {
        const building = state.freezecam?.kind === 'object';
        if (n === 'buildingstatushealthimagebg') return building;
        if (n === 'playerstatushealthimagebg') return !building;
      }
      if (base === 'cspectatortargetid') {
        // CSpectatorTargetID: the watched player's team background and health; no avatar, item or streak.
        const spec = local?.spectating;
        // The element itself (hudlayout.res starts it hidden; the game shows it while someone is watched).
        if (n === 'cspectatortargetid') return !!spec;
        if (n === 'targetidbg') return false;
        if (n === 'targetidbg_spec_blue') return spec?.team === 3;
        if (n === 'targetidbg_spec_red') return spec?.team === 2;
        if (n === 'spectatorguihealth') return !!spec;
        if (n === 'ammoicon' || n === 'killstreakicon' || n === 'moveablesubpanel' || n === 'avatarimage') return false;
      }
      return gate(file, rawName);
    },
    progressFor(file, rawName) {
      const n = rawName.toLowerCase();
      const meter = meters.progress(file, n) ?? buildings.progress(file, n) ?? player.progress(file, n) ?? round.progress(file, n);
      if (meter !== undefined) return meter;
      return progress(file, rawName);
    },
    overridesFor(file, keyPath, host = file): Readonly<Record<string, string>> | undefined {
      const base = baseOf(file);
      const n = keyPath[keyPath.length - 1]?.toLowerCase() ?? '';
      const own = mvm?.overrides(file, n) ??
        meters.overrides(file, n) ??
        buildings.overrides(file, n) ??
        targets.overrides(file, n) ??
        healthOverrides(file, host, n) ??
        player.overrides(file, n, host) ??
        death.overrides(file, n);
      if (own) return own;
      const objective = round.overrides(file, n, keyPath[keyPath.length - 2]?.toLowerCase() ?? '');
      if (objective) return objective;
      // CTFHealthPanel: the health cross the code fills from the bottom (hud/health_color), grey when dead.
      if (n === 'playerstatushealthimage') {
        const fc = state.freezecam;
        const spec = local && !local.alive ? local.spectating : null;
        const [health, max] =
          base === 'freezepanelkillerhealth' && fc
            ? [fc.killerHealth, fc.killerMaxHealth]
            : base === 'spectatorguihealth' && spec
              ? [spec.health, spec.maxHealth]
              : [local?.alive ? local.health : 0, local?.maxHealth ?? 1];
        if (health <= 0)
          return {
            image: '../hud/health_dead',
            scaleimage: '1',
          };
        return {
          image: '../hud/health_color',
          scaleimage: '1',
          [FILL_KEY]: String(frac(health, max)),
        };
      }
      const text = textFor(file, keyPath);
      return text === undefined
        ? iconOverride(src?.source, file, n)
        : {
            labeltext: text,
          };
    },
  };

  function healthGate(host: string, n: string): boolean | undefined {
    const t = targets.health(host);
    if (!t) return undefined;
    if (n === 'playerstatushealthbonusimage') return !t.h.building && !!bonusImage(t.h, undefined, t.block, 1);
    if (n === 'playerstatushealthimagebg') return t.h.health > 0;
    if (n === 'buildingstatushealthimagebg') return t.h.health > 0 && !!t.h.building;
    return undefined;
  }

  function healthOverrides(file: string, host: string, n: string) {
    const t = host !== file ? targets.health(host) : undefined;
    return t && healthPanel(t.h, t.block, n, src?.source && fileProps(src.source, file, 'PlayerStatusHealthBonusImage'), src?.screen);
  }

  function textFor(file: string, keyPath: readonly string[]): string | undefined {
    const base = baseOf(file);
    const n = keyPath[keyPath.length - 1]?.toLowerCase() ?? '';
    if (n === 'playerstatushealthvalue') {
      // The health panels loaded into the freeze cam (the killer) and a target ID (who is watched).
      const fc = state.freezecam;
      if (base === 'freezepanelkillerhealth' && fc) return String(Math.max(0, fc.killerHealth));
      const spec = local?.spectating;
      if (base === 'spectatorguihealth' && spec && !local?.alive) return String(Math.max(0, spec.health));
    }
    return undefined;
  }
}
