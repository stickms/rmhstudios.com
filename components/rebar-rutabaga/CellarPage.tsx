/**
 * The cellar: a descent. The page is a section drawing read downwards, from the hall's slab to the old oil store
 * 3.2 metres below it. A fixed gauge on the wall tracks the depth and the temperature falling with it; the pairings are
 * the racks you pass; at the bottom, one dot for each of the 1,400 bottles.
 *
 * Server HTML is whole and still: every section prints its own depth, the gauge is added by script (only when motion is
 * allowed) and the bottle grid is fully lit until the gauge is there to light it.
 */
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { JUICE_PAIRING_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { courseText, juicePairing } from './copy';
import { RrLink, useKronor } from './shared';
import { prefersReducedMotion } from './motion/prefers';

/** The depth of the floor of the oil store below the hall's slab, metres; and the temperature at each end, °C. */
export const STORE_DEPTH_M = 3.2;
export const HALL_TEMP_C = 19;
export const STORE_TEMP_C = 11;

/** Depth and temperature at a fraction of the way down. Pure, so a test can hold the ends. */
export function readingAt(p: number): { depth: number; temp: number } {
  const q = Math.min(1, Math.max(0, p));
  return {
    depth: Math.round(q * STORE_DEPTH_M * 10) / 10,
    temp: Math.round(HALL_TEMP_C - q * (HALL_TEMP_C - STORE_TEMP_C)),
  };
}

/** "Riesling, Mosel 2021" -> the name big, the place small. */
function splitPour(s: string): [string, string] {
  const i = s.indexOf(', ');
  return i < 0 ? [s, ''] : [s.slice(0, i), s.slice(i + 2)];
}

function Racks() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  return (
    <section className="rp-cel-sec" aria-labelledby="rp-pour">
      <div className="rp-rule" aria-hidden="true" />
      <p className="rp-depth">
        <bdi>0.4 m</bdi> · <bdi>18 °C</bdi> · {t('cellar.depthRacks', { defaultValue: 'The first racks' })}
      </p>
      <h2 id="rp-pour" className="rp-h2">
        {t('cellar.pourTitle', { defaultValue: 'Eight pours for nine courses.' })}
      </h2>
      <p className="rp-lede">
        {t('cellar.pourLede', {
          defaultValue:
            'The birch caviar is served with nothing, because anything would be in the way. Every other course has one glass, poured at the table, about 70 ml.',
        })}
      </p>
      <table className="rp-racks">
        <caption>
          {t('cellar.cardCaption', {
            defaultValue:
              'Wine pairing {{wine}} a guest; juice pairing {{juice}}, pressed and fermented in the kitchen.',
            wine: kr(WINE_PAIRING_SEK),
            juice: kr(JUICE_PAIRING_SEK),
          })}
        </caption>
        <thead>
          <tr>
            <th scope="col">{t('cellar.colCourse', { defaultValue: 'Course' })}</th>
            <th scope="col">{t('cellar.colWine', { defaultValue: 'Wine' })}</th>
            <th scope="col">{t('cellar.colJuice', { defaultValue: 'Juice' })}</th>
          </tr>
        </thead>
        <tbody>
          {COURSES.map((c) => {
            const text = courseText(c.id, t);
            const none = c.id === 'birch-caviar';
            const [wine, place] = splitPour(text.pairing);
            return (
              <tr key={c.id}>
                <th scope="row" className="rp-rack-course">
                  <span className="rp-rack-no" aria-hidden="true">
                    {String(c.no).padStart(2, '0')}
                  </span>
                  <RrLink to={`/rebar-rutabaga/menu/${c.id}`}>{text.name}</RrLink>
                </th>
                <td className="rp-rack-wine" data-none={none ? 'true' : 'false'}>
                  <span>
                    <span className="rp-pour">{wine}</span>
                    {place ? <span className="rp-place">{place}</span> : null}
                  </span>
                </td>
                <td className="rp-rack-juice">
                  <span className="rp-pour rp-pour-juice">{juicePairing(c.id, t)}</span>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}

function Downstairs() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const facts = [
    [t('cellar.factBottles', { defaultValue: 'Bottles' }), new Intl.NumberFormat(i18n.language || 'en').format(1400)],
    [t('cellar.factTemp', { defaultValue: 'Temperature' }), '11 °C'],
    [t('cellar.factDepth', { defaultValue: 'Below the slab' }), '3.2 m'],
    [
      t('cellar.factGlass', { defaultValue: 'By the glass' }),
      t('cellar.factGlassValue', { defaultValue: 'Twelve, changed weekly' }),
    ],
    [
      t('cellar.factCorkage', { defaultValue: 'Your own bottle' }),
      t('cellar.factCorkageValue', { defaultValue: '{{price}}, one bottle per table', price: kr(450) }),
    ],
  ] as const;
  return (
    <section className="rp-cel-sec rp-cel-down" aria-labelledby="rp-down">
      <div className="rp-rule" aria-hidden="true" />
      <p className="rp-depth">
        <bdi>3.2 m</bdi> · <bdi>11 °C</bdi> · {t('cellar.depthStore', { defaultValue: 'The oil store' })}
      </p>
      <div className="rp-down-grid">
        <div>
          <h2 id="rp-down" className="rp-h2">
            {t('cellar.downTitle', { defaultValue: 'The foundry’s oil store.' })}
          </h2>
          <p className="rp-body">
            {t('cellar.downBody', {
              defaultValue:
                'The foundry kept its cutting oil in a concrete pit under the weighbridge, which holds eleven degrees all year without a compressor. It took four months to get the smell out. Now it holds 1,400 bottles, mostly the cool, high-acid wines that stand up to a sphere: Mosel, Jura, Chablis, the Loire, the northern Rhône.',
            })}
          </p>
          <p className="rp-body">
            {t('cellar.downBody2', {
              defaultValue:
                'Non-drinkers are not an afterthought: the juice pairing is made in the kitchen that afternoon, from the same producers as the food.',
            })}
          </p>
          <dl className="rp-facts">
            {facts.map(([k, v]) => (
              <div key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
          </dl>
        </div>
        <figure className="rp-bottles-fig">
          <div
            className="rp-bottles"
            role="img"
            aria-label={t('cellar.bottlesLabel', {
              defaultValue:
                'A grid of 1,400 dots, thirty-five across and forty down: one for each bottle in the store.',
            })}
          >
            <div className="rp-bottles-lit" />
          </div>
          <figcaption>{t('cellar.bottlesCaption', { defaultValue: 'One dot for each bottle. 35 × 40.' })}</figcaption>
        </figure>
      </div>
    </section>
  );
}

export function CellarPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const root = useRef<HTMLDivElement>(null);

  // The gauge: while the page is scrolled, write the fraction of the way down as one CSS variable and two readouts.
  // One passive listener and one rAF per scroll burst; nothing runs while the page is still. Not armed under reduced
  // motion: the sections carry their own printed depth.
  useEffect(() => {
    const el = root.current;
    if (!el || prefersReducedMotion()) return;
    el.dataset.live = 'true';
    const wrap = el.querySelector<HTMLElement>('.rp-cel-wrap');
    if (!wrap) return;
    const depthEl = el.querySelector<HTMLElement>('[data-depth]');
    const tempEl = el.querySelector<HTMLElement>('[data-temp]');
    let raf = 0;
    const update = () => {
      raf = 0;
      // Depth is the way down through the descent itself (the slab to the oil store), not the page: the gauge stops
      // with the last section and never runs on over the closing line or the footer.
      const box = wrap.getBoundingClientRect();
      const max = Math.max(1, box.height - window.innerHeight);
      const p = Math.min(1, Math.max(0, -box.top / max));
      const r = readingAt(p);
      el.style.setProperty('--p', p.toFixed(4));
      el.style.setProperty('--lit', String(Math.min(1, Math.max(0, (p - 0.72) / 0.22)).toFixed(3)));
      if (depthEl) depthEl.textContent = r.depth.toFixed(1);
      if (tempEl) tempEl.textContent = String(r.temp);
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(update);
    };
    update();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll, { passive: true });
    return () => {
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onScroll);
      if (raf) cancelAnimationFrame(raf);
      delete el.dataset.live;
    };
  }, []);

  return (
    <div className="rp-page rp-site rp-p-cellar" ref={root}>
      <div className="rp-cel-wrap">
        <aside className="rp-gauge" aria-hidden="true">
          <div className="rp-gauge-ruler">
            <span className="rp-gauge-mark" />
            {[0, 0.5, 1, 1.5, 2, 2.5, 3].map((m) => (
              <span key={m} className="rp-gauge-n" style={{ insetBlockStart: `${(m / STORE_DEPTH_M) * 100}%` }}>
                {m.toFixed(1)}
              </span>
            ))}
            <span className="rp-gauge-n" style={{ insetBlockStart: '100%' }}>
              3.2
            </span>
          </div>
          <p className="rp-gauge-read">
            <bdi>
              <b data-depth>0.0</b> m
            </bdi>
            <bdi>
              <b data-temp>19</b> °C
            </bdi>
          </p>
        </aside>

        <div className="rp-cel-body">
          <header className="rp-cel-hero">
            <div className="rp-slab">
              <span>
                {t('cellar.slabCaption', { defaultValue: "The hall's slab" })}, <bdi>0.0 m</bdi>
              </span>
            </div>
            <div className="rp-rule rp-cel-rule" aria-hidden="true" />
            <div className="rp-cel-hero-grid">
              <div className="rp-cel-hero-text">
                <p className="rp-depth">
                  <bdi>0.0 m</bdi> · <bdi>19 °C</bdi> · {t('cellar.depthSlab', { defaultValue: 'The hall’s slab' })}
                </p>
                <h1 className="rp-title">
                  {t('cellar.h1', { defaultValue: 'Three metres down, where it stays eleven degrees.' })}
                </h1>
                <p className="rp-lede">
                  {t('cellar.lede', {
                    defaultValue:
                      'Two pairings, poured course by course: one from the cellar under the weighbridge, one pressed and fermented in the kitchen. Both are optional; neither is an afterthought.',
                  })}
                </p>
              </div>
              <figure className="rp-vault">
                <img
                  src="/images/rebar-rutabaga/cellar-vault-1600.webp"
                  width={1600}
                  height={1000}
                  alt={t('cellar.vaultAlt', {
                    defaultValue: 'A barrel-vaulted stone cellar with one small window letting in daylight.',
                  })}
                  suppressHydrationWarning
                />
                <figcaption>{t('cellar.vaultCaption', { defaultValue: 'A stone vault, not ours.' })}</figcaption>
              </figure>
            </div>
          </header>

          <Racks />
          <Downstairs />
        </div>
      </div>

      <footer className="rp-cel-end">
        <p className="rp-closing">
          {t('cellar.closingLine', { defaultValue: 'The first glass is birch sap, and it is on the house.' })}
        </p>
        <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
          {t('site.closing.reserve', { defaultValue: 'Take a table' })}
        </RrLink>
      </footer>
    </div>
  );
}
