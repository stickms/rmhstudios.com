/**
 * The Mews' own error and not-found pages, so a failed load or a bad address
 * keeps the reader inside the microsite. "Try again" reloads the route before
 * resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { Cta } from './shared';

/** A coach door drawn in the chrome colours: shut with a keyhole, or ajar (the error page). */
function DoorMark({ ajar = false }: { ajar?: boolean }) {
  return (
    <svg
      className="rmhc-status-door"
      viewBox="0 0 120 160"
      aria-hidden="true"
      focusable="false"
      fill="none"
      stroke="#d4af5a"
      strokeWidth="1.5"
    >
      <path d="M12 156V52a48 48 0 0 1 96 0v104z" />
      <path d="M20 156V54a40 40 0 0 1 80 0v102" strokeOpacity="0.5" />
      {ajar ? (
        <>
          <path d="M60 14v142" />
          <path d="M60 22 100 36v104L60 150z" fill="#1d1416" />
          <path d="M70 66 90 72v22l-20 6z" strokeOpacity="0.6" />
          <path d="M70 112 90 108v20l-20 6z" strokeOpacity="0.6" />
        </>
      ) : (
        <>
          <path d="M60 14v142" />
          <rect x="28" y="44" width="26" height="40" rx="2" strokeOpacity="0.6" />
          <rect x="66" y="44" width="26" height="40" rx="2" strokeOpacity="0.6" />
          <rect x="28" y="96" width="26" height="42" rx="2" strokeOpacity="0.6" />
          <rect x="66" y="96" width="26" height="42" rx="2" strokeOpacity="0.6" />
          <circle cx="60" cy="90" r="4.5" fill="#d4af5a" stroke="none" />
          <path d="M58 93h4l1.5 9h-7z" fill="#d4af5a" stroke="none" />
        </>
      )}
      <path d="M4 156h112" />
    </svg>
  );
}

export function CarsErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-cars');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-cars:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="rmhc-status" role="alert">
      <div className="rmhc-wrap">
        <div className="rmhc-frame rmhc-status-panel">
          <DoorMark ajar />
          <h1 className="rmhc-title">
            {t('status-error-door', { defaultValue: 'The door is ajar, and something is wrong.' })}
          </h1>
          <p className="rmhc-lede">
            {t('status-error-line', { defaultValue: 'This page failed to load. Try again, or return to the Mews.' })}
          </p>
          <div className="rmhc-hero-actions">
            <button type="button" className="rmhc-cta rmhc-cta-gilt" onClick={retry}>
              {t('status-retry', { defaultValue: 'Try again' })}
            </button>
            <Cta to="/rmh-cars" variant="line">
              {t('status-home-yard', { defaultValue: 'Back to the yard' })}
            </Cta>
          </div>
        </div>
      </div>
    </section>
  );
}

export function CarsNotFoundPage() {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <section className="rmhc-status">
      <div className="rmhc-wrap">
        <div className="rmhc-frame rmhc-status-panel">
          <DoorMark />
          <h1 className="rmhc-title">{t('status-missing-door', { defaultValue: 'The door is closed.' })}</h1>
          <p className="rmhc-lede">
            {t('status-missing-line-door', {
              defaultValue:
                'The page you asked for is not in the Mews. The yard and the showroom are both a door away.',
            })}
          </p>
          <div className="rmhc-hero-actions">
            <Cta to="/rmh-cars">{t('status-home-yard', { defaultValue: 'Back to the yard' })}</Cta>
            <Cta to="/rmh-cars/models" variant="line">
              {t('status-showroom', { defaultValue: 'Open the showroom' })}
            </Cta>
          </div>
        </div>
      </div>
    </section>
  );
}

/**
 * Ride and Drive signed out: the same shut coach door as the not-found page, with the one way in. The wording is the
 * app's own (its keys stay in its namespace); the link carries the reader back to the app after signing in.
 */
export function CarsSignIn({
  title,
  description,
  actionLabel,
  callbackURL,
  className,
}: {
  title: string;
  description: string;
  actionLabel?: string;
  callbackURL: string;
  className?: string;
}) {
  const { t } = useTranslation('common');
  return (
    <section className={`rmhc-status${className ? ` ${className}` : ''}`}>
      <div className="rmhc-wrap">
        <div className="rmhc-frame rmhc-status-panel">
          <DoorMark />
          <h1 className="rmhc-title">{title}</h1>
          <p className="rmhc-lede">{description}</p>
          <div className="rmhc-hero-actions">
            <Link to="/login" search={{ callbackURL }} className="rmhc-cta rmhc-cta-gilt">
              {actionLabel ?? t('sign-in', { defaultValue: 'Sign in' })}
            </Link>
          </div>
        </div>
      </div>
    </section>
  );
}
