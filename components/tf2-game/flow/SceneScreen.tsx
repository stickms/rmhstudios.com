/**
 * One of TF2's screens drawn from the HUD's own files (lib/tf2-game/client/flow/flow-scene.ts): its scene on
 * a canvas, and real, transparent buttons exactly where the file's buttons are, named for screen readers.
 * Hovering or focusing one draws its armed look. Where a finger could not hit them (a phone) the same
 * buttons are listed at 44 px beside the picture.
 *
 * It paints when what it shows changes (a press, a hover, an edit of the file, a texture arriving), and frame
 * by frame only while a 3D model on it moves.
 */

import { useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState, useSyncExternalStore, type ReactNode } from 'react';
import { detectTouchFirst } from '@/lib/tf2-game/client/input/touch';
import type { FlowScene, FlowTarget } from '@/lib/tf2-game/client/flow/flow-scene';
import type { SceneSource } from '@/lib/tf2-game/client/custom-hud/scene';
import type { ImageStore } from '@/lib/tf2-hud/assets/images';
import type { Screen } from '@/lib/tf2-hud/layout/geometry';
import { cn } from '@/lib/utils';
import MenuCanvas from '../menus/MenuCanvas';
import { isTyping, moveFocus } from '../menu-nav';
import { useFlowLabel } from './use-flow-label';
import './flow.css';

const subscribeNoop = () => () => {};
/** Below this a file's button is too small for a finger. */
const TOUCH_TARGET = 40;

/** A file may have two buttons for one thing (an X and Close): a list needs one. */
const firstOf = (t: FlowTarget, i: number, all: FlowTarget[]) => {
  const same = JSON.stringify(t.action);
  return all.findIndex((o) => JSON.stringify(o.action) === same) === i;
};

/** What a HUD's screens are drawn with: a `PreparedHud` or a `MenuSource`. */
export interface HudArt {
  source: SceneSource;
  images: ImageStore;
  imageListeners: Set<() => void>;
}

export interface SceneScreenProps {
  art: HudArt;
  build: (at: {
    source: SceneSource;
    screen: Screen;
    hover: string | null;
    hasImage: (path: string) => boolean | undefined;
  }) => FlowScene;
  /** A press, with the button's id. */
  onAction: (action: FlowTarget['action'], id: string) => void;
  /** The screen's accessible name. */
  title: string;
  /** Its depth among what the HUD has on screen (custom-hud/drawn.ts). */
  z: number;
  /** It covers what is behind it: presses outside its buttons stop here, or do this. */
  cover?: boolean;
  onOutside?: () => void;
  onBack?: () => void;
  /** The wheel turned over it, in pixels down. */
  onWheel?: (built: FlowScene, dy: number) => void;
  /** Focus its first button when it opens. */
  focusFirst?: boolean;
  /** The menu behind this one lists that button already, so a phone's list leaves it out. */
  listedBehind?: (action: FlowTarget['action']) => boolean;
  /** Page pieces over the picture (an item's icon, a 3D model), placed from the scene. Not pressable. */
  overlay?: (built: FlowScene) => ReactNode;
  /** Fields to type in, over the text boxes the picture has. */
  field?: (built: FlowScene) => ReactNode;
  /** What it says, for screen readers (the canvas is a picture of it). */
  text?: string;
  className?: string;
}

export default function SceneScreen({
  art,
  build,
  onAction,
  title,
  z,
  cover = false,
  onOutside,
  onBack,
  onWheel,
  focusFirst = false,
  listedBehind,
  overlay,
  field,
  text,
  className,
}: SceneScreenProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const [screen, setScreen] = useState<Screen | null>(null);
  const [hover, setHover] = useState<string | null>(null);
  const [images, arrived] = useReducer((n: number) => n + 1, 0);
  const touch = useSyncExternalStore(subscribeNoop, detectTouchFirst, () => false);
  const label = useFlowLabel();

  useEffect(() => {
    art.imageListeners.add(arrived);
    return () => {
      art.imageListeners.delete(arrived);
    };
  }, [art]);

  useLayoutEffect(() => {
    const el = rootRef.current;
    if (!el) return undefined;
    const measure = () => {
      const w = Math.round(el.clientWidth);
      const h = Math.round(el.clientHeight);
      setScreen((cur) => (cur && cur.w === w && cur.h === h ? cur : { w, h }));
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const hasImage = useCallback(
    (path: string): boolean | undefined => {
      const tex = art.images.get(path);
      return tex === undefined ? undefined : tex !== null;
    },
    // `images` re-creates it when a texture arrives, so the screen is rebuilt.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [art, images],
  );
  const built = useMemo(
    () => (screen && screen.w > 1 && screen.h > 1 ? build({ source: art.source, screen, hover, hasImage }) : null),
    [art, build, screen, hover, hasImage],
  );
  const targets = built?.targets ?? [];
  // The buttons stay where they are in the page, top to bottom as first seen, while pointing at one repaints
  // the picture in another order: moving a button under a press would lose the click.
  const [places] = useState(() => new Map<string, number>());
  for (const t of targets) if (!places.has(t.id)) places.set(t.id, Math.round(t.rect.y) * 1e5 + t.rect.x);
  const placed = targets
    .map((t, above) => ({ t, above }))
    .sort((a, b) => (places.get(a.t.id) ?? 0) - (places.get(b.t.id) ?? 0));
  const own = listedBehind ? targets.filter((t) => !listedBehind(t.action)) : targets;
  const list = touch && own.some((t) => t.rect.h < TOUCH_TARGET || t.rect.w < TOUCH_TARGET);

  const ready = targets.length > 0;
  useEffect(() => {
    const root = rootRef.current;
    if (focusFirst && ready && root && !isTyping(root))
      root.querySelector<HTMLElement>('[data-menu-item]')?.focus({ preventScroll: true });
  }, [focusFirst, ready]);
  // A press may take the pressed button away (another page): the keys stay with the screen.
  const held = useRef(false);
  useEffect(() => {
    if (cover && held.current && document.activeElement === document.body) rootRef.current?.focus({ preventScroll: true });
  }, [cover, built]);

  const item = (t: FlowTarget, above?: number) => (
    <button
      key={t.id}
      type="button"
      data-menu-item
      data-flow={t.action.kind === 'request' ? t.action.request : t.action.kind === 'command' ? t.action.command : t.action.kind}
      className={above !== undefined ? 'tf2f-hit' : 'tf2m-list-btn tf2f-list-btn'}
      style={above !== undefined ? { left: t.rect.x, top: t.rect.y, width: t.rect.w, height: t.rect.h, zIndex: above + 1 } : undefined}
      aria-label={above !== undefined ? label(t) : undefined}
      aria-pressed={t.checked}
      aria-expanded={t.expanded}
      onClick={() => onAction(t.action, t.id)}
      onPointerEnter={() => setHover(t.id)}
      onPointerLeave={() => setHover((h) => (h === t.id ? null : h))}
      onFocus={() => setHover(t.id)}
      onBlur={() => setHover((h) => (h === t.id ? null : h))}
    >
      {above !== undefined ? null : `${t.checked ? '✓ ' : ''}${label(t)}`}
    </button>
  );

  return (
    <div
      ref={rootRef}
      className={cn('tf2f-screen', className)}
      data-cover={cover || undefined}
      style={{ zIndex: z }}
      tabIndex={cover ? -1 : undefined}
      onFocus={() => (held.current = true)}
      onBlur={(e) => {
        if (e.relatedTarget) held.current = e.currentTarget.contains(e.relatedTarget);
      }}
      role="region"
      aria-label={title}
      onKeyDown={(e) => {
        // A field keeps its own keys.
        if (e.target instanceof HTMLInputElement && e.key !== 'Escape') return;
        if (e.key === 'ArrowDown' || e.key === 'ArrowRight') moveFocus(e.currentTarget, 1);
        else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') moveFocus(e.currentTarget, -1);
        else if (e.key === 'Escape' && onBack) onBack();
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
      onWheel={onWheel && built ? (e) => onWheel(built, e.deltaY) : undefined}
      onClick={(e) => {
        if (e.target === e.currentTarget) onOutside?.();
      }}
    >
      {built && screen ? (
        <MenuCanvas
          scene={built.scene}
          images={art.images}
          listeners={art.imageListeners}
          width={screen.w}
          height={screen.h}
          className="tf2f-canvas"
          shows={built.shows}
          z={z}
        />
      ) : null}
      {built && overlay ? (
        <div className="tf2f-overlay" aria-hidden="true">
          {overlay(built)}
        </div>
      ) : null}
      {built ? field?.(built) : null}
      {text ? <p className="sr-only">{text}</p> : null}
      {list ? <div className="tf2f-list tf2m-list">{own.filter((t) => !t.minor).filter(firstOf).map((t) => item(t))}</div> : null}
      {placed.filter(({ t }) => !list || !own.includes(t) || t.minor).map(({ t, above }) => item(t, above))}
    </div>
  );
}
