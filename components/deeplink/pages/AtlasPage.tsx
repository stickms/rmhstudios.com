/**
 * The atlas as a celestial planisphere of the brain: the lateral and medial surfaces of the 1918 engraving in gilt line
 * on the deepest lapis, inside the graduated limb of a real star chart, with eight numbered stars and a legend of the
 * eight plates beside it. Chart and List are two views of the same data (`?view=list`; phones open on the list).
 * Hovering or focusing a pin or a legend row lights both and outlines the region; Enter goes to its plate. Region
 * boundaries are approximate and for orientation only, and the chart says so.
 */
import { useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { REGION_IDS } from '@/lib/deeplink/site';
import type { RegionId } from '@/lib/deeplink/site';
import { PLATES, REGION_MARKS } from '../data/chart';
import type { PlateView } from '../data/chart';
import { useRegionList } from '../data/regions';
import type { RegionCopy } from '../data/regions';
import { plateNumeral } from '../palette';
import { TitleBand } from '../pieces';
import { DlLink } from '../shared';

const VIEWS: readonly PlateView[] = ['lateral', 'medial'];

function Projection({
  view,
  regions,
  active,
  setActive,
  deepWord,
  absentWord,
}: {
  view: PlateView;
  regions: RegionCopy[];
  active: RegionId | null;
  setActive: (id: RegionId | null) => void;
  deepWord: string;
  absentWord: string;
}) {
  const { t } = useTranslation('c-deeplink');
  const g = PLATES[view];
  const here = regions.filter((r) => REGION_MARKS[r.id].view === view);
  return (
    <figure className="at-proj" data-view={view} style={{ '--w': g.w, '--h': g.h } as CSSProperties}>
      <div className="at-frame">
        <div
          className="at-ink"
          style={{
            maskImage: `url(${g.src})`,
            WebkitMaskImage: `url(${g.src})`,
            blockSize: `${(g.imgH / g.h) * 100}%`,
          }}
          role="img"
          aria-label={
            view === 'lateral'
              ? t('atlas.alt-lateral', {
                  defaultValue: 'Engraving of the left cerebral hemisphere seen from the side, front to the left',
                })
              : t('atlas.alt-medial', {
                  defaultValue: 'Engraving of the left cerebral hemisphere seen from the middle, front to the left',
                })
          }
        />
        <svg className="at-marks" viewBox={`0 0 ${g.w} ${g.h}`} aria-hidden="true" focusable="false">
          {here.map((r) => {
            const m = REGION_MARKS[r.id];
            return (
              <ellipse
                key={r.id}
                className="at-outline"
                data-deep={m.deep || undefined}
                data-on={active === r.id || undefined}
                cx={m.cx}
                cy={m.cy}
                rx={m.rx}
                ry={m.ry}
                transform={`rotate(${m.rot} ${m.cx} ${m.cy})`}
              />
            );
          })}
        </svg>
        {here.map((r) => {
          const m = REGION_MARKS[r.id];
          const n = REGION_IDS.indexOf(r.id) + 1;
          const on = active === r.id;
          return (
            <div
              key={r.id}
              className="at-sounding"
              data-side={m.side}
              data-on={on || undefined}
              data-dim={(active !== null && !on) || undefined}
              style={{ left: `${(m.x / g.w) * 100}%`, top: `${(m.y / g.h) * 100}%`, '--i': n } as CSSProperties}
            >
              <DlLink
                to={`/deeplink/atlas/${r.id}`}
                className="at-pin"
                aria-label={`${n}. ${r.name}${m.deep ? ` (${deepWord})` : ''}`}
                onMouseEnter={() => setActive(r.id)}
                onMouseLeave={() => setActive(null)}
                onFocus={() => setActive(r.id)}
                onBlur={() => setActive(null)}
              >
                <span className="at-disc" aria-hidden="true">
                  {n}
                </span>
              </DlLink>
              <span className="at-name" aria-hidden="true">
                {r.name}
                {m.deep ? <span className="at-deep"> · {deepWord}</span> : null}
                {m.below ? <span className="at-deep"> · {absentWord}</span> : null}
              </span>
            </div>
          );
        })}
        <svg className="at-scale" viewBox="0 0 120 20" aria-hidden="true" focusable="false">
          <path d="M1 6V14M1 10H80M80 6V14M40 8V12" />
          <text x="86" y="14">
            20 mm
          </text>
        </svg>
      </div>
      <figcaption className="at-cap">
        {view === 'lateral'
          ? t('atlas.cap-lateral', { defaultValue: 'Lateral surface, left hemisphere. Front to the left.' })
          : t('atlas.cap-medial', { defaultValue: 'Medial surface, left hemisphere. Front to the left.' })}
      </figcaption>
    </figure>
  );
}

export function AtlasPage() {
  const { t, i18n } = useTranslation('c-deeplink');
  const lang = i18n.language;
  const regions = useRegionList();
  const [active, setActive] = useState<RegionId | null>(null);
  const [view, setView] = useState<PlateView>('lateral');
  // The choice lives in the URL so it survives back navigation; with none, phones open on the list and wider screens on the chart.
  const { view: asked } = useSearch({ from: '/deeplink/atlas/' });
  const navigate = useNavigate();
  const [phone, setPhone] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia('(max-width: 599px)');
    const on = () => setPhone(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  const effective = asked ?? (phone ? 'list' : 'chart');
  const choose = (v: 'chart' | 'list') =>
    void navigate({ to: '/deeplink/atlas', search: { view: v }, replace: true, resetScroll: false });
  const deepWord = t('atlas.deep', { defaultValue: 'deep' });
  const absentWord = t('atlas.absent', { defaultValue: 'not shown in this view' });
  return (
    <div className="at" data-view={view} data-mode={asked ?? 'auto'}>
      <TitleBand
        size="sm"
        className="at-head"
        eyebrow={t('atlas.eyebrow', { defaultValue: 'Eight soundings on two projections · orientation only' })}
        title={<span className="at-h1">{t('atlas.index-title', { defaultValue: 'The atlas' })}</span>}
        lede={t('atlas.index-lede', {
          defaultValue:
            'Each plate describes what is recorded in a region, what decoding work there targets, what published studies show, and the caveats a careful reader should carry. It is an engineer’s atlas: signals and models, not anatomy lessons or medical claims.',
        })}
      >
        <div className="at-toggle" role="group" aria-label={t('atlas.view-label', { defaultValue: 'View' })}>
          <button
            type="button"
            className="at-toggle-btn"
            aria-pressed={effective === 'chart'}
            onClick={() => choose('chart')}
          >
            {t('atlas.view-chart', { defaultValue: 'Chart' })}
          </button>
          <button
            type="button"
            className="at-toggle-btn"
            aria-pressed={effective === 'list'}
            onClick={() => choose('list')}
          >
            {t('atlas.view-list', { defaultValue: 'List' })}
          </button>
        </div>
      </TitleBand>

      <div className="at-sheet">
        <div className="at-chart">
          <span className="at-ring" aria-hidden="true" />
          <div className="at-tabs" role="group" aria-label={t('atlas.views', { defaultValue: 'Projection' })}>
            {VIEWS.map((v) => (
              <button key={v} type="button" className="at-tab" aria-pressed={view === v} onClick={() => setView(v)}>
                {v === 'lateral'
                  ? t('atlas.tab-lateral', { defaultValue: 'Lateral' })
                  : t('atlas.tab-medial', { defaultValue: 'Medial' })}
              </button>
            ))}
          </div>
          <div className="at-projs">
            {VIEWS.map((v) => (
              <Projection
                key={v}
                view={v}
                regions={regions}
                active={active}
                setActive={setActive}
                deepWord={deepWord}
                absentWord={absentWord}
              />
            ))}
          </div>
        </div>
        <div className="at-aside">
          <h3 className="at-key-h">{t('atlas.key-title', { defaultValue: 'Signs used' })}</h3>
          <ul className="at-key">
            <li>
              <span className="at-disc at-key-disc" aria-hidden="true">
                1
              </span>
              {t('atlas.key-pin', { defaultValue: 'A region with its own plate; the number is the plate’s' })}
            </li>
            <li>
              <svg viewBox="0 0 34 16" width="34" height="16" aria-hidden="true" focusable="false">
                <ellipse cx="17" cy="8" rx="15" ry="6" className="at-outline" data-on="" />
              </svg>
              {t('atlas.key-outline', { defaultValue: 'Its approximate extent, outlined when you point at it' })}
            </li>
            <li>
              <svg viewBox="0 0 34 16" width="34" height="16" aria-hidden="true" focusable="false">
                <ellipse cx="17" cy="8" rx="15" ry="6" className="at-outline" data-deep="" data-on="" />
              </svg>
              {t('atlas.key-deep', { defaultValue: 'A deep structure, or one the plate does not draw' })}
            </li>
          </ul>
          <p className="at-grid-note">
            {t('atlas.ring-note', {
              defaultValue:
                'The ring is Cellarius’ planisphere, a frame for orientation, not a coordinate system. Not stereotaxic.',
            })}
          </p>
        </div>

        <nav className="at-legend" aria-label={t('atlas.legend', { defaultValue: 'The eight plates' })}>
          <h2 className="at-legend-h">{t('atlas.list-title', { defaultValue: 'Choose a region' })}</h2>
          <ol>
            {regions.map((r, i) => (
              <li key={r.id} data-on={active === r.id || undefined}>
                <DlLink
                  to={`/deeplink/atlas/${r.id}`}
                  className="at-entry"
                  onMouseEnter={() => setActive(r.id)}
                  onMouseLeave={() => setActive(null)}
                  onFocus={() => setActive(r.id)}
                  onBlur={() => setActive(null)}
                >
                  <span className="at-n">{i + 1}</span>
                  <span className="at-entry-name">{r.name}</span>
                  <span className="at-entry-theme">
                    {r.theme}
                    {REGION_MARKS[r.id].deep ? ` · ${deepWord}` : ''} · {plateNumeral(i + 1, lang)}
                  </span>
                </DlLink>
              </li>
            ))}
          </ol>
        </nav>
      </div>

      <section className="at-notes" aria-labelledby="at-notes-h">
        <h2 id="at-notes-h" className="at-notes-h">
          {t('atlas.notes-title', { defaultValue: 'Remarks' })}
        </h2>
        <ol>
          <li>
            <h3>{t('atlas.r1-title', { defaultValue: 'The base is a drawing' })}</h3>
            <p>
              {t('atlas.r1-body', {
                defaultValue:
                  'The chart is printed over two plates from Gray’s Anatomy of 1918. It is an engraving for orientation, with no scan data and no patient behind it.',
              })}
            </p>
          </li>
          <li>
            <h3>{t('atlas.r2-title', { defaultValue: 'Region boundaries are approximate' })}</h3>
            <p>
              {t('atlas.r2-body', {
                defaultValue:
                  'The eight plates mark regions by rough position only. Real boundaries differ between people and between atlases, so treat the chart as a map legend, not a measurement.',
              })}
            </p>
          </li>
          <li>
            <h3>{t('atlas.r3-title', { defaultValue: 'Deep structures are dashed' })}</h3>
            <p>
              {t('atlas.r3-body', {
                defaultValue:
                  'The hippocampus and thalamus lie inside the hemisphere and are outlined with a dashed line on the medial plate. The cerebellum lies below both plates and is drawn beneath the lateral one.',
              })}
            </p>
          </li>
        </ol>
        <p className="at-onward">
          <DlLink to="/deeplink" className="at-link">
            {t('atlas.next-front', { defaultValue: 'The front page: a recording and its error bars.' })}
          </DlLink>
          <DlLink to="/deeplink/glossary" className="at-link">
            {t('atlas.next-glossary-line', { defaultValue: 'The terms the plates use.' })}
          </DlLink>
        </p>
      </section>
    </div>
  );
}
