/**
 * The pinned brain tour: an engraved stipple brain inside the astrolabe, and eight plates, one per atlas region. While
 * the section is pinned the scroll drives the camera from region to region, the alidade turns to the plate's name on
 * the limb, and the plates cross-fade.
 *
 * Without scripts, under reduced motion, or before the client arms it, the same markup is a static plate list beside a
 * poster of the brain, so every word is in the server HTML. WebGL only replaces the poster once it has drawn.
 */
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { REGION_IDS } from '@/lib/deeplink/site';
import { registerCanvasRedraw } from '@/lib/render/canvas-redraw';
import { Astrolabe, roman } from '../ornament';
import { DlLink } from '../shared';
import { useGsapScope } from '../motion/useGsapScope';
import { prefersReducedMotion } from '../motion/prefers';
import type { RegionCopy } from '../data/regions';
import { alidadeAngle, tourState } from './brain-math';
import type { TourState } from './brain-math';
import type { BrainRenderer } from './brain-gl';

export const STIPPLE_URL = '/deeplink/brain-stipple.bin';
export const POSTER_URL = '/deeplink/brain-plate.webp';

/** Plates 6 and 7 are deep structures: the outer surface is thinned so the highlighted points show through. */
const XRAY = new Set([5, 6]);

export function BrainTour({ regions }: { regions: RegionCopy[] }) {
  const { t } = useTranslation('c-deeplink');
  const host = useRef<HTMLDivElement>(null);
  const renderer = useRef<BrainRenderer | null>(null);
  const state = useRef<TourState>(tourState(0));
  const n = regions.length;

  const paint = () => {
    const s = state.current;
    const xray = (XRAY.has(s.from) ? 1 - s.mix : 0) + (XRAY.has(s.to) ? s.mix : 0);
    renderer.current?.draw(s.pose, s.from, s.to, s.mix, xray);
  };

  // The renderer: fetched and built when the tour nears the viewport; the poster stays if anything fails.
  useEffect(() => {
    const el = host.current;
    if (!el || prefersReducedMotion()) return;
    let disposed = false;
    let ro: ResizeObserver | null = null;
    let releaseRedraw: (() => void) | null = null;
    const start = async () => {
      try {
        const [{ createBrainRenderer }, res] = await Promise.all([import('./brain-gl'), fetch(STIPPLE_URL)]);
        if (!res.ok) throw new Error(`brain-stipple: ${res.status}`);
        const buf = await res.arrayBuffer();
        if (disposed) return;
        const canvas = document.createElement('canvas');
        canvas.className = 'dl-brain-canvas';
        canvas.setAttribute('aria-hidden', 'true');
        const r = createBrainRenderer(canvas, buf);
        const size = () => {
          const box = el.getBoundingClientRect();
          r.resize(box.width, box.height, Math.min(window.devicePixelRatio || 1, window.innerWidth < 768 ? 1.25 : 1.75));
          paint();
        };
        renderer.current = r;
        // WebGL keeps no picture between frames, so a reader (the idle takeover's capture) asks for one.
        releaseRedraw = registerCanvasRedraw(canvas, paint);
        el.appendChild(canvas);
        ro = new ResizeObserver(size);
        ro.observe(el);
        size();
        el.dataset.live = 'true';
      } catch {
        el.dataset.live = 'false';
      }
    };
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          io.disconnect();
          void start();
        }
      },
      { rootMargin: '60% 0px' },
    );
    io.observe(el);
    return () => {
      disposed = true;
      io.disconnect();
      ro?.disconnect();
      releaseRedraw?.();
      renderer.current?.dispose();
      renderer.current = null;
      el.querySelector('canvas')?.remove();
      delete el.dataset.live;
    };
    // paint reads refs only, so the renderer is built once.
  }, []);

  const scope = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const section = scope.current;
    if (reduced || !section) return;
    const stage = section.querySelector<HTMLElement>('.dl-tour-stage');
    const plates = gsap.utils.toArray<HTMLElement>('.dl-tour-plate', section);
    const ticks = gsap.utils.toArray<HTMLElement>('.dl-tour-tick', section);
    const alidade = section.querySelector<SVGGElement>('.dl-alidade');
    const labels = gsap.utils.toArray<SVGTextPathElement>('textPath', section);
    if (!stage) return;
    section.classList.add('is-armed');
    let active = -1;
    const proxy = { p: 0 };
    const apply = () => {
      const s = tourState(proxy.p);
      state.current = s;
      paint();
      const x = proxy.p * (n - 1);
      plates.forEach((pl, i) => {
        const o = Math.max(0, 1 - Math.abs(x - i) * 2.4);
        pl.style.opacity = String(o);
        pl.style.transform = `translateY(${(i - x) * 36}px)`;
        pl.style.visibility = o > 0.02 ? 'visible' : 'hidden';
      });
      if (alidade) gsap.set(alidade, { rotation: alidadeAngle(x, n), svgOrigin: '500 500' });
      if (s.active !== active) {
        active = s.active;
        ticks.forEach((tk, i) => tk.toggleAttribute('data-active', i === active));
        labels.forEach((l, i) => l.toggleAttribute('data-active', i === active));
        plates.forEach((pl, i) => pl.toggleAttribute('data-active', i === active));
      }
    };
    gsap.to(proxy, {
      p: 1,
      ease: 'none',
      onUpdate: apply,
      scrollTrigger: {
        trigger: section,
        pin: stage,
        start: 'top top',
        end: () => `+=${window.innerHeight * (n - 1) * 0.85}`,
        scrub: 0.7,
        anticipatePin: 1,
        invalidateOnRefresh: true,
      },
    });
    apply();
    return () => {
      section.classList.remove('is-armed');
      plates.forEach((pl) => {
        pl.style.opacity = '';
        pl.style.transform = '';
        pl.style.visibility = '';
        pl.removeAttribute('data-active');
      });
    };
  });

  return (
    <section ref={scope} className="dl-tour" aria-labelledby="dl-tour-title">
      <h2 id="dl-tour-title" className="dl-sr">
        {t('tour.title', { defaultValue: 'A tour of the atlas, in eight plates' })}
      </h2>
      <div className="dl-tour-stage">
        <figure className="dl-tour-instrument">
          <Astrolabe labels={regions.map((r) => ({ id: r.id, label: r.name }))} />
          <div ref={host} className="dl-brain-host">
            <img
              className="dl-brain-poster"
              src={POSTER_URL}
              alt={t('tour.poster-alt', {
                defaultValue: 'An engraving of a human brain seen from the front and side, stippled in gilt on lapis.',
              })}
              width={640}
              height={640}
              loading="lazy"
              decoding="async"
            />
          </div>
          <figcaption className="dl-tour-caption">
            {t('tour.caption', {
              defaultValue:
                'Stipple from a 3D brain model. Regions are marked approximately, for orientation; they are not an anatomical parcellation.',
            })}
          </figcaption>
        </figure>
        <ol className="dl-tour-plates">
          {regions.map((r, i) => (
            <li key={r.id} className="dl-tour-plate">
              <p className="dl-sc dl-tour-num">
                {t('tour.plate', { defaultValue: 'Plate {{n}} of {{total}}', n: roman(i + 1), total: roman(n) })}
                <span className="dl-tour-theme"> · {r.theme}</span>
              </p>
              <h3 className="dl-tour-name">{r.name}</h3>
              <p className="dl-tour-lede">{r.lede}</p>
              <DlLink to={`/deeplink/atlas/${r.id}`} className="dl-link">
                {t('tour.open', { defaultValue: 'Open the plate' })}
              </DlLink>
            </li>
          ))}
        </ol>
        <ol className="dl-tour-ticks" aria-hidden="true">
          {REGION_IDS.map((id, i) => (
            <li key={id} className="dl-tour-tick">
              {roman(i + 1)}
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
