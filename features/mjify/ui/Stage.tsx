import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { EmptyState } from '@/components/ui/empty-state';
import { STAGE_MAX_CSS } from '../engine/constants';
import type { Mjify } from './useMjify';

interface StageProps {
  mj: Mjify;
  onDropFile: (file: File) => void;
}

export function Stage({ mj, onDropFile }: StageProps) {
  const { t } = useTranslation('mjify');
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const { resize } = mj;
  const unsupported = mj.state === 'unsupported';
  const drawing = mj.state === 'drawing';

  // The stage's pixel size follows its box: a functional measurement, not decoration.
  useEffect(() => {
    const wrap = wrapRef.current;
    if (!wrap || unsupported) return;
    // ui-observer-ok: sizes the WebGL backing store to the laid-out stage
    const observer = new ResizeObserver(() => resize(wrap.clientWidth));
    observer.observe(wrap);
    resize(wrap.clientWidth);
    return () => observer.disconnect();
  }, [resize, unsupported]);

  if (unsupported) {
    return mj.unsupportedReason === 'webgl' ? (
      <EmptyState
        title={t('unsupported.title', { defaultValue: 'MJify needs WebGL2' })}
        description={t('unsupported.description', { defaultValue: 'This browser or device cannot draw the animation.' })}
      />
    ) : (
      <EmptyState
        title={t('failed.title', { defaultValue: 'MJify could not start' })}
        description={t('failed.description', { defaultValue: 'Reload the page to try again.' })}
      />
    );
  }

  const name = mj.current?.name ?? '';
  const label = drawing
    ? t('stage.drawing', { defaultValue: 'Drawing canvas' })
    : mj.reverse
      ? t('stage.back', { defaultValue: '{{name}}, turning back', name })
      : t('stage.forward', { defaultValue: '{{name}}, turning into Marlon Jack', name });

  return (
    <div
      ref={wrapRef}
      data-testid="mjify-stage"
      className="surface-field aspect-square w-full overflow-hidden"
      style={{ maxWidth: STAGE_MAX_CSS }}
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => {
        e.preventDefault();
        const file = e.dataTransfer.files[0];
        if (file) onDropFile(file);
      }}
    >
      <canvas
        ref={mj.canvasRef}
        role="img"
        aria-label={label}
        className={drawing ? 'block size-full touch-none cursor-crosshair' : 'block size-full'}
        onPointerDown={mj.pointerDown}
        onPointerMove={mj.pointerMove}
        onPointerUp={mj.pointerUp}
        onPointerCancel={mj.pointerUp}
      />
    </div>
  );
}
