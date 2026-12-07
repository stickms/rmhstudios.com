/**
 * The house: a crane rail you ride sideways. Sixty-three years on one slab, each date a load hung from the hook. The
 * page is one horizontal track (native scroll, snap, the arrow buttons and the keyboard all work); on a wide screen with
 * a mouse the wheel also moves it until it reaches either end, then the page scrolls on. Each plate swings on its cable
 * as the track moves: a damped spring driven by scroll velocity, run only while there is something to settle.
 *
 * Under reduced motion the track lies down into a plain vertical list with no swing. Server HTML is the whole list.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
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

const COLUMNS = [80, 260, 440, 620, 800, 980, 1160];
const CAGES = [140, 200, 320, 380, 500, 560, 680, 740, 860, 920, 1040, 1100];
const TABLES = [150, 330, 510, 690, 870, 1050];
const BULBS = Array.from({ length: 24 }, (_, i) => Math.round((70 + i * 46.5) * 10) / 10);

/** The hall in section, two states split at `wipe` (percent): the cages and the hook on the left, the tables and bulbs on the right. */
function HallSection({ wipe }: { wipe: number }) {
  const x = (wipe / 100) * 1240;
  return (
    <svg className="rp-section-svg" viewBox="0 0 1240 520" aria-hidden="true" focusable="false">
      <defs>
        <clipPath id="rp-aa-then">
          <rect x="0" y="0" width={x} height="520" />
        </clipPath>
        <clipPath id="rp-aa-now">
          <rect x={x} y="0" width={1240 - x} height="520" />
        </clipPath>
      </defs>
      <g className="rp-aa-line" fill="none" strokeLinecap="round">
        <path d="M20 150L620 40L1220 150" strokeWidth="2.2" />
        <path d="M20 150H1220" strokeWidth="1.5" />
        {COLUMNS.slice(0, -1).map((cx, i) => (
          <path key={cx} d={`M${cx} 150L${(cx + COLUMNS[i + 1]!) / 2} ${Math.round(150 - 110 * (1 - Math.abs(cx + 90 - 620) / 600))}`} strokeWidth="1" opacity="0.7" />
        ))}
        {COLUMNS.map((cx) => (
          <path key={cx} d={`M${cx} 150V470`} strokeWidth="1.8" />
        ))}
        <path d="M20 214H1220" strokeWidth="2.6" />
        <path d="M20 222H1220" strokeWidth="1" opacity="0.6" />
        <path d="M0 470H1240" strokeWidth="2.4" />
        <path d="M0 482H1240" strokeWidth="1" opacity="0.5" />
      </g>
      <g clipPath="url(#rp-aa-then)" className="rp-aa-then" fill="none" strokeWidth="1.6">
        {CAGES.map((cx) => (
          <g key={cx}>
            <rect x={cx - 18} y="380" width="36" height="90" />
            <path d={`M${cx - 18} 410H${cx + 18}M${cx - 18} 440H${cx + 18}M${cx} 380V470`} />
          </g>
        ))}
        <path d="M620 222V300M608 300C608 316 632 316 632 300" strokeWidth="2.4" />
      </g>
      <g clipPath="url(#rp-aa-now)" className="rp-aa-now">
        {BULBS.map((bx) => (
          <g key={bx}>
            <path d={`M${bx} 150V262`} stroke="currentColor" strokeWidth="0.9" />
            <circle cx={bx} cy="268" r="6" className="rp-aa-bulb" />
          </g>
        ))}
        {TABLES.map((tx) => (
          <g key={tx} fill="none" stroke="currentColor" strokeWidth="1.8">
            <path d={`M${tx - 52} 420H${tx + 52}M${tx - 44} 420V470M${tx + 44} 420V470`} />
            <path d={`M${tx - 74} 470V436H${tx - 60}M${tx + 74} 470V436H${tx + 60}`} strokeWidth="1.2" />
            <circle cx={tx} cy="410" r="5" className="rp-aa-bulb" stroke="none" />
          </g>
        ))}
      </g>
      <path d={`M${x} 14V506`} className="rp-aa-wipe" />
      <path d={`M${x - 9} 14H${x + 9}M${x - 9} 506H${x + 9}`} className="rp-aa-wipe" />
    </svg>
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

function Load({ img, children, n }: { img?: string; children: ReactNode; n?: number }) {
  return (
    <div className="rp-load" style={{ '--n': n ?? 0 } as CSSProperties}>
      <span className="rp-cable" aria-hidden="true" />
      <div className="rp-plate">
        {img ? <img className="rp-plate-img" src={img} width={800} height={800} alt="" loading="lazy" decoding="async" /> : null}
        {children}
      </div>
    </div>
  );
}

export function HousePage() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const stage = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const [wipe, setWipe] = useState(50);
  usePageGround('#b9b5ab');

  const dated = [
    ['1963', t('house.tl1963', { defaultValue: 'Göteborgs Armeringsverkstad pours the slab on Verkstadsgatan and hangs a ten-tonne crane on a rail 6.2 metres up.' }), '/images/rebar-rutabaga/house-1963-800.avif'],
    ['1971', t('house.tl1971', { defaultValue: 'The busiest year: cages for the estates going up north of the river, two shifts, sixty men.' }), undefined],
    ['1998', t('house.tl1998', { defaultValue: 'The last cage leaves on a Friday. The hall stands empty for twenty-one years with the bending templates still on the wall.' }), '/images/rebar-rutabaga/house-1998-800.avif'],
    ['2019', t('house.tl2019', { defaultValue: 'The kitchen takes the lease and spends fourteen months taking things out: paint, a mezzanine, a dropped ceiling, a carpet somebody laid in 2004.' }), undefined],
    ['2021', t('house.tl2021', { defaultValue: 'Opening night: nine courses, all of them spheres, for twenty-two people. The first rutabaga had been in salt since the lease was signed.' }), undefined],
    ['2023', t('house.tl2023', { defaultValue: 'The first star. The inspector’s only note was about the chairs.' }), undefined],
    ['2025', t('house.tl2025', { defaultValue: 'The second star. The chairs were not changed.' }), undefined],
  ] as const;
  const kept = [
    ['1963', t('house.keptFloor', { defaultValue: 'The slab' }), t('house.keptFloorBody', { defaultValue: 'Board-formed, patched where the cages stood, never polished. The last course is made to look like it.' }), '/images/rebar-rutabaga/house-slab-800.avif'],
    ['10 t', t('house.keptRail', { defaultValue: 'The crane rail' }), t('house.keptRailBody', { defaultValue: 'Load-tested in 2020 and certified for ten tonnes. It carries the light cables and nothing else.' }), undefined],
    ['20 t', t('house.keptBridge', { defaultValue: 'The weighbridge' }), t('house.keptBridgeBody', { defaultValue: 'Still calibrated, still in the entrance. Every guest crosses it. We covered the display.' }), undefined],
    ['212', t('house.keptTemplates', { defaultValue: 'The templates' }), t('house.keptTemplatesBody', { defaultValue: 'Two hundred and twelve plywood bending patterns, one for every shape of bar the foundry made, hung in the private room.' }), undefined],
  ] as const;

  // The swing, and the wheel. All of it is skipped under reduced motion; the track is then a plain list.
  useEffect(() => {
    const el = track.current;
    const st = stage.current;
    if (!el || !st || prefersReducedMotion()) return;
    st.dataset.live = 'true';
    const rtl = getComputedStyle(el).direction === 'rtl';
    let raf = 0;
    let a = 0;
    let w = 0;
    let target = 0;
    let last = el.scrollLeft;
    let lastT = performance.now();
    let lastScrollAt = 0;
    let prev = 0;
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
    const onScroll = () => {
      const now = performance.now();
      const dx = (el.scrollLeft - last) * (rtl ? -1 : 1);
      const dtms = Math.max(8, now - lastT);
      last = el.scrollLeft;
      lastT = now;
      lastScrollAt = now;
      target = targetAngle((dx / dtms) * 1000);
      if (!raf) {
        prev = now;
        raf = requestAnimationFrame(loop);
      }
    };
    const wide = window.matchMedia('(min-width: 900px) and (pointer: fine)');
    const onWheel = (e: WheelEvent) => {
      if (!wide.matches || e.ctrlKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      const pos = Math.abs(el.scrollLeft);
      const max = el.scrollWidth - el.clientWidth;
      if ((e.deltaY > 0 && pos >= max - 1) || (e.deltaY < 0 && pos <= 1)) return;
      e.preventDefault();
      el.scrollLeft += e.deltaY * (rtl ? -1 : 1);
    };
    el.addEventListener('scroll', onScroll, { passive: true });
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => {
      el.removeEventListener('scroll', onScroll);
      el.removeEventListener('wheel', onWheel);
      if (raf) cancelAnimationFrame(raf);
      delete st.dataset.live;
    };
  }, []);

  const go = useCallback((dir: 1 | -1) => {
    const el = track.current;
    if (!el) return;
    const rtl = getComputedStyle(el).direction === 'rtl';
    el.scrollBy({ left: dir * (rtl ? -1 : 1) * Math.round(el.clientWidth * 0.72), behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
  }, []);

  const arrowKeys = (e: React.KeyboardEvent) => {
    if (e.target !== track.current) return;
    if (e.key === 'ArrowRight') go(1);
    else if (e.key === 'ArrowLeft') go(-1);
    else return;
    e.preventDefault();
  };

  const nf = new Intl.NumberFormat(i18n.language || 'en');
  return (
    <div className="rp-page rp-p-house" ref={stage}>
      <div
        className="rp-track"
        ref={track}
        tabIndex={0}
        role="region"
        aria-label={t('house.trackLabel', { defaultValue: 'The house, sixty-three years from left to right. Scroll sideways, or use the arrow keys.' })}
        onKeyDown={arrowKeys}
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
                {t('house.hint', { defaultValue: 'The rail runs left to right, 1963 to 2025. Move along it.' })}
                <span className="rp-hint-arrow" aria-hidden="true" />
              </p>
            </header>
          </Bay>

          <Bay className="rp-bay-aa">
            <div className="rp-aa">
              <div className="rp-aa-text">
                <p className="rp-kicker">{t('house.engraveKicker', { defaultValue: 'Section A–A, foundry hall' })}</p>
                <h2 className="rp-h2">{t('house.engraveTitle', { defaultValue: 'Same roof. Different trade.' })}</h2>
                <p className="rp-aa-p">
                  {t('house.then', {
                    defaultValue: '1963–1998: rebar cut, bent and tied into cages on the slab, lifted by the overhead crane onto lorries at the weighbridge. Up to forty tonnes of steel a day.',
                  })}
                </p>
                <p className="rp-aa-p">
                  {t('house.now', {
                    defaultValue: 'Since 2021: six blackened-steel tables of twelve-millimetre plate, twenty-two chairs of steam-bent ash, twenty-four bulbs and the crane rail, which carries nothing.',
                  })}
                </p>
              </div>
              <figure className="rp-aa-fig">
                <HallSection wipe={wipe} />
                <label className="rp-wipe">
                  <span>
                    <bdi>1963–98</bdi>
                  </span>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={wipe}
                    onChange={(e) => setWipe(Number(e.target.value))}
                    aria-label={t('house.wipeLabel', { defaultValue: 'Slide between the foundry years and the dining room' })}
                    aria-valuetext={t('house.wipeValue', { defaultValue: '{{pct}} per cent foundry', pct: 100 - wipe })}
                  />
                  <span>
                    <bdi>2021</bdi>
                  </span>
                </label>
              </figure>
            </div>
          </Bay>

          {dated.map(([year, text, img], i) => (
            <Bay key={year} className="rp-bay-date">
              <h2 className="rp-year">
                <bdi>{year}</bdi>
              </h2>
              <Load img={img} n={i}>
                <p className="rp-tag">{t('house.loadNo', { defaultValue: 'Load {{n}} of {{total}}', n: i + 1, total: dated.length })}</p>
                <p className="rp-plate-body">{text}</p>
              </Load>
            </Bay>
          ))}

          <Bay className="rp-bay-keptintro" trolley={false}>
            <div className="rp-kept-head">
              <p className="rp-kicker">{t('house.keptKicker', { defaultValue: 'Kept, not restored' })}</p>
              <h2 className="rp-h2">{t('house.keptTitle', { defaultValue: 'Nothing distressed, nothing pretending.' })}</h2>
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
              <p className="rp-closing">{t('house.closingLine', { defaultValue: 'Cross the weighbridge. Nobody will read the number.' })}</p>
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
                  defaultValue: '{{tonnes}} tonnes a day, 1963 to 1998. Rail at 6.2 metres. {{templates}} templates on the wall.',
                  tonnes: nf.format(40),
                  templates: nf.format(212),
                })}
              </p>
            </div>
          </Bay>
        </ol>
      </div>

      <div className="rp-controls">
        <button type="button" className="rp-ctl" onClick={() => go(-1)} aria-label={t('house.prev', { defaultValue: 'Back along the rail' })}>
          <span className="rp-ctl-arrow rp-ctl-back" aria-hidden="true" />
        </button>
        <button type="button" className="rp-ctl" onClick={() => go(1)} aria-label={t('house.next', { defaultValue: 'Forward along the rail' })}>
          <span className="rp-ctl-arrow" aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}
