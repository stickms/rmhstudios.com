/**
 * One atlas plate: the engraved hemisphere (lateral or medial, by where the structure is) printed in gilt line on the
 * lapis, inside a double gilt frame, with the region inked in its own pigment, held still on one side while the numbered notes scroll on the other.
 * Odd plates put the specimen on the start side, even plates on the end side. The notes are what is recorded there, what
 * decoding work targets, what the literature shows, the caveats, and what the co-scientist does about it. Region
 * boundaries on the engraving are approximate and for orientation only.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { REGION_IDS } from '@/lib/deeplink/site';
import type { RegionId } from '@/lib/deeplink/site';
import { REGION_ACCENT } from '@/lib/deeplink/palette';
import { PLATES, REGION_MARKS } from '../data/chart';
import { plateNumeral } from '../palette';
import { useRegionCopy } from '../data/regions';
import { RefList } from '../RefList';
import { Ornament } from '../pieces';
import { DlLink } from '../shared';

function Specimen({ id, caption }: { id: RegionId; caption: string }) {
  const { t } = useTranslation('c-deeplink');
  const m = REGION_MARKS[id];
  const g = PLATES[m.view];
  const rot = `rotate(${m.rot} ${m.cx} ${m.cy})`;
  return (
    <figure className="rg-specimen">
      <div className="rg-frame">
        <Ornament kind="corner" />
        <Ornament kind="corner" className="dl-orn-end" />
        <svg className="rg-plate" viewBox={`0 0 ${g.w} ${g.h}`} role="img" aria-label={caption}>
          <defs>
            <mask id="rg-ink" maskUnits="userSpaceOnUse" x="0" y="0" width={g.w} height={g.imgH}>
              <image href={g.src} x="0" y="0" width={g.w} height={g.imgH} />
            </mask>
            <clipPath id="rg-region">
              <ellipse cx={m.cx} cy={m.cy} rx={m.rx} ry={m.ry} transform={rot} />
            </clipPath>
          </defs>
          <rect className="rg-base" x="0" y="0" width={g.w} height={g.imgH} mask="url(#rg-ink)" />
          <ellipse className="rg-wash" cx={m.cx} cy={m.cy} rx={m.rx} ry={m.ry} transform={rot} />
          <rect
            className="rg-lit"
            x="0"
            y="0"
            width={g.w}
            height={g.imgH}
            mask="url(#rg-ink)"
            clipPath="url(#rg-region)"
          />
          <ellipse
            className="rg-outline"
            data-deep={m.deep || undefined}
            cx={m.cx}
            cy={m.cy}
            rx={m.rx}
            ry={m.ry}
            transform={rot}
            pathLength={1}
          />
          <path className="rg-cross" d={`M${m.cx} 0V${g.h}M0 ${m.cy}H${g.w}`} />
        </svg>
      </div>
      <figcaption className="rg-cap">
        <span>{caption}</span>
        <span>{t('rg.approx', { defaultValue: 'Region boundaries approximate' })}</span>
        {m.deep ? (
          <span className="rg-deep">{t('rg.deep', { defaultValue: 'Deep structure: dashed outline' })}</span>
        ) : null}
        {m.below ? (
          <span className="rg-deep">{t('rg.below', { defaultValue: 'Lies below this plate: drawn beneath it' })}</span>
        ) : null}
      </figcaption>
    </figure>
  );
}

export function RegionPage({ id }: { id: RegionId }) {
  const { t, i18n } = useTranslation('c-deeplink');
  const lang = i18n.language;
  const all = useRegionCopy();
  const r = all[id];
  const i = REGION_IDS.indexOf(id);
  const prev = all[REGION_IDS[(i + REGION_IDS.length - 1) % REGION_IDS.length]!];
  const next = all[REGION_IDS[(i + 1) % REGION_IDS.length]!];
  const view = REGION_MARKS[id].view;
  const sections = [
    { key: 'signals', label: t('atlas.h.signals', { defaultValue: 'What is recorded' }), body: r.signals },
    { key: 'targets', label: t('atlas.h.targets', { defaultValue: 'What decoding work targets' }), body: r.targets },
    { key: 'shown', label: t('atlas.h.shown', { defaultValue: 'What the literature shows' }), body: r.shown },
  ];
  const vars = { '--pg-accent': REGION_ACCENT[id] } as CSSProperties;
  const numeral = plateNumeral(i + 1, lang);
  return (
    <article className="rg" data-side={i % 2 === 0 ? 'start' : 'end'} style={vars} data-region={id}>
      <div className="rg-split">
        <div className="rg-stage">
          <Specimen
            id={id}
            caption={
              view === 'lateral'
                ? t('rg.view-lateral', { defaultValue: 'Left lateral view' })
                : t('rg.view-medial', { defaultValue: 'Left medial view' })
            }
          />
          {id === 'cerebellum' ? (
            <figure className="rg-inset">
              <img
                src="/deeplink/cajal-purkinje.webp"
                width={432}
                height={684}
                loading="lazy"
                decoding="async"
                suppressHydrationWarning
                alt={t('rg.cajal-alt', {
                  defaultValue:
                    'Ink drawing of two Purkinje cells with their branching dendrites among small granule cells',
                })}
              />
              <figcaption>
                {t('rg.cajal', {
                  defaultValue:
                    'Purkinje and granule cells of the pigeon cerebellum, drawn by Santiago Ramón y Cajal in 1899.',
                })}
              </figcaption>
            </figure>
          ) : null}
          {id === 'hippocampus' ? (
            <figure className="rg-inset">
              <img
                src="/deeplink/cajal-ammon-432.webp"
                srcSet="/deeplink/cajal-ammon-432.webp 432w, /deeplink/cajal-ammon-864.webp 864w"
                sizes="110px"
                width={432}
                height={775}
                loading="lazy"
                decoding="async"
                suppressHydrationWarning
                alt={t('regions.hippocampus.inset-alt', {
                  defaultValue:
                    'Ink drawing by Cajal of a giant pyramidal cell of the hippocampus (Ammon’s horn), its apical dendrite rising through the layers',
                })}
              />
              <figcaption>
                {t('rg.cajal-ammon', {
                  defaultValue: 'A giant cell of Ammon’s horn, drawn by Santiago Ramón y Cajal.',
                })}{' '}
                {t('credit.wellcome-cc-by', { defaultValue: 'Wellcome Collection, CC BY 4.0.' })}
              </figcaption>
            </figure>
          ) : null}
        </div>

        <div className="rg-text">
          <header className="rg-head">
            <span className="rg-bignum" aria-hidden="true">
              {numeral}
            </span>
            <p className="rg-plate-no dl-sc">
              {t('rg.plate-of', {
                defaultValue: 'Plate {{n}} of {{total}}',
                n: plateNumeral(i + 1, lang),
                total: plateNumeral(REGION_IDS.length, lang),
              })}
            </p>
            <h1 className="rg-h1">{r.name}</h1>
            <p className="rg-theme">{r.theme}</p>
            <p className="rg-lede">{r.lede}</p>
          </header>

          <ol className="rg-notes">
            {sections.map((s, k) => (
              <li key={s.key} className="rg-note">
                <span className="rg-note-n" aria-hidden="true">
                  {plateNumeral(k + 1, lang)}
                </span>
                <section aria-labelledby={`rg-${s.key}`}>
                  <h2 id={`rg-${s.key}`} className="rg-note-h">
                    {s.label}
                  </h2>
                  <p className="rg-p">{s.body}</p>
                </section>
              </li>
            ))}
            <li className="rg-note rg-caveat-wrap">
              <span className="rg-note-n" aria-hidden="true" />
              <section className="rg-caveat" aria-labelledby="rg-caveats">
                <h2 id="rg-caveats" className="rg-caveat-h dl-sc">
                  <svg viewBox="0 0 20 18" width="20" height="18" aria-hidden="true" focusable="false">
                    <path d="M10 1.5 19 17H1Z M10 7v5 M10 14.2v.6" />
                  </svg>
                  {t('mark.caveat', { defaultValue: 'Caveat' })}
                </h2>
                <p className="rg-p">{r.caveats}</p>
              </section>
            </li>
            <li className="rg-note">
              <span className="rg-note-n" aria-hidden="true">
                {plateNumeral(4, lang)}
              </span>
              <section aria-labelledby="rg-co">
                <h2 id="rg-co" className="rg-note-h">
                  {t('atlas.h.co', { defaultValue: 'What the co-scientist does with claims about it' })}
                </h2>
                <p className="rg-p">{r.coScientist}</p>
              </section>
            </li>
          </ol>

          <RefList
            title={t('atlas.refs', { defaultValue: 'References for this plate' })}
            ids={r.cites}
            className="rg-refs"
          />

          <nav className="rg-pn" aria-label={t('rg.neighbours', { defaultValue: 'Neighbouring plates' })}>
            <DlLink
              to={`/deeplink/atlas/${prev.id}`}
              rel="prev"
              className="rg-pn-link"
              style={{ '--nb': REGION_ACCENT[prev.id] } as CSSProperties}
            >
              <span className="rg-pn-k">{t('rg.prev', { defaultValue: 'Previous plate' })}</span>
              <span className="rg-pn-v">{prev.name}</span>
            </DlLink>
            <DlLink to="/deeplink/atlas" className="rg-pn-link rg-pn-all">
              <span className="rg-pn-k">{t('atlas.all', { defaultValue: 'The whole atlas' })}</span>
              <span className="rg-pn-v">{t('atlas.all-line', { defaultValue: 'All eight plates.' })}</span>
            </DlLink>
            <DlLink
              to={`/deeplink/atlas/${next.id}`}
              rel="next"
              className="rg-pn-link"
              style={{ '--nb': REGION_ACCENT[next.id] } as CSSProperties}
            >
              <span className="rg-pn-k">{t('rg.next', { defaultValue: 'Next plate' })}</span>
              <span className="rg-pn-v">{next.name}</span>
            </DlLink>
          </nav>
        </div>
      </div>
    </article>
  );
}
