/**
 * Paper: a sheet lying on the bench, the calculator's one boxed surface (spec docs/superpowers/specs/2026-12-09-
 * rmhcalculator-redesign.md sections 3.5 and 5.6). The readout, the plot and the notebook are each one.
 *
 * `grid` rules it as graph paper (8px minor, 40px major, opaque tones so a crossing is one tone); `marks` draws the
 * four registration marks at its corners, one `aria-hidden` SVG. `arrive` sweeps the marks in once, 150ms after the
 * sheet first appears (`rmhcalc-draw`, styles/base.css); the attribute then goes, so a panel hidden and shown again
 * does not replay it. Under Still or reduce-motion the marks are simply there.
 */
import { useEffect, useState, type HTMLAttributes, type ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { T_WIPE } from '@/components/rmhcalculator/motion';

/** The sweep's delay, its length, and a frame to spare. */
const ARRIVE_MS = 150 + T_WIPE + 50;

/** Each mark: a 12px L, 6px in from its corner. Drawn from a nested viewport at that corner, so any size works. */
const MARKS: Array<{ x: string; y: string; d: string }> = [
  { x: '0', y: '0', d: 'M6 18V6H18' },
  { x: '100%', y: '0', d: 'M-18 6H-6V18' },
  { x: '100%', y: '100%', d: 'M-6 -18V-6H-18' },
  { x: '0', y: '100%', d: 'M18 -6H6V-18' },
];

export function Paper({
  as: Tag = 'div',
  grid = false,
  marks = false,
  arrive = false,
  className,
  children,
  ...rest
}: {
  as?: 'div' | 'section';
  grid?: boolean;
  marks?: boolean;
  arrive?: boolean;
  className?: string;
  children?: ReactNode;
} & Omit<HTMLAttributes<HTMLElement>, 'className' | 'children'>) {
  const [arriving, setArriving] = useState(arrive);
  useEffect(() => {
    if (!arriving) return;
    const id = window.setTimeout(() => setArriving(false), ARRIVE_MS);
    return () => window.clearTimeout(id);
  }, [arriving]);

  return (
    <Tag
      {...rest}
      className={cn('rmhcalc-paper', className)}
      data-grid={grid ? '' : undefined}
      data-arrive={marks && arriving ? '' : undefined}
    >
      {marks ? (
        <svg className="rmhcalc-paper__marks" aria-hidden="true" focusable="false">
          {MARKS.map((m) => (
            <svg key={`${m.x}${m.y}`} x={m.x} y={m.y} overflow="visible">
              <path className="rmhcalc-paper__mark" d={m.d} pathLength={1} />
            </svg>
          ))}
        </svg>
      ) : null}
      {children}
    </Tag>
  );
}
