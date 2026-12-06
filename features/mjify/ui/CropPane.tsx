import { useEffect, useId, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Slider } from '@/components/ui/slider';
import { CROP_ZOOM_MAX, CROP_ZOOM_MIN, PREVIEW_SIDE } from '../engine/constants';
import type { CropScale, RgbImage } from '../engine/types';
import type { Engine } from './engine';

interface CropPaneProps {
  heading: string;
  engine: Engine;
  image: RgbImage | null;
  crop: CropScale;
  onCrop: (crop: CropScale) => void;
  onChangeImage: () => void;
  changeLabel: string;
  extra?: React.ReactNode;
  testId?: string;
}

/** Paint RGB bytes into a canvas of the same side. */
export function paintRgb(canvas: HTMLCanvasElement | null, rgb: Uint8Array, side: number, rgbToRgba: (b: Uint8Array) => Uint8Array) {
  const ctx = canvas?.getContext('2d');
  if (!canvas || !ctx) return;
  ctx.putImageData(new ImageData(new Uint8ClampedArray(rgbToRgba(rgb)), side, side), 0, 0);
}

export function CropPane({ heading, engine, image, crop, onCrop, onChangeImage, changeLabel, extra, testId }: CropPaneProps) {
  const { t } = useTranslation('mjify');
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const id = useId();

  useEffect(() => {
    if (!image) return;
    paintRgb(canvasRef.current, engine.image.applyCrop(image, crop, PREVIEW_SIDE), PREVIEW_SIDE, engine.image.rgbToRgba);
  }, [engine, image, crop]);

  const rows: Array<{ key: 'scale' | 'x' | 'y'; label: string; min: number; max: number }> = [
    { key: 'scale', label: t('crop.zoom', { defaultValue: 'Zoom' }), min: CROP_ZOOM_MIN, max: CROP_ZOOM_MAX },
    { key: 'x', label: t('crop.horizontal', { defaultValue: 'Horizontal' }), min: -1, max: 1 },
    { key: 'y', label: t('crop.vertical', { defaultValue: 'Vertical' }), min: -1, max: 1 },
  ];

  return (
    <div className="flex min-w-0 flex-col gap-3" data-testid={testId ? `${testId.replace('mjify-crop-', 'mjify-pane-')}` : undefined}>
      <p className="t-label text-site-text">{heading}</p>
      <div
        className="surface-field flex items-center justify-center overflow-hidden"
        style={{ width: PREVIEW_SIDE, height: PREVIEW_SIDE, maxWidth: '100%' }}
      >
        {image ? (
          <canvas
            ref={canvasRef}
            width={PREVIEW_SIDE}
            height={PREVIEW_SIDE}
            role="img"
            aria-label={heading}
            data-testid={testId}
            className="size-full"
          />
        ) : (
          <span className="px-2 text-center text-xs text-site-text-muted">
            {t('crop.none', { defaultValue: 'No image yet' })}
          </span>
        )}
      </div>
      <div>
        <Button size="sm" onClick={onChangeImage}>
          {changeLabel}
        </Button>
      </div>
      {rows.map((row) => (
        <div key={row.key} className="flex flex-col gap-1">
          <Label id={`${id}-${row.key}`}>{row.label}</Label>
          <Slider
            aria-labelledby={`${id}-${row.key}`}
            min={row.min}
            max={row.max}
            step={0.01}
            disabled={!image}
            value={[crop[row.key]]}
            onValueChange={([v]) => onCrop({ ...crop, [row.key]: v ?? crop[row.key] })}
          />
        </div>
      ))}
      {extra ? <div>{extra}</div> : null}
    </div>
  );
}
