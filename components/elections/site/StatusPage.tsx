/** RMH Elections' own not-found and error pages, rendered inside the microsite's chrome. */
import { useTranslation } from 'react-i18next';
import { Cartouche, Laurel, Swag } from './ornament';
import { ElLink, useSectionLabels } from './Layout';
import { ELECTION_SECTIONS } from '@/lib/elections/site';

export function ElectionsNotFoundPage() {
  const { t } = useTranslation('c-elections');
  const labels = useSectionLabels();
  return (
    <section className="el-status el-wrap" aria-labelledby="el-status-h">
      <Swag className="el-status__swag" />
      <Cartouche tone="ivory" crest={<Laurel className="el-status__laurel" />}>
        <p className="el-eyebrow">{t('site.nf.eyebrow', { defaultValue: 'Error 404 · Ballot spoiled' })}</p>
        <h1 id="el-status-h" className="el-display el-status__h">
          {t('site.nf.title', { defaultValue: 'No such precinct.' })}
        </h1>
        <p className="el-lede">
          {t('site.nf.body', {
            defaultValue:
              'That address is not on any ballot we count. The pages below are; the live board is on the overview.',
          })}
        </p>
        <ul className="el-status__links">
          <li>
            <ElLink section={null}>{labels.overview}</ElLink>
          </li>
          {ELECTION_SECTIONS.map((s) => (
            <li key={s}>
              <ElLink section={s}>{labels[s]}</ElLink>
            </li>
          ))}
        </ul>
      </Cartouche>
    </section>
  );
}

export function ElectionsErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-elections');
  const message = error instanceof Error ? error.message : null;
  return (
    <section className="el-status el-wrap" aria-labelledby="el-status-h" role="alert">
      <Swag className="el-status__swag" />
      <Cartouche tone="ivory">
        <p className="el-eyebrow">{t('site.err.eyebrow', { defaultValue: 'Recount in progress' })}</p>
        <h1 id="el-status-h" className="el-display el-status__h">
          {t('site.err.title', { defaultValue: 'This page failed to report.' })}
        </h1>
        <p className="el-lede">
          {t('site.err.body', {
            defaultValue: 'Something broke while loading it. The count itself is unaffected; try again, or go back to the board.',
          })}
        </p>
        {import.meta.env.DEV && message ? <pre className="el-status__pre">{message}</pre> : null}
        <p className="el-status__actions">
          {reset ? (
            <button type="button" className="el-btn el-btn--pink" onClick={reset}>
              {t('error.retry', { defaultValue: 'Try again' })}
            </button>
          ) : null}
          <ElLink section={null} className="el-btn el-btn--ghost">
            {t('site.err.board', { defaultValue: 'The live board' })}
          </ElLink>
        </p>
      </Cartouche>
    </section>
  );
}
