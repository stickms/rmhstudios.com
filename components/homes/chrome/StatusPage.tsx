/**
 * RMHHomes: the not-found and error pages, on survey paper. The 404 is a house that is not there:
 * the mark's roof on its lot line with the right wall missing, drawn in ink on a lot outlined in survey red. (A listing that is
 * gone, rented or removed is the listing page's own state, not this one.)
 */
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Mark } from './Mark';

export function HomesNotFoundPage() {
  const { t } = useTranslation('c-homes');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  return (
    <section className="hm-status" aria-labelledby="hm-status-h">
      <span className="hm-status-lot" aria-hidden="true">
        <Mark open className="hm-status-mark" />
      </span>
      <p className="hm-status-addr">
        <span aria-hidden="true">404</span> Lot Line Road
      </p>
      <h1 id="hm-status-h" className="hm-status-h">
        {t('nf-title', { defaultValue: 'No house at this address.' })}
      </h1>
      <p className="hm-status-p">
        {t('nf-body', { defaultValue: 'Nothing is filed under {{path}}. The lot is empty or the number is wrong.', path: pathname })}
      </p>
      <p className="hm-status-links">
        <Link to="/homes" className="hm-btn">
          {t('nf-browse', { defaultValue: 'Browse homes' })}
        </Link>
        <Link to="/homes/submit" className="hm-textlink">
          {t('nf-post', { defaultValue: 'Post a listing' })}
        </Link>
        <Link to="/" className="hm-textlink">
          {t('nf-home', { defaultValue: 'RMH Studios' })}
        </Link>
      </p>
    </section>
  );
}

export function HomesErrorPage({ error, reset }: { error: unknown; reset: () => void }) {
  const { t } = useTranslation('c-homes');
  void error;
  return (
    <section className="hm-status" aria-labelledby="hm-status-h">
      <span className="hm-status-lot" aria-hidden="true">
        <Mark open className="hm-status-mark" />
      </span>
      <p className="hm-status-addr">
        <span aria-hidden="true">500</span> Lot Line Road
      </p>
      <h1 id="hm-status-h" className="hm-status-h">
        {t('err-title', { defaultValue: 'The survey did not come back.' })}
      </h1>
      <p className="hm-status-p">{t('err-body', { defaultValue: 'Something broke while this page loaded. Nothing you saved is lost.' })}</p>
      <p className="hm-status-links">
        <button type="button" className="hm-btn" onClick={reset}>
          {t('err-retry', { defaultValue: 'Try again' })}
        </button>
        <Link to="/homes" className="hm-textlink">
          {t('nf-browse', { defaultValue: 'Browse homes' })}
        </Link>
      </p>
    </section>
  );
}
