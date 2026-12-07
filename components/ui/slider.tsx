import * as React from 'react';

import { cn } from '@/lib/utils';
import { clamp } from '@/lib/core/math';

/**
 * A plain slider: a 4px `--site-border` track, the selected range filled in `--site-accent`, and a 16px round thumb in
 * the accent with a `--site-bg` ring, inside a 44px-high hit area (A3). No chrome or reflective finish.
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

const THUMB = 16;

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

  const percentOf = (v: number) => ((clamp(v, min, max) - min) / (max - min || 1)) * 100;
  // One thumb fills from the start; several fill between the first and the last.
  const rangeStart = values.length > 1 ? percentOf(values[0]!) : 0;
  const rangeEnd = percentOf(values[values.length - 1] ?? min);

  return (
    <span
      data-slot="slider"
      data-orientation={orientation}
      data-disabled={disabled ? '' : undefined}
      aria-disabled={disabled || undefined}
      aria-hidden={ariaHidden}
      ref={setRoot}
      className={cn(
        'relative flex h-11 w-full touch-none items-center select-none data-disabled:opacity-50 data-[orientation=vertical]:h-full data-[orientation=vertical]:min-h-44 data-[orientation=vertical]:w-11 data-[orientation=vertical]:flex-col',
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
        className="bg-site-border relative grow overflow-hidden rounded-full data-[orientation=horizontal]:h-1 data-[orientation=horizontal]:w-full data-[orientation=vertical]:h-full data-[orientation=vertical]:w-1"
      >
        <span
          data-slot="slider-range"
          className="bg-site-accent absolute"
          style={
            vertical
              ? { left: 0, right: 0, bottom: `${rangeStart}%`, top: `${100 - rangeEnd}%` }
              : { top: 0, bottom: 0, left: `${rangeStart}%`, right: `${100 - rangeEnd}%` }
          }
        />
      </span>
      {values.map((v, index) => {
        const percent = percentOf(v);
        const offset = thumbOffset(THUMB, percent);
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
              className="bg-site-accent block size-4 shrink-0 cursor-grab rounded-full border-2 border-site-bg shadow-sm transition-transform duration-(--m1) ease-[ease] hover:scale-110 active:cursor-grabbing data-disabled:pointer-events-none motion-reduce:transition-none motion-reduce:hover:scale-100"
            />
          </span>
        );
      })}
    </span>
  );
}

export { Slider };
