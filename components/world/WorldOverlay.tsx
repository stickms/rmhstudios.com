import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { Box, ChevronDown } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { collectPage } from './collect';
import type { World, WorldLabels } from './engine';
import './world.css';

interface Props {
  onClose: () => void;
}

/**
 * The world, over the page (docs/world.md): the page read into blocks (`collect.ts`) and laid out by `engine.ts` as a
 * road you travel along by scrolling. This layer is a modal: the page behind is inert, Escape or Back closes it, and
 * focus returns to where it was.
 */
export default function WorldOverlay({ onClose }: Props) {
  const { t } = useTranslation('feed');
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const worldRef = useRef<World | null>(null);
  const backRef = useRef<HTMLButtonElement>(null);
  const [failed, setFailed] = useState(false);
  const [moved, setMoved] = useState(false);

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
    let startedAt = -1;
    const page = collectPage();
    const labels: WorldLabels = {
      pageWidth: t('world-page-width', { defaultValue: 'page   W = {{width}} px', width: '{{width}}' }),
      pageLength: t('world-page-length', { defaultValue: 'road   L = {{length}} px', length: '{{length}}' }),
      wordsAxis: t('world-words-axis', { defaultValue: 'words per post' }),
    };
    if (!page || !canvasRef.current || !rootRef.current) {
      setFailed(true);
    } else {
      import('./engine')
        .then(({ createWorld }) => {
          if (cancelled || !canvasRef.current || !rootRef.current) return;
          worldRef.current = createWorld(canvasRef.current, rootRef.current, page, labels, ({ progress }) => {
            if (startedAt < 0) startedAt = progress;
            if (Math.abs(progress - startedAt) > 0.01) setMoved(true);
          });
          backRef.current?.focus();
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
    // The world is built once per opening; a language change while it is open keeps the labels it was built with.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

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
        <div className="world__panel">
          <p className="world__big">{t('world-unavailable', { defaultValue: 'The 3D world could not open here.' })}</p>
          <Button variant="primary" onClick={onClose}>
            {t('world-close', { defaultValue: 'close' })}
          </Button>
        </div>
      ) : (
        <p className="world__hint" data-hidden={moved || undefined}>
          <span>{t('world-scroll-hint', { defaultValue: 'Scroll to move along the page' })}</span>
          <ChevronDown aria-hidden />
        </p>
      )}

      <Button ref={backRef} variant="ghost" className="world__back" onClick={onClose}>
        <Box aria-hidden />
        {t('world-back', { defaultValue: 'Back' })}
      </Button>
    </div>,
    document.body,
  );
}
