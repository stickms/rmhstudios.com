/**
 * The cabinet's engraved plates: one line engraving per field, drawn in SVG
 * from geometry rather than pictures, with the figures each one shows. The
 * figures are real constructions (the conic sections, a Warren truss, the
 * Müller-Lyer illusion, a Lorenz curve, Cajal's neuron) so a plate means
 * something to a reader of its field. Every stroke may be engraved in by
 * motion (`orn-draw`, `pathLength="1"`); the plate is decoration beside the
 * figure list, which carries the same content in words.
 */
import { useMemo, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { FieldId } from '@/lib/rmh-research/types';

const D = { pathLength: 1, className: 'orn-draw' } as const;
const f1 = (x: number) => x.toFixed(1);

/** A branching path (lungs, dendrites, trees): `depth` forks from (x, y) at `angle` (radians). */
function branches(x: number, y: number, angle: number, len: number, depth: number, spread: number, shrink = 0.72): string {
  if (depth === 0 || len < 2) return '';
  const x2 = x + Math.cos(angle) * len;
  const y2 = y + Math.sin(angle) * len;
  return (
    `M${f1(x)} ${f1(y)} L${f1(x2)} ${f1(y2)} ` +
    branches(x2, y2, angle - spread, len * shrink, depth - 1, spread * 0.92, shrink) +
    branches(x2, y2, angle + spread * 0.86, len * shrink * 0.94, depth - 1, spread * 0.92, shrink)
  );
}

/** Parallel hatching lines across a box: the engraver's shading. */
function hatch(x: number, y: number, w: number, h: number, gap: number, slope = 1): string {
  let d = '';
  for (let k = -h; k < w; k += gap) {
    const xa = x + Math.max(0, k);
    const ya = y + Math.max(0, -k);
    const len = Math.min(w - Math.max(0, k), h - Math.max(0, -k));
    if (len > 0) d += `M${f1(xa)} ${f1(ya)} l${f1(len)} ${f1(len * slope)} `;
  }
  return d;
}

function Label({ x, y, children }: { x: number; y: number; children: string }) {
  return (
    <text x={x} y={y} className="plate-label">
      {children}
    </text>
  );
}

const ART: Record<FieldId, () => ReactNode> = {
  mathematics: () => (
    <>
      <path {...D} strokeWidth="1.4" d="M140 34 L52 250 M140 34 L228 250" />
      <ellipse {...D} cx="140" cy="250" rx="88" ry="20" strokeWidth="1.2" />
      <ellipse {...D} cx="140" cy="168" rx="50" ry="13" strokeWidth="1.1" transform="rotate(-16 140 168)" />
      <path {...D} strokeWidth="1" d="M86 218 C120 150 160 150 192 214" strokeDasharray="0" />
      <path {...D} strokeWidth="0.5" d={hatch(150, 60, 60, 180, 7, 2.4)} opacity="0.55" />
      <circle {...D} cx="312" cy="98" r="54" strokeWidth="1.2" />
      <path {...D} strokeWidth="0.9" d={Array.from({ length: 6 }, (_, i) => {
        const a = (i * Math.PI) / 3;
        const b = ((i + 1) * Math.PI) / 3;
        return `M${f1(312 + 54 * Math.cos(a))} ${f1(98 + 54 * Math.sin(a))} L${f1(312 + 54 * Math.cos(b))} ${f1(98 + 54 * Math.sin(b))}`;
      }).join(' ')} />
      <path {...D} strokeWidth="0.7" d="M258 98 H366 M312 44 V152" />
      <path {...D} strokeWidth="1.2" d={`M262 268 ${Array.from({ length: 21 }, (_, i) => {
        const x = -50 + i * 5;
        return `L${f1(312 + x)} ${f1(268 - (x * x) / 40)}`;
      }).join(' ')}`} />
      <path {...D} strokeWidth="0.8" d="M258 282 H366" />
      <circle cx="312" cy="258" r="2.4" fill="currentColor" stroke="none" />
      <Label x={316} y={256}>F</Label>
      <Label x={146} y={30}>A</Label>
      <Label x={368} y={279}>d</Label>
    </>
  ),
  'computer-science': () => {
    const nodes: { x: number; y: number; d: number }[] = [];
    const edges: string[] = [];
    const build = (x: number, y: number, d: number, w: number) => {
      nodes.push({ x, y, d });
      if (d === 4) return;
      for (const s of [-1, 1]) {
        const cx = x + s * w;
        const cy = y + 52;
        edges.push(`M${f1(x)} ${f1(y + 9)} L${f1(cx)} ${f1(cy - 9)}`);
        build(cx, cy, d + 1, w / 2);
      }
    };
    build(200, 30, 0, 96);
    return (
      <>
        <path {...D} strokeWidth="0.9" d={edges.join(' ')} />
        {nodes.map((p, i) => (
          <circle key={i} {...D} cx={p.x} cy={p.y} r={p.d === 4 ? 5 : 9} strokeWidth="1.1" />
        ))}
        {nodes
          .filter((p) => p.d === 4)
          .map((p, i) => (
            <Label key={`l${i}`} x={p.x - 3} y={p.y + 20}>
              {String(i % 2)}
            </Label>
          ))}
        <rect {...D} x="40" y="262" width="320" height="28" strokeWidth="1" />
        <path strokeWidth="0" fill="currentColor" d={Array.from({ length: 40 }, (_, i) => (i * 7) % 3 === 0 ? `M${48 + i * 7.8} ${268 + ((i * 5) % 3) * 6}h4v4h-4z` : '').join('')} />
      </>
    );
  },
  engineering: () => {
    const xs = Array.from({ length: 9 }, (_, i) => 40 + i * 40);
    const top = xs.slice(0, -1).map((x) => x + 20);
    const zig = xs
      .slice(0, -1)
      .map((x, i) => `M${x} 200 L${top[i]} 140 L${x + 40} 200`)
      .join(' ');
    return (
      <>
        <path {...D} strokeWidth="1.8" d="M30 200 H370" />
        <path {...D} strokeWidth="1.4" d={`M${top[0]} 140 H${top[top.length - 1]}`} />
        <path {...D} strokeWidth="1" d={zig} />
        <path {...D} strokeWidth="1.2" d="M40 200 L28 252 H72 L60 200 M340 200 L328 252 H372 L360 200" />
        <path {...D} strokeWidth="0.5" d={hatch(28, 252, 44, 10, 5) + hatch(328, 252, 44, 10, 5)} />
        <path {...D} strokeWidth="1" d="M200 60 V128 M193 118 L200 130 L207 118 M120 76 V128 M113 118 L120 130 L127 118 M280 76 V128 M273 118 L280 130 L287 118" />
        <path {...D} strokeWidth="0.8" d="M10 272 C40 266 60 278 90 272 C120 266 140 278 170 272 C200 266 220 278 250 272 C280 266 300 278 330 272 C360 266 380 278 395 272" />
        <path {...D} strokeWidth="0.6" d="M20 286 C50 280 70 292 100 286 C130 280 150 292 180 286 C210 280 230 292 260 286 C290 280 310 292 340 286" />
        <Label x={206} y={56}>W</Label>
      </>
    );
  },
  physics: () => {
    const swings = [-32, -16, 0, 16, 32];
    return (
      <>
        <path {...D} strokeWidth="1.4" d="M60 36 H160" />
        <path {...D} strokeWidth="0.6" d={hatch(60, 26, 100, 10, 6)} />
        {swings.map((deg, i) => {
          const a = ((90 + deg) * Math.PI) / 180;
          const x = 110 + Math.cos(a) * 170;
          const y = 36 + Math.sin(a) * 170;
          return (
            <g key={deg} opacity={deg === -32 ? 1 : 0.35 + i * 0.08}>
              <path {...D} strokeWidth={deg === -32 ? 1.2 : 0.6} d={`M110 36 L${f1(x)} ${f1(y)}`} />
              <circle {...D} cx={f1(x)} cy={f1(y)} r="11" strokeWidth={deg === -32 ? 1.3 : 0.7} />
            </g>
          );
        })}
        <path {...D} strokeWidth="0.7" strokeDasharray="3 4" d="M20 172 A170 170 0 0 0 200 172" />
        <path {...D} strokeWidth="1.3" d="M262 232 L346 232 L304 156 Z" />
        <path {...D} strokeWidth="1" d="M204 214 L284 200" />
        <path {...D} strokeWidth="0.9" d="M318 196 L392 160 M320 199 L392 176 M321 202 L392 192 M322 205 L392 208 M323 208 L392 224" />
        <Label x={104} y={28}>O</Label>
        <Label x={296} y={252}>Δ</Label>
      </>
    );
  },
  chemistry: () => (
    <>
      <circle {...D} cx="120" cy="170" r="46" strokeWidth="1.4" />
      <path {...D} strokeWidth="1.3" d="M150 135 C180 100 240 96 280 150 L300 188" />
      <path {...D} strokeWidth="1.3" d="M160 145 C186 116 236 114 270 160 L290 196" />
      <circle {...D} cx="316" cy="226" r="36" strokeWidth="1.3" />
      <path {...D} strokeWidth="1.1" d="M296 196 L304 194 M300 186 L310 190" />
      <path {...D} strokeWidth="0.5" d={hatch(286, 230, 60, 30, 5)} opacity="0.6" />
      <path {...D} strokeWidth="1.1" d="M74 230 H166 M84 230 L70 290 M156 230 L170 290 M120 230 V290" />
      <path {...D} strokeWidth="1" d="M120 226 C104 214 108 200 116 192 C114 204 124 206 122 196 C134 206 134 220 120 226 Z" />
      <path {...D} strokeWidth="0.6" d="M88 170 C100 162 140 162 152 170" />
      <path {...D} strokeWidth="0.5" d={hatch(80, 172, 80, 36, 6)} opacity="0.5" />
      <circle cx="304" cy="206" r="2" fill="currentColor" stroke="none" />
      <circle cx="306" cy="214" r="1.6" fill="currentColor" stroke="none" />
    </>
  ),
  astronomy: () => {
    const orbits = [36, 62, 92, 126, 164];
    return (
      <>
        {orbits.map((r, i) => (
          <ellipse key={r} {...D} cx="200" cy="150" rx={r} ry={r * 0.42} strokeWidth={i === 2 ? 1.1 : 0.7} />
        ))}
        <circle {...D} cx="200" cy="150" r="16" strokeWidth="1.4" />
        <path {...D} strokeWidth="0.7" d={Array.from({ length: 16 }, (_, i) => {
          const a = (i * Math.PI) / 8;
          return `M${f1(200 + Math.cos(a) * 19)} ${f1(150 + Math.sin(a) * 19)} L${f1(200 + Math.cos(a) * 26)} ${f1(150 + Math.sin(a) * 26)}`;
        }).join(' ')} />
        {orbits.map((r, i) => {
          const a = 0.6 + i * 1.3;
          const x = 200 + Math.cos(a) * r;
          const y = 150 + Math.sin(a) * r * 0.42;
          return (
            <g key={`p${r}`}>
              <circle {...D} cx={f1(x)} cy={f1(y)} r={3 + i * 0.9} strokeWidth="1" />
              {i === 2 ? <circle {...D} cx={f1(x)} cy={f1(y)} r="13" strokeWidth="0.5" /> : null}
            </g>
          );
        })}
        <path {...D} strokeWidth="1.2" d="M200 166 V250 M170 262 C180 252 220 252 230 262 M150 272 H250" />
        <path {...D} strokeWidth="0.5" d={hatch(150, 272, 100, 10, 5)} />
      </>
    );
  },
  earth: () => {
    const layer = (base: number, amp: number) =>
      `M10 ${base} ${Array.from({ length: 39 }, (_, i) => {
        const x = 10 + i * 10;
        return `L${x} ${f1(base - amp * Math.exp(-(((x - 230) / 90) ** 2)))}`;
      }).join(' ')}`;
    return (
      <>
        <path {...D} strokeWidth="1.4" d={layer(120, 40)} />
        <path {...D} strokeWidth="1.1" d={layer(160, 46)} />
        <path {...D} strokeWidth="1.1" d={layer(200, 50)} />
        <path {...D} strokeWidth="1.1" d={layer(240, 54)} />
        <path {...D} strokeWidth="1.1" d={layer(280, 58)} />
        <path {...D} strokeWidth="0.5" d={hatch(150, 130, 160, 24, 6)} opacity="0.55" />
        <path {...D} strokeWidth="0.5" d={hatch(140, 210, 180, 20, 9, -1)} opacity="0.5" />
        <path {...D} strokeWidth="0.8" d="M10 118 C20 112 30 124 40 118 C50 112 60 124 70 118 C80 112 90 124 100 118" />
        <path {...D} strokeWidth="1.2" d="M300 30 V258 M288 30 L300 6 L312 30 Z M292 18 H308" />
        <path {...D} strokeWidth="0.7" strokeDasharray="2 3" d="M300 258 V292" />
        <Label x={306} y={290}>b</Label>
      </>
    );
  },
  biology: () => (
    <>
      <path {...D} strokeWidth="1.4" d="M50 262 C70 200 120 120 214 52 C200 140 150 230 50 262 Z" />
      <path {...D} strokeWidth="1.1" d="M50 262 C100 200 150 130 214 52" />
      <path {...D} strokeWidth="0.7" d={Array.from({ length: 7 }, (_, i) => {
        const t = 0.15 + i * 0.11;
        const x = 50 + (214 - 50) * t;
        const y = 262 - (262 - 52) * t;
        return `M${f1(x)} ${f1(y)} C${f1(x - 8)} ${f1(y - 30)} ${f1(x - 30)} ${f1(y - 34)} ${f1(x - 46)} ${f1(y - 30)} M${f1(x)} ${f1(y)} C${f1(x + 22)} ${f1(y + 6)} ${f1(x + 34)} ${f1(y - 4)} ${f1(x + 46)} ${f1(y - 16)}`;
      }).join(' ')} />
      <circle {...D} cx="306" cy="160" r="72" strokeWidth="1.4" />
      <circle {...D} cx="296" cy="150" r="24" strokeWidth="1.2" />
      <circle cx="300" cy="146" r="6" fill="currentColor" stroke="none" />
      <path {...D} strokeWidth="0.7" d="M262 196 C272 186 282 206 292 196 C302 186 312 206 322 196 M266 206 C276 196 286 216 296 206 C306 196 316 216 326 206" />
      <ellipse {...D} cx="340" cy="118" rx="16" ry="8" strokeWidth="1" transform="rotate(30 340 118)" />
      <path {...D} strokeWidth="0.6" d="M330 112 C336 122 340 108 346 120 C350 128 352 116 354 122" />
      <ellipse {...D} cx="258" cy="122" rx="12" ry="6" strokeWidth="1" transform="rotate(-20 258 122)" />
    </>
  ),
  medicine: () => (
    <>
      <path {...D} strokeWidth="1.6" d="M194 20 V96 M206 20 V96" />
      <path {...D} strokeWidth="0.5" d="M194 30 H206 M194 42 H206 M194 54 H206 M194 66 H206 M194 78 H206" />
      <path {...D} strokeWidth="1" d={branches(200, 96, Math.PI * 0.82, 48, 6, 0.42)} />
      <path {...D} strokeWidth="1" d={branches(200, 96, Math.PI * 0.18, 48, 6, 0.42)} />
      <path {...D} strokeWidth="1" strokeDasharray="4 3" d="M184 104 C120 96 70 150 70 220 C70 268 110 286 160 276 C186 270 190 220 188 160 Z" />
      <path {...D} strokeWidth="1" strokeDasharray="4 3" d="M216 104 C280 96 330 150 330 220 C330 268 290 286 240 276 C214 270 210 220 212 160 Z" />
    </>
  ),
  neuroscience: () => (
    <>
      <path {...D} strokeWidth="1.4" d="M134 136 C146 122 166 126 172 140 C178 156 166 172 150 170 C134 168 124 150 134 136 Z" />
      <circle cx="152" cy="150" r="5" fill="currentColor" stroke="none" />
      <path {...D} strokeWidth="0.9" d={branches(140, 138, -2.3, 38, 5, 0.5)} />
      <path {...D} strokeWidth="0.9" d={branches(150, 132, -1.5, 40, 5, 0.46)} />
      <path {...D} strokeWidth="0.9" d={branches(136, 160, 2.4, 36, 5, 0.5)} />
      <path {...D} strokeWidth="0.9" d={branches(150, 170, 1.7, 32, 4, 0.5)} />
      <path {...D} strokeWidth="1.2" d="M172 150 H330" />
      {[0, 1, 2, 3, 4].map((i) => (
        <rect key={i} {...D} x={186 + i * 28} y="144" width="22" height="12" rx="6" strokeWidth="1" />
      ))}
      <path {...D} strokeWidth="0.9" d={branches(330, 150, -0.5, 22, 3, 0.6) + branches(330, 150, 0.5, 22, 3, 0.6)} />
      <Label x={142} y={196}>s</Label>
      <Label x={250} y={138}>a</Label>
    </>
  ),
  psychology: () => (
    <>
      <path {...D} strokeWidth="1.6" d="M50 100 H190 M50 200 H190" />
      <path {...D} strokeWidth="1.2" d="M50 100 L70 84 M50 100 L70 116 M190 100 L170 84 M190 100 L170 116" />
      <path {...D} strokeWidth="1.2" d="M50 200 L30 184 M50 200 L30 216 M190 200 L210 184 M190 200 L210 216" />
      <path {...D} strokeWidth="0.5" strokeDasharray="2 4" d="M50 70 V240 M190 70 V240" />
      <rect {...D} x="250" y="110" width="80" height="80" strokeWidth="1.3" />
      <rect {...D} x="280" y="80" width="80" height="80" strokeWidth="1.3" />
      <path {...D} strokeWidth="1.1" d="M250 110 L280 80 M330 110 L360 80 M250 190 L280 160 M330 190 L360 160" />
      <Label x={110} y={84}>a</Label>
      <Label x={110} y={238}>b</Label>
    </>
  ),
  'social-sciences': () => (
    <>
      <path {...D} strokeWidth="1.3" d="M40 30 V250 H220" />
      <path {...D} strokeWidth="1.3" d="M60 60 C110 120 150 170 210 230" />
      <path {...D} strokeWidth="1.3" d="M60 230 C110 180 150 130 210 60" />
      <path {...D} strokeWidth="0.7" strokeDasharray="3 4" d="M135 145 V250 M135 145 H40" />
      <circle cx="135" cy="145" r="3.2" fill="currentColor" stroke="none" />
      <Label x={142} y={140}>E</Label>
      <Label x={26} y={40}>P</Label>
      <Label x={214} y={266}>Q</Label>
      <Label x={196} y={56}>S</Label>
      <Label x={198} y={244}>D</Label>
      <rect {...D} x="256" y="70" width="120" height="120" strokeWidth="1.2" />
      <path {...D} strokeWidth="0.8" d="M256 190 L376 70" />
      <path {...D} strokeWidth="1.3" d="M256 190 C320 186 356 150 376 70" />
      <path {...D} strokeWidth="0.5" d={hatch(262, 96, 100, 90, 8)} opacity="0.45" />
      <Label x={360} y={206}>L</Label>
    </>
  ),
};

/** The plate's engraving for one field. */
export function FieldPlate({ field, className = '' }: { field: FieldId; className?: string }) {
  const Art = ART[field];
  return (
    <svg className={`plate-svg ${className}`.trim()} viewBox="0 0 400 300" fill="none" stroke="currentColor" strokeLinecap="round" aria-hidden="true">
      <rect x="4" y="4" width="392" height="292" strokeWidth="0.6" opacity="0.5" />
      {Art()}
    </svg>
  );
}

export interface PlateFigure {
  /** "Fig. 1" etc. are the sheet's; this is the figure's title and its note. */
  title: string;
  note: string;
}

/** What each plate draws, in words: the figure list beside the engraving. */
export function usePlateFigures(): (field: FieldId) => PlateFigure[] {
  const { t } = useTranslation('c-rmh-research');
  return useMemo(() => {
    const table: Record<FieldId, PlateFigure[]> = {
      mathematics: [
        { title: t('plate-mathematics-1', { defaultValue: 'The sections of a cone' }), note: t('plate-mathematics-1-note', { defaultValue: 'A plane through a cone at different angles cuts a circle, an ellipse, a parabola or a hyperbola: four curves, one construction.' }) },
        { title: t('plate-mathematics-2', { defaultValue: 'The hexagon in its circle' }), note: t('plate-mathematics-2-note', { defaultValue: 'Six chords each equal to the radius close exactly: the side of the inscribed hexagon is the radius itself.' }) },
        { title: t('plate-mathematics-3', { defaultValue: 'A parabola from focus and directrix' }), note: t('plate-mathematics-3-note', { defaultValue: 'Every point on the curve is as far from the point F as from the line d.' }) },
      ],
      'computer-science': [
        { title: t('plate-cs-1', { defaultValue: 'A complete binary tree of depth four' }), note: t('plate-cs-1-note', { defaultValue: 'Thirty-one nodes, sixteen leaves, so each leaf is found in four decisions, which is why balanced trees search in logarithmic time.' }) },
        { title: t('plate-cs-2', { defaultValue: 'A punched record' }), note: t('plate-cs-2-note', { defaultValue: 'Data as holes in a card, read by position: the oldest storage format still drawn in every textbook.' }) },
      ],
      engineering: [
        { title: t('plate-engineering-1', { defaultValue: 'A Warren truss under load' }), note: t('plate-engineering-1-note', { defaultValue: 'Equilateral triangles carry the deck: each diagonal is purely in tension or compression, so the members can be thin.' }) },
        { title: t('plate-engineering-2', { defaultValue: 'Piers in running water' }), note: t('plate-engineering-2-note', { defaultValue: 'The supports stand in the current, which is where most bridges are lost: to scour at the footing, not to load.' }) },
      ],
      physics: [
        { title: t('plate-physics-1', { defaultValue: 'A pendulum through its swing' }), note: t('plate-physics-1-note', { defaultValue: 'For small swings the period depends only on the length and gravity, not on the weight of the bob or the width of the arc.' }) },
        { title: t('plate-physics-2', { defaultValue: 'White light through a prism' }), note: t('plate-physics-2-note', { defaultValue: 'Each colour bends by a different amount, so one beam leaves as a spectrum.' }) },
      ],
      chemistry: [
        { title: t('plate-chemistry-1', { defaultValue: 'A retort and its receiver' }), note: t('plate-chemistry-1-note', { defaultValue: 'Heat drives the volatile part up and over; it condenses in the neck and collects in the cooler flask.' }) },
        { title: t('plate-chemistry-2', { defaultValue: 'The lamp and stand' }), note: t('plate-chemistry-2-note', { defaultValue: 'Distillation separates by boiling point: the oldest purification in the laboratory and still the commonest.' }) },
      ],
      astronomy: [
        { title: t('plate-astronomy-1', { defaultValue: 'An orrery of five planets' }), note: t('plate-astronomy-1-note', { defaultValue: 'Orbits drawn in perspective about the sun; an outer planet takes longer to go round, as Kepler’s third law sets.' }) },
        { title: t('plate-astronomy-2', { defaultValue: 'A satellite about the third planet' }), note: t('plate-astronomy-2-note', { defaultValue: 'A moon on its own small circle, carried along the larger one.' }) },
      ],
      earth: [
        { title: t('plate-earth-1', { defaultValue: 'Strata folded into an anticline' }), note: t('plate-earth-1-note', { defaultValue: 'Layers laid down flat and later arched: the oldest rock is at the core of the fold.' }) },
        { title: t('plate-earth-2', { defaultValue: 'A borehole through the fold' }), note: t('plate-earth-2-note', { defaultValue: 'A core drilled at the crest reads the layers in the order they were deposited.' }) },
      ],
      biology: [
        { title: t('plate-biology-1', { defaultValue: 'A leaf and its venation' }), note: t('plate-biology-1-note', { defaultValue: 'A midrib and alternate veins: the network that carries water out and sugar back.' }) },
        { title: t('plate-biology-2', { defaultValue: 'A cell in section' }), note: t('plate-biology-2-note', { defaultValue: 'Nucleus and nucleolus, the folded membrane of the reticulum, and two mitochondria with their cristae.' }) },
      ],
      medicine: [
        { title: t('plate-medicine-1', { defaultValue: 'The bronchial tree' }), note: t('plate-medicine-1-note', { defaultValue: 'The windpipe divides again and again, about twenty-three times, until the air reaches some three hundred million alveoli.' }) },
        { title: t('plate-medicine-2', { defaultValue: 'The two lungs in outline' }), note: t('plate-medicine-2-note', { defaultValue: 'The left is the smaller of the two: it makes room for the heart.' }) },
      ],
      neuroscience: [
        { title: t('plate-neuroscience-1', { defaultValue: 'A neuron, after Cajal' }), note: t('plate-neuroscience-1-note', { defaultValue: 'Dendrites gather input to the cell body s; one axon a carries the output away.' }) },
        { title: t('plate-neuroscience-2', { defaultValue: 'The myelinated axon' }), note: t('plate-neuroscience-2-note', { defaultValue: 'Insulating sheaths with gaps between them: the signal jumps from gap to gap, many times faster than along bare fibre.' }) },
      ],
      psychology: [
        { title: t('plate-psychology-1', { defaultValue: 'The Müller-Lyer figures' }), note: t('plate-psychology-1-note', { defaultValue: 'Lines a and b are the same length. Almost everyone sees b as longer, and still does after measuring them.' }) },
        { title: t('plate-psychology-2', { defaultValue: 'The Necker cube' }), note: t('plate-psychology-2-note', { defaultValue: 'One drawing, two cubes: perception flips between them and cannot hold both at once.' }) },
      ],
      'social-sciences': [
        { title: t('plate-social-1', { defaultValue: 'Supply, demand and equilibrium' }), note: t('plate-social-1-note', { defaultValue: 'Where the supply curve S meets the demand curve D, at E, the market clears at one price and one quantity.' }) },
        { title: t('plate-social-2', { defaultValue: 'A Lorenz curve' }), note: t('plate-social-2-note', { defaultValue: 'Share of income against share of people: the further the curve L bows from the diagonal, the less equal the distribution.' }) },
      ],
    };
    return (field: FieldId) => table[field];
  }, [t]);
}
