import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { Box } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { collectPage } from './collect';
import type { World, WorldHud, WorldLabels } from './engine';
import './world.css';

interface Props {
  onClose: () => void;
}

/**
 * The world, over the page (docs/world.md): the page read into blocks (`collect.ts`), drawn in 3D by `engine.ts`, and
 * the game played on it. This layer is a modal: the page behind is inert, Escape or Back closes it, and focus returns
 * to where it was. The canvas takes the keys and the wheel only while a run is on.
 */
export default function WorldOverlay({ onClose }: Props) {
  const { t, i18n } = useTranslation('feed');
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const worldRef = useRef<World | null>(null);
  const [hud, setHud] = useState<WorldHud | null>(null);
  const [failed, setFailed] = useState(false);
  const startRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    const frame = document.querySelector('.site-shell__frame');
    frame?.setAttribute('inert', '');
    document.documentElement.setAttribute('data-world', 'open');
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKey);

    let cancelled = false;
    const page = collectPage();
    const labels: WorldLabels = {
      pageWidth: t('world-page-width', { defaultValue: 'page   W = {{width}} px', width: '{{width}}' }),
      hole: t('world-hole', { defaultValue: 'hole   r = {{radius}} px', radius: '{{radius}}' }),
      boost: t('world-boost', { defaultValue: 'boost   jump' }),
      boostLine: t('world-boost-line', { defaultValue: 'v → {{speed}} px/s   z ↑ {{height}} px', speed: '{{speed}}', height: '{{height}}' }),
      finale: t('world-finale', { defaultValue: 'finale   jump' }),
      finaleLine: t('world-finale-line', { defaultValue: 'z ↑ {{height}} px', height: '{{height}}' }),
      push: t('world-push', { defaultValue: 'push   {{dir}}', dir: '{{dir}}' }),
      pushLine: t('world-push-line', { defaultValue: 'a = {{accel}} px/s²', accel: '{{accel}}' }),
      finish: t('world-finish', { defaultValue: 'finish' }),
      minSpeed: t('world-min-speed', { defaultValue: 'v ≥ {{speed}} px/s', speed: '{{speed}}' }),
    };
    if (!page || !canvasRef.current || !rootRef.current) {
      setFailed(true);
    } else {
      import('./engine')
        .then(({ createWorld }) => {
          if (cancelled || !canvasRef.current || !rootRef.current) return;
          worldRef.current = createWorld(canvasRef.current, rootRef.current, page, labels, setHud);
          startRef.current?.focus();
        })
        .catch(() => !cancelled && setFailed(true));
    }
    return () => {
      cancelled = true;
      worldRef.current?.dispose();
      worldRef.current = null;
      window.removeEventListener('keydown', onKey);
      frame?.removeAttribute('inert');
      document.documentElement.removeAttribute('data-world');
      before?.focus?.();
    };
    // The world is built once per opening; a language change mid-run keeps the labels it was built with.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const n = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 0 });
  const clock = (s: number) => `${Math.floor(s / 60)}:${(s % 60).toFixed(1).padStart(4, '0')}`;
  const phase = hud?.phase ?? 'intro';

  return createPortal(
    <div
      ref={rootRef}
      className="world"
      role="dialog"
      aria-modal="true"
      aria-label={t('world-label', { defaultValue: 'RMH in three dimensions' })}
      style={{ '--world-top': `${window.scrollY}px` } as CSSProperties}
    >
      <canvas ref={canvasRef} className="world__canvas" aria-hidden="true" />

      {failed ? (
        <div className="world__panel world__panel--center">
          <p className="world__big">{t('world-unavailable', { defaultValue: 'The 3D world could not open here.' })}</p>
          <Button variant="primary" onClick={onClose}>
            {t('world-close', { defaultValue: 'close' })}
          </Button>
        </div>
      ) : null}

      {!failed && phase === 'intro' ? (
        <div className="world__panel world__panel--center">
          <p className="world__big">{t('world-intro', { defaultValue: 'This page, in three dimensions.' })}</p>
          <p className="world__meta">
            {t('world-intro-line', { defaultValue: 'Roll up the page to its top. Words and nodes are points; holes end the run.' })}
          </p>
          <Button ref={startRef} variant="primary" onClick={() => worldRef.current?.start()}>
            {t('world-start', { defaultValue: 'start' })}
          </Button>
        </div>
      ) : null}

      {hud && (phase === 'playing' || phase === 'flying-in') ? (
        <dl className="world__hud" aria-live="off">
          <div>
            <dt>{t('world-speed', { defaultValue: 'speed' })}</dt>
            <dd>{t('world-speed-value', { defaultValue: '{{speed}} px/s', speed: n.format(hud.speed) })}</dd>
          </div>
          <div>
            <dt>{t('world-to-finish', { defaultValue: 'to the finish' })}</dt>
            <dd>{t('world-to-finish-value', { defaultValue: '↑ {{distance}} px', distance: n.format(hud.toFinish) })}</dd>
          </div>
          <div>
            <dt>{t('world-time', { defaultValue: 'time' })}</dt>
            <dd>{clock(hud.time)}</dd>
          </div>
          <div>
            <dt>{t('world-points', { defaultValue: 'points' })}</dt>
            <dd>{n.format(hud.points)}</dd>
          </div>
        </dl>
      ) : null}

      {phase === 'playing' || phase === 'flying-in' || phase === 'intro' ? (
        <dl className="world__keys">
          <div>
            <dt>{t('world-steer-keys', { defaultValue: '← →   A D' })}</dt>
            <dd>{t('world-steer', { defaultValue: 'steer' })}</dd>
          </div>
          <div>
            <dt>{t('world-faster-keys', { defaultValue: '↑   W   scroll up' })}</dt>
            <dd>{t('world-faster', { defaultValue: 'faster' })}</dd>
          </div>
          <div>
            <dt>{t('world-brake-keys', { defaultValue: '↓   S   scroll down' })}</dt>
            <dd>{t('world-brake', { defaultValue: 'brake' })}</dd>
          </div>
          <div>
            <dt>{t('world-hop-key', { defaultValue: 'space' })}</dt>
            <dd>{t('world-hop', { defaultValue: 'hop' })}</dd>
          </div>
        </dl>
      ) : null}

      {hud && (phase === 'fell' || phase === 'finished') ? (
        <div className="world__panel world__panel--center" role="status">
          <p className="world__big">
            {phase === 'fell'
              ? t('world-fell', { defaultValue: 'Fell in a hole' })
              : t('world-finished', { defaultValue: 'Finished' })}
          </p>
          {phase === 'finished' ? (
            <dl className="world__result">
              <div>
                <dt>{t('world-time', { defaultValue: 'time' })}</dt>
                <dd>{clock(hud.time)}</dd>
              </div>
              <div>
                <dt>{t('world-breakdown', { defaultValue: 'breakdown' })}</dt>
                <dd>
                  {t('world-sum', {
                    defaultValue: '{{nodes}} nodes + {{words}} words + {{jumps}} for jumps',
                    nodes: n.format(hud.nodes),
                    words: n.format(hud.words),
                    jumps: n.format(hud.jumps),
                  })}
                </dd>
              </div>
              <div>
                <dt>{t('world-points', { defaultValue: 'points' })}</dt>
                <dd>{t('world-points-of', { defaultValue: '{{points}} of {{max}}', points: n.format(hud.points), max: n.format(hud.max) })}</dd>
              </div>
              <div>
                <dt>{t('world-grade', { defaultValue: 'grade' })}</dt>
                <dd className="world__grade">{hud.grade}</dd>
              </div>
            </dl>
          ) : (
            <p className="world__meta">{t('world-game-over', { defaultValue: 'fall in: game over' })}</p>
          )}
          <div className="world__actions">
            <Button variant="primary" onClick={() => worldRef.current?.again()}>
              {t('world-again', { defaultValue: 'again' })}
            </Button>
            <Button variant="default" onClick={onClose}>
              {t('world-close', { defaultValue: 'close' })}
            </Button>
          </div>
        </div>
      ) : null}

      <Button variant="ghost" className="world__back" onClick={onClose}>
        <Box aria-hidden />
        {t('world-back', { defaultValue: 'Back' })}
      </Button>
    </div>,
    document.body,
  );
}
