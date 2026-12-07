/**
 * The academy's own error and not-found pages, so a failed load or a bad
 * address keeps the reader inside RMH Research (its bar, its footer, its
 * voice) instead of dropping them onto the main site's fallback.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error
 * stays on the match, so a bare reset would only re-throw it.
 */
import { useCallback, useEffect, useId, useRef } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';


/** A wax seal cracked in two: the halves rest 14px apart (in CSS), so the still path is the page already broken. */
function CrackedSeal({ className = '' }: { className?: string }) {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const clip = `crack-${uid}`;
  const left = 'M-10 -10 L52 -10 L52 6 L66 22 L54 36 L68 52 L58 66 L64 78 L64 100 L-10 100 Z';
  const right = 'M130 -10 L52 -10 L52 6 L66 22 L54 36 L68 52 L58 66 L64 78 L64 100 L130 100 Z';
  return (
    <svg className={`status-seal ${className}`.trim()} viewBox="0 0 120 84" aria-hidden="true">
      <defs>
        <clipPath id={`${clip}-a`}>
          <path d={left} />
        </clipPath>
        <clipPath id={`${clip}-b`}>
          <path d={right} />
        </clipPath>
      </defs>
      {[
        { id: 'a', clip: `${clip}-a` },
        { id: 'b', clip: `${clip}-b` },
      ].map((half) => (
        <g key={half.id} className={`status-seal-half status-seal-half--${half.id}`} clipPath={`url(#${half.clip})`}>
          <circle cx="60" cy="42" r="34" fill="#8a1c1c" />
          <circle cx="60" cy="42" r="29" fill="none" stroke="#4b0b0b" strokeWidth="1.4" />
          <circle cx="60" cy="42" r="33" fill="none" stroke="#b8392d" strokeWidth="0.8" />
          <text x="60" y="52" textAnchor="middle" fontFamily="Playfair Display, serif" fontStyle="italic" fontWeight="700" fontSize="30" fill="#b8392d">
            R
          </text>
        </g>
      ))}
    </svg>
  );
}

export function ResearchErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-research');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-research:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="status" role="alert">
      <div className="wrap">
        <div className="status-letter">
          <CrackedSeal />
          <p className="kicker">{t('status.error.kicker', { defaultValue: 'Erratum' })}</p>
          <h1 className="h1">{t('status.error.title', { defaultValue: 'This leaf failed to print.' })}</h1>
          <p className="lede">
            {t('status.error.line', { defaultValue: 'The page could not be loaded. Try again, or return to the frontispiece.' })}
          </p>
          <div className="actions">
            <button type="button" className="btn" onClick={retry}>
              {t('status.error.retry', { defaultValue: 'Try again' })}
            </button>
            <Link className="btn-quiet" to="/rmh-research">
              {t('status.home', { defaultValue: 'Return to the frontispiece' })}
            </Link>
          </div>
        </div>
      </div>
    </section>
  );
}

export function ResearchNotFoundPage() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <section className="status">
      <div className="wrap">
        <div className="status-letter">
          <CrackedSeal />
          <p className="kicker">{t('status.not-found.kicker', { defaultValue: 'Folio missing' })}</p>
          <h1 className="h1">{t('status.not-found.title', { defaultValue: 'No such leaf in the archive.' })}</h1>
          <p className="lede">
            {t('status.not-found.line', {
              defaultValue: 'This address names no paper, author, field or page of the academy. The archive search finds what it holds.',
            })}
          </p>
          <form className="status-form" role="search" action="/rmh-research/archive" method="get">
            <label className="vh" htmlFor="status-q">
              {t('status.search-label', { defaultValue: 'Search the archive' })}
            </label>
            <input id="status-q" className="field field--lg" type="search" name="q" maxLength={200} autoComplete="off" placeholder={t('status.search-placeholder', { defaultValue: 'Title, author or keyword' })} />
            <button className="btn btn--lg" type="submit">
              {t('status.search', { defaultValue: 'Search the archive' })}
            </button>
          </form>
          <div className="actions">
            <Link className="btn-quiet" to="/rmh-research">
              {t('status.home', { defaultValue: 'Return to the frontispiece' })}
            </Link>
          </div>
        </div>
      </div>
    </section>
  );
}
