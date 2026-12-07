/**
 * RMH Elections' own not-found and error pages, rendered inside the microsite's bare chrome with no data. A spoiled
 * ballot: one sheet in the middle of the viewport (the only centred layout on the site) with both ovals filled and a
 * rubber stamp across it. The 404 prints the bad address on the write-in line (React escapes it); the way home is the
 * list below the sheet.
 */
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Oval } from '../BallotOval';
import { ElLink, useSectionLabels } from './Layout';
import { ELECTION_SECTIONS } from '@/lib/elections/site';

/** The part of the address after /elections/, shortened so a long one cannot break the sheet. */
function useBadSlug(): string {
  const path = useRouterState({ select: (s) => s.location.pathname });
  const rest = path.replace(/^\/elections\/?/, '');
  return rest.length > 48 ? `${rest.slice(0, 47)}…` : rest;
}

export function ElectionsNotFoundPage() {
  const { t } = useTranslation('c-elections');
  const labels = useSectionLabels();
  const slug = useBadSlug();
  return (
    <section className="st" data-page="status" aria-labelledby="st-h">
      <div className="st-sheet">
        <p className="st-run">{t('site.nf.eyebrow', { defaultValue: 'Error 404 · Ballot spoiled' })}</p>
        <h1 id="st-h">
          <span className="st-code" aria-hidden>
            404
          </span>
          {t('site.nf.title', { defaultValue: 'No such precinct.' })}
        </h1>
        <div className="st-contest">
          <p className="st-q" aria-hidden>
            {t('site.nf.q', { defaultValue: 'Shall this address be counted?' })}
          </p>
          <ul className="st-ovals" aria-hidden>
            <li>
              <Oval pct={100} />
              <b>{t('site.fx.read.yes.front', { defaultValue: 'Yes' })}</b>
            </li>
            <li>
              <Oval pct={100} />
              <b>{t('measures.no', { defaultValue: 'No' })}</b>
            </li>
          </ul>
          <span className="st-stamp" aria-hidden>
            {t('site.nf.stamp', { defaultValue: 'Spoiled' })}
          </span>
        </div>
        <p className="st-writein">
          <span>{t('site.nf.writein', { defaultValue: 'Write-in' })}</span>
          <code>/{slug}</code>
        </p>
        <p className="st-body">
          {t('site.nf.body', {
            defaultValue:
              'That address is not on any ballot we count. The pages below are; the live board is on the overview.',
          })}
        </p>
      </div>
      <nav className="st-ways" aria-label={t('site.nf.ways', { defaultValue: 'Pages on this site' })}>
        <ul>
          <li>
            <ElLink section={null}>{labels.overview}</ElLink>
          </li>
          {ELECTION_SECTIONS.map((s) => (
            <li key={s}>
              <ElLink section={s}>{labels[s]}</ElLink>
            </li>
          ))}
        </ul>
      </nav>
    </section>
  );
}

export function ElectionsErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-elections');
  const message = error instanceof Error ? error.message : null;
  return (
    <section className="st" data-page="status" aria-labelledby="st-h" role="alert">
      <div className="st-sheet">
        <p className="st-run">{t('site.err.eyebrow', { defaultValue: 'Recount in progress' })}</p>
        <h1 id="st-h">
          <span className="st-code" aria-hidden>
            {t('site.err.code', { defaultValue: 'Error' })}
          </span>
          {t('site.err.title', { defaultValue: 'This page failed to report.' })}
        </h1>
        <p className="st-body">
          {t('site.err.body', {
            defaultValue:
              'Something broke while loading it. The count itself is unaffected; try again, or go back to the board.',
          })}
        </p>
        {import.meta.env.DEV && message ? <pre className="st-pre">{message}</pre> : null}
        <p className="st-actions">
          {reset ? (
            <button type="button" className="st-btn st-btn--solid" onClick={reset}>
              {t('error.retry', { defaultValue: 'Try again' })}
            </button>
          ) : null}
          <ElLink section={null} className="st-btn">
            {t('site.err.board', { defaultValue: 'The live board' })}
          </ElLink>
        </p>
        <span className="st-stamp" aria-hidden>
          {t('site.err.stamp', { defaultValue: 'Recount' })}
        </span>
      </div>
    </section>
  );
}
