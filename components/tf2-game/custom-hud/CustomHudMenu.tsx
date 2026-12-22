/**
 * A menu drawn from the custom HUD's own file, as TF2 draws it: the scoreboard
 * (`scoreboard.res`), team select (`teammenu.res`) or class select
 * (`classselection.res`) — used in place of the game's own menu only when the
 * selected HUD ships that file (`PreparedHud.menus`).
 *
 * The panels come from the HUD editor's scene builder and painter
 * (lib/tf2-game/client/custom-hud/menus.ts) on one canvas, so the menu looks
 * exactly as the editor previews it, with the live game's numbers in it. The
 * canvas is decoration for assistive tech; over it lies a layer of real,
 * transparent buttons exactly where the HUD's buttons are: mouse, touch,
 * keyboard (Tab / arrows / Enter, and the number keys GameHud handles) and
 * gamepad (`useMenuNav`) all work, and each button is named for screen
 * readers. Hovering or focusing one arms it (its armed colours and, in the
 * class menu, the team-coloured picture) like the game's buttons.
 *
 * Painting happens when the menu's inputs change (a menu is open for seconds,
 * and rebuilding it costs a few ms) and when a texture arrives; the 3D models in
 * it (the doors, the class) are drawn each frame while they move, over flat
 * layers that are painted once (use-painted-scene.ts).
 */

import { useEffect, useMemo, useReducer, useRef, useState, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { X } from 'lucide-react';
import type { Scene } from '@/lib/tf2-hud/scene/types';
import { addDrawn } from '@/lib/tf2-game/client/custom-hud/drawn';
import { withFallbackTokens, type PreparedHud } from '@/lib/tf2-game/client/custom-hud/renderer';
import {
  buildMenu,
  classPortraitFor,
  type HudMenuKind,
  type MenuAction,
  type MenuResult,
  type MenuTarget,
} from '@/lib/tf2-game/client/custom-hud/menus';
import { classPlayer, RANDOM_CLASS_MODEL } from '@/lib/tf2-game/client/custom-hud/class-player';
import { loadItemCatalog } from '@/lib/tf2-game/client/item-catalog';
import type { PanelShows } from '@/lib/tf2-game/render/panels/scene-painter';
import type { Catalog } from '@/lib/tf2-loadout/catalog-types';
import { buildMvmScoreboard } from '@/lib/tf2-game/client/custom-hud/mvm-scoreboard';
import type { ClassChoice } from '@/lib/tf2-game/net/events';
import type { HudState } from '@/lib/tf2-game/client/hud-state';
import { CLASS_NAMES } from '@/lib/tf2-game/core/constants';
import { useMenuNav } from '../menu-nav';
import { useClassNames, useTeamNames } from '../strings';
import { NO_INSETS, safeScreen, useHudContext } from '../use-hud';
import Scoreboard from '../tf2/Scoreboard';
import { usePaintedScene } from './use-painted-scene';

/** What the menu's inputs are, as a string: the menu is rebuilt only when it changes. */
function inputKey(kind: HudMenuKind, state: HudState, team: number | undefined): string {
  const m = state.match;
  const l = state.local;
  const rows = state.scoreboard
    .map(
      (r) =>
        `${r.id}:${r.name}:${r.team}:${r.cls}:${r.score}:${r.kills}:${r.deaths}:${r.assists}:${r.ping}:${+r.dead}:${+r.bot}:${+r.dominated}:${+r.nemesis}:${r.dominating ?? 0}:${r.stats ? Object.values(r.stats).join() : ''}`,
    )
    .join('|');
  const clock = m.mapTimeLeft === null || m.mapTimeLeft === undefined ? -1 : Math.floor(m.mapTimeLeft);
  return [
    kind,
    team,
    l?.team,
    l?.cls,
    l?.desiredCls,
    l?.name,
    m.map,
    m.server,
    m.redScore,
    m.blueScore,
    clock,
    state.mvm ? JSON.stringify(state.mvm) : '',
    rows,
  ].join('\u0001');
}

/** The scene with stand-ins where a class button's own picture is missing (see `classPortraitFor`). */
function withPortraits(scene: Scene, hud: PreparedHud, team: number): Scene {
  let changed = false;
  const nodes = scene.nodes.map((n) => {
    let ops = n.ops;
    for (let i = 0; i < ops.length; i++) {
      const op = ops[i];
      if (op.t !== 'image' || hud.images.get(op.path) !== null) continue;
      const stand = classPortraitFor(op.path, team);
      if (!stand) continue;
      if (ops === n.ops) ops = [...n.ops];
      ops[i] = {
        ...op,
        path: stand,
        native: false,
      };
      changed = true;
    }
    return ops === n.ops
      ? n
      : {
          ...n,
          ops,
        };
  });
  return changed
    ? {
        ...scene,
        nodes,
      }
    : scene;
}

const NO_SHOWS: PanelShows = {};
/** `SetSequence( ACT_IDLE )` is the model's sequence 1: the question mark turning where a class's chest would be. */
const RANDOM_TURNS = { name: 'selection', at: 1 };

/** The doors swing open under the pointer and shut behind it (`CTFTeamButton::SetMouseEnteredState`). */
function useDoors(doors: MenuResult['doors'], hover: string | null): PanelShows {
  const [shows, setShows] = useState(NO_SHOWS);
  const was = useRef<string | null>(null);
  const turn = useRef(0);
  const shut = doors?.filter((d) => d.shut).map((d) => d.model).join() ?? '';
  useEffect(() => {
    if (!shut) return;
    const play = { name: 'idle_disabled', at: ++turn.current };
    setShows((s) => ({ ...s, ...Object.fromEntries(shut.split(',').map((m) => [m, { play }])) }));
  }, [shut]);
  const ref = useRef(doors);
  ref.current = doors;
  useEffect(() => {
    const swing = (button: string | null, name: string) => {
      const door = ref.current?.find((d) => d.button === button && !d.shut);
      if (door) setShows((s) => ({ ...s, [door.model]: { play: { name, at: ++turn.current } } }));
    };
    swing(was.current, 'exit_enabled');
    swing(hover, 'enter_enabled');
    was.current = hover;
  }, [hover]);
  return shows;
}

/** The class picked out, standing in the class menu with its loadout on (`CTFClassMenu::SelectClass`). */
function useClassModel(chosen: MenuResult['chosen'], team: number): PanelShows | null {
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const wanted = !!chosen;
  useEffect(() => {
    if (!wanted) return undefined;
    let alive = true;
    void loadItemCatalog().then((c) => alive && setCatalog(c));
    return () => {
      alive = false;
    };
  }, [wanted]);
  return useMemo(() => {
    if (!chosen) return null;
    return {
      tfplayermodel: chosen === 'random' ? { model: RANDOM_CLASS_MODEL, skin: team === 3 ? 1 : 0, play: RANDOM_TURNS } : { player: classPlayer(chosen, team, catalog) },
    };
  }, [chosen, team, catalog]);
}

export default function CustomHudMenu({
  hud,
  kind,
  state,
  team,
  start = null,
  fallbackTokens,
  onAction,
  onClose,
}: {
  hud: PreparedHud;
  kind: HudMenuKind;
  state: HudState;
  /** The class menu's team. */
  team?: number;
  /** The class it opens with, when it comes back from a screen of its own. */
  start?: ClassChoice | null;
  /** The game's built-in stand-ins for `#Token`s no file defines. */
  fallbackTokens: ReadonlyMap<string, string>;
  onAction: (action: MenuAction) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation('c-tf2-game');
  const teams = useTeamNames();
  const classNames = useClassNames();
  const { screen, safe = NO_INSETS } = useHudContext();
  const inner = safeScreen(screen, safe);
  const menuScreen = useMemo(
    () => ({
      w: Math.round(inner.w),
      h: Math.round(inner.h),
    }),
    [inner.w, inner.h],
  );
  const [hover, setHover] = useState<string | null>(null);
  // The class menu keeps the last class pointed at (CTFClassMenu::SelectClass); Enter and Space confirm it.
  const [selected, setSelected] = useState<string | null>(start);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const [images, imageArrived] = useReducer((n: number) => n + 1, 0);
  const interactive = kind !== 'scoreboard';

  const source = useMemo(() => withFallbackTokens(hud.source, fallbackTokens), [hud, fallbackTokens]);
  const key = inputKey(kind, state, team);
  const stateRef = useRef(state);
  stateRef.current = state;
  const built = useMemo(
    () =>
      (kind === 'scoreboard' && stateRef.current.mvm ? buildMvmScoreboard : buildMenu)({
        kind,
        state: stateRef.current,
        source,
        screen: menuScreen,
        hover,
        selected,
        team,
      }),
    // `key` stands for the parts of `state` the menu reads.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [kind, key, source, menuScreen, hover, selected, team],
  );

  // What it draws, for the HUD editor's panel picker.
  const sceneRef = useRef<Scene>(built.scene);
  sceneRef.current = built.scene;
  useEffect(() => {
    const el = canvasRef.current;
    return el ? addDrawn({ el, z: 10, read: () => ({ scene: sceneRef.current, x: 0, y: 0 }) }) : undefined;
  }, []);

  // A texture the menu names arrived: a class button may need its stand-in, or no longer.
  useEffect(() => {
    hud.imageListeners.add(imageArrived);
    return () => {
      hud.imageListeners.delete(imageArrived);
    };
  }, [hud]);
  const scene = useMemo(
    () => (kind === 'class' ? withPortraits(built.scene, hud, team ?? 2) : built.scene),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [kind, built, hud, team, images],
  );

  const doors = useDoors(built.doors, hover);
  const chosen = useClassModel(built.chosen, team ?? 2);
  const noModel = usePaintedScene(canvasRef, { scene, images: hud.images, listeners: hud.imageListeners, shows: chosen ?? doors });

  useMenuNav(rootRef, interactive, onClose, {
    grid: true,
  });

  const label = (target: MenuTarget): string => {
    const a = target.action;
    if (a.kind === 'team')
      return a.team === 'blue'
        ? teams[3]
        : a.team === 'red'
          ? teams[2]
          : a.team === 'spectator'
            ? teams[1]
            : t('team_auto', {
                defaultValue: 'Auto-assign',
              });
    if (a.kind === 'class') return classNames[a.cls === 'random' ? 0 : CLASS_NAMES.indexOf(a.cls)] ?? '';
    if (a.kind === 'loadout')
      return t('loadout', {
        defaultValue: 'Loadout',
      });
    return t('menu_close', {
      defaultValue: 'Close',
    });
  };
  const count = (target: MenuTarget): number | null => {
    const a = target.action;
    if (a.kind === 'class' && a.cls !== 'random') {
      const cls = CLASS_NAMES.indexOf(a.cls);
      return state.scoreboard.filter((r) => r.team === team && r.cls === cls).length;
    }
    if (a.kind === 'team' && (a.team === 'blue' || a.team === 'red')) {
      const tm = a.team === 'blue' ? 3 : 2;
      return state.scoreboard.filter((r) => r.team === tm).length;
    }
    return null;
  };

  const frame: CSSProperties = {
    top: safe.top,
    left: safe.left,
    width: menuScreen.w,
    height: menuScreen.h,
  };
  const title =
    kind === 'team'
      ? t('team_menu', {
          defaultValue: 'Choose a team',
        })
      : kind === 'class'
        ? t('class_menu', {
            defaultValue: 'Choose a class',
          })
        : t('scores_title', {
            defaultValue: 'Scoreboard',
          });

  return (
    <div
      ref={rootRef}
      className="tf2g-custom-menu"
      data-kind={kind}
      data-hud={hud.hud.meta.name}
      role={interactive ? 'region' : undefined}
      aria-label={interactive ? title : undefined}
      onKeyDownCapture={(e) => {
        // CTFTeamMenu: Space joins whichever team needs a player, whatever is focused. Enter picks the focused door.
        if (kind !== 'team' || e.key !== ' ' || e.repeat) return;
        e.preventDefault();
        onAction({ kind: 'team', team: 'auto' });
      }}
    >
      {/* The HUD's own menus draw their backdrop (a 3D room in TF2); a dim stands in for the world behind. */}
      <div className="tf2g-dim" aria-hidden="true" />
      <canvas ref={canvasRef} className="tf2g-custom-menu-canvas" style={frame} aria-hidden="true" />
      {interactive ? (
        <div className="tf2g-custom-menu-hits" style={frame}>
          {built.targets.map((target) => {
            const n = count(target);
            const name = label(target);
            const door = built.doors?.find((d) => d.button === target.name)?.model;
            // Named on screen where the HUD's picture, or the team's 3D door, is not to be had.
            const missing = target.image
              ? hud.images.get(target.image) === null && !classPortraitFor(target.image, team ?? 2)
              : target.action.kind === 'team' && (!door || noModel.has(door));
            return (
              <button
                key={target.id}
                type="button"
                className="tf2g-custom-menu-btn"
                data-menu-item
                data-current={target.preselected ?? target.current}
                data-missing={missing ? true : undefined}
                aria-current={target.current ? 'true' : undefined}
                aria-label={n !== null ? `${name} (${n})` : name}
                aria-keyshortcuts={target.hotkey !== undefined ? String(target.hotkey) : undefined}
                style={{
                  left: target.rect.x,
                  top: target.rect.y,
                  width: target.rect.w,
                  height: target.rect.h,
                }}
                onClick={() => onAction(target.action.kind === 'loadout' ? { ...target.action, cls: built.chosen } : target.action)}
                onPointerEnter={(e) => {
                  setHover(target.name);
                  if (target.action.kind === 'class') e.currentTarget.focus({ preventScroll: true });
                }}
                onPointerLeave={() => setHover((h) => (h === target.name ? null : h))}
                onFocus={() => {
                  setHover(target.name);
                  if (target.action.kind === 'class') setSelected(target.name);
                }}
                onBlur={() => setHover((h) => (h === target.name ? null : h))}
              >
                {/* Shown only where the HUD's picture for this button is missing (CSS), so it still reads. */}
                <span aria-hidden="true">{name}</span>
              </button>
            );
          })}
          <button
            type="button"
            className="tf2g-select-close"
            aria-label={t('menu_close', {
              defaultValue: 'Close',
            })}
            onClick={onClose}
          >
            <X aria-hidden="true" />
          </button>
        </div>
      ) : (
        // The scoreboard's numbers, for screen readers (the canvas is a picture of them).
        <div className="sr-only">
          <Scoreboard rows={state.scoreboard} match={state.match} localTeam={state.local?.team ?? 0} />
        </div>
      )}
    </div>
  );
}
