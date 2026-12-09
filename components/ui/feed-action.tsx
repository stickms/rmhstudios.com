import * as React from 'react';
import type { LucideIcon } from 'lucide-react';

import { cn } from '@/lib/utils';

/**
 * The one control a post's or a reply's action row is made of (Steel K8, owner 2026-11-13: icons, not words). It owns
 * the `.feed-action` look in `components/feed/feed.css`, so the heart, the repost, the reply, the three dots and the
 * word-only controls ("Hide today's question", "Show replies", "Cancel") are one component and cannot drift apart.
 *
 *  - Icon form: a 16px icon in muted ink with its count beside it. `label` is the control's name (visually hidden, and
 *    the hover title). `pressed` makes it a toggle (`aria-pressed`); `on` only draws the "on" ink for a control that
 *    is not a toggle (a menu button whose state is shown). On is ink, never a colour (A2).
 *  - Text form (no `icon`): a word, underlined at rest like every text-only control, so it reads as clickable.
 *
 * Keeps the 44px hit area (A3) through the stylesheet's `::after`.
 *
 * It answers a change, not a mount: when its count changes the new number rolls in from below (or above, when it went
 * down), and when the control turns on its glyph grows back to size on the press spring (`data-tick`, `data-pop` in
 * components/feed/feed/base.css; transform and opacity only, over M3, nothing under Still). A row that
 * renders already liked, or a count that arrives with the page, does not move.
 */
type Tick = 'up' | 'down';

/** Which way a count went, from two formatted counts ("9", "1.2K"); up when it cannot tell. */
function tickOf(prev: string | null | undefined, next: string | null | undefined): Tick {
  const a = parseFloat(prev ?? '0');
  const b = parseFloat(next ?? '0');
  const scale = (s: string | null | undefined) => (/k/i.test(s ?? '') ? 1e3 : /m/i.test(s ?? '') ? 1e6 : 1);
  return Number.isFinite(a) && Number.isFinite(b) && b * scale(next) < a * scale(prev) ? 'down' : 'up';
}

/** The count's last change and the glyph's last turn on, as keys that restart their one-shot animations. */
function useChangeTicks(count: string | null | undefined, isOn: boolean | undefined) {
  const prev = React.useRef({ count, isOn });
  const [ticks, setTicks] = React.useState<{ tick: Tick | null; n: number; pops: number }>({
    tick: null,
    n: 0,
    pops: 0,
  });
  // Layout effect: the re-render lands before paint, so the new number never shows unanimated for a frame.
  React.useLayoutEffect(() => {
    const was = prev.current;
    prev.current = { count, isOn };
    const counted = (was.count ?? '') !== (count ?? '');
    const popped = !was.isOn && !!isOn;
    if (!counted && !popped) return;
    setTicks((t) => ({
      tick: counted ? tickOf(was.count, count) : t.tick,
      n: counted ? t.n + 1 : t.n,
      pops: popped ? t.pops + 1 : t.pops,
    }));
  }, [count, isOn]);
  return ticks;
}
type FeedActionProps = Omit<React.ComponentProps<'button'>, 'title' | 'children'> & {
  /** Icon form. Omit for a text-only action, whose visible text is `children`. */
  icon?: LucideIcon;
  /** Accessible name and hover title. Required with `icon`. */
  label?: string;
  /** The heart's filled glyph when on. */
  fill?: boolean;
  /** The count already formatted by the caller (the feed's `formatCount` honours "hide counts"); nothing when empty (K8). */
  count?: string | null;
  /** A toggle: sets `aria-pressed` and the on state. */
  pressed?: boolean;
  /** The on state without `aria-pressed`, for a button whose state is exposed another way. */
  on?: boolean;
  /** A lone glyph (the three dots): a wider hit area and no screen-reader duplicate of the `aria-label`. */
  iconOnly?: boolean;
  /** Text form: the word. Icon form: extra screen-reader text after the count ("Reposted"). */
  children?: React.ReactNode;
};

export function FeedAction({
  icon: Icon,
  label,
  fill,
  count,
  pressed,
  on,
  iconOnly,
  className,
  type = 'button',
  children,
  ...props
}: FeedActionProps) {
  const isOn = pressed ?? on;
  const ticks = useChangeTicks(count, isOn);
  if (!Icon) {
    return (
      <button
        type={type}
        data-slot="feed-action"
        aria-pressed={pressed}
        data-on={isOn ? '' : undefined}
        className={cn('feed-action feed-action--text', className)}
        {...props}
      >
        {children}
      </button>
    );
  }
  return (
    <button
      type={type}
      data-slot="feed-action"
      aria-pressed={pressed}
      data-on={isOn ? '' : undefined}
      aria-label={iconOnly ? label : undefined}
      title={label}
      className={cn('feed-action', iconOnly && 'feed-action--icon', className)}
      {...props}
    >
      <Icon
        className="feed-action__icon"
        key={`glyph-${ticks.pops}`}
        data-fill={fill ? '' : undefined}
        data-pop={ticks.pops ? '' : undefined}
        aria-hidden
      />
      {!iconOnly && <span className="sr-only">{label}</span>}
      {count ? (
        <span key={`count-${ticks.n}`} className="feed-action__count" data-tick={ticks.tick ?? undefined}>
          {count}
        </span>
      ) : null}
      {children}
    </button>
  );
}
