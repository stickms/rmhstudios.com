/**
 * The atlas: an index of the eight plates around the engraved brain, and one plate per region (the signals recorded
 * there, what decoding work targets, what the literature shows, the caveats, and how the co-scientist treats claims
 * about it). Region boundaries on the engraving are approximate and for orientation only.
 */
import { useTranslation } from 'react-i18next';
import { REGION_IDS } from '@/lib/deeplink/site';
import type { RegionId } from '@/lib/deeplink/site';
import { POSTER_URL } from '../brain/BrainTour';
import { useRegionCopy, useRegionList } from '../data/regions';
import { usePageMotion } from '../motion/usePageMotion';
import { Astrolabe, PlateFrame, roman } from '../ornament';
import { DlLink, NextPlates, PageHero, References, SectionHead } from '../shared';

function Engraving({ caption }: { caption: string }) {
  return (
    <figure className="dl-engraving dl-rise">
      <div className="dl-engraving-disc">
        <Astrolabe className="dl-engraving-astrolabe" />
        <img src={POSTER_URL} width={640} height={640} alt="" loading="lazy" decoding="async" className="dl-engraving-img" />
      </div>
      <figcaption className="dl-figure-caption">{caption}</figcaption>
    </figure>
  );
}

export function RegionPage({ id }: { id: RegionId }) {
  const { t } = useTranslation('c-deeplink');
  const all = useRegionCopy();
  const r = all[id];
  const i = REGION_IDS.indexOf(id);
  const prev = all[REGION_IDS[(i + REGION_IDS.length - 1) % REGION_IDS.length]!];
  const next = all[REGION_IDS[(i + 1) % REGION_IDS.length]!];
  const scope = usePageMotion<HTMLDivElement>([id]);
  const sections = [
    { key: 'signals', label: t('atlas.h.signals', { defaultValue: 'What is recorded' }), body: r.signals },
    { key: 'targets', label: t('atlas.h.targets', { defaultValue: 'What decoding work targets' }), body: r.targets },
    { key: 'shown', label: t('atlas.h.shown', { defaultValue: 'What the literature shows' }), body: r.shown },
  ];
  return (
    <div ref={scope} className="dl-page dl-region">
      <PageHero
        plate={t('atlas.plate', { defaultValue: 'Atlas plate {{n}} of {{total}}', n: roman(i + 1), total: roman(REGION_IDS.length) })}
        label={r.theme}
        title={r.name}
        lede={r.lede}
      />
      <div className="dl-wrap dl-region-layout">
        <div className="dl-region-text">
          {sections.map((s, k) => (
            <section key={s.key} className="dl-cap-section dl-rise" aria-labelledby={`dl-region-${s.key}`}>
              <p className="dl-sc dl-cap-section-num">{roman(k + 1)}</p>
              <h2 id={`dl-region-${s.key}`} className="dl-cap-section-title">
                {s.label}
              </h2>
              <p>{s.body}</p>
            </section>
          ))}
          <PlateFrame as="section" tone="lapis" className="dl-cap-limits dl-rise" labelledBy="dl-region-caveats">
            <h2 id="dl-region-caveats" className="dl-cap-section-title">
              {t('atlas.h.caveats', { defaultValue: 'Caveats' })}
            </h2>
            <p>{r.caveats}</p>
          </PlateFrame>
          <section className="dl-cap-section dl-rise" aria-labelledby="dl-region-co">
            <p className="dl-sc dl-cap-section-num">{roman(4)}</p>
            <h2 id="dl-region-co" className="dl-cap-section-title">
              {t('atlas.h.co', { defaultValue: 'What the co-scientist does with claims about it' })}
            </h2>
            <p>{r.coScientist}</p>
          </section>
        </div>
        <aside className="dl-region-aside">
          <Engraving
            caption={t('atlas.engraving', {
              defaultValue: 'The engraved brain, lateral view. Region boundaries in the tour are approximate and for orientation only.',
            })}
          />
        </aside>
      </div>
      <div className="dl-wrap">
        <References title={t('atlas.refs', { defaultValue: 'References for this plate' })} ids={r.cites} />
      </div>
      <NextPlates
        links={[
          { to: `/deeplink/atlas/${prev.id}`, label: prev.name, line: prev.theme },
          { to: '/deeplink/atlas', label: t('atlas.all', { defaultValue: 'The whole atlas' }), line: t('atlas.all-line', { defaultValue: 'All eight plates.' }) },
          { to: `/deeplink/atlas/${next.id}`, label: next.name, line: next.theme },
        ]}
      />
    </div>
  );
}

export function AtlasIndex() {
  const { t } = useTranslation('c-deeplink');
  const regions = useRegionList();
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-atlas">
      <PageHero
        plate={t('atlas.index-plate', { defaultValue: 'Plate IV' })}
        label={t('atlas.index-label', { defaultValue: 'Eight regions, engraved' })}
        title={t('atlas.index-title', { defaultValue: 'The atlas' })}
        lede={t('atlas.index-lede', {
          defaultValue:
            'Each plate describes what is recorded in a region, what decoding work there targets, what published studies show, and the caveats a careful reader should carry. It is an engineer’s atlas: signals and models, not anatomy lessons or medical claims.',
        })}
      />
      <section className="dl-section dl-wrap" aria-labelledby="dl-atlas-list">
        <SectionHead
          id="dl-atlas-list"
          label={t('atlas.list-label', { defaultValue: 'The plates' })}
          title={t('atlas.list-title', { defaultValue: 'Choose a region' })}
        />
        <ol className="dl-atlas-grid">
          {regions.map((r, i) => (
            <PlateFrame key={r.id} as="li" className="dl-atlas-card dl-rise">
              <p className="dl-sc dl-cap-num">{roman(i + 1)}</p>
              <h3 className="dl-cap-name">
                <DlLink to={`/deeplink/atlas/${r.id}`} className="dl-stretch">
                  {r.name}
                </DlLink>
              </h3>
              <p className="dl-cap-motto">{r.theme}</p>
              <p className="dl-cap-summary">{r.lede}</p>
            </PlateFrame>
          ))}
        </ol>
      </section>
      <NextPlates
        links={[
          {
            to: '/deeplink',
            label: t('atlas.next-tour', { defaultValue: 'The tour' }),
            line: t('atlas.next-tour-line', { defaultValue: 'The same plates around the turning brain, on the frontispiece.' }),
          },
          {
            to: '/deeplink/glossary',
            label: t('atlas.next-glossary', { defaultValue: 'Glossary' }),
            line: t('atlas.next-glossary-line', { defaultValue: 'The terms the plates use.' }),
          },
        ]}
      />
    </div>
  );
}
