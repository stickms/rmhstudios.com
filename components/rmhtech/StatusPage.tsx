/**
 * The 404 and the error page, composed from the page kit (kit.tsx) on the stage: a neuron at rest, with nothing to fire
 * it, over a centred launch line (the readout as its eyebrow, the title, one sentence, the blue pill). A flat trace at
 * -70 mV runs the width of the band, and one action potential, the real Hodgkin-Huxley spike from
 * `lib/adaptive-intelligence/neuro.ts`, is drawn left to right when the reader presses "Go to the front page" (the spike
 * travels, then the page navigates). Under Still the link navigates at once. The error variant keeps the flat line and
 * offers "Try again".
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset would
 * only re-throw it.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { MouseEvent } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { hhRun } from '@/lib/adaptive-intelligence/neuro';
import { motionStill } from '@/lib/appearance/prefs';
import { AiPage } from './Shell';
import { Band, Hero } from './kit';
import './status.css';

const W = 1000;
const H = 200;
/** y of a potential in mV: -80 at the bottom edge, +45 at the top. */
const Y = (mv: number) => H - 24 - ((mv + 80) / 125) * (H - 48);
const REST = -70;

/** One real action potential, from the HH neuron under 10 uA/cm2, shifted so that it rests at -70 mV. */
function spikePoints(): [number, number][] {
  const run = hhRun('rk4', 0.05, 10, 30);
  const first = run.spikes[0] ?? 8;
  const from = Math.max(0, run.t.findIndex((t) => t >= first - 1.2));
  const to = run.t.findIndex((t) => t >= first + 4.2);
  const pts: [number, number][] = [];
  const x0 = run.t[from] ?? 0;
  for (let i = from; i <= (to < 0 ? run.t.length - 1 : to); i++) {
    pts.push([(run.t[i]! - x0) * 24, Y(run.v[i]! + (REST + 65))]);
  }
  return pts;
}

/** The whole trace: flat, the spike in the middle of the width, flat again. */
function tracePath(): { d: string; flat: string } {
  const pts = spikePoints();
  const width = pts[pts.length - 1]![0];
  const start = W / 2 - width / 2;
  const y0 = Y(REST);
  const f = (n: number) => Math.round(n * 10) / 10;
  const body = pts.map(([x, y]) => `L${f(start + x)} ${f(y)}`).join('');
  return { d: `M0 ${y0}H${f(start)}${body}H${W}`, flat: `M0 ${y0}H${W}` };
}

function Trace({ firing, onDone }: { firing: boolean; onDone?: () => void }) {
  const { t } = useTranslation('c-rmhtech');
  const { d, flat } = useMemo(() => tracePath(), []);
  return (
    <svg
      className="ai-status-trace"
      viewBox={`0 0 ${W} ${H}`}
      role="img"
      aria-label={t('status.trace', { defaultValue: 'A flat trace at minus 70 millivolts: a neuron at rest.' })}
    >
      <g className="ai-status-grid" aria-hidden="true">
        <line x1="0" x2={W} y1={Y(0)} y2={Y(0)} />
        <line x1="0" x2={W} y1={Y(-30)} y2={Y(-30)} />
        <text x="4" y={Y(0) - 6}>
          0 mV
        </text>
        <text x="4" y={Y(REST) - 8}>
          −70 mV
        </text>
      </g>
      <path className="ai-status-flat" d={flat} />
      <path
        className={firing ? 'ai-status-fire is-firing' : 'ai-status-fire'}
        d={d}
        onAnimationEnd={onDone}
      />
    </svg>
  );
}

export function AiNotFoundPage() {
  const { t } = useTranslation('c-rmhtech');
  const router = useRouter();
  const [firing, setFiring] = useState(false);
  const go = useCallback(() => void router.navigate({ to: '/adaptive-intelligence' }), [router]);
  const onClick = (e: MouseEvent<HTMLAnchorElement>) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches || motionStill()) return;
    e.preventDefault();
    setFiring(true);
  };
  return (
    <AiPage id="status" ground="screen">
      <Band ground="screen" width="wide" className="ai-status-band" labelledBy="ai-h1">
        <section className="ai-status">
          <Trace firing={firing} onDone={firing ? go : undefined} />
          <Hero
            eyebrow={<span className="ai-status-read">{t('status.read', { defaultValue: 'V = −70 mV. No spike.' })}</span>}
            title={t('status.not-found.title-2', { defaultValue: 'No such page.' })}
            lede={t('status.not-found.line', {
              defaultValue: 'Nothing lives at this address. The page may have moved, or the link may be mistyped.',
            })}
            actions={
              <Link to="/adaptive-intelligence" className="ai-btn" onClick={onClick}>
                {t('status.home', { defaultValue: 'Go to the front page' })}
              </Link>
            }
          />
        </section>
      </Band>
    </AiPage>
  );
}

export function AiErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmhtech');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'adaptive-intelligence:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <AiPage id="status" ground="screen">
      <Band ground="screen" width="wide" className="ai-status-band" labelledBy="ai-h1">
        <section className="ai-status" role="alert">
          <Trace firing={false} />
          <Hero
            eyebrow={
              <span className="ai-status-read">{t('status.read-error', { defaultValue: 'V = −70 mV. Nothing arrived.' })}</span>
            }
            title={t('status.error.title-2', { defaultValue: 'The run stopped.' })}
            lede={t('status.error.line', {
              defaultValue: 'This page failed to load. Try again, or go back to the front page.',
            })}
            actions={
              <>
                {/* ui-handrolled-ok: the status page is the keynote scheme's blue pill; the kit's Button follows the site theme */}
                <button type="button" className="ai-btn" onClick={retry}>
                  {t('status.error.retry', { defaultValue: 'Try again' })}
                </button>
                <Link to="/adaptive-intelligence" className="ai-btn ai-btn--ghost">
                  {t('status.home', { defaultValue: 'Go to the front page' })}
                </Link>
              </>
            }
          />
        </section>
      </Band>
    </AiPage>
  );
}
