/**
 * /rmh-research/credits: everything on these pages that someone else made. The plates come first, each drawn with its
 * number, title, maker, date, holder, where it was taken from, its licence and what we changed; then the faces, the
 * code we ported, and where the indexes behind the numbers are credited. The pages themselves carry no credit lines,
 * only a plate's number, which links here (`Plate.tsx`). A catalogue raisonné in the notation: each entry is an object
 * (a), hung from its numeral.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { FACES, PLATES, type PlateLicence } from './credits-data';
import { Trail } from './chrome';
import { PLATE_NUMERAL, PlateImage, usePlateWords } from './Plate';

function useLicenceNames(): Record<PlateLicence, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    'Public domain': t('rr-cr-lic-pd', { defaultValue: 'Public domain' }),
    'CC0 1.0': t('rr-cr-lic-cc0', { defaultValue: 'CC0 1.0' }),
    'No known restrictions (Library of Congress)': t('rr-cr-lic-loc', {
      defaultValue: 'No known restrictions (Library of Congress)',
    }),
  };
}

/** A day as the reader's calendar writes it, from an ISO date. Latin digits in Arabic, as the other pages. */
function useDay(): (iso: string) => string {
  const { i18n } = useTranslation();
  const lang = i18n.language === 'ar' ? 'ar-u-nu-latn' : i18n.language;
  const fmt = new Intl.DateTimeFormat(lang, { year: 'numeric', month: 'long', day: 'numeric', timeZone: 'UTC' });
  return (iso) => fmt.format(new Date(`${iso}T00:00:00Z`));
}

export default function CreditsPage() {
  const { t } = useTranslation('c-rmh-research');
  const words = usePlateWords();
  const licences = useLicenceNames();
  const day = useDay();
  return (
    <div className="rr-wrap cr">
      <header className="rr-pagehead cr-top">
        <Trail steps={[{ label: t('rr-cr-trail', { defaultValue: 'Credits' }) }]} />
        <h1 className="rr-h1">{t('rr-cr-title', { defaultValue: 'What others made' })}</h1>
        <p className="rr-lede">
          {t('rr-cr-lede', {
            defaultValue:
              'The plates on these pages are old printed and drawn records of reasoning, each in the public domain. They are shown without captions; this page says where each one comes from and what we changed.',
          })}
        </p>
      </header>

      <section className="rr-section cr-sec" aria-labelledby="cr-plates">
        <h2 id="cr-plates" className="rr-h2">
          {t('rr-cr-plates', { defaultValue: 'Plates' })}
        </h2>
        <ol className="cr-plates">
          {PLATES.map((p) => {
            const w = words[p.id];
            return (
              <li key={p.id} id={p.id} className="cr-plate" data-plate={p.id} data-tone={p.tone}>
                <span className="cr-n">{PLATE_NUMERAL[p.placement]}</span>
                <div className="cr-fig rr-plate" data-tone={p.tone}>
                  <PlateImage plate={p} alt={w?.alt ?? p.alt} />
                </div>
                <div className="cr-text">
                  <h3 className="cr-title">
                    <bdi>{p.title}</bdi>
                  </h3>
                  <dl className="rr-kv cr-kv">
                    <dt>{t('rr-cr-by', { defaultValue: 'Made by' })}</dt>
                    <dd>
                      <bdi>{p.creator}</bdi>, <bdi>{p.date}</bdi>
                    </dd>
                    <dt>{t('rr-cr-held', { defaultValue: 'Held by' })}</dt>
                    <dd>
                      <bdi>{p.holder}</bdi>
                    </dd>
                    <dt>{t('rr-cr-from', { defaultValue: 'Taken from' })}</dt>
                    <dd>
                      <a className="rr-link" href={p.source.url} target="_blank" rel="noopener">
                        <bdi>{p.source.name}</bdi>
                      </a>
                      {', '}
                      <span suppressHydrationWarning>
                        {t('rr-cr-on', { defaultValue: 'read on {{day}}', day: day(p.taken) })}
                      </span>
                    </dd>
                    <dt>{t('rr-cr-licence', { defaultValue: 'Licence' })}</dt>
                    <dd>
                      <a className="rr-link" href={p.licence.url} target="_blank" rel="noopener">
                        {licences[p.licence.name]}
                      </a>
                    </dd>
                    <dt>{t('rr-cr-changed', { defaultValue: 'Changed' })}</dt>
                    <dd>{w?.changed ?? p.changed}</dd>
                  </dl>
                </div>
              </li>
            );
          })}
        </ol>
      </section>

      <section className="rr-section cr-sec" aria-labelledby="cr-faces">
        <h2 id="cr-faces" className="rr-h2">
          {t('rr-cr-faces', { defaultValue: 'Faces' })}
        </h2>
        <ul className="cr-list">
          {FACES.map((f) => (
            <li key={f.family}>
              <h3 className="cr-item">
                <a className="rr-link" href={f.source.url} target="_blank" rel="noopener">
                  <bdi>{f.family}</bdi>
                </a>
              </h3>
              <p className="cr-gloss">
                <bdi>{f.authors}</bdi>, <bdi>{f.version}</bdi>.{' '}
                <a className="rr-link" href={f.licence.url} target="_blank" rel="noopener">
                  {t('rr-cr-ofl', { defaultValue: 'SIL Open Font License 1.1' })}
                </a>
                {f.reservedNames.length > 0 ? (
                  <>
                    {' '}
                    {t('rr-cr-reserved', {
                      defaultValue: 'Reserved names: {{names}}.',
                      names: f.reservedNames.join(', '),
                    })}
                  </>
                ) : null}
              </p>
            </li>
          ))}
        </ul>
      </section>

      <section className="rr-section cr-sec" aria-labelledby="cr-code">
        <h2 id="cr-code" className="rr-h2">
          {t('rr-cr-code', { defaultValue: 'Code' })}
        </h2>
        <ul className="cr-list">
          <li>
            <h3 className="cr-item">
              <a className="rr-link" href="https://github.com/mozilla/pdf.js" target="_blank" rel="noopener">
                pdf.js
              </a>
            </h3>
            <p className="cr-gloss">
              {t('rr-cr-pdfjs', {
                defaultValue:
                  'Mozilla. It draws the pages in the reader, and the reader’s text layer follows its rules. Apache License 2.0.',
              })}
            </p>
          </li>
        </ul>
      </section>

      <section className="rr-section cr-sec" aria-labelledby="cr-data">
        <h2 id="cr-data" className="rr-h2">
          {t('rr-cr-data', { defaultValue: 'Numbers' })}
        </h2>
        <p className="cr-gloss cr-para">
          {t('rr-cr-data-text', {
            defaultValue:
              'Every paper, researcher and count comes from open indexes, each named beside its data. Their licences, their terms and their state today are on the sources page.',
          })}{' '}
          <Link className="rr-link" to="/rmh-research/sources">
            {t('rr-foot-about-sources', { defaultValue: 'About the sources' })}
          </Link>
        </p>
      </section>

      <section className="rr-section cr-sec" aria-labelledby="cr-else">
        <h2 id="cr-else" className="rr-h2">
          {t('rr-cr-else', { defaultValue: 'On the Psychology page' })}
        </h2>
        <ul className="cr-list">
          <li>
            <h3 className="cr-item">
              <a className="rr-link" href="https://commons.wikimedia.org/wiki/File:Inkblot_1.tif" target="_blank" rel="noopener">
                {t('rr-cr-blots', { defaultValue: 'Inkblots 1 to 10' })}
              </a>
            </h3>
            <p className="cr-gloss">
              {t('rr-cr-blots-text', {
                defaultValue:
                  'Hermann Rorschach, Psychodiagnostik, 1921. Public domain, taken from Wikimedia Commons. Turned to grey, levels set and toned; each plate cropped whole and to one wing.',
              })}
            </p>
          </li>
          <li>
            <h3 className="cr-item">{t('rr-cr-portraits', { defaultValue: 'Portraits' })}</h3>
            <p className="cr-gloss">
              {t('rr-cr-portraits-text', {
                defaultValue:
                  'From Wikimedia Commons, each credited with its author and licence beside it on the Psychology page.',
              })}{' '}
              <Link className="rr-link" to="/rmh-research/psychology">
                {t('rr-nav-psychology', { defaultValue: 'Psychology' })}
              </Link>
            </p>
          </li>
        </ul>
      </section>
    </div>
  );
}
