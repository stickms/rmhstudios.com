/**
 * Credits, composed from the page kit (kit.tsx): every picture on the site in one place, so the pages themselves carry
 * no credit lines. A centred launch line, then the photographs of Steve Jobs as a grid of prints, each with its year,
 * the pages it appears on, its photographer, its licence and its source; then the two plates; then the type. The
 * licences link to their deeds and the sources to the originals. Nothing on this page moves but the kit's arrival.
 */
import { useTranslation } from 'react-i18next';
import { AiPage, useDirectoryNames } from '../Shell';
import { Band, Hero, SectionHead } from '../kit';
import { PHOTOS, photoImg, type KeynotePhotoId } from '../keynote/photos';
import { HALL_PHOTO_IDS } from '../keynote/hall-ids';
import { useBands } from '../keynote/PageBand';
import type { AiPageId } from '../registry';
import './credits.css';

/** Creative Commons deeds by the licence name the credit line prints. */
const DEEDS: Record<string, string> = {
  'CC BY 2.0': 'https://creativecommons.org/licenses/by/2.0/',
  'CC BY-SA 2.0': 'https://creativecommons.org/licenses/by-sa/2.0/',
  'CC BY-SA 3.0': 'https://creativecommons.org/licenses/by-sa/3.0/',
};
const OFL = 'https://openfontlicense.org/';

/** The photographs in the order of the years they were taken, the memorial first. */
const ORDER: readonly KeynotePhotoId[] = [
  'memorial',
  ...(Object.keys(PHOTOS) as KeynotePhotoId[])
    .filter((id) => id !== 'memorial')
    .sort((a, b) => PHOTOS[a].year - PHOTOS[b].year || a.localeCompare(b)),
];

type Credit = {
  key: string;
  img: { src: string; srcSet?: string; width: number; height: number };
  year: number;
  author: string;
  licence: string;
  deed?: string;
  source: string;
  where: string;
};

function Print({ c, sourceLabel }: { c: Credit; sourceLabel: string }) {
  return (
    <li className="cd-item" data-rise="">
      <figure className="cd-fig">
        <div className="cd-thumb">
          <img
            {...c.img}
            sizes="(min-width: 1100px) 240px, (min-width: 700px) 30vw, 44vw"
            alt=""
            loading="lazy"
            decoding="async"
            suppressHydrationWarning
          />
        </div>
        <figcaption className="cd-cap">
          <span className="cd-year">{c.year}</span>
          <span className="cd-author">{c.author}</span>
          <span className="cd-licence">
            {c.deed ? (
              <a href={c.deed} rel="license noreferrer" className="cd-link">
                {c.licence}
              </a>
            ) : (
              c.licence
            )}
          </span>
          <span className="cd-where" dir="auto">
            {c.where}
          </span>
          <a href={c.source} rel="noreferrer" className="cd-link cd-source">
            {sourceLabel}
          </a>
        </figcaption>
      </figure>
    </li>
  );
}

export default function CreditsPage() {
  const { t, i18n } = useTranslation('c-rmhtech');
  const names = useDirectoryNames();
  const bands = useBands();
  // Each name is isolated (U+2068 … U+2069) so a right-to-left conjunction never runs into a left-to-right page name.
  const list = (items: string[]) =>
    new Intl.ListFormat(i18n.language || 'en', { style: 'long', type: 'conjunction' }).format(
      items.map((s) => `\u2068${s}\u2069`),
    );

  const licenceText = (raw: string) => {
    const l = raw.trim();
    if (/^public domain$/i.test(l)) return t('credits.licence.pd', { defaultValue: 'Public domain' });
    if (/^used with permission$/i.test(l))
      return t('credits.licence.permission', { defaultValue: 'Used with permission' });
    return l;
  };

  const whereFor = (id: KeynotePhotoId) => {
    const out: string[] = [];
    if (id === 'memorial') out.push(t('credits.where.memorial', { defaultValue: 'the overview’s opening' }));
    if (HALL_PHOTO_IDS.includes(id)) out.push(t('credits.where.hall', { defaultValue: 'the overview’s last section' }));
    for (const [page, band] of Object.entries(bands) as [AiPageId, { photo: KeynotePhotoId }][]) {
      if (band.photo !== id) continue;
      // the datasheet and the listing are templates: their band is at the foot of every model and every study
      if (page === 'model') out.push(t('credits.where.model', { defaultValue: 'every model’s page' }));
      else if (page === 'simulation') out.push(t('credits.where.simulation', { defaultValue: 'every study’s page' }));
      else out.push(names[page]);
    }
    return t('credits.shown', { defaultValue: 'Shown on {{pages}}', pages: list(out) });
  };

  const photos: Credit[] = ORDER.map((id) => {
    const p = PHOTOS[id];
    const cut = p.credit.lastIndexOf(', ');
    const author = cut > 0 ? p.credit.slice(0, cut) : p.credit;
    const licence = cut > 0 ? p.credit.slice(cut + 2) : '';
    return {
      key: id,
      img: photoImg(id),
      year: p.year,
      author,
      licence: licenceText(licence),
      deed: DEEDS[licence],
      source: p.source,
      where: whereFor(id),
    };
  });

  const plates: Credit[] = [
    {
      key: 'cajal',
      img: { src: '/images/adaptive-intelligence/cajal-purkinje.webp', width: 437, height: 694 },
      year: 1899,
      author: 'Santiago Ramón y Cajal, Instituto Cajal, Madrid',
      licence: licenceText('public domain'),
      source: 'https://commons.wikimedia.org/wiki/File:PurkinjeCell.jpg',
      where: t('credits.shown', {
        defaultValue: 'Shown on {{pages}}',
        pages: t('credits.where.overview', { defaultValue: 'the overview' }),
      }),
    },
    {
      key: 'atkins',
      img: { src: '/images/adaptive-intelligence/atkins-plate.webp', width: 1000, height: 1382 },
      year: 1853,
      author: 'Anna Atkins, Photographs of British Algae',
      licence: licenceText('public domain'),
      source: 'https://commons.wikimedia.org/wiki/File:Anna_Atkins_Cystoseira_granulata.jpg',
      where: t('credits.shown', { defaultValue: 'Shown on {{pages}}', pages: names['open-problems'] }),
    },
  ];

  const source = t('credits.source', { defaultValue: 'Original' });

  return (
    <AiPage id="credits" ground="paper">
      <Band ground="paper" width="wide" className="cd-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('credits.eyebrow', { defaultValue: 'Credits' })}
          title={t('credits.title', { defaultValue: 'Every picture,' })}
          turn={t('credits.turn', { defaultValue: 'and who made it.' })}
          lede={t('credits.lede', {
            defaultValue:
              'The photographs and plates on this site, with where each appears, who made it, and the licence it is shared under.',
          })}
        />
      </Band>

      <Band ground="paper" width="wide" labelledBy="cd-photos-h" tight>
        <SectionHead
          id="cd-photos-h"
          title={t('credits.photos.title', { defaultValue: 'Photographs of Steve Jobs.' })}
          lede={t('credits.photos.lede', {
            defaultValue:
              'Used with the consent of his estate. Four are shared under CC BY-SA, and our black and white copies of those four are shared under the same licence.',
          })}
        />
        <ul className="cd-grid" aria-labelledby="cd-photos-h">
          {photos.map((c) => (
            <Print key={c.key} c={c} sourceLabel={source} />
          ))}
        </ul>
      </Band>

      <Band ground="paper" width="wide" labelledBy="cd-plates-h" tight>
        <SectionHead
          id="cd-plates-h"
          title={t('credits.plates.title', { defaultValue: 'Plates.' })}
          lede={t('credits.plates.lede', {
            defaultValue: 'Two nineteenth century prints, both in the public domain.',
          })}
        />
        <ul className="cd-grid" aria-labelledby="cd-plates-h">
          {plates.map((c) => (
            <Print key={c.key} c={c} sourceLabel={source} />
          ))}
        </ul>
      </Band>

      <Band ground="paper" width="wide" labelledBy="cd-type-h" tight>
        <SectionHead id="cd-type-h" title={t('credits.type.title', { defaultValue: 'Type.' })} />
        <dl className="cd-type" data-rise="">
          <div className="cd-type-row">
            <dt>Inter</dt>
            <dd>
              Rasmus Andersson ·{' '}
              <a href={OFL} rel="license noreferrer" className="cd-link">
                SIL Open Font License 1.1
              </a>
            </dd>
          </div>
          <div className="cd-type-row">
            <dt>DM Mono</dt>
            <dd>
              Colophon Foundry ·{' '}
              <a href={OFL} rel="license noreferrer" className="cd-link">
                SIL Open Font License 1.1
              </a>
            </dd>
          </div>
        </dl>
        <p className="cd-note" data-rise="">
          {t('credits.data-note', {
            defaultValue: 'Data sets and published models are cited on the pages that use them.',
          })}
        </p>
      </Band>
    </AiPage>
  );
}
