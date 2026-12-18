/**
 * A flat lump behind a control that morphs between two outlines: its CSS (`className`) clips it to `--a` and animates
 * the clip to `--b`. Chrome runs a clip-path animation on the compositor but rasters the layer again every frame; on
 * the full tier, with the boil worker, the worker draws the morph into a canvas instead (`boxClassName` places it and
 * carries the CSS motion), and the CSS lump hides. Hover, a press and an open state recolour the lump in CSS: the
 * canvas reads the colour again when they change.
 */
import { useEffect, useRef, useState } from 'react';
import { polygonPoints, type BoilSpec } from './boil-geometry';
import { useBoilItem, type Boil } from './useBoil';

const RECOLOUR = ['pointerenter', 'pointerleave', 'pointerdown', 'pointerup', 'pointercancel'] as const;

export function BoilPatch({ boil, className, boxClassName }: { boil: Boil | null; className: string; boxClassName: string }) {
  const host = useRef<HTMLSpanElement>(null);
  const box = useRef<HTMLSpanElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  // Once the worker draws, the CSS lump is hidden and its animation gone: keep the outlines and timing from the first
  // reading, and read only the colour after that.
  const [read] = useState(() => {
    let shape: BoilSpec['shape'] | null = null;
    return (h: HTMLElement): BoilSpec | null => {
      const sp = patchSpec(h);
      if (sp) shape = sp.shape;
      return sp ?? (shape && { shape, margin: 0, fill: getComputedStyle(h).backgroundColor, fps: 30 });
    };
  });
  const handle = useBoilItem(boil, box, canvas, host, read);
  useEffect(() => {
    const control = host.current?.parentElement;
    if (!boil || !control) return;
    // after the event, when the new :hover or :active state has its style (a task, not a frame: nothing is drawn here)
    let later = 0;
    const again = () => {
      window.clearTimeout(later);
      later = window.setTimeout(() => handle.current?.repaint(), 0);
    };
    for (const e of RECOLOUR) control.addEventListener(e, again);
    const mo = new MutationObserver(again);
    mo.observe(control, { attributes: true, attributeFilter: ['aria-expanded', 'aria-current', 'class'] });
    return () => {
      window.clearTimeout(later);
      for (const e of RECOLOUR) control.removeEventListener(e, again);
      mo.disconnect();
    };
  }, [boil, handle]);
  return (
    <>
      <span ref={host} className={className} aria-hidden="true" />
      {boil && (
        <span ref={box} className={`rr-boil ${boxClassName}`} aria-hidden="true">
          <canvas ref={canvas} />
        </span>
      )}
    </>
  );
}

/** The two outlines, colour and timing of the lump's clip-path morph, as its CSS has them; null if it has none. */
export function patchSpec(host: HTMLElement): BoilSpec | null {
  const own = getComputedStyle(host);
  const a = polygonPoints(own.getPropertyValue('--a'));
  const b = polygonPoints(own.getPropertyValue('--b'));
  const run = host
    .getAnimations()
    .find((x) => (x.effect as KeyframeEffect | null)?.getKeyframes().some((k) => 'clipPath' in k));
  const period = Number(run?.effect?.getTiming().duration) / 1000;
  if (!a || !b || a.length !== b.length || !(period > 0)) return null;
  return {
    shape: { kind: 'morph', a, b, period, start: Number(run?.currentTime ?? 0) / 1000 },
    margin: 0,
    fill: own.backgroundColor,
    fps: 30,
  };
}
