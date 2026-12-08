/**
 * RMH Datacenter: the overview. The estate seen from orbit at night, and scrolling is descending onto it.
 *
 * One scene owns the screen: NASA's Black Marble night lights on a globe, tinted to sodium amber, with the six campuses
 * ringed at their real longitude and latitude. The descent is a list of stops (the orbit, then each campus in order
 * of megawatts, with a story stop between some of them), and the caption stack shows the stop the scroll is on.
 *
 * The page is complete without any of that. In server HTML the stops are an ordinary list under a still poster of the
 * same view; the sticky scene (CSS, `@media (scripting: enabled)` and no reduced motion) and the WebGL globe are
 * additions that arrive after hydration, and a weak device, no WebGL, or a lost context leaves the poster in place.
 *
 * Every figure is derived from `lib/datacenter/campuses.ts`, so the front page and the campus pages cannot disagree.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { CAMPUSES, FLEET_PUE, TOTAL_MW } from '@/lib/datacenter/campuses';
import { ORBIT_VIEW, altitudeKm, buildStages, posterPoint, viewAt, type Stage } from '@/lib/datacenter/globe-view';
import { useWebglEffect } from '@/components/venture-fx/useWebglEffect';
import type { MountHandle } from '@/components/venture-fx/webgl/mount';
import { isLowEndCapability } from '@/lib/low-end';
import { DcLink, LedBar, PanelHead } from './chrome';
import { useCampusNames } from './useCampusNames';
import { useCampusCopy } from './campus-copy';
import type { GlobeParams } from './globe/globe-effect';

// NASA Black Marble (public/rmh-datacenter/CREDITS.md) and two stills of the same view the shader draws at the orbit
// stop, one per seating (a wide viewport seats the globe beside the caption, a tall one above it).
const posterWide = '/rmh-datacenter/index-night-wide.webp';
const posterTall = '/rmh-datacenter/index-night-tall.webp';
const texture = '/rmh-datacenter/black-marble-2048.webp';

const WIDE_ASPECT = 1600 / 900;
const TALL_ASPECT = 560 / 1200;

function useProducts() {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    {
      id: 'colocation',
      code: 'PL-01',
      name: t('home-pl-colo-name', { defaultValue: 'Colocation' }),
      desc: t('home-pl-colo-desc', {
        defaultValue:
          'Locked cages, full racks and half racks on a raised floor, with A+B feeds, metered PDUs and your own hands on your own hardware.',
      }),
    },
    {
      id: 'bare-metal',
      code: 'PL-02',
      name: t('home-pl-metal-name', { defaultValue: 'Bare metal' }),
      desc: t('home-pl-metal-desc', {
        defaultValue:
          'Dedicated servers provisioned in minutes, with no hypervisor between your workload and the silicon it was sized for.',
      }),
    },
    {
      id: 'accelerated',
      code: 'PL-03',
      name: t('home-pl-gpu-name', { defaultValue: 'Accelerated compute' }),
      desc: t('home-pl-gpu-desc', {
        defaultValue:
          'Direct-to-chip liquid cooled GPU halls built for training runs that would trip a 6 kW rack, sold by the node or by the pod.',
      }),
    },
    {
      id: 'storage',
      code: 'PL-04',
      name: t('home-pl-storage-name', { defaultValue: 'Storage' }),
      desc: t('home-pl-storage-desc', {
        defaultValue:
          'NVMe block, S3-compatible object and tape archive in the same building as your compute, so a restore is a cross-connect rather than an egress bill.',
      }),
    },
    {
      id: 'resilience',
      code: 'PL-05',
      name: t('home-pl-dr-name', { defaultValue: 'Resilience' }),
      desc: t('home-pl-dr-desc', {
        defaultValue:
          'A warm second site on another grid and another fibre path, with a failover you are contractually required to rehearse twice a year.',
      }),
    },
  ];
}

/** The four stories between the campus stops: the old front page's four sections, now read at altitude. */
function useStories() {
  const { t } = useTranslation('c-rmh-datacenter');
  return {
    floor: {
      kicker: t('s01-kicker', { defaultValue: 'The floor' }),
      heading: t('s01-heading', { defaultValue: 'We were the first tenant, so the hall is built like one' }),
      body: t('s01-lede', {
        defaultValue:
          'Most colocation is a landlord business: someone builds the shell, and the people running workloads inside it are somebody else. Every RMH hall was specified by the team that had to run a platform in it — which is why the power density, the cross-connect fees and the change-window policy all look like they were written by a tenant.',
      }),
      points: [
        t('s01-f1', { defaultValue: 'Racks sold at the density they can actually draw' }),
        t('s01-f2', { defaultValue: 'Cross-connects are a one-time fee, never a monthly rent' }),
        t('s01-f3', { defaultValue: 'Maintenance windows published a quarter ahead' }),
        t('s01-f4', { defaultValue: 'The same change calendar we schedule our own migrations against' }),
      ],
      to: '/rmh-datacenter/tour' as const,
      cta: t('home-nave-tour', { defaultValue: 'Walk the hall' }),
    },
    power: {
      kicker: t('home-nave-power-kicker', { defaultValue: 'The power train' }),
      heading: t('home-nave-power-heading', { defaultValue: 'Two of everything, each able to carry the hall alone' }),
      body: t('home-nave-power-body', {
        defaultValue:
          'Two utility feeds, two lithium-ion UPS trains holding the full load for eight minutes, an N+1 generator plant with 72 hours of fuel on site, and an A+B busway to every cabinet metered per outlet.',
      }),
      points: [] as string[],
      to: '/rmh-datacenter/power' as const,
      cta: t('read-the-power-file', { defaultValue: 'How the power train is built' }),
    },
    cooling: {
      kicker: t('home-nave-cool-kicker', { defaultValue: 'The cooling' }),
      heading: t('pow-s3-heading', { defaultValue: 'Three loops, chosen by climate' }),
      body: t('pow-s3-lede', {
        defaultValue:
          'There is no single right cooling design; there is a right one for the ambient outside the wall. Each campus was built for its own climate rather than to a group standard.',
      }),
      points: [] as string[],
      to: '/rmh-datacenter/cooling' as const,
      cta: t('home-nave-cool-cta', { defaultValue: 'See the thermal window' }),
    },
    network: {
      kicker: t('home-nave-net-kicker', { defaultValue: 'The network' }),
      heading: t('home-nave-net-heading', { defaultValue: 'Six campuses on one autonomous system' }),
      body: t('net-lede', {
        defaultValue:
          'The campuses are not six unrelated facilities that happen to share a logo. They sit on one autonomous system with lit fibre between them, so traffic between two RMH halls never touches the public internet and is never billed as egress.',
      }),
      points: [] as string[],
      to: '/rmh-datacenter/network' as const,
      cta: t('home-nave-net-cta', { defaultValue: 'Read the latency matrix' }),
    },
  };
}

/**
 * The still poster already carries the campus rings (it is a screenshot of the shader at the orbit stop), so the
 * overlay adds only each campus's code, set from the same projection the shader's camera uses.
 */
function PosterPins({ aspect }: { aspect: number }) {
  const svg = useRef<SVGSVGElement>(null);
  // A code that would land on the "148 MW" numeral is left off the poster: the stops below list every campus anyway,
  // and a label set over a letterform reads as a fault on the first screen of the site.
  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const clear = () => {
      const num = document.querySelector('.ix-numeral')?.getBoundingClientRect();
      for (const text of el.querySelectorAll('text')) {
        const r = text.getBoundingClientRect();
        const hit = !!num && r.width > 0 && r.right > num.left - 6 && r.left < num.right + 6 && r.bottom > num.top - 6 && r.top < num.bottom + 6;
        text.toggleAttribute('data-hide', hit);
      }
    };
    clear();
    void document.fonts?.ready.then(clear);
    window.addEventListener('resize', clear);
    return () => window.removeEventListener('resize', clear);
  }, [aspect]);
  return (
    <svg ref={svg} className="ix-pins" aria-hidden="true" focusable="false">
      {CAMPUSES.map((c) => {
        const p = posterPoint(c.code, ORBIT_VIEW, aspect);
        if (!p) return null;
        return (
          <text key={c.id} x={`${p.x}%`} y={`${p.y}%`} dx="16" dy="-14">
            {c.code}
          </text>
        );
      })}
    </svg>
  );
}

export default function HomePage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const fmt = useLocaleFormat();
  const names = useCampusNames();
  const copy = useCampusCopy();
  const products = useProducts();
  const stories = useStories();
  const stages = useMemo(() => buildStages(), []);

  const [active, setActive] = useState(0);
  const [still, setStill] = useState(false);
  const [live, setLive] = useState(false);
  const track = useRef<HTMLDivElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const handle = useRef<MountHandle | null>(null);
  const params = useMemo<GlobeParams>(
    () => ({ texture, stages, stage: 0, active: 0, rtl: false }),
    [stages],
  );

  // After hydration: a weak device keeps the poster, and everything else may arm the globe and the scroll.
  useEffect(() => {
    const weak = isLowEndCapability();
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    // Nothing is sticky below 900px: a phone keeps the still poster and the stops as a plain list. The seating is read
    // again when the window crosses 900px, so a resized desktop window and a rotated tablet switch mode.
    const wide = window.matchMedia('(min-width: 900px)');
    const seat = () => {
      const narrow = !wide.matches;
      setStill(weak || narrow);
      setLive(!weak && !reduced && !narrow);
    };
    seat();
    params.rtl = getComputedStyle(document.documentElement).direction === 'rtl';
    wide.addEventListener('change', seat);
    return () => wide.removeEventListener('change', seat);
  }, [params]);

  const status = useWebglEffect<GlobeParams>({
    host,
    load: () => import('./globe/globe-effect'),
    params,
    enabled: live,
    rootMargin: '0px',
    className: 'ix-canvas-el',
    handle,
  });

  // The scroll names the stop; the globe eases toward it and the caption follows.
  useEffect(() => {
    if (still || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const el = track.current;
    if (!el) return;
    let raf = 0;
    const read = () => {
      raf = 0;
      const r = el.getBoundingClientRect();
      const span = Math.max(1, r.height - window.innerHeight);
      const p = Math.max(0, Math.min(1, -r.top / span));
      const s = p * (stages.length - 1);
      params.stage = s;
      const idx = Math.round(s);
      params.active = idx;
      setActive((a) => (a === idx ? a : idx));
      el.style.setProperty('--ix-alt', String(altitudeKm(viewAt(stages, s).dist)));
      handle.current?.wake();
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(read);
    };
    read();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll);
    return () => {
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onScroll);
      if (raf) cancelAnimationFrame(raf);
    };
  }, [stages, still, params]);

  const lead = (stage: Stage) => (stage.campus ? names[stage.campus.id] : '');
  const globeOn = status === 'live';

  return (
    <>
      <section
        className="ix-scene"
        aria-label={t('home-scene-label', { defaultValue: 'The estate from orbit, descending campus by campus' })}
        data-still={still ? 'true' : 'false'}
        data-globe={globeOn ? 'on' : 'off'}
      >
        <div ref={track} className="ix-track" style={{ '--ix-n': stages.length } as CSSProperties}>
          <div className="ix-stick">
            <div ref={host} className="ix-canvas">
              <div className="ix-cover">
              <picture>
                <source media="(max-width: 760px)" srcSet={posterTall} width={560} height={1200} />
                <img
                  className="ix-poster"
                  src={posterWide}
                  width={1600}
                  height={900}
                  alt={t('home-poster-alt', {
                    defaultValue:
                      'The Earth at night from orbit, lit by city lights, with the estate’s campuses ringed over North America and Europe.',
                  })}
                  fetchPriority="high"
                  suppressHydrationWarning
                  decoding="async"
                />
              </picture>
              <div className="ix-pins-wide">
                <PosterPins aspect={WIDE_ASPECT} />
              </div>
              <div className="ix-pins-tall">
                <PosterPins aspect={TALL_ASPECT} />
              </div>
              </div>
            </div>

            <ol className="ix-stages">
              {stages.map((stage, i) => {
                const on = i === active;
                const c = stage.campus;
                const story = stage.kind === 'story' ? stories[stage.id.replace('story-', '') as keyof typeof stories] : null;
                return (
                  <li
                    key={stage.id}
                    id={stage.kind === 'campus' ? stage.id : undefined}
                    className="ix-stage"
                    data-kind={stage.kind}
                    data-on={on ? 'true' : 'false'}
                  >
                    {stage.kind === 'orbit' ? (
                      <div className="ix-hero">
                        <p className="ix-numeral" aria-hidden="true">
                          {TOTAL_MW}
                          <span> MW</span>
                        </p>
                        <div className="ix-hero-copy">
                        <PanelHead id="home" />
                        <h1>{t('hero-heading', { defaultValue: 'Floor space, power and a network that is already there.' })}</h1>
                        <p className="ix-lede">
                          {t('hero-lede', {
                            defaultValue:
                              'RMH Datacenter is the infrastructure arm of RMH Studios. We build and run the halls the rest of the group sits in — six owned campuses, a private backbone between all of them — and we sell the space, the power and the cooling we did not use.',
                          })}
                        </p>
                        <dl className="ix-figures">
                          <div>
                            <dt>{t('stat-sites-label', { defaultValue: 'Campuses' })}</dt>
                            <dd>{CAMPUSES.length}</dd>
                          </div>
                          <div>
                            <dt>{t('stat-power-label', { defaultValue: 'Contracted' })}</dt>
                            <dd>{TOTAL_MW} MW</dd>
                          </div>
                          <div>
                            <dt>{t('stat-pue-label', { defaultValue: 'Fleet PUE' })}</dt>
                            <dd>{FLEET_PUE.toFixed(2)}</dd>
                          </div>
                          <div>
                            <dt>{t('stat-uptime-label', { defaultValue: 'Committed' })}</dt>
                            <dd>99.999%</dd>
                          </div>
                        </dl>
                        <p className="ix-actions">
                          <DcLink to="/rmh-datacenter/platform" className="ix-btn is-solid">
                            {t('see-the-platform', { defaultValue: 'See the platform' })}
                          </DcLink>
                          <DcLink to="/rmh-datacenter/contact" className="ix-btn">
                            {t('request-capacity', { defaultValue: 'Request capacity' })}
                          </DcLink>
                        </p>
                        </div>
                      </div>
                    ) : stage.kind === 'campus' && c ? (
                      <div className="ix-card">
                        <p className="ix-code">
                          {c.code} · {c.region}
                        </p>
                        <h2>{lead(stage)}</h2>
                        <p className="ix-mw">
                          {c.megawatts}
                          <span> MW</span>
                        </p>
                        <dl className="ix-data">
                          <div>
                            <dt>{t('fac-stat-halls', { defaultValue: 'Halls' })}</dt>
                            <dd>{c.halls}</dd>
                          </div>
                          <div>
                            <dt>{t('spec-pue', { defaultValue: 'PUE (TTM)' })}</dt>
                            <dd>{c.pue.toFixed(2)}</dd>
                          </div>
                          <div>
                            <dt>{t('meter-committed', { defaultValue: 'Committed' })}</dt>
                            <dd>{Math.round(c.committed * 100)}%</dd>
                          </div>
                        </dl>
                        <LedBar ratio={c.committed} className="ix-led" />
                        <p className="ix-cooling">{copy[c.id].cooling}</p>
                        <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="ix-open">
                          {t('home-open-campus', { defaultValue: 'Open {{name}}', name: names[c.id] })}
                        </DcLink>
                      </div>
                    ) : story ? (
                      <div className="ix-card ix-story">
                        <p className="ix-code">
                          {String(i).padStart(2, '0')} · {story.kicker}
                        </p>
                        <h2>{story.heading}</h2>
                        <p className="ix-body">{story.body}</p>
                        {story.points.length ? (
                          <ul className="ix-points">
                            {story.points.map((p) => (
                              <li key={p}>{p}</li>
                            ))}
                          </ul>
                        ) : null}
                        <DcLink to={story.to} className="ix-open">
                          {story.cta}
                        </DcLink>
                      </div>
                    ) : null}
                  </li>
                );
              })}
            </ol>

            <div className="ix-ruler" aria-hidden="true">
              <span className="ix-alt">
                {t('home-altitude', { defaultValue: 'ALT' })} <b>{fmt.number(altitudeKm(viewAt(stages, active).dist))}</b> km
              </span>
              <ul>
                {stages.map((s, i) => (
                  <li key={s.id} data-on={i === active ? 'true' : 'false'} data-kind={s.kind} />
                ))}
              </ul>
            </div>
          </div>
        </div>
      </section>

      <section className="ix-ways" aria-labelledby="ix-ways-h">
        <h2 id="ix-ways-h">{t('s02-heading', { defaultValue: 'Five ways to take delivery of the same building' })}</h2>
        <ul>
          {products.map((p) => (
            <li key={p.id}>
              <DcLink to="/rmh-datacenter/platform" hash={p.id} className="ix-way">
                <span className="ix-way-code">{p.code}</span>
                <span className="ix-way-name">{p.name}</span>
                <span className="ix-way-desc">{p.desc}</span>
              </DcLink>
            </li>
          ))}
        </ul>
        <p className="ix-ways-cta">
          <span>
            <b>{t('cta-heading', { defaultValue: 'Tell us the load, not the product name' })}</b>
            {t('cta-body', {
              defaultValue:
                'Kilowatts, cabinets, where your users are and what you have to be compliant with. We will come back with the halls that fit and the ones that do not.',
            })}
          </span>
          <DcLink to="/rmh-datacenter/contact" className="ix-btn is-solid">
            {t('request-capacity', { defaultValue: 'Request capacity' })}
          </DcLink>
        </p>
      </section>
    </>
  );
}
