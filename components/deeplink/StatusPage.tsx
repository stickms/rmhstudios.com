/**
 * RMH Deeplink's own error and not-found pages, so a failed load or a bad address keeps the reader inside the site.
 * A plot with a missing observation: forty points with their error bars, and one that is not there. On an error the
 * same plot has one whisker cut. "Try again" reloads the route before resetting the boundary: a loader error stays on
 * the match, so a bare reset would only re-throw it.
 */
import { useCallback, useEffect, useMemo, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { mulberry32 } from '@/lib/core/rng';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { NAV_SECTIONS } from '@/lib/deeplink/nav';
import { useNavLabels } from './nav-labels';
import { DlLink } from './shared';

const W = 640;
const H = 420;
const PAD = { l: 16, r: 16, t: 20, b: 16 };

interface Point {
  x: number;
  y: number;
  e: number;
}

/** Forty observations on a gently rising line, each with its error bar. Deterministic: the same plot every visit. */
function observations(): Point[] {
  const rand = mulberry32(404);
  const pts: Point[] = [];
  for (let i = 0; i < 40; i++) {
    const u = (i + 0.5) / 40;
    const x = PAD.l + u * (W - PAD.l - PAD.r);
    const trend = 0.18 + 0.58 * u;
    const y = H - PAD.b - (trend + (rand() - 0.5) * 0.22) * (H - PAD.t - PAD.b);
    pts.push({ x, y, e: 8 + rand() * 22 });
  }
  return pts;
}

const MISSING = 23;

function Scatter({ cut, label }: { cut?: boolean; label: string }) {
  const { t } = useTranslation('c-deeplink');
  const pts = useMemo(() => observations(), []);
  return (
    <figure className="dl-scatter-fig">
      <svg className="dl-scatter" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={label}>
        <line className="dl-axis" x1={PAD.l} y1={H - PAD.b} x2={W - PAD.r} y2={H - PAD.b} />
        <line className="dl-axis" x1={PAD.l} y1={PAD.t} x2={PAD.l} y2={H - PAD.b} />
        {pts.map((p, i) => {
          if (i === MISSING) {
            return (
              <g key={i}>
                <circle className="dl-missing" cx={p.x} cy={p.y} r={9} />
              </g>
            );
          }
          const len = p.e * 2;
          return (
            <g key={i}>
              <path
                className="dl-whisker"
                style={{ ['--len' as string]: len + 8 }}
                d={`M${p.x} ${p.y - p.e}V${p.y + p.e}M${p.x - 3.5} ${p.y - p.e}h7M${p.x - 3.5} ${p.y + p.e}h7`}
              />
              <circle className="dl-dot" cx={p.x} cy={p.y} r={3} />
            </g>
          );
        })}
        {cut ? (
          <path
            className="dl-whisker dl-whisker-cut"
            d={`M${pts[MISSING]!.x} ${pts[MISSING]!.y - 22}V${pts[MISSING]!.y - 12}`}
          />
        ) : null}
      </svg>
      {/* The labels are HTML beside the plot, not SVG text, so they stay 14px however far the plot scales down. */}
      <figcaption className="dl-scatter-cap" aria-hidden="true">
        <span>{t('status.axis-y', { defaultValue: 'page' })} &uarr;</span>
        <span>{t('status.axis-x', { defaultValue: 'address' })} &rarr;</span>
        <span className="dl-scatter-note">
          {cut
            ? t('status.note-error', { defaultValue: 'whisker cut' })
            : t('status.note-missing', { defaultValue: 'n = 0' })}
        </span>
      </figcaption>
    </figure>
  );
}

export function DeeplinkErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-deeplink');
  const router = useRouter();
  const retryBtn = useRef<HTMLButtonElement>(null);
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'deeplink:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    retryBtn.current?.focus();
  }, []);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="dl-status" role="alert">
      <div className="dl-status-copy">
        <h1 className="dl-status-title">
          {t('status.error.title-plot', { defaultValue: 'The page failed to load.' })}
        </h1>
        <p className="dl-status-line">
          {t('status.error.line-plot', {
            defaultValue:
              'One whisker is cut: something went wrong on our side. Try again, or go back to the front page.',
          })}
        </p>
        <button ref={retryBtn} type="button" className="dl-btn dl-btn-gilt dl-status-retry" onClick={retry}>
          {t('status.error.retry', { defaultValue: 'Try again' })}
        </button>
        <div className="dl-status-links">
          <DlLink to="/deeplink" className="dl-btn">
            {t('status.home', { defaultValue: 'Front page' })}
          </DlLink>
        </div>
      </div>
      <Scatter
        cut
        label={t('status.error.plot-alt', {
          defaultValue: 'A scatter plot of forty observations with error bars; one error bar is cut short.',
        })}
      />
    </section>
  );
}

export function DeeplinkNotFoundPage() {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  return (
    <section className="dl-status">
      <div className="dl-status-copy">
        <h1 className="dl-status-title">
          {t('status.not-found.title-plot', { defaultValue: 'No data at this address.' })}
        </h1>
        <p className="dl-status-line">
          {t('status.not-found.line-links', {
            defaultValue:
              'The point is missing from the plot. The page may have moved when the site was rebuilt. These links reach every section.',
          })}
        </p>
        <nav className="dl-status-links" aria-label={t('footer.nav-label', { defaultValue: 'All pages' })}>
          <DlLink to="/deeplink" className="dl-btn dl-btn-gilt">
            {t('status.home', { defaultValue: 'Front page' })}
          </DlLink>
          {NAV_SECTIONS.map((s) => (
            <DlLink key={s.id} to={s.to ?? s.items[0]!} className="dl-btn">
              {s.to ? labels.section(s.id) : labels.page(s.items[0]!)}
            </DlLink>
          ))}
        </nav>
      </div>
      <Scatter
        label={t('status.not-found.plot-alt', {
          defaultValue:
            'A scatter plot of forty observations with error bars; one observation is absent, drawn as a dashed circle.',
        })}
      />
    </section>
  );
}
