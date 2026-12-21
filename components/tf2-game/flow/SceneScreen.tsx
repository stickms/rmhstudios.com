/**
 * One of TF2's screens drawn from the HUD's own files (lib/tf2-game/client/flow/flow-scene.ts): its scene on
 * a canvas, and real, transparent buttons exactly where the file's buttons are, named for screen readers.
 * Hovering or focusing one draws its armed look. Where a finger could not hit them (a phone) the same
 * buttons are listed at 44 px beside the picture.
 *
 * It paints when what it shows changes (a press, a hover, an edit of the file, a texture arriving): no loop.
 */

import { useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState, useSyncExternalStore } from 'react';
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
  onAction: (action: FlowTarget['action']) => void;
  /** The screen's accessible name. */
  title: string;
  /** Its depth among what the HUD has on screen (custom-hud/drawn.ts). */
  z: number;
  /** It covers what is behind it: presses outside its buttons stop here, or do this. */
  cover?: boolean;
  onOutside?: () => void;
  onBack?: () => void;
  /** Focus its first button when it opens. */
  focusFirst?: boolean;
  /** The menu behind this one lists that button already, so a phone's list leaves it out. */
  listedBehind?: (action: FlowTarget['action']) => boolean;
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
  focusFirst = false,
  listedBehind,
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
  const own = listedBehind ? targets.filter((t) => !listedBehind(t.action)) : targets;
  const list = touch && own.some((t) => t.rect.h < TOUCH_TARGET || t.rect.w < TOUCH_TARGET);

  const ready = targets.length > 0;
  useEffect(() => {
    const root = rootRef.current;
    if (focusFirst && ready && root && !isTyping(root))
      root.querySelector<HTMLElement>('[data-menu-item]')?.focus({ preventScroll: true });
  }, [focusFirst, ready]);

  const item = (t: FlowTarget, placed: boolean) => (
    <button
      key={t.id}
      type="button"
      data-menu-item
      data-flow={t.action.kind === 'request' ? t.action.request : t.action.kind}
      className={placed ? 'tf2f-hit' : 'tf2m-list-btn tf2f-list-btn'}
      style={placed ? { left: t.rect.x, top: t.rect.y, width: t.rect.w, height: t.rect.h } : undefined}
      aria-label={placed ? label(t) : undefined}
      aria-pressed={t.checked}
      onClick={() => onAction(t.action)}
      onPointerEnter={() => setHover(t.id)}
      onPointerLeave={() => setHover((h) => (h === t.id ? null : h))}
      onFocus={() => setHover(t.id)}
      onBlur={() => setHover((h) => (h === t.id ? null : h))}
    >
      {placed ? null : `${t.checked ? '✓ ' : ''}${label(t)}`}
    </button>
  );

  return (
    <div
      ref={rootRef}
      className={cn('tf2f-screen', className)}
      data-cover={cover || undefined}
      style={{ zIndex: z }}
      role="region"
      aria-label={title}
      onKeyDown={(e) => {
        if (e.key === 'ArrowDown' || e.key === 'ArrowRight') moveFocus(e.currentTarget, 1);
        else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') moveFocus(e.currentTarget, -1);
        else if (e.key === 'Escape' && onBack) onBack();
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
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
          z={z}
        />
      ) : null}
      {text ? <p className="sr-only">{text}</p> : null}
      {list ? <div className="tf2f-list tf2m-list">{own.filter(firstOf).map((t) => item(t, false))}</div> : null}
      {targets.filter((t) => !list || !own.includes(t)).map((t) => item(t, true))}
    </div>
  );
}
