/**
 * /rmh-fashion/studio — "The fitting viewport". The 3D studio (`components/rmhfashion/FashionStudio`, unchanged in
 * behaviour) sits in a dark viewport with a measured floor's dimension lines drawn over its stage, a read-out strip
 * beneath it, and a hanger rail of every collection look underneath.
 *
 * The studio is drawn with the site's `--site-*` tokens and the shared `Button`/`Slider` primitives; inside
 * `.rmhf-studio` those tokens are re-pointed at the viewport's palette (fashion-studio.css), so it wears the page's
 * colours without a second copy of its controls. Its three.js stage stays a lazy chunk behind the studio's own
 * height-holding fallback.
 *
 * The dimension lines are an SVG laid over the stage and sized to it: a vertical line with arrowheads from crown to
 * floor labelled with the figure's height (placed by `figureSpan`, which the camera shares), and a leader to the
 * outermost layer's thickness. Both read what the studio reports through `onMeasure`; they never touch the stage.
 *
 * `?look=<id>` opens the studio dressed in that look; the studio is keyed by it, so picking another look starts
 * a fresh fitting rather than merging into the current one.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { FashionStudio, type StudioMeasure } from '../FashionStudio';
import { useFashionLabels } from '../labels';
import { findLook, outfitForLook } from '@/lib/fashion/collections';
import { figureSpan } from '@/lib/fashion/framing';
import { useCollections } from './copy';
import { FLink } from './shared';

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** The dimension lines over the stage. `box` is the stage's rectangle inside the viewport. */
function Dimensions({ box, m, layerName }: { box: Box; m: StudioMeasure; layerName: string | null }) {
  const { t } = useTranslation('c-rmhfashion');
  const { top, floor } = figureSpan(m.heightCm / 100);
  const y1 = top * box.height;
  const y2 = floor * box.height;
  const x = Math.min(44, box.width * 0.1);
  const mid = (y1 + y2) / 2;
  const leaderY = y1 + (y2 - y1) * 0.36;
  const lx = box.width * 0.5 + Math.min(box.width * 0.22, 120);
  return (
    <svg
      className="sv-dim"
      aria-hidden="true"
      focusable="false"
      style={{ insetInlineStart: box.left, top: box.top, width: box.width, height: box.height }}
      viewBox={`0 0 ${box.width} ${box.height}`}
    >
      <g className="sv-dim-line">
        <path d={`M${x} ${y2}V${y1}`} />
        <path
          d={`M${x - 5} ${y1 + 9}L${x} ${y1}L${x + 5} ${y1 + 9}M${x - 5} ${y2 - 9}L${x} ${y2}L${x + 5} ${y2 - 9}`}
        />
        <path d={`M${x - 12} ${y1}H${x + 12}M${x - 12} ${y2}H${x + 12}`} />
      </g>
      <text className="sv-dim-text" x={x + 12} y={mid} dominantBaseline="middle">
        {t('studio.dim-height', { defaultValue: '{{cm}} cm', cm: m.heightCm })}
      </text>
      <g className="sv-dim-line">
        <path d={`M${lx} ${leaderY}H${box.width - 14}`} />
        <circle cx={lx} cy={leaderY} r="3" />
      </g>
      <text className="sv-dim-text" x={box.width - 14} y={leaderY - 8} textAnchor="end">
        {layerName
          ? t('studio.dim-layer', { defaultValue: '{{name}}, {{mm}} mm', name: layerName.toLowerCase(), mm: m.layerMm })
          : t('studio.dim-bare', { defaultValue: 'bare, 0 mm' })}
      </text>
    </svg>
  );
}

export default function StudioPage({ look }: { look?: string }) {
  const { t, garments } = useFashionLabels();
  const collections = useCollections();
  const found = look ? findLook(look) : null;
  const current = found
    ? collections.find((c) => c.id === found.collection)?.looks.find((l) => l.look.id === look)
    : undefined;

  const [m, setM] = useState<StudioMeasure | null>(null);
  const [box, setBox] = useState<Box | null>(null);
  const view = useRef<HTMLDivElement>(null);
  const onMeasure = useCallback((next: StudioMeasure) => setM(next), []);

  // Keep the overlay the size of the stage, which is a lazy chunk and a responsive grid cell.
  useEffect(() => {
    const root = view.current;
    if (!root) return;
    let stage: Element | null = null;
    let raf = 0;
    const measure = () => {
      raf = 0;
      stage = root.querySelector('.rmhfash-stage');
      if (!stage) return setBox(null);
      const a = root.getBoundingClientRect();
      const b = stage.getBoundingClientRect();
      const next = {
        left: Math.round(b.left - a.left),
        top: Math.round(b.top - a.top),
        width: Math.round(b.width),
        height: Math.round(b.height),
      };
      setBox((prev) =>
        prev &&
        prev.left === next.left &&
        prev.top === next.top &&
        prev.width === next.width &&
        prev.height === next.height
          ? prev
          : next,
      );
    };
    const queue = () => {
      if (!raf) raf = requestAnimationFrame(measure);
    };
    const ro = new ResizeObserver(queue);
    ro.observe(root);
    const mo = new MutationObserver(() => {
      queue();
      const s = root.querySelector('.rmhfash-stage');
      if (s && s !== stage) ro.observe(s);
    });
    mo.observe(root, { childList: true, subtree: true });
    // The stage sticks beside the long wardrobe on wide screens, so its place moves with the page.
    window.addEventListener('scroll', queue, { passive: true });
    queue();
    return () => {
      window.removeEventListener('scroll', queue);
      ro.disconnect();
      mo.disconnect();
      if (raf) cancelAnimationFrame(raf);
    };
  }, []);

  const layerName = m?.layer ? (garments[m.layer] ?? m.layer) : null;

  return (
    <div className="sv">
      <header className="sv-head fx-wrap">
        <p className="fx-caps sv-kicker">{t('nav.studio', { defaultValue: 'Studio' })}</p>
        <h1 className="sv-title">
          {current ? current.copy.name : t('studio.title', { defaultValue: 'The fitting room' })}
        </h1>
        <p className="fx-caps sv-sub">
          {current
            ? t('studio.script-look', { defaultValue: 'Dressed in {{name}}', name: current.copy.name })
            : t('studio.hud-free', { defaultValue: 'Free fitting: dress the figure from the wardrobe' })}
        </p>
      </header>

      <section className="sv-viewport fx-wrap" aria-label={t('studio.label', { defaultValue: 'The 3D studio' })}>
        <div ref={view} className="sv-frame">
          <div className="rmhf-studio">
            <FashionStudio
              key={found ? look : 'default'}
              initial={found ? outfitForLook(look) : undefined}
              onMeasure={onMeasure}
            />
          </div>
          {box && m ? <Dimensions box={box} m={m} layerName={layerName} /> : null}
        </div>
        {m ? (
          <dl className="fx-caps sv-stats">
            <div>
              <dt>{t('studio.stat-height', { defaultValue: 'Height' })}</dt>
              <dd>{t('studio.dim-height', { defaultValue: '{{cm}} cm', cm: m.heightCm })}</dd>
            </div>
            <div>
              <dt>{t('studio.stat-layers', { defaultValue: 'Layers' })}</dt>
              <dd>{m.count}</dd>
            </div>
            <div>
              <dt>{t('studio.stat-outer', { defaultValue: 'Outer layer' })}</dt>
              <dd>
                {layerName
                  ? t('studio.stat-outer-value', {
                      defaultValue: '{{name}}, {{mm}} mm',
                      name: layerName.toLowerCase(),
                      mm: m.layerMm,
                    })
                  : t('studio.stat-none', { defaultValue: 'none' })}
              </dd>
            </div>
          </dl>
        ) : null}
      </section>

      <section className="sv-rail fx-wrap" aria-labelledby="rmhf-picker">
        <h2 id="rmhf-picker" className="sv-h2">
          {t('studio.picker-title', { defaultValue: 'Start from a look' })}
        </h2>
        <p className="sv-note">
          {t('studio.picker-body', {
            defaultValue:
              'Each opens the studio dressed in that look, on that look’s figure. Everything stays yours to change.',
          })}
        </p>
        <div className="sv-rails">
          {collections.map((c) => (
            <div key={c.id} className="sv-hang">
              <h3 className="fx-caps sv-hang-name">{c.copy.name}</h3>
              <ul className="sv-hang-list">
                {c.looks.map((l) => (
                  <li key={l.look.id}>
                    <FLink
                      to="/rmh-fashion/studio"
                      look={l.look.id}
                      className="sv-chip"
                      aria-current={l.look.id === look ? 'true' : undefined}
                    >
                      <svg className="sv-hook" viewBox="0 0 24 14" aria-hidden="true" focusable="false">
                        <path d="M12 0v3.4a3 3 0 1 1-3 3M12 3.4L1 13h22L12 3.4" />
                      </svg>
                      <span>
                        {l.look.id === look ? <span aria-hidden="true">✓ </span> : null}
                        {l.copy.name}
                      </span>
                    </FLink>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
