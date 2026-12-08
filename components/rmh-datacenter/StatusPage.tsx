/**
 * RMH Datacenter's own error and not-found pages, so a failed load or a bad address keeps the reader inside the
 * microsite (its bar, its footer, its voice) instead of dropping them onto the main site's fallback. Both are drawn
 * on the neutral chrome ground with a patch panel and one cable that is not where it should be, so a dead address
 * never inherits some page's palette.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { DcLink, PanelHead } from './chrome';

/** Six ports and one empty: its cable hangs from the panel instead. `fault` draws the cable cut short. */
function Unplugged({ fault }: { fault?: boolean }) {
  const ports = [0, 1, 2, 3, 4, 5];
  const gap = 96;
  return (
    <svg className="dcb-unplugged" viewBox="0 0 600 150" aria-hidden="true" focusable="false">
      <defs>
        <pattern id="dcb-hazard" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <rect width="4" height="8" fill="#ffb347" />
          <rect x="4" width="4" height="8" fill="#101214" />
        </pattern>
      </defs>
      <rect x="4" y="4" width="592" height="64" />
      {ports.map((i) => (
        <g key={i}>
          <rect x={24 + i * gap} y="16" width="64" height="40" strokeDasharray={i === 3 ? '4 4' : undefined} />
          {i !== 3 ? <path d={`M${40 + i * gap} 30h32M${40 + i * gap} 42h32`} /> : null}
          <text x={24 + i * gap} y="86" opacity={i === 3 ? 0 : undefined}>
            {`PORT 0${i + 1}`}
          </text>
        </g>
      ))}
      <path className="cable" d={fault ? 'M312 40v42l-16 24' : 'M312 70c0 34-30 24-30 60'} />
      <rect x={fault ? 284 : 270} y={fault ? 104 : 124} width="24" height="16" className="cable-end" transform={fault ? 'rotate(-30 296 112)' : undefined} />
    </svg>
  );
}

export function DcErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    // A failed reload is reported, then the boundary resets either way.
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-datacenter:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    // A chunk deleted by a deploy: retrying would refetch the same dead URL.
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="dcb-status" role="alert">
      <Unplugged fault />
      <PanelHead id="status" />
      <h1>{t('status-fault-title', { defaultValue: 'Port fault.' })}</h1>
      <p>
        {t('status-fault-line', {
          defaultValue: 'This page failed to load. The B side is still up: try again, or go back to the overview.',
        })}
      </p>
      <div className="dcb-status-links">
        <button type="button" className="is-primary" onClick={retry}>
          {t('status-retry', { defaultValue: 'Try again' })}
        </button>
        <DcLink to="/rmh-datacenter">{t('status-home', { defaultValue: 'Go to the overview' })}</DcLink>
      </div>
    </section>
  );
}

export function DcNotFoundPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  return (
    <section className="dcb-status">
      <Unplugged />
      <PanelHead id="status" />
      <h1>{t('status-nocable-title', { defaultValue: 'No cable on this port.' })}</h1>
      <p>
        {t('status-nocable-line', {
          defaultValue: 'There is no page at this address, or it moved. Every campus and every page is one click away.',
        })}
      </p>
      <div className="dcb-status-links">
        <DcLink to="/rmh-datacenter/facilities" className="is-primary">
          {t('fac-title', { defaultValue: 'Facilities' })}
        </DcLink>
        <DcLink to="/rmh-datacenter">{t('status-home', { defaultValue: 'Go to the overview' })}</DcLink>
      </div>
    </section>
  );
}
