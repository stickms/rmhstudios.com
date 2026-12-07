/**
 * The house: a crane rail you ride sideways. Sixty-three years on one slab, each date a load hung from the hook.
 *
 * On a wide screen with motion allowed the page is a tall block with a sticky stage; vertical scroll rides the rail
 * (a CSS scroll-driven animation moves the track along X and pauses on each load; where the browser lacks scroll
 * timelines a passive scroll listener drives the same keyframes). The arrow buttons and the Left and Right keys step
 * bay to bay by scrolling the page to that bay, and focus moving into a bay scrolls it into view. Each plate swings on
 * its cable as you scroll: a damped spring driven by scroll speed, run only while it has something to settle.
 *
 * Below 900px, under reduced motion and without script the rail lies down into a plain vertical list: a cable down the
 * side, each load a dated card, the section drawing as two photographs side by side. Server HTML is the whole list.
 */
import { useCallback, useEffect, useId, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { RrLink } from './shared';
import { usePageGround } from './usePageGround';
import { prefersReducedMotion } from './motion/prefers';

/** Spring constants of the swinging plate: stiffness and damping, per second; the largest swing in degrees. */
export const SWING = { k: 38, c: 5.5, maxDeg: 7 } as const;

/** One integration step of the plate: angle and angular velocity towards `target` degrees. Pure, so a test holds it. */
export function swingStep(a: number, w: number, target: number, dt: number): { a: number; w: number } {
  const acc = SWING.k * (target - a) - SWING.c * w;
  const w2 = w + acc * dt;
  return { a: a + w2 * dt, w: w2 };
}

/** The angle a given scroll speed (px per second) pulls the plate to, clamped to ±maxDeg. */
export function targetAngle(pxPerSec: number): number {
  return Math.max(-SWING.maxDeg, Math.min(SWING.maxDeg, -pxPerSec * 0.0042));
}

/** The hall in two states: the foundry's years under, the dining room over, split at `wipe` (percent) by a line you drag. */
function HallWipe({
  wipe,
  then,
  now,
  thenAlt,
  nowAlt,
}: {
  wipe: number;
  then: string;
  now: string;
  thenAlt: string;
  nowAlt: string;
}) {
  return (
    <div className="rp-wipe-img" style={{ '--wipe': `${wipe}%` } as CSSProperties}>
      <img
        className="rp-wipe-then"
        src={then}
        width={1600}
        height={1000}
        alt={thenAlt}
        loading="lazy"
        decoding="async"
        suppressHydrationWarning
      />
      <img
        className="rp-wipe-now"
        src={now}
        width={1600}
        height={1000}
        alt={nowAlt}
        loading="lazy"
        decoding="async"
        suppressHydrationWarning
      />
      <span className="rp-wipe-line" aria-hidden="true" />
    </div>
  );
}

/** A bay: a trolley on the rail, a cable, and the load that swings from it. */
function Bay({ className, children, trolley = true }: { className?: string; children: ReactNode; trolley?: boolean }) {
  return (
    <li className={`rp-bay ${className ?? ''}`}>
      {trolley ? <span className="rp-trolley" aria-hidden="true" /> : null}
      {children}
    </li>
  );
}

function Load({ img, children, n, first }: { img?: string; children: ReactNode; n?: number; first?: boolean }) {
  return (
    <div className="rp-load" style={{ '--n': n ?? 0 } as CSSProperties}>
      <span className="rp-cable" aria-hidden="true" />
      <div className="rp-plate">
        {img ? (
          <img
            className="rp-plate-img"
            src={img}
            width={800}
            height={800}
            alt=""
            loading={first ? 'eager' : 'lazy'}
            decoding="async"
            suppressHydrationWarning
          />
        ) : null}
        {children}
      </div>
    </div>
  );
}

const PIN = '(min-width: 900px) and (prefers-reduced-motion: no-preference)';

/** The bays of the rail, in order: the number of stops the ride makes. */
const BAYS = 15;

export function HousePage() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const tall = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const [wipe, setWipe] = useState(50);
  const wipeId = useId();
  usePageGround('#b9b5ab');

  const dated = [
    [
      '1963',
      t('house.tl1963', {
        defaultValue:
          'Göteborgs Armeringsverkstad pours the slab on Verkstadsgatan and hangs a ten-tonne crane on a rail 6.2 metres up.',
      }),
      '/images/rebar-rutabaga/house-1963-800.webp',
    ],
    [
      '1971',
      t('house.tl1971', {
        defaultValue: 'The busiest year: cages for the estates going up north of the river, two shifts, sixty men.',
      }),
      undefined,
    ],
    [
      '1998',
      t('house.tl1998', {
        defaultValue:
          'The last cage leaves on a Friday. The hall stands empty for twenty-one years with the bending templates still on the wall.',
      }),
      '/images/rebar-rutabaga/house-1998-800.webp',
    ],
    [
      '2019',
      t('house.tl2019', {
        defaultValue:
          'The kitchen takes the lease and spends fourteen months taking things out: paint, a mezzanine, a dropped ceiling, a carpet somebody laid in 2004.',
      }),
      undefined,
    ],
    [
      '2021',
      t('house.tl2021', {
        defaultValue:
          'Opening night: nine courses, all of them spheres, for twenty-two people. The first rutabaga had been in salt since the lease was signed.',
      }),
      undefined,
    ],
    [
      '2023',
      t('house.tl2023', { defaultValue: 'The first star. The inspector’s only note was about the chairs.' }),
      undefined,
    ],
    ['2025', t('house.tl2025', { defaultValue: 'The second star. The chairs were not changed.' }), undefined],
  ] as const;
  const kept = [
    [
      '1963',
      t('house.keptFloor', { defaultValue: 'The slab' }),
      t('house.keptFloorBody', {
        defaultValue:
          'Board-formed, patched where the cages stood, never polished. The last course is made to look like it.',
      }),
      '/images/rebar-rutabaga/house-slab-800.webp',
    ],
    [
      '10 t',
      t('house.keptRail', { defaultValue: 'The crane rail' }),
      t('house.keptRailBody', {
        defaultValue: 'Load-tested in 2020 and certified for ten tonnes. It carries the light cables and nothing else.',
      }),
      undefined,
    ],
    [
      '20 t',
      t('house.keptBridge', { defaultValue: 'The weighbridge' }),
      t('house.keptBridgeBody', {
        defaultValue: 'Still calibrated, still in the entrance. Every guest crosses it. We covered the display.',
      }),
      undefined,
    ],
    [
      '212',
      t('house.keptTemplates', { defaultValue: 'The templates' }),
      t('house.keptTemplatesBody', {
        defaultValue:
          'Two hundred and twelve plywood bending patterns, one for every shape of bar the foundry made, hung in the private room.',
      }),
      undefined,
    ],
  ] as const;

  // The ride's geometry: where the stage sits on the page, and how far a bay is along the rail.
  const pinned = useCallback(() => typeof window !== 'undefined' && window.matchMedia(PIN).matches, []);
  const range = useCallback(() => {
    const el = tall.current;
    const st = stage.current;
    if (!el || !st) return null;
    const top = el.getBoundingClientRect().top + window.scrollY;
    const navH = parseFloat(getComputedStyle(st).insetBlockStart) || 0;
    const start = top - navH;
    return { start, length: Math.max(1, el.offsetHeight - st.offsetHeight) };
  }, []);
  /** Progress along the ride (0 to 1) for a bay: the distance of the bay along the track over the distance the track can move. */
  const bayProgress = useCallback((bay: HTMLElement) => {
    const tr = track.current;
    const bays = tr?.firstElementChild as HTMLElement | null;
    if (!tr || !bays) return 0;
    const rtl = getComputedStyle(tr).direction === 'rtl';
    const b = bay.getBoundingClientRect();
    const l = bays.getBoundingClientRect();
    const from = rtl ? l.right - b.right : b.left - l.left;
    const max = bays.scrollWidth - tr.clientWidth;
    return Math.max(0, Math.min(1, max > 0 ? from / max : 0));
  }, []);

  const bayList = useCallback(() => Array.from(track.current?.querySelectorAll<HTMLElement>('.rp-bay') ?? []), []);
  const scrollToBay = useCallback(
    (bay: HTMLElement, smooth = true) => {
      const r = range();
      if (!r) return;
      // The ride holds still on each bay between its two keyframes, so aim for the middle of the hold.
      const i = bayList().indexOf(bay);
      const mid = i < 0 ? bayProgress(bay) : i / (BAYS - 1);
      window.scrollTo({
        top: r.start + mid * r.length,
        behavior: smooth && !prefersReducedMotion() ? 'smooth' : 'auto',
      });
    },
    [range, bayList, bayProgress],
  );
  const step = useCallback(
    (dir: 1 | -1) => {
      const r = range();
      if (!r) return;
      const p = (window.scrollY - r.start) / r.length;
      const at = Math.round(p * (BAYS - 1));
      const next = Math.max(0, Math.min(BAYS - 1, at + dir));
      const bay = bayList()[next];
      if (bay) scrollToBay(bay);
    },
    [range, bayList, scrollToBay],
  );

  // The swing, and the ride without scroll timelines. All of it is skipped when the rail lies down into a list.
  useEffect(() => {
    const st = stage.current;
    const tr = track.current;
    if (!st || !tr) return;
    const mq = window.matchMedia(PIN);
    let raf = 0;
    let a = 0;
    let w = 0;
    let target = 0;
    let lastY = window.scrollY;
    let lastT = performance.now();
    let lastScrollAt = 0;
    let prev = 0;
    const timelines = typeof CSS !== 'undefined' && CSS.supports('animation-timeline: view()');
    const bays = tr.firstElementChild as HTMLElement | null;
    const loop = (now: number) => {
      const dt = Math.min(0.033, (now - prev) / 1000 || 0.016);
      prev = now;
      if (now - lastScrollAt > 90) target = 0;
      const s = swingStep(a, w, target, dt);
      a = s.a;
      w = s.w;
      st.style.setProperty('--swing', `${a.toFixed(3)}deg`);
      if (Math.abs(a) > 0.02 || Math.abs(w) > 0.02 || Math.abs(target) > 0.02) raf = requestAnimationFrame(loop);
      else {
        raf = 0;
        a = 0;
        w = 0;
        st.style.setProperty('--swing', '0deg');
      }
    };
    const drive = () => {
      if (timelines || !bays) return;
      const r = range();
      if (!r) return;
      const p = Math.max(0, Math.min(1, (window.scrollY - r.start) / r.length));
      bays.style.animationDelay = `${-p}s`;
      const fill = st.querySelector<HTMLElement>('.rp-prog > span');
      if (fill) fill.style.animationDelay = `${-p}s`;
    };
    const onScroll = () => {
      if (!mq.matches) return;
      drive();
      const now = performance.now();
      const dy = window.scrollY - lastY;
      const dtms = Math.max(8, now - lastT);
      lastY = window.scrollY;
      lastT = now;
      lastScrollAt = now;
      target = targetAngle((dy / dtms) * 1000 * 0.9);
      if (!raf) {
        prev = now;
        raf = requestAnimationFrame(loop);
      }
    };
    if (!timelines) st.dataset.ride = 'js';
    drive();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      window.removeEventListener('scroll', onScroll);
      if (raf) cancelAnimationFrame(raf);
      delete st.dataset.ride;
      if (bays) bays.style.animationDelay = '';
    };
  }, [range]);

  const onKey = (e: React.KeyboardEvent) => {
    if (e.target !== track.current || !pinned()) return;
    const rtl = getComputedStyle(track.current!).direction === 'rtl';
    if (e.key === 'ArrowRight') step(rtl ? -1 : 1);
    else if (e.key === 'ArrowLeft') step(rtl ? 1 : -1);
    else return;
    e.preventDefault();
  };
  // Tabbing to a control in a bay the ride has not reached brings that bay along.
  const onFocus = (e: React.FocusEvent) => {
    if (!pinned()) return;
    const bay = (e.target as HTMLElement).closest<HTMLElement>('.rp-bay');
    if (!bay) return;
    const r = range();
    const i = bayList().indexOf(bay);
    if (!r || i < 0) return;
    const p = (window.scrollY - r.start) / r.length;
    if (Math.abs(p - i / (BAYS - 1)) > 0.5 / (BAYS - 1)) scrollToBay(bay, false);
  };

  const nf = new Intl.NumberFormat(i18n.language || 'en');
  const thenAlt = t('house.thenAlt', {
    defaultValue: 'The inside of a foundry hall in the working years, an overhead crane above the floor. Not our hall.',
  });
  const nowAlt = t('house.nowAlt', {
    defaultValue: 'A long table laid for dinner under hanging lamps in a high hall. Not our hall.',
  });
  return (
    <div className="rp-page rp-p-house">
      <div className="rp-tall" ref={tall}>
        <div className="rp-stage" ref={stage}>
          <div
            className="rp-track"
            ref={track}
            tabIndex={0}
            role="region"
            aria-label={t('house.trackLabelRail', {
              defaultValue:
                'The house, sixty-three years from left to right. Scroll down to ride the rail, or use the arrow keys.',
            })}
            onKeyDown={onKey}
            onFocus={onFocus}
          >
            <ol className="rp-bays">
              <Bay className="rp-bay-intro" trolley={false}>
                <header className="rp-intro">
                  <p className="rp-kicker">{t('house.kicker', { defaultValue: 'The house' })}</p>
                  <h1 className="rp-h1">{t('house.title', { defaultValue: 'A foundry that kept its floor.' })}</h1>
                  <p className="rp-lede">
                    {t('house.lede', {
                      defaultValue:
                        'For thirty-five years the hall on Verkstadsgatan cut and bent reinforcing bar. It closed in 1998, stood empty for twenty-one years, and reopened in 2021 as a dining room for twenty-two, with the crane rail still overhead.',
                    })}
                  </p>
                  <p className="rp-hint">
                    {t('house.hintRide', { defaultValue: 'The rail runs 1963 to 2025. Scroll down to ride it.' })}
                    <span className="rp-hint-arrow" aria-hidden="true" />
                  </p>
                </header>
              </Bay>

              {dated.map(([year, text, img], i) => (
                <Bay key={year} className={i === 0 ? 'rp-bay-date rp-bay-first' : 'rp-bay-date'}>
                  <h2 className="rp-year">
                    <bdi>{year}</bdi>
                  </h2>
                  <Load img={img} n={i} first={i === 0}>
                    <p className="rp-tag">
                      {t('house.loadNo', { defaultValue: 'Load {{n}} of {{total}}', n: i + 1, total: dated.length })}
                    </p>
                    <p className="rp-plate-body">{text}</p>
                  </Load>
                </Bay>
              ))}

              <Bay className="rp-bay-aa">
                <div className="rp-aa">
                  <div className="rp-aa-text">
                    <p className="rp-kicker">
                      {t('house.engraveKicker', { defaultValue: 'Section A–A, foundry hall' })}
                    </p>
                    <h2 className="rp-h2">
                      {t('house.engraveTitle', { defaultValue: 'Same roof. Different trade.' })}
                    </h2>
                    <p className="rp-aa-p">
                      {t('house.then', {
                        defaultValue:
                          '1963–1998: rebar cut, bent and tied into cages on the slab, lifted by the overhead crane onto lorries at the weighbridge. Up to forty tonnes of steel a day.',
                      })}
                    </p>
                    <p className="rp-aa-p">
                      {t('house.now', {
                        defaultValue:
                          'Since 2021: six blackened-steel tables of twelve-millimetre plate, twenty-two chairs of steam-bent ash, twenty-four bulbs and the crane rail, which carries nothing.',
                      })}
                    </p>
                  </div>
                  <div className="rp-aa-figs">
                    <figure className="rp-aa-live">
                      <HallWipe
                        wipe={wipe}
                        then="/images/rebar-rutabaga/house-hall-then-1200.webp"
                        now="/images/rebar-rutabaga/house-hall-now-1200.webp"
                        thenAlt={thenAlt}
                        nowAlt={nowAlt}
                      />
                      <label className="rp-wipe" htmlFor={wipeId}>
                        <span>
                          <bdi>1963–98</bdi>
                        </span>
                        <input
                          id={wipeId}
                          type="range"
                          min={0}
                          max={100}
                          step={1}
                          value={wipe}
                          onChange={(e) => setWipe(Number(e.target.value))}
                          aria-label={t('house.wipeLabel', {
                            defaultValue: 'Slide between the foundry years and the dining room',
                          })}
                          aria-valuetext={t('house.wipeValue', {
                            defaultValue: '{{pct}} per cent foundry',
                            pct: 100 - wipe,
                          })}
                        />
                        <span>
                          <bdi>2021</bdi>
                        </span>
                      </label>
                    </figure>
                    <div className="rp-aa-still">
                      <figure>
                        <img
                          src="/images/rebar-rutabaga/house-hall-then-1200.webp"
                          width={1600}
                          height={1000}
                          alt={thenAlt}
                          loading="lazy"
                          decoding="async"
                          suppressHydrationWarning
                        />
                        <figcaption className="rp-tag">
                          <bdi>1963–98</bdi>
                        </figcaption>
                      </figure>
                      <figure>
                        <img
                          src="/images/rebar-rutabaga/house-hall-now-1200.webp"
                          width={1600}
                          height={1000}
                          alt={nowAlt}
                          loading="lazy"
                          decoding="async"
                          suppressHydrationWarning
                        />
                        <figcaption className="rp-tag">
                          <bdi>2021</bdi>
                        </figcaption>
                      </figure>
                    </div>
                    <p className="rp-photo-note">
                      {t('house.photoNote', {
                        defaultValue:
                          'Two halls that are not ours: a foundry floor, and a table laid in a hall like it.',
                      })}
                    </p>
                  </div>
                </div>
              </Bay>

              <Bay className="rp-bay-keptintro" trolley={false}>
                <div className="rp-kept-head">
                  <p className="rp-kicker">{t('house.keptKicker', { defaultValue: 'Kept, not restored' })}</p>
                  <h2 className="rp-h2">
                    {t('house.keptTitle', { defaultValue: 'Nothing distressed, nothing pretending.' })}
                  </h2>
                </div>
              </Bay>
              {kept.map(([fig, title, body, img], i) => (
                <Bay key={title} className="rp-bay-kept">
                  <p className="rp-year rp-year-kept" aria-hidden="true">
                    <bdi>{fig}</bdi>
                  </p>
                  <Load img={img} n={i + 3}>
                    <h3 className="rp-plate-title">{title}</h3>
                    <p className="rp-plate-body">{body}</p>
                  </Load>
                </Bay>
              ))}

              <Bay className="rp-bay-end" trolley={false}>
                <div className="rp-end">
                  <p className="rp-closing">
                    {t('house.closingLine', { defaultValue: 'Cross the weighbridge. Nobody will read the number.' })}
                  </p>
                  <div className="rp-end-links">
                    <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
                      {t('site.closing.reserve', { defaultValue: 'Take a table' })}
                    </RrLink>
                    <RrLink to="/rebar-rutabaga/rooms" className="rp-textlink">
                      {t('house.toRooms', { defaultValue: 'The rooms' })}
                    </RrLink>
                  </div>
                  <p className="rp-end-figs">
                    {t('house.figs', {
                      defaultValue:
                        '{{tonnes}} tonnes a day, 1963 to 1998. Rail at 6.2 metres. {{templates}} templates on the wall.',
                      tonnes: nf.format(40),
                      templates: nf.format(212),
                    })}
                  </p>
                </div>
              </Bay>
            </ol>
          </div>

          <div className="rp-controls">
            <button
              type="button"
              className="rp-ctl"
              onClick={() => step(-1)}
              aria-label={t('house.prev', { defaultValue: 'Back along the rail' })}
            >
              <span className="rp-ctl-arrow rp-ctl-back" aria-hidden="true" />
            </button>
            <button
              type="button"
              className="rp-ctl"
              onClick={() => step(1)}
              aria-label={t('house.next', { defaultValue: 'Forward along the rail' })}
            >
              <span className="rp-ctl-arrow" aria-hidden="true" />
            </button>
          </div>
          <div className="rp-prog" aria-hidden="true">
            <span />
          </div>
        </div>
      </div>
    </div>
  );
}
