/**
 * The cabinet's engraved plates: one engraving per field, drawn in SVG from
 * geometry rather than pictures. Each is a different drawing of a real
 * construction of its science (the conic sections, a Warren truss, the
 * Müller-Lyer illusion, a Lorenz curve, Cajal's neuron) cut the way a
 * nineteenth-century engraver cut it: three line weights (`e3` contour,
 * `e2` form, `e1` hairline), shade laid in as hatching on the side away from
 * one light (upper left), and, on the plate page, numbered callouts whose
 * leader lines run to the parts the figure captions describe. Contours are
 * engraved in by motion (`orn-draw`, `pathLength="1"`); the plate is
 * decoration beside the figure list, which carries the same content in words.
 */
import { useId, useMemo, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { FieldId } from '@/lib/rmh-research/types';

const D = { pathLength: 1, className: 'orn-draw' } as const;
const f1 = (x: number) => x.toFixed(1);
type Pt = readonly [number, number];
const poly = (pts: readonly Pt[], close = false) => `M${pts.map(([x, y]) => `${f1(x)} ${f1(y)}`).join(' L')}${close ? ' Z' : ''}`;

interface HatchOpts {
  /** Line angle in degrees (0 = horizontal). */
  angle?: number;
  gap?: number;
  /** Bounding box of the shape, x y w h: the lines are laid across it only. */
  box: readonly [number, number, number, number];
  /** Shade only the side away from the light: the shape's lit copy, moved by this vector, is cut out. */
  light?: Pt;
  /** Dotted instead of solid (stipple). */
  dots?: boolean;
  weight?: 'e1' | 'e2';
}

/** Parallel lines across a box at an angle, as one path. */
function hatchPath({ angle = 45, gap = 3, box: [bx, by, bw, bh] }: HatchOpts): string {
  const a = (angle * Math.PI) / 180;
  const d: Pt = [Math.cos(a), Math.sin(a)];
  const n: Pt = [-d[1], d[0]];
  const cx = bx + bw / 2;
  const cy = by + bh / 2;
  const half = Math.hypot(bw, bh) / 2;
  let out = '';
  for (let s = -half; s <= half; s += gap) {
    const px = cx + n[0] * s;
    const py = cy + n[1] * s;
    out += `M${f1(px - d[0] * half)} ${f1(py - d[1] * half)} L${f1(px + d[0] * half)} ${f1(py + d[1] * half)} `;
  }
  return out;
}

interface Kit {
  /** Hatching clipped to a shape (a fragment of JSX), optionally only the shadow side. */
  H: (shape: ReactNode, o: HatchOpts) => ReactNode;
  /** A callout: a dot on the part, a leader, a label. Shown on the plate page only. */
  C: (p: Pt, l: Pt, text: string, anchor?: 'start' | 'end') => ReactNode;
  fig: (n: number) => string;
}

function Art({ field, uid, callouts, fig }: { field: FieldId; uid: string; callouts: boolean; fig: (n: number) => string }) {
  let k = 0;
  const kit: Kit = {
    fig,
    H: (shape, o) => {
      const id = `${uid}h${k++}`;
      return (
        <g className="plate-hatch" key={id}>
          <defs>
            <clipPath id={`${id}c`}>{shape}</clipPath>
            {o.light ? (
              <mask id={`${id}m`} maskUnits="userSpaceOnUse" x="0" y="0" width="400" height="300">
                <rect width="400" height="300" fill="#fff" stroke="none" />
                <g transform={`translate(${o.light[0]} ${o.light[1]})`} fill="#000" stroke="none">
                  {shape}
                </g>
              </mask>
            ) : null}
          </defs>
          <g clipPath={`url(#${id}c)`}>
            <path
              className={o.weight ?? 'e1'}
              mask={o.light ? `url(#${id}m)` : undefined}
              d={hatchPath(o)}
              strokeDasharray={o.dots ? '0.1 3.2' : undefined}
              strokeLinecap={o.dots ? 'round' : 'butt'}
            />
          </g>
        </g>
      );
    },
    C: (p, l, text, anchor = 'start') =>
      callouts ? (
        <g className="plate-co" key={`co${k++}`}>
          <path className="e1" d={`M${p[0]} ${p[1]} L${l[0]} ${l[1]}`} />
          <circle cx={p[0]} cy={p[1]} r="1.7" className="plate-dot" />
          <text x={l[0] + (anchor === 'end' ? -4 : 4)} y={l[1] + 3.5} textAnchor={anchor} className="plate-label">
            {text}
          </text>
        </g>
      ) : null,
  };
  return <>{ART[field](kit)}</>;
}

/** A tree of forks as segments grouped by depth, so the trunk can be cut heavier than the twigs. */
function tree(x: number, y: number, angle: number, len: number, depth: number, spread: number, shrink: number, level = 0, out: string[] = []): string[] {
  if (depth === 0 || len < 2) return out;
  const x2 = x + Math.cos(angle) * len;
  const y2 = y + Math.sin(angle) * len;
  out[level] = `${out[level] ?? ''}M${f1(x)} ${f1(y)} L${f1(x2)} ${f1(y2)} `;
  tree(x2, y2, angle - spread, len * shrink, depth - 1, spread * 0.92, shrink, level + 1, out);
  tree(x2, y2, angle + spread * 0.86, len * shrink * 0.94, depth - 1, spread * 0.92, shrink, level + 1, out);
  return out;
}
const weightOf = (level: number) => (level < 2 ? 'e3' : level < 4 ? 'e2' : 'e1');

const PAPER = 'var(--plate-ground, #efe5cf)';

const ART: Record<FieldId, (k: Kit) => ReactNode> = {
  mathematics: ({ H, C, fig }) => {
    const cone = poly([[110, 34], [32, 214], [188, 214]], true);
    const hex: Pt[] = Array.from({ length: 6 }, (_, i) => [312 + 44 * Math.cos((i * Math.PI) / 3), 76 + 44 * Math.sin((i * Math.PI) / 3)] as Pt);
    const para = `M${Array.from({ length: 21 }, (_, i) => {
      const x = -52 + i * 5.2;
      return `${f1(312 + x)} ${f1(237 - (x * x) / 60)}`;
    }).join(' L')}`;
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <g className="e2">
          <path {...D} className="e3 orn-draw" d="M110 34 L32 214 M110 34 L188 214" />
          <path {...D} className="e3 orn-draw" d="M32 214 A78 18 0 0 0 188 214" />
          <path className="e1" strokeDasharray="3 3" d="M32 214 A78 18 0 0 1 188 214" />
          <path {...D} className="e2 orn-draw" d="M50 150 L176 118 L186 134 L60 168 Z" />
          <ellipse {...D} className="e3 orn-draw" cx="118" cy="143" rx="48" ry="11" transform="rotate(-14 118 143)" />
        </g>
        {H(<path d={cone} />, { angle: 62, gap: 3.4, box: [32, 34, 156, 180], light: [-26, 0] })}
        {H(<ellipse cx="118" cy="143" rx="48" ry="11" transform="rotate(-14 118 143)" />, { angle: 0, gap: 2.4, box: [60, 110, 120, 70], light: [-6, -4], weight: 'e2' })}
        {C([156, 132], [214, 112], fig(1))}
        <g className="e2">
          <circle {...D} className="e3 orn-draw" cx="312" cy="76" r="44" />
          <path {...D} className="e2 orn-draw" d={poly(hex, true)} />
          <path className="e1" d={hex.map(([x, y]) => `M312 76 L${f1(x)} ${f1(y)}`).join(' ')} />
          <path className="e1" strokeDasharray="2 3" d="M334 38 A44 44 0 0 1 356 76" />
        </g>
        {H(<path d={poly([[312, 76], hex[0] as Pt, hex[1] as Pt], true)} />, { angle: 0, gap: 2.6, box: [312, 38, 44, 40], weight: 'e1' })}
        {C([334, 38], [352, 20], fig(2), 'end')}
        <g className="e2">
          <path {...D} className="e3 orn-draw" d={para} />
          <path {...D} className="e2 orn-draw" d="M244 252 H378" />
          <path className="e1" d="M312 252 V274 M250 252 l-5 7 M268 252 l-5 7 M286 252 l-5 7 M304 252 l-5 7 M322 252 l-5 7 M340 252 l-5 7 M358 252 l-5 7 M376 252 l-5 7" />
          <path className="e1" strokeDasharray="2 3" d="M346 217.7 L312 222 M346 217.7 V252" />
          <circle cx="312" cy="222" r="2.4" className="plate-dot" />
          <circle cx="346" cy="217.7" r="2" className="plate-dot" />
        </g>
        <text x="318" y="216" className="plate-label">F</text>
        <text x="374" y="246" textAnchor="end" className="plate-label">d</text>
        <text x="316" y="270" className="plate-label">A</text>
        {C([262, 204], [246, 190], fig(3), 'end')}
      </>
    );
  },

  'computer-science': ({ H, C, fig }) => {
    const nodes: { x: number; y: number; d: number; i: number }[] = [];
    const edges: string[] = [];
    let leaf = 0;
    const build = (x: number, y: number, d: number, w: number) => {
      const me = { x, y, d, i: d === 4 ? leaf++ : -1 };
      nodes.push(me);
      if (d === 4) return;
      for (const s of [-1, 1]) {
        edges.push(`M${f1(x)} ${f1(y)} L${f1(x + s * w)} ${f1(y + 42)}`);
        build(x + s * w, y + 42, d + 1, w / 2);
      }
    };
    build(200, 36, 0, 84);
    // the path of four decisions: always the second branch from the root, then left, right, left
    const path: Pt[] = [[200, 36], [284, 78], [242, 120], [263, 162], [252.5, 204]];
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path className="e1" d={edges.join(' ')} />
        <path {...D} className="e3 orn-draw" d={poly(path)} />
        {nodes.map((p, i) => (
          <circle key={i} cx={p.x} cy={p.y} r={p.d === 4 ? 4.6 : 8.5 - p.d * 0.6} fill={PAPER} className={p.d < 2 ? 'e3' : 'e2'} />
        ))}
        {H(<circle cx="200" cy="36" r="8.5" />, { angle: 45, gap: 1.8, box: [190, 26, 20, 20], weight: 'e1' })}
        {H(<circle cx="284" cy="80" r="7.9" />, { angle: -45, gap: 1.8, box: [274, 70, 20, 20] })}
        {nodes.filter((p) => p.d === 4).map((p) => <circle key={`f${p.i}`} cx={p.x} cy={p.y} r="2.4" className="plate-dot" />)}
        {nodes.filter((p) => p.d === 4).map((p) => (
          <text key={`l${p.i}`} x={p.x} y={p.y + 14} textAnchor="middle" className="plate-label plate-num">{String((p.i * 5) % 2)}</text>
        ))}
        {C([192, 33], [112, 24], fig(1), 'end')}
        <path {...D} className="e3 orn-draw" d="M62 252 H360 V284 H40 V274 Z" />
        <path className="e1" d="M40 274 L62 252" />
        {Array.from({ length: 38 }, (_, i) => {
          const rows = (i * 7 + (i >> 2)) % 4;
          return Array.from({ length: 4 }, (_, r) => (rows === r || (i * 3 + r) % 5 === 0 ? <rect key={`${i}-${r}`} x={72 + i * 7.5} y={255 + r * 6.4} width="3.4" height="4.2" className="plate-hole" /> : null));
        })}
        {H(<path d="M62 252 H360 V284 H40 V274 Z" />, { angle: 0, gap: 3, box: [40, 252, 320, 32], light: [0, -4] })}
        {C([352, 252], [372, 236], fig(2), 'end')}
      </>
    );
  },

  engineering: ({ H, C, fig }) => {
    const xs = Array.from({ length: 9 }, (_, i) => 60 + i * 35);
    const tops = xs.slice(0, -1).map((x) => x + 17.5);
    const zig = xs.slice(0, -1).map((x, i) => `M${x} 146 L${tops[i]} 100 L${x + 35} 146`).join(' ');
    const pier = (x: number) => poly([[x - 22, 146], [x + 22, 146], [x + 28, 252], [x - 28, 252]], true);
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path className="e1" d={Array.from({ length: 12 }, (_, i) => `M14 ${202 + i * i * 0.55 + i * 2.5} H386`).join(' ')} />
        <path fill={PAPER} className="e3" d={`${pier(52)} `} />
        <path fill={PAPER} className="e3" d={`${pier(348)} `} />
        {H(<path d={pier(52)} />, { angle: 38, gap: 3.2, box: [24, 146, 56, 106], light: [-14, 0] })}
        {H(<path d={pier(348)} />, { angle: 38, gap: 3.2, box: [320, 146, 56, 106], light: [-14, 0] })}
        {H(<path d={pier(52)} />, { angle: -52, gap: 3.2, box: [24, 146, 56, 106], light: [-14, 0] })}
        {H(<path d={pier(348)} />, { angle: -52, gap: 3.2, box: [320, 146, 56, 106], light: [-14, 0] })}
        <path {...D} className="e2 orn-draw" d="M14 202 C40 198 60 206 82 202 M318 202 C340 198 360 206 386 202" />
        <path {...D} className="e3 orn-draw" d="M14 262 H20 C34 262 36 278 52 278 C68 278 70 262 84 262 H316 C330 262 332 278 348 278 C364 278 366 262 380 262 H386" />
        <path {...D} className="e3 orn-draw" d="M60 146 H340" />
        <path {...D} className="e3 orn-draw" d="M77.5 100 H322.5" />
        <path {...D} className="e2 orn-draw" d={zig} />
        <path {...D} className="e3 orn-draw" d="M30 146 H370 M30 152 H370" />
        {H(<path d="M30 146 H370 V152 H30 Z" />, { angle: 0, gap: 1.6, box: [30, 146, 340, 6] })}
        <path className="e2" d="M130 60 V90 M124 82 L130 92 L136 82 M200 60 V90 M194 82 L200 92 L206 82 M270 60 V90 M264 82 L270 92 L276 82" />
        <path className="e1" d="M120 58 H280" />
        <text x="204" y="52" className="plate-label">W</text>
        {C([165, 126], [118, 76], fig(1), 'end')}
        {C([56, 236], [98, 270], fig(2))}
      </>
    );
  },

  physics: ({ H, C, fig }) => {
    const swings = [-32, -16, 0, 16, 32];
    const bob = (deg: number): Pt => {
      const a = ((90 + deg) * Math.PI) / 180;
      return [110 + Math.cos(a) * 170, 36 + Math.sin(a) * 170];
    };
    const [bx, by] = bob(-32);
    const prism = poly([[262, 232], [346, 232], [304, 158]], true);
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path {...D} className="e3 orn-draw" d="M56 34 H164" />
        {H(<path d="M56 24 H164 V34 H56 Z" />, { angle: 45, gap: 3.2, box: [56, 24, 108, 10] })}
        <path className="e1" strokeDasharray="3 3" d="M110 36 V206" />
        <path className="e1" d={swings.map((deg) => {
          const a = ((90 + deg) * Math.PI) / 180;
          return `M${f1(110 + Math.cos(a) * 176)} ${f1(36 + Math.sin(a) * 176)} L${f1(110 + Math.cos(a) * 184)} ${f1(36 + Math.sin(a) * 184)}`;
        }).join(' ')} />
        <path className="e1" strokeDasharray="1 3" d="M18 180 A170 170 0 0 0 202 180" />
        {swings.map((deg, i) => {
          const [x, y] = bob(deg);
          const main = deg === -32;
          return (
            <g key={deg} opacity={main ? 1 : 0.42 + i * 0.05}>
              <path className={main ? 'e2' : 'e1'} d={`M110 36 L${f1(x)} ${f1(y)}`} />
              <circle cx={f1(x)} cy={f1(y)} r="11" fill={PAPER} className={main ? 'e3' : 'e1'} />
            </g>
          );
        })}
        {H(<circle cx={f1(bx)} cy={f1(by)} r="11" />, { angle: 55, gap: 1.7, box: [bx - 11, by - 11, 22, 22], light: [-4.5, -4.5] })}
        <circle cx="110" cy="36" r="2.4" className="plate-dot" />
        <text x="102" y="26" className="plate-label" textAnchor="end">O</text>
        {C([bx + 8, by - 8], [226, 118], fig(1))}
        <path {...D} className="e3 orn-draw" d={prism} />
        {H(<path d={prism} />, { angle: 58, gap: 2.2, box: [262, 158, 84, 74], light: [-16, 4] })}
        <path {...D} className="e2 orn-draw" d="M196 218 L286 202" />
        <path className="e2" d="M276 196 L288 201.6 L278 208" />
        <path className="e1" d={Array.from({ length: 7 }, (_, i) => `M322 198 L372 ${156 + i * 11}`).join(' ')} />
        <path className="e2" d="M322 198 L372 156 M322 198 L372 222" />
        {C([346, 232], [372, 262], fig(2), 'end')}
        <text x="382" y="158" className="plate-label">R</text>
        <text x="382" y="228" className="plate-label">V</text>
      </>
    );
  },

  chemistry: ({ H, C, fig }) => {
    const bulb = <circle cx="130" cy="150" r="46" />;
    const flask = <circle cx="300" cy="238" r="32" />;
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <circle {...D} className="e3 orn-draw" cx="130" cy="150" r="46" fill={PAPER} />
        <path {...D} className="e3 orn-draw" d="M162 120 C206 84 270 100 294 152 L304 188" />
        <path {...D} className="e2 orn-draw" d="M170 136 C206 108 256 120 278 160 L288 190" />
        <path className="e2" d="M288 190 L292 204 M304 188 L308 204" />
        {H(bulb, { angle: 52, gap: 2, box: [84, 104, 92, 92], light: [-9, -9] })}
        {H(<path d="M84 160 A46 46 0 0 0 176 160 Z" />, { angle: 0, gap: 2.8, box: [84, 160, 92, 40] })}
        <path className="e1" d="M92 160 H168" />
        <circle {...D} className="e3 orn-draw" cx="300" cy="238" r="32" fill={PAPER} />
        <path {...D} className="e3 orn-draw" d="M292 206 V196 M308 206 V196 M288 196 H312" />
        {H(flask, { angle: 52, gap: 2, box: [268, 206, 64, 64], light: [-7, -7] })}
        {H(<path d="M270 236 H330 V270 H270 Z" />, { angle: 0, gap: 3, box: [268, 236, 64, 34] })}
        <path className="e1" d="M272 236 H328" />
        <path className="e1" d="M300 190 C300 196 302 200 300 206" strokeDasharray="1.5 2.5" />
        <path {...D} className="e2 orn-draw" d="M72 202 A58 7 0 0 0 188 202 A58 7 0 0 0 72 202" />
        <path className="e3" d="M80 206 L70 282 M180 206 L190 282" />
        <path className="e2" d="M126 288 L124 206 M136 206 L134 288" strokeOpacity="0" />
        <path {...D} className="e3 orn-draw" d="M100 264 C100 250 112 246 130 246 C148 246 160 250 160 264 C160 276 148 282 130 282 C112 282 100 276 100 264 Z" fill={PAPER} />
        <path className="e2" d="M126 246 V238 H134 V246" />
        {H(<path d="M100 264 C100 250 112 246 130 246 C148 246 160 250 160 264 C160 276 148 282 130 282 C112 282 100 276 100 264 Z" />, { angle: 60, gap: 1.8, box: [100, 246, 60, 36], light: [-8, -5] })}
        <path {...D} className="e3 orn-draw" d="M130 236 C122 226 126 218 130 212 C132 220 138 220 136 214 C144 224 140 232 130 236 Z" />
        {C([92, 118], [56, 66], fig(1))}
        {C([158, 268], [208, 274], fig(2))}
        <text x="306" y="188" className="plate-label">c</text>
      </>
    );
  },

  astronomy: ({ H, C, fig }) => {
    const orbits = [36, 62, 92, 126, 164];
    const cx = 200;
    const cy = 138;
    const planets = orbits.map((r, i) => {
      const a = 0.5 + i * 1.3;
      return { r, x: cx + Math.cos(a) * r, y: cy + Math.sin(a) * r * 0.42, pr: 3.6 + i * 0.9 };
    });
    const ticks = Array.from({ length: 72 }, (_, i) => {
      const a = (i * Math.PI) / 36;
      const len = i % 6 === 0 ? 8 : 4;
      const x1 = cx + Math.cos(a) * 164;
      const y1 = cy + Math.sin(a) * 164 * 0.42;
      const x2 = cx + Math.cos(a) * (164 + len);
      const y2 = cy + Math.sin(a) * (164 + len) * 0.42;
      return `M${f1(x1)} ${f1(y1)} L${f1(x2)} ${f1(y2)}`;
    }).join(' ');
    const p3 = planets[2] as { x: number; y: number };
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path className="e1" d={ticks} />
        {orbits.map((r, i) => (
          <ellipse key={r} {...D} className={i === 4 ? 'e2 orn-draw' : 'e1 orn-draw'} cx={cx} cy={cy} rx={r} ry={r * 0.42} />
        ))}
        <path className="e1" d={planets.map((p) => `M${cx} ${cy} L${f1(p.x)} ${f1(p.y)}`).join(' ')} strokeDasharray="1 3" />
        <path {...D} className="e3 orn-draw" d="M200 156 V262 M178 262 C186 254 214 254 222 262 M150 276 H250" />
        {H(<path d="M150 276 H250 V286 H150 Z" />, { angle: 45, gap: 3, box: [150, 276, 100, 10] })}
        <path className="e2" d="M176 262 C186 250 214 250 224 262" />
        <circle {...D} className="e3 orn-draw" cx={cx} cy={cy} r="15" fill={PAPER} />
        {H(<circle cx={cx} cy={cy} r="15" />, { angle: 30, gap: 1.6, box: [185, 123, 30, 30], light: [-5, -5] })}
        <path className="e1" d={Array.from({ length: 24 }, (_, i) => {
          const a = (i * Math.PI) / 12;
          const l = i % 2 ? 24 : 29;
          return `M${f1(cx + Math.cos(a) * 18)} ${f1(cy + Math.sin(a) * 18)} L${f1(cx + Math.cos(a) * l)} ${f1(cy + Math.sin(a) * l)}`;
        }).join(' ')} />
        {planets.map((p, i) => (
          <g key={p.r}>
            <circle cx={f1(p.x)} cy={f1(p.y)} r={p.pr} fill={PAPER} className="e2" />
            {H(<circle cx={f1(p.x)} cy={f1(p.y)} r={p.pr} />, { angle: 50, gap: 1.4, box: [p.x - p.pr, p.y - p.pr, p.pr * 2, p.pr * 2], light: [-p.pr * 0.45, -p.pr * 0.45] })}
            {i === 3 ? <ellipse cx={f1(p.x)} cy={f1(p.y)} rx={p.pr * 2.1} ry={p.pr * 0.55} className="e1" transform={`rotate(-18 ${f1(p.x)} ${f1(p.y)})`} /> : null}
          </g>
        ))}
        <circle cx={f1(p3.x)} cy={f1(p3.y)} r="14" className="e1" strokeDasharray="2 2.5" />
        <circle cx={f1(p3.x + 10)} cy={f1(p3.y - 9.5)} r="2.8" fill={PAPER} className="e2" />
        {C([p3.x + 12, p3.y - 12], [150, 66], fig(2))}
        {C([51.4, 108.9], [30, 62], fig(1))}
      </>
    );
  },

  earth: ({ H, C, fig }) => {
    const bases = [78, 110, 146, 184, 224, 258];
    const amp = [38, 42, 46, 50, 54, 58];
    const yAt = (i: number, x: number) => (bases[i] as number) - (amp[i] as number) * Math.exp(-(((x - 158) / 82) ** 2));
    const xs = Array.from({ length: 27 }, (_, i) => 28 + i * 10);
    const line = (i: number) => xs.map((x) => `${f1(x)} ${f1(Math.min(yAt(i, x), 250))}`);
    const band = (i: number) => `M${line(i).join(' L')} L${[...line(i + 1)].reverse().join(' L')} Z`;
    const hatches: Parameters<Kit['H']>[1][] = [
      { dots: true, angle: 0, gap: 5, box: [28, 34, 260, 216] },
      { angle: 0, gap: 3.2, box: [28, 34, 260, 216] },
      { angle: 45, gap: 3.6, box: [28, 34, 260, 216] },
      { angle: 80, gap: 3, box: [28, 34, 260, 216], weight: 'e2' },
      { angle: -35, gap: 2.4, box: [28, 34, 260, 216] },
    ];
    const coreX = 322;
    const cut = (i: number) => Math.min(yAt(i, 158), 250);
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <clipPath id="earth-frame"><rect x="28" y="34" width="260" height="216" /></clipPath>
        {hatches.map((h, i) => <g key={i}>{H(<path d={band(i)} />, h)}</g>)}
        <g clipPath="url(#earth-frame)">
          {bases.slice(0, 5).map((_, i) => (
            <path key={i} {...D} className={i === 0 ? 'e3 orn-draw' : 'e2 orn-draw'} d={`M${line(i).join(' L')}`} fill="none" />
          ))}
        </g>
        <rect {...D} className="e3 orn-draw" x="28" y="34" width="260" height="216" />
        <rect x="152" y="34" width="12" height="216" fill={PAPER} className="e2" />
        <path className="e1" d="M158 34 V250" strokeDasharray="1.5 3" />
        {hatches.map((h, i) => {
          const y0 = i === 0 ? 34 : cut(i - 1);
          const y1 = cut(i);
          return (
            <g key={`c${i}`}>
              <rect x={coreX - 12} y={y0 + 0.5} width="24" height={Math.max(y1 - y0 - 1, 1)} fill={PAPER} className="e2" />
              {H(<rect x={coreX - 12} y={y0 + 0.5} width="24" height={Math.max(y1 - y0 - 1, 1)} />, { ...h, light: [-7, 0] })}
              <path className="e1" strokeDasharray="1.5 3" d={`M164 ${f1(y1)} L${coreX - 12} ${f1(y1)}`} />
            </g>
          );
        })}
                {C([70, 70], [44, 24], fig(1))}
        {C([coreX + 12, 90], [338, 56], fig(2))}
      </>
    );
  },

  biology: ({ H, C, fig }) => {
    const leaf = 'M40 262 C56 190 120 110 214 50 C220 140 140 232 40 262 Z';
    const veins = Array.from({ length: 8 }, (_, i) => {
      const t = 0.14 + i * 0.1;
      const x = 40 + 174 * t;
      const y = 262 - 212 * t;
      return `M${f1(x)} ${f1(y)} C${f1(x - 6)} ${f1(y - 28 + t * 8)} ${f1(x - 26)} ${f1(y - 36)} ${f1(x - 44 + t * 10)} ${f1(y - 34 + t * 12)} M${f1(x)} ${f1(y)} C${f1(x + 20)} ${f1(y + 8)} ${f1(x + 34)} ${f1(y - 2)} ${f1(x + 48 - t * 14)} ${f1(y - 18 - t * 4)}`;
    }).join(' ');
    const cell = <circle cx="304" cy="164" r="72" />;
    const mito = (x: number, y: number, rot: number) => (
      <g key={`${x}`} transform={`rotate(${rot} ${x} ${y})`}>
        <ellipse cx={x} cy={y} rx="15" ry="7" fill={PAPER} className="e2" />
        <path className="e1" d={`M${x - 11} ${y} h4 v-4 M${x - 5} ${y} h4 v5 M${x + 1} ${y} h4 v-5 M${x + 7} ${y} h4 v4`} />
      </g>
    );
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path {...D} className="e3 orn-draw" d={leaf} fill={PAPER} />
        <path className="e3" d="M40 262 C58 200 120 130 214 50" />
        <path className="e2" d="M40 262 L28 284 C24 288 20 286 24 282" />
        {H(<path d={leaf} />, { angle: 64, gap: 2.4, box: [30, 50, 190, 214], light: [-18, -10] })}
        <clipPath id="bio-leaf"><path d={leaf} /></clipPath>
        <path className="e1" clipPath="url(#bio-leaf)" d={veins} />
        <circle {...D} className="e3 orn-draw" cx="304" cy="164" r="72" fill={PAPER} />
        <circle className="e1" cx="304" cy="164" r="68" />
        {H(cell, { angle: 50, gap: 2.2, box: [232, 92, 144, 144], light: [-12, -12] })}
        <circle cx="292" cy="150" r="26" fill={PAPER} className="e3" />
        <circle cx="292" cy="150" r="22" className="e1" strokeDasharray="1 2.5" />
        <circle cx="296" cy="146" r="8" fill="currentColor" className="e1" />
        {H(<circle cx="292" cy="150" r="26" />, { angle: 0, gap: 1.8, box: [266, 124, 52, 52], light: [-7, -7] })}
        <path className="e1" d="M262 204 C274 192 286 216 298 204 C310 192 322 216 334 204 M266 214 C278 202 290 226 302 214 C314 202 326 226 338 214 M270 224 C282 212 294 236 306 224 C318 212 330 236 342 224" />
        <path className="e1" d="M330 116 C340 108 352 112 358 124" />
        {mito(342, 130, 28)}
        {mito(268, 120, -24)}
        {mito(330, 190, 70)}
        {C([128, 170], [64, 120], fig(1))}
        {C([352, 190], [372, 254], fig(2), 'end')}
      </>
    );
  },

  medicine: ({ H, C, fig }) => {
    const right = 'M186 96 C150 92 100 124 76 188 C62 226 72 266 114 272 C150 276 180 266 190 230 C194 190 192 140 186 96 Z';
    const left = 'M214 96 C256 92 300 122 322 184 C336 222 326 262 290 268 C262 272 234 266 226 236 C220 214 224 188 220 176 C214 160 214 120 214 96 Z';
    const t1 = tree(200, 100, Math.PI * 0.8, 52, 6, 0.42, 0.74);
    const t2 = tree(200, 100, Math.PI * 0.2, 48, 6, 0.42, 0.74);
    const merged = t1.map((s, i) => `${s}${t2[i] ?? ''}`);
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path {...D} className="e3 orn-draw" d={right} fill={PAPER} />
        <path {...D} className="e3 orn-draw" d={left} fill={PAPER} />
        {H(<path d={right} />, { angle: 62, gap: 2.4, box: [60, 90, 140, 190], light: [14, 6] })}
        {H(<path d={left} />, { angle: 62, gap: 2.4, box: [210, 90, 130, 190], light: [14, 6] })}
        <path className="e1" d="M80 200 C110 190 150 200 190 232 M108 150 C130 150 160 176 188 196 M222 190 C250 182 290 196 324 224" />
        <path className="e1" strokeDasharray="1 3" d="M222 176 C240 190 252 214 250 250" />
        <rect {...D} className="e2 orn-draw" x="194" y="22" width="12" height="78" fill={PAPER} />
        <path className="e1" d={Array.from({ length: 12 }, (_, i) => `M194 ${30 + i * 6} H206`).join(' ')} />
        {merged.map((d, i) => <path key={i} className={weightOf(i)} d={d} />)}
        <path className="e1" d="M200 100 L188 110 M200 100 L212 110" />
        {C([203, 62], [262, 40], fig(1))}
        {C([224, 200], [286, 276], fig(2))}
              </>
    );
  },

  neuroscience: ({ H, C, fig }) => {
    const soma = 'M104 144 C112 124 140 122 152 138 C164 154 154 178 134 180 C112 182 96 162 104 144 Z';
    const dend = [
      tree(110, 138, -2.5, 30, 5, 0.5, 0.74),
      tree(128, 130, -1.6, 32, 5, 0.46, 0.74),
      tree(108, 164, 2.6, 28, 5, 0.5, 0.74),
      tree(132, 178, 1.8, 28, 4, 0.5, 0.74),
    ];
    const sheaths = [0, 1, 2, 3].map((i) => 176 + i * 38);
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        {dend.map((t, i) => t.map((d, lv) => <path key={`${i}-${lv}`} className={lv < 2 ? 'e2' : 'e1'} d={d} />))}
        <path {...D} className="e3 orn-draw" d={soma} fill={PAPER} />
        {H(<path d={soma} />, { angle: 0, gap: 1.7, box: [96, 122, 70, 60], light: [-8, -6] })}
        <circle cx="130" cy="152" r="7" className="e2" fill={PAPER} />
        <circle cx="130" cy="152" r="2.6" className="plate-dot" />
        <path className="e2" d="M152 152 H176" />
        <path {...D} className="e2 orn-draw" d="M176 152 H336" />
        {sheaths.map((x, i) => (
          <g key={x}>
            <rect x={x} y="144" width="30" height="16" rx="7" fill={PAPER} className="e2" />
            {H(<rect x={x} y="144" width="30" height="16" rx="7" />, { angle: 0, gap: 2, box: [x, 144, 30, 16], light: [0, -5] })}
            {i === 3 ? null : null}
          </g>
        ))}
        <path className="e2" d="M328 152 L350 138 M328 152 L352 152 M328 152 L350 166 M350 138 L362 128 M350 138 L364 142 M350 166 L362 176 M350 166 L364 162" />
        <circle cx="352" cy="152" r="3" className="e2" fill={PAPER} />
        <circle cx="362" cy="128" r="3" className="e2" fill={PAPER} />
        <circle cx="364" cy="142" r="3" className="e2" fill={PAPER} />
        <circle cx="362" cy="176" r="3" className="e2" fill={PAPER} />
        <circle cx="364" cy="162" r="3" className="e2" fill={PAPER} />
        {/* the loupe on one node of Ranvier */}
        <path className="e1" strokeDasharray="2 3" d="M222 152 L282 202 M214 152 L330 226" />
        <clipPath id="neuro-loupe"><circle cx="302" cy="238" r="40" /></clipPath>
        <circle cx="302" cy="238" r="40" fill={PAPER} className="e3" />
        <g clipPath="url(#neuro-loupe)">
          <path className="e2" d="M258 233 H346 M258 243 H346" />
          <rect x="258" y="212" width="38" height="21" fill={PAPER} className="e2" />
          <rect x="258" y="243" width="38" height="21" fill={PAPER} className="e2" />
          <rect x="312" y="212" width="38" height="21" fill={PAPER} className="e2" />
          <rect x="312" y="243" width="38" height="21" fill={PAPER} className="e2" />
          <path className="e1" d="M258 218 H296 M258 224 H296 M258 249 H296 M258 255 H296 M312 218 H350 M312 224 H350 M312 249 H350 M312 255 H350" />
        </g>
        <circle cx="302" cy="238" r="43" className="e1" />
        <text x="140" y="196" className="plate-label">s</text>
        <text x="256" y="140" className="plate-label">a</text>
        <text x="296" y="238" className="plate-label" textAnchor="middle" dy="3">n</text>
        {C([100, 168], [30, 262], fig(1))}
        {C([262, 252], [214, 272], fig(2), 'end')}
      </>
    );
  },

  psychology: ({ H, C, fig }) => {
    const cube = poly([[262, 120], [326, 120], [326, 184], [262, 184]], true);
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path className="e1" strokeDasharray="2 3" d="M50 56 V232 M200 56 V232" />
        <path {...D} className="e3 orn-draw" d="M50 96 H200" />
        <path {...D} className="e3 orn-draw" d="M50 96 L32 78 M50 96 L32 114 M200 96 L218 78 M200 96 L218 114" />
        <path {...D} className="e3 orn-draw" d="M50 172 H200" />
        <path {...D} className="e3 orn-draw" d="M50 172 L68 154 M50 172 L68 190 M200 172 L182 154 M200 172 L182 190" />
        <path className="e1" d={Array.from({ length: 31 }, (_, i) => `M${50 + i * 5} 220 v${i % 5 === 0 ? 10 : 5}`).join(' ')} />
        <path className="e2" d="M50 220 H200" />
        <text x="50" y="244" className="plate-label plate-num">0</text>
        <text x="200" y="244" className="plate-label plate-num" textAnchor="middle">150</text>
        <text x="116" y="84" className="plate-label">a</text>
        <text x="116" y="200" className="plate-label" dy="-14">b</text>
        <rect {...D} className="e3 orn-draw" x="262" y="120" width="64" height="64" fill="none" />
        <rect {...D} className="e3 orn-draw" x="290" y="92" width="64" height="64" fill="none" />
        <path className="e2" d="M262 120 L290 92 M326 120 L354 92 M262 184 L290 156 M326 184 L354 156" />
        <path className="e1" strokeDasharray="2.5 2.5" d="M290 92 V156 H354 M290 156 L262 184" />
        {H(<path d="M262 120 L290 92 V156 L262 184 Z" />, { angle: 68, gap: 2.2, box: [262, 92, 28, 92] })}
        {H(<path d={cube} />, { angle: 0, gap: 4, box: [262, 120, 64, 64], light: [-30, -30], weight: 'e1' })}
        {C([262, 152], [226, 262], fig(2))}
        {C([32, 96], [16, 56], fig(1))}
      </>
    );
  },

  'social-sciences': ({ H, C, fig }) => {
    const cs = poly([[60, 64], [60, 146], [133, 146]], true);
    const ps = poly([[60, 228], [60, 146], [133, 146]], true);
    const lens = `M250 250 C310 246 358 214 376 124 L250 250 Z`;
    return (
      <>
        <rect x="4" y="4" width="392" height="292" className="e2" />
        <rect x="10" y="10" width="380" height="280" className="e1" />
        <path {...D} className="e3 orn-draw" d="M40 32 V250 H226" />
        <path className="e3" d="M34 40 L40 28 L46 40 M218 244 L230 250 L218 256" />
        {H(<path d={cs} />, { angle: 50, gap: 2.6, box: [60, 64, 74, 82] })}
        {H(<path d={ps} />, { angle: -40, gap: 3.6, box: [60, 146, 74, 82] })}
        <path {...D} className="e3 orn-draw" d="M60 64 L206 228" />
        <path {...D} className="e3 orn-draw" d="M60 228 L206 64" />
        <path className="e1" strokeDasharray="3 3" d="M133 146 V250 M133 146 H40" />
        <path className="e1" d={Array.from({ length: 9 }, (_, i) => `M${60 + i * 20} 250 v5`).join(' ') + Array.from({ length: 9 }, (_, i) => ` M40 ${60 + i * 21} h-5`).join('')} />
        <circle cx="133" cy="146" r="3" className="plate-dot" />
        <text x="140" y="140" className="plate-label">E</text>
        <text x="26" y="40" className="plate-label" textAnchor="end">P</text>
        <text x="226" y="272" className="plate-label">Q</text>
        <text x="196" y="58" className="plate-label">S</text>
        <text x="196" y="242" className="plate-label">D</text>
        {C([133, 146], [150, 30], fig(1))}
        <path {...D} className="e3 orn-draw" d="M250 124 H376 V250 H250 Z" />
        <path className="e1" d={Array.from({ length: 5 }, (_, i) => `M${250 + (i + 1) * 21} 250 v-4 M250 ${250 - (i + 1) * 21} h4`).join(' ')} />
        <path {...D} className="e2 orn-draw" d="M250 250 L376 124" />
        <path {...D} className="e3 orn-draw" d="M250 250 C316 246 358 214 376 124" />
        {H(<path d={lens} />, { angle: 45, gap: 2.4, box: [250, 124, 126, 126] })}
        <text x="368" y="270" className="plate-label" textAnchor="end">L</text>
        {C([330, 226], [296, 106], fig(2))}
      </>
    );
  },
};

/** The plate's engraving for one field. `callouts` adds the numbered leader lines of the plate page. */
export function FieldPlate({ field, className = '', callouts = false }: { field: FieldId; className?: string; callouts?: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  const uid = `pl${useId().replace(/\W/g, '')}${field.slice(0, 3)}`;
  const fig = (no: number) => t('plp-fig-no', { defaultValue: 'Fig. {{no}}', no });
  return (
    <svg className={`plate-svg ${className}`.trim()} viewBox="0 0 400 300" fill="none" stroke="currentColor" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <Art field={field} uid={uid} callouts={callouts} fig={fig} />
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
