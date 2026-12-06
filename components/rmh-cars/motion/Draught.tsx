import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import type { ReactNode } from 'react';
import type { CarBodySpec } from '@/lib/rideshare/cars';
import { buildSilhouette } from '@/lib/rideshare/car-hull';
import { formatMetres, type BodyDimensions } from '@/lib/rmh-cars/specs';
import { gsap } from './gsap';
import { PIN_QUERY, STACK_QUERY } from './prefers';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export interface DraughtRow {
  id: 'length' | 'height' | 'wheelbase';
  label: string;
}

/**
 * The coachbuilder's draught: a body's side elevation with its length, height
 * and wheelbase dimensioned on the drawing, beside the same figures as a list.
 *
 * Server HTML and reduced motion: the finished drawing. Motion allowed: the
 * outline draws itself, then each dimension line and its figure, and the row it
 * belongs to lights up; on a screen that can pin, the scene holds while that
 * sequence scrubs with the scroll.
 */
export function Draught({
  spec,
  dims,
  rows,
  title,
  aside,
}: {
  spec: CarBodySpec;
  dims: BodyDimensions;
  rows: DraughtRow[];
  title: string;
  aside?: ReactNode;
}) {
  const ref = useRef<HTMLElement>(null);
  const s = useMemo(() => buildSilhouette(spec), [spec]);
  const L = spec.length;
  const pad = L * 0.16;
  const box = { x: s.box.x - pad, y: s.box.y - pad * 0.9, w: s.box.width + pad * 2, h: s.box.height + pad * 2.2 };
  const ground = 0;
  const lowY = ground + pad * 0.7;
  const frontX = s.box.x - pad * 0.45;
  const axles = s.wheels.map((w) => w.cx);
  const a0 = Math.min(...axles);
  const a1 = Math.max(...axles);
  const top = s.box.y;
  const fs = L * 0.045;
  const tick = L * 0.018;
  const value: Record<DraughtRow['id'], number> = { length: dims.length, height: dims.height, wheelbase: dims.wheelbase };

  useIsoLayoutEffect(() => {
    const root = ref.current;
    if (!root) return;
    const mm = gsap.matchMedia(root);
    const build = (pinned: boolean) => {
      const outline = root.querySelector('[data-outline]');
      const groups = Array.from(root.querySelectorAll<SVGGElement>('[data-dim]'));
      const rowEls = Array.from(root.querySelectorAll<HTMLElement>('[data-dim-row]'));
      const tl = gsap.timeline({
        scrollTrigger: pinned
          ? { trigger: root, start: 'top top', end: '+=160%', pin: true, scrub: 0.5 }
          : { trigger: root, start: 'top 75%', once: true },
      });
      tl.fromTo(outline, { strokeDasharray: 1, strokeDashoffset: 1 }, { strokeDashoffset: 0, duration: 1.4, ease: 'power2.inOut' });
      groups.forEach((g, i) => {
        tl.fromTo(
          g.querySelectorAll('[data-line]'),
          { strokeDasharray: 1, strokeDashoffset: 1 },
          { strokeDashoffset: 0, duration: 0.7, ease: 'power2.out' },
        );
        tl.fromTo(g.querySelector('text'), { opacity: 0 }, { opacity: 1, duration: 0.3 }, '<0.4');
        if (rowEls[i]) tl.fromTo(rowEls[i], { opacity: 0.35 }, { opacity: 1, duration: 0.3 }, '<');
      });
    };
    mm.add(PIN_QUERY, () => build(true));
    mm.add(STACK_QUERY, () => build(false));
    return () => mm.revert();
  }, []);

  const dimLine = (id: DraughtRow['id'], d: string, tx: number, ty: number, vertical = false) => (
    <g data-dim={id} key={id}>
      <path d={d} data-line="" pathLength={1} fill="none" stroke="#d4af5a" strokeWidth={1} vectorEffect="non-scaling-stroke" />
      <text
        x={tx}
        y={ty}
        fontSize={fs}
        fill="#f4ead6"
        textAnchor="middle"
        transform={vertical ? `rotate(-90 ${tx} ${ty})` : undefined}
        className="rmhc-draught-figure"
      >
        {formatMetres(value[id])}
      </text>
    </g>
  );

  return (
    <section ref={ref} className="rmhc-draught" data-draw-manual="">
      <div className="rmhc-wrap rmhc-draught-grid">
        <figure className="rmhc-frame rmhc-draught-plate">
          <svg viewBox={`${box.x} ${box.y} ${box.w} ${box.h}`} role="img" aria-label={title} className="rmhc-draught-svg">
            <defs>
              <pattern id={`rmhc-grid-${spec.id}`} width={L / 20} height={L / 20} patternUnits="userSpaceOnUse">
                <path d={`M ${L / 20} 0 L 0 0 0 ${L / 20}`} fill="none" stroke="#d4af5a" strokeOpacity="0.12" strokeWidth={L / 900} />
              </pattern>
            </defs>
            <rect x={box.x} y={box.y} width={box.w} height={box.h} fill={`url(#rmhc-grid-${spec.id})`} />
            <line x1={box.x} x2={box.x + box.w} y1={ground} y2={ground} stroke="#b0172f" strokeWidth={1} vectorEffect="non-scaling-stroke" />
            <path d={s.outline} fill="url(#rmhc-lacquer)" fillOpacity="0.55" stroke="none" />
            <path
              d={s.outline}
              data-outline=""
              pathLength={1}
              fill="none"
              stroke="url(#rmhc-gilt)"
              strokeWidth={1.8}
              strokeLinejoin="round"
              vectorEffect="non-scaling-stroke"
            />
            {s.wheels.map((w, i) => (
              <circle key={i} cx={w.cx} cy={w.cy} r={w.r} fill="none" stroke="#d4af5a" strokeWidth={1.2} vectorEffect="non-scaling-stroke" />
            ))}
            {rows.map((r) =>
              r.id === 'length'
                ? dimLine(
                    'length',
                    `M ${s.box.x} ${lowY - tick} V ${lowY + tick} M ${s.box.x} ${lowY} H ${s.box.x + s.box.width} M ${s.box.x + s.box.width} ${lowY - tick} V ${lowY + tick}`,
                    s.box.x + s.box.width / 2,
                    lowY + fs * 1.4,
                  )
                : r.id === 'height'
                  ? dimLine(
                      'height',
                      `M ${frontX - tick} ${ground} H ${frontX + tick} M ${frontX} ${ground} V ${top} M ${frontX - tick} ${top} H ${frontX + tick}`,
                      frontX - fs * 0.9,
                      (ground + top) / 2,
                      true,
                    )
                  : axles.length > 1
                    ? dimLine(
                        'wheelbase',
                        `M ${a0} ${ground + tick * 3} V ${ground + tick * 5} M ${a0} ${ground + tick * 4} H ${a1} M ${a1} ${ground + tick * 3} V ${ground + tick * 5}`,
                        (a0 + a1) / 2,
                        ground + tick * 4 - fs * 0.5,
                      )
                    : null,
            )}
          </svg>
          <figcaption className="rmhc-caption">{title}</figcaption>
        </figure>
        <div className="rmhc-draught-side">
          <dl className="rmhc-dims">
            {rows.map((r) => (
              <div key={r.id} data-dim-row="">
                <dt>{r.label}</dt>
                <dd>{formatMetres(value[r.id])}</dd>
              </div>
            ))}
          </dl>
          {aside}
        </div>
      </div>
    </section>
  );
}
