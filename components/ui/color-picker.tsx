import * as React from 'react';
import { useTranslation } from 'react-i18next';

import { Input } from '@/components/ui/input';
import { clamp } from '@/lib/core/math';
import { hexToHsv, hsvToHex, normalizeHex, type Hsv } from '@/lib/hsv-color';
import { cn } from '@/lib/utils';

/**
 * The marker on the pad and the hue strip. The pad is an arbitrary colour, so a token pair is the only thing that
 * reads on all of it: a `--site-bg` ring inside a `--site-text` ring is light on one and dark on the other in both
 * editions. A ring, not a shadow (no shadow on UI that is not an overlay).
 */
const MARKER =
  'pointer-events-none absolute size-4 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-site-bg outline-2 outline-site-text';

/** The hue spectrum as one gradient. A picture of the colours being chosen from, not decoration. */
const HUE_GRADIENT = `linear-gradient(to right, ${[0, 60, 120, 180, 240, 300, 360].map((h) => `hsl(${h} 100% 50%)`).join(', ')})`;

export interface ColorPickerProps {
  /** `#rrggbb`. */
  value: string;
  onChange: (hex: string) => void;
  className?: string;
}

/**
 * A colour picker: a saturation/brightness pad over a hue strip, and a hex field (Steel `Input`, K4).
 *
 * Replaces `react-colorful`. Both controls are `role="slider"` and take the arrow keys (Shift for steps of ten), and
 * the strip has a 44px touch target (A3). `dir="ltr"` keeps the pad and the spectrum from mirroring in `ar`: red is
 * on the left of the strip in every language.
 */
export function ColorPicker({ value, onChange, className }: ColorPickerProps) {
  const { t } = useTranslation('c-ui');
  const normalized = normalizeHex(value) ?? '#000000';
  const [hsv, setHsv] = React.useState<Hsv>(() => hexToHsv(normalized));
  // The hex this picker last agreed with its parent on: a different `value` is an outside change (a swatch was
  // picked) and the pad follows it; our own `onChange` echoing back is not.
  const [synced, setSynced] = React.useState(normalized);
  const [draft, setDraft] = React.useState<string | null>(null);
  if (normalized !== synced) {
    setSynced(normalized);
    setHsv((prev) => keepHue(hexToHsv(normalized), prev));
  }

  const emit = (next: Hsv) => {
    const hex = hsvToHex(next);
    setHsv(next);
    setSynced(hex);
    onChange(hex);
  };

  const padRef = React.useRef<HTMLDivElement>(null);
  const hueRef = React.useRef<HTMLDivElement>(null);

  const fromPad = (e: React.PointerEvent) => {
    const rect = padRef.current?.getBoundingClientRect();
    if (!rect?.width || !rect.height) return;
    emit({
      ...hsv,
      s: clamp(((e.clientX - rect.left) / rect.width) * 100, 0, 100),
      v: clamp(100 - ((e.clientY - rect.top) / rect.height) * 100, 0, 100),
    });
  };
  const fromHue = (e: React.PointerEvent) => {
    const rect = hueRef.current?.getBoundingClientRect();
    if (!rect?.width) return;
    emit({ ...hsv, h: clamp(((e.clientX - rect.left) / rect.width) * 360, 0, 360) });
  };

  const onPadKey = (e: React.KeyboardEvent) => {
    const step = e.shiftKey ? 10 : 1;
    const delta: Record<string, [number, number]> = {
      ArrowRight: [step, 0],
      ArrowLeft: [-step, 0],
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
    };
    const d = delta[e.key];
    if (!d) return;
    e.preventDefault();
    emit({ ...hsv, s: clamp(hsv.s + d[0], 0, 100), v: clamp(hsv.v + d[1], 0, 100) });
  };
  const onHueKey = (e: React.KeyboardEvent) => {
    const step = e.shiftKey ? 10 : 1;
    const next: Record<string, number> = {
      ArrowRight: hsv.h + step,
      ArrowUp: hsv.h + step,
      ArrowLeft: hsv.h - step,
      ArrowDown: hsv.h - step,
      Home: 0,
      End: 360,
    };
    const h = next[e.key];
    if (h === undefined) return;
    e.preventDefault();
    emit({ ...hsv, h: clamp(h, 0, 360) });
  };

  const hex = hsvToHex(hsv);
  const dragging = (e: React.PointerEvent) => e.currentTarget.hasPointerCapture(e.pointerId);

  return (
    <div dir="ltr" data-slot="color-picker" className={cn('flex w-56 max-w-full flex-col gap-3', className)}>
      <div
        ref={padRef}
        role="slider"
        tabIndex={0}
        aria-label={t('color-picker-pad', { defaultValue: 'Saturation and brightness' })}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(hsv.s)}
        aria-valuetext={t('color-picker-pad-value', {
          defaultValue: 'Saturation {{s}}%, brightness {{v}}%',
          s: Math.round(hsv.s),
          v: Math.round(hsv.v),
        })}
        className="relative h-40 w-full cursor-crosshair touch-none rounded-site-sm border border-site-border"
        // White to the hue across, transparent to black down: the colour space itself, which is why it is a gradient.
        style={{
          backgroundColor: `hsl(${hsv.h} 100% 50%)`,
          backgroundImage: 'linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, transparent)',
        }}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          fromPad(e);
        }}
        onPointerMove={(e) => dragging(e) && fromPad(e)}
        onKeyDown={onPadKey}
      >
        <span aria-hidden className={MARKER} style={{ left: `${hsv.s}%`, top: `${100 - hsv.v}%` }} />
      </div>

      {/* The strip is 12px tall; the slider around it is 44px (A3). */}
      <div
        ref={hueRef}
        role="slider"
        tabIndex={0}
        aria-label={t('color-picker-hue', { defaultValue: 'Hue' })}
        aria-valuemin={0}
        aria-valuemax={360}
        aria-valuenow={Math.round(hsv.h)}
        className="relative flex h-11 w-full cursor-pointer touch-none items-center"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          fromHue(e);
        }}
        onPointerMove={(e) => dragging(e) && fromHue(e)}
        onKeyDown={onHueKey}
      >
        <div
          aria-hidden
          className="pointer-events-none h-3 w-full rounded-full border border-site-border"
          style={{ backgroundImage: HUE_GRADIENT }}
        />
        <span aria-hidden className={cn(MARKER, 'top-1/2')} style={{ left: `${(hsv.h / 360) * 100}%` }} />
      </div>

      <div className="flex items-center gap-2">
        <span
          aria-hidden
          className="size-10 shrink-0 rounded-site border border-site-border"
          style={{ backgroundColor: hex }}
        />
        <Input
          value={draft ?? hex}
          maxLength={7}
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
          aria-label={t('color-picker-hex', { defaultValue: 'Hex colour' })}
          className="font-mono"
          onChange={(e) => {
            setDraft(e.target.value);
            const typed = normalizeHex(e.target.value);
            if (typed) emit(keepHue(hexToHsv(typed), hsv));
          }}
          onBlur={() => setDraft(null)}
        />
      </div>
    </div>
  );
}

/** A grey or black has no hue of its own; keep the one the person was on so the strip does not jump to red. */
function keepHue(next: Hsv, prev: Hsv): Hsv {
  return next.s === 0 || next.v === 0 ? { ...next, h: prev.h } : next;
}
