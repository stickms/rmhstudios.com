/**
 * The microsite's gears, neurons, punched cards and frames as inline SVG, drawn from ./geometry.
 *
 * Every stroke carries `pathLength="1"` and the class `k-draw`, so CSS (the first
 * screen) or GSAP (`[data-draw]`, usePageMotion) can draw it in. All of it is
 * decoration: `aria-hidden`, never focusable, never behind body text.
 */
import { memo, useMemo } from 'react';
import type { ReactNode } from 'react';
import { bitsOf, divider, filigreeCorner, gear, neuron, punchCard } from './geometry';

interface SvgProps {
  className?: string;
  /** Opt this ornament into the scroll draw-in (usePageMotion). */
  draw?: boolean;
}

function Svg({ viewBox, className, draw, children }: SvgProps & { viewBox: string; children: ReactNode }) {
  return (
    <svg
      className={`k-orn ${className ?? ''}`.trim()}
      viewBox={viewBox}
      aria-hidden="true"
      focusable="false"
      data-draw={draw ? '' : undefined}
    >
      {children}
    </svg>
  );
}

function Stroke({ d, className }: { d: string; className: string }) {
  return <path d={d} pathLength={1} className={`k-draw ${className}`} />;
}

export const Gear = memo(function Gear({
  teeth = 24,
  spokes = 6,
  ...rest
}: SvgProps & { teeth?: number; spokes?: number }) {
  const p = useMemo(() => gear({ teeth, spokes }), [teeth, spokes]);
  return (
    <Svg viewBox="-110 -110 220 220" {...rest}>
      <g className="k-spin">
        <Stroke d={p.rim} className="k-s-shell" />
        <Stroke d={p.spokes} className="k-s-lattice" />
        <Stroke d={p.hub} className="k-s-core" />
      </g>
    </Svg>
  );
});

export const Neuron = memo(function Neuron({
  seed = 1,
  depth = 4,
  ...rest
}: SvgProps & { seed?: number; depth?: number }) {
  const p = useMemo(() => neuron({ seed, depth }), [seed, depth]);
  return (
    <Svg viewBox="-170 -190 340 380" {...rest}>
      <g className="k-sway">
        <Stroke d={p.dendrites} className="k-s-lattice" />
        <Stroke d={p.axon} className="k-s-spine" />
        <Stroke d={p.soma} className="k-s-shell" />
        <Stroke d={p.buttons} className="k-s-core" />
      </g>
    </Svg>
  );
});

/** A Jacquard card punched with the bits of `text` (a seed, a hash prefix): the same bytes the page quotes. */
export const PunchCard = memo(function PunchCard({ text = 'seed', ...rest }: SvgProps & { text?: string }) {
  const p = useMemo(() => punchCard(bitsOf(text)), [text]);
  return (
    <Svg viewBox="-116 -46 232 92" {...rest}>
      <Stroke d={p.card} className="k-s-shell" />
      <Stroke d={p.holes} className="k-s-core" />
      <Stroke d={p.lacing} className="k-s-spine" />
    </Svg>
  );
});

const CORNER = filigreeCorner();

/** One gilt corner; `pos` places and mirrors it. */
function Corner({ pos }: { pos: 'tl' | 'tr' | 'bl' | 'br' }) {
  return (
    <svg className={`k-corner k-corner--${pos}`} viewBox="0 0 200 200" aria-hidden="true" focusable="false">
      <path d={CORNER.fillet} pathLength={1} className="k-draw k-g-fillet" />
      <path d={CORNER.scroll} pathLength={1} className="k-draw k-g-scroll" />
      <path d={CORNER.leaves} pathLength={1} className="k-draw k-g-leaf" />
      <path d={CORNER.pearls} className="k-g-pearl" />
    </svg>
  );
}

/**
 * A gilt cartouche: four filigree corners and a double fillet around the
 * content. The ornament sits in the frame's margin, never under its text. The
 * frame is symmetrical, so its corners are placed physically and read the same
 * in either writing direction.
 */
export function Frame({
  children,
  className = '',
  as: Tag = 'div',
}: {
  children: ReactNode;
  className?: string;
  as?: 'div' | 'section' | 'article' | 'aside' | 'figure';
}) {
  return (
    <Tag className={`k-frame ${className}`.trim()}>
      <Corner pos="tl" />
      <Corner pos="tr" />
      <Corner pos="bl" />
      <Corner pos="br" />
      <div className="k-frame-inner">{children}</div>
    </Tag>
  );
}

const DIVIDER = divider();
const DIVIDER_GEAR = gear({ teeth: 16, spokes: 4 });

/** An acanthus rule between sections, with a small gear at its centre. */
export function Divider({ className = '' }: { className?: string }) {
  return (
    <div className={`k-divider ${className}`.trim()} aria-hidden="true">
      <svg viewBox="-500 -40 1000 80" preserveAspectRatio="xMidYMid meet" focusable="false" data-draw="">
        <path d={DIVIDER.stem} pathLength={1} className="k-draw k-g-scroll" />
        <path d={DIVIDER.leaves} pathLength={1} className="k-draw k-g-leaf" />
        <g transform="scale(0.32)">
          <path d={DIVIDER_GEAR.rim} pathLength={1} className="k-draw k-g-scroll" />
          <path d={DIVIDER_GEAR.hub} pathLength={1} className="k-draw k-g-leaf" />
        </g>
      </svg>
    </div>
  );
}

/** One of the three drawings by name, for data-driven pages (models, simulations). */
export function Specimen({
  kind,
  seed = 1,
  className,
  draw,
}: {
  kind: 'gear' | 'neuron' | 'card';
  seed?: number;
  className?: string;
  draw?: boolean;
}) {
  switch (kind) {
    case 'gear':
      return <Gear teeth={14 + (seed % 5) * 4} spokes={4 + (seed % 3)} className={className} draw={draw} />;
    case 'neuron':
      return <Neuron seed={seed} className={className} draw={draw} />;
    case 'card':
      return <PunchCard text={`TMC${seed}`} className={className} draw={draw} />;
  }
}

/** The brand mark, gilded: the logo file used as a mask over a gold gradient. */
export function GiltMark({ className = '' }: { className?: string }) {
  return <span className={`k-giltmark ${className}`.trim()} aria-hidden="true" />;
}
