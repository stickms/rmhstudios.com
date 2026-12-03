import * as React from 'react';

import { cn } from '@/lib/utils';
import { clamp } from '@/lib/core/math';

/**
 * Steel K7: track 2px in `--site-border`, thumb a real 22 x 10px pill (`rounded-full` = 5px), hit area 44px high (A3). The
 * thumb is chrome per section 4.1 (flat grey until approached, pressed or focused). The thumb itself is the chrome
 * element: `data-chrome="pill"` for the renderer (section 4.3 V4), `.chrome-thumb` for the gradient. The root is the
 * `.chrome-host` that owns `--c` and the 20px proximity zone (app/styles/steel-chrome.css).
 *
 * In-house (it was `@radix-ui/react-slider`): one or more `role="slider"` thumbs, arrow / Page / Home / End keys, a
 * press or drag anywhere on the 44px root moves the nearest thumb, and the values are `number[]` as before. The thumb
 * is inset by half its own width at the ends so it never leaves the track.
 */

type Orientation = 'horizontal' | 'vertical';

export interface SliderProps
  extends Omit<React.ComponentPropsWithoutRef<'span'>, 'defaultValue' | 'onChange' | 'dir'> {
  value?: number[];
  defaultValue?: number[];
  min?: number;
  max?: number;
  step?: number;
  orientation?: Orientation;
  disabled?: boolean;
  /** Smallest gap between neighbouring thumbs, in steps. */
  minStepsBetweenThumbs?: number;
  onValueChange?(value: number[]): void;
  /** Fires when a drag ends or a key press lands, with the final values. */
  onValueCommit?(value: number[]): void;
  ref?: React.Ref<HTMLSpanElement>;
}

const THUMB_W = 22;
const THUMB_H = 10;

function decimals(n: number): number {
  const s = String(n);
  const dot = s.indexOf('.');
  return dot < 0 ? 0 : s.length - dot - 1;
}

/** Snap to the step grid anchored at `min`, without float drift (`0.1 + 0.2`). */
function snap(value: number, min: number, max: number, step: number): number {
  const places = Math.max(decimals(step), decimals(min));
  const snapped = Math.round((value - min) / step) * step + min;
  return clamp(Number(snapped.toFixed(places)), min, max);
}

/** Distance (px) to nudge a thumb wrapper so its edge meets the track end at 0% and 100%. */
function thumbOffset(size: number, percent: number): number {
  const half = size / 2;
  return half - (percent / 50) * half;
}

function Slider({
  className,
  value: valueProp,
  defaultValue,
  min = 0,
  max = 100,
  step = 1,
  orientation = 'horizontal',
  disabled = false,
  minStepsBetweenThumbs = 0,
  onValueChange,
  onValueCommit,
  'aria-label': ariaLabel,
  'aria-labelledby': ariaLabelledby,
  'aria-describedby': ariaDescribedby,
  'aria-hidden': ariaHidden,
  style,
  onPointerDown,
  onPointerMove,
  onPointerUp,
  onPointerCancel,
  ref,
  ...props
}: SliderProps) {
  const [uncontrolled, setUncontrolled] = React.useState<number[]>(defaultValue ?? [min]);
  const values = valueProp ?? uncontrolled;
  const vertical = orientation === 'vertical';
  const rootRef = React.useRef<HTMLSpanElement | null>(null);
  const thumbRefs = React.useRef<Array<HTMLSpanElement | null>>([]);
  const active = React.useRef(-1);
  const latest = React.useRef({ values, onValueChange, onValueCommit });
  latest.current = { values, onValueChange, onValueCommit };

  const setRoot = React.useCallback(
    (node: HTMLSpanElement | null) => {
      rootRef.current = node;
      if (typeof ref === 'function') ref(node);
      else if (ref) (ref as React.MutableRefObject<HTMLSpanElement | null>).current = node;
    },
    [ref],
  );

  /** Move thumb `index` to `next`, keeping the thumbs ordered and `minStepsBetweenThumbs` apart. */
  const update = React.useCallback(
    (next: number, index: number, commit: boolean) => {
      const current = latest.current.values;
      const gap = minStepsBetweenThumbs * step;
      const lower = index > 0 ? current[index - 1]! + gap : min;
      const upper = index < current.length - 1 ? current[index + 1]! - gap : max;
      const value = clamp(snap(next, min, max, step), lower, upper);
      const changed = value !== current[index];
      if (changed) {
        const copy = current.slice();
        copy[index] = value;
        if (valueProp === undefined) setUncontrolled(copy);
        latest.current.values = copy;
        latest.current.onValueChange?.(copy);
      }
      if (commit) latest.current.onValueCommit?.(latest.current.values);
    },
    [min, max, step, minStepsBetweenThumbs, valueProp],
  );

  const valueAt = (event: React.PointerEvent): number => {
    const rect = rootRef.current!.getBoundingClientRect();
    const fraction = vertical
      ? (rect.bottom - event.clientY) / (rect.height || 1)
      : (event.clientX - rect.left) / (rect.width || 1);
    return min + clamp(fraction, 0, 1) * (max - min);
  };

  const closest = (target: number): number => {
    let best = 0;
    let distance = Infinity;
    values.forEach((v, i) => {
      const d = Math.abs(v - target);
      // Ties go to the later thumb when the pointer is past it, so a pair stacked at one end can still be separated.
      if (d < distance || (d === distance && target > v)) {
        distance = d;
        best = i;
      }
    });
    return best;
  };

  const keyDown = (event: React.KeyboardEvent, index: number) => {
    if (disabled) return;
    const current = values[index]!;
    const big = step * 10;
    let next: number | null = null;
    switch (event.key) {
      case 'ArrowRight':
      case 'ArrowUp':
        next = current + (event.shiftKey ? big : step);
        break;
      case 'ArrowLeft':
      case 'ArrowDown':
        next = current - (event.shiftKey ? big : step);
        break;
      case 'PageUp':
        next = current + big;
        break;
      case 'PageDown':
        next = current - big;
        break;
      case 'Home':
        next = min;
        break;
      case 'End':
        next = max;
        break;
    }
    if (next === null) return;
    event.preventDefault();
    update(next, index, true);
  };

  return (
    <span
      data-slot="slider"
      data-orientation={orientation}
      data-disabled={disabled ? '' : undefined}
      aria-disabled={disabled || undefined}
      aria-hidden={ariaHidden}
      ref={setRoot}
      className={cn(
        'chrome-host flex h-11 w-full touch-none items-center select-none data-disabled:opacity-50 data-[orientation=vertical]:h-full data-[orientation=vertical]:min-h-44 data-[orientation=vertical]:w-11 data-[orientation=vertical]:flex-col',
        className,
      )}
      style={style}
      {...props}
      onPointerDown={(event) => {
        onPointerDown?.(event);
        if (event.defaultPrevented || disabled || event.button !== 0) return;
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        const index = closest(valueAt(event));
        active.current = index;
        update(valueAt(event), index, false);
        thumbRefs.current[index]?.focus();
      }}
      onPointerMove={(event) => {
        onPointerMove?.(event);
        if (active.current < 0 || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
        update(valueAt(event), active.current, false);
      }}
      onPointerUp={(event) => {
        onPointerUp?.(event);
        if (active.current < 0) return;
        if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
        active.current = -1;
        latest.current.onValueCommit?.(latest.current.values);
      }}
      onPointerCancel={(event) => {
        onPointerCancel?.(event);
        active.current = -1;
      }}
    >
      <span
        data-slot="slider-track"
        data-orientation={orientation}
        className="bg-site-border relative grow data-[orientation=horizontal]:h-0.5 data-[orientation=horizontal]:w-full data-[orientation=vertical]:h-full data-[orientation=vertical]:w-0.5"
      />
      {values.map((v, index) => {
        const percent = ((clamp(v, min, max) - min) / (max - min || 1)) * 100;
        const offset = thumbOffset(vertical ? THUMB_H : THUMB_W, percent);
        return (
          <span
            key={index}
            // Wrapper: placed along the track; the cross axis is the flex container's own centring.
            style={{
              position: 'absolute',
              [vertical ? 'bottom' : 'left']: `calc(${percent}% + ${offset}px)`,
              transform: vertical ? 'translateY(50%)' : 'translateX(-50%)',
            }}
          >
            <span
              role="slider"
              data-slot="slider-thumb"
              data-chrome="pill"
              data-orientation={orientation}
              data-disabled={disabled ? '' : undefined}
              ref={(node) => {
                thumbRefs.current[index] = node;
              }}
              tabIndex={disabled ? undefined : 0}
              aria-valuemin={min}
              aria-valuemax={max}
              aria-valuenow={v}
              aria-orientation={orientation}
              aria-disabled={disabled || undefined}
              // The role=slider element is the thumb, not the root: the caller's label names it.
              aria-label={ariaLabel}
              aria-labelledby={ariaLabelledby}
              aria-describedby={ariaDescribedby}
              onKeyDown={(event) => keyDown(event, index)}
              className="chrome-thumb block h-2.5 w-[22px] shrink-0 rounded-full data-disabled:pointer-events-none"
            />
          </span>
        );
      })}
    </span>
  );
}

export { Slider };
