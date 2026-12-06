import { useEffect, useId, useRef, useState } from 'react';
import { ArrowRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Notice } from '@/components/ui/rules';
import { Select } from '@/components/ui/select';
import { Slider } from '@/components/ui/slider';
import { NAME_INPUT_MAX, OVERLAP_SIDE, PROXIMITY_MAX, PROXIMITY_MIN, SIDE_MAX, SIDE_MIN } from '../engine/constants';
import type { Algorithm, GenerationSettings, RgbImage } from '../engine/types';
import { CropPane, paintRgb } from './CropPane';
import type { Engine } from './engine';
import type { Draft } from './useMjify';

interface NewImageDialogProps {
  open: boolean;
  engine: Engine;
  draft: Draft;
  error: string | null;
  onChange: (update: (draft: Draft) => Draft) => void;
  onPickFile: (target: 'source' | 'target') => void;
  onStart: () => void;
  onClose: () => void;
  /** Called once the dialog has finished closing; return true when the page has put focus somewhere itself. */
  onCloseFocus: () => boolean;
}

export function NewImageDialog({ open, engine, draft, error, onChange, onPickFile, onStart, onClose, onCloseFocus }: NewImageDialogProps) {
  const { t } = useTranslation('mjify');
  const id = useId();
  const [advanced, setAdvanced] = useState(false);
  const [defaultTarget, setDefaultTarget] = useState<RgbImage | null>(null);
  const overlapRef = useRef<HTMLCanvasElement | null>(null);
  const { settings, sourceImage } = draft;
  const targetImage = settings.customTarget ?? defaultTarget;

  useEffect(() => {
    let alive = true;
    void engine.target.targetPreviewImage({ customTarget: null }).then((image) => {
      if (alive) setDefaultTarget(image);
    });
    return () => {
      alive = false;
    };
  }, [engine]);

  useEffect(() => {
    if (!sourceImage || !targetImage) return;
    const a = engine.image.applyCrop(sourceImage, settings.sourceCrop, OVERLAP_SIDE);
    const b = engine.image.applyCrop(targetImage, settings.targetCrop, OVERLAP_SIDE);
    paintRgb(overlapRef.current, engine.image.overlapPreview(a, b, OVERLAP_SIDE), OVERLAP_SIDE, engine.image.rgbToRgba);
  }, [engine, sourceImage, targetImage, settings.sourceCrop, settings.targetCrop]);

  const patch = (next: Partial<GenerationSettings> & { nameTouched?: boolean }) => {
    const { nameTouched, ...settingsPatch } = next;
    onChange((d) => ({
      ...d,
      ...(nameTouched === undefined ? {} : { nameTouched }),
      settings: { ...d.settings, ...settingsPatch },
    }));
  };

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent mobileFullscreen className="max-w-3xl sm:max-w-3xl" onCloseAutoFocus={(event) => {
          if (onCloseFocus()) event.preventDefault();
        }}>
        <DialogHeader>
          <DialogTitle>{t('dialog.title', { defaultValue: 'MJify an image' })}</DialogTitle>
          <DialogDescription>
            {t('dialog.description', { defaultValue: 'Pick an image and set how it should line up with Marlon Jack.' })}
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-name`}>{t('dialog.name', { defaultValue: 'Name' })}</Label>
          <Input
            id={`${id}-name`}
            value={settings.name}
            maxLength={NAME_INPUT_MAX}
            onChange={(e) => patch({ name: e.target.value, nameTouched: true })}
          />
        </div>

        <div className="grid grid-cols-2 gap-4 md:grid-cols-[1fr_auto_1fr] md:items-start">
          <CropPane
            heading={t('dialog.source', { defaultValue: 'Your image' })}
            engine={engine}
            image={sourceImage}
            crop={settings.sourceCrop}
            onCrop={(sourceCrop) => patch({ sourceCrop })}
            onChangeImage={() => onPickFile('source')}
            changeLabel={t('dialog.change', { defaultValue: 'Change image' })}
            testId="mjify-crop-source"
          />
          <div className="hidden flex-col items-center gap-3 self-center md:flex">
            <canvas
              ref={overlapRef}
              width={OVERLAP_SIDE}
              height={OVERLAP_SIDE}
              role="img"
              aria-label={t('dialog.overlap', { defaultValue: 'Overlap of the two images' })}
              className="surface-field size-24"
            />
            <ArrowRight className="size-4 text-site-text-muted rtl:rotate-180" aria-hidden />
          </div>
          <CropPane
            heading={t('dialog.target', { defaultValue: 'Target' })}
            engine={engine}
            image={targetImage}
            crop={settings.targetCrop}
            onCrop={(targetCrop) => patch({ targetCrop })}
            onChangeImage={() => onPickFile('target')}
            changeLabel={t('dialog.change', { defaultValue: 'Change image' })}
            testId="mjify-crop-target"
            extra={
              settings.customTarget !== null ? (
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => patch({ customTarget: null, targetCrop: { x: 0, y: 0, scale: 1 } })}
                  data-testid="mjify-target-default"
                >
                  {t('dialog.defaultTarget', { defaultValue: 'Use Marlon Jack' })}
                </Button>
              ) : null
            }
          />
        </div>

        {error ? <Notice tone="danger">{error}</Notice> : null}

        <div className="flex flex-col gap-3">
          <div>
            <Button variant="ghost" size="sm" aria-expanded={advanced} aria-controls={`${id}-advanced`} onClick={() => setAdvanced((v) => !v)}>
              {t('dialog.advanced', { defaultValue: 'Advanced' })}
            </Button>
          </div>
          {advanced ? (
            <div id={`${id}-advanced`} className="flex flex-col gap-4">
              <div className="flex flex-col gap-1">
                <Label id={`${id}-side`}>
                  {t('dialog.resolution', { defaultValue: 'Resolution' })}: {settings.side}
                </Label>
                <Slider
                  aria-labelledby={`${id}-side`}
                  min={SIDE_MIN}
                  max={SIDE_MAX}
                  step={32}
                  value={[settings.side]}
                  onValueChange={([v]) => patch({ side: v ?? settings.side })}
                />
              </div>
              <div className="flex flex-col gap-1">
                <Label id={`${id}-prox`}>
                  {t('dialog.proximity', { defaultValue: 'Proximity importance' })}: {settings.proximity}
                </Label>
                <Slider
                  aria-labelledby={`${id}-prox`}
                  min={PROXIMITY_MIN}
                  max={PROXIMITY_MAX}
                  step={1}
                  value={[settings.proximity]}
                  onValueChange={([v]) => patch({ proximity: v ?? settings.proximity })}
                />
              </div>
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`${id}-algo`}>{t('dialog.algorithm', { defaultValue: 'Algorithm' })}</Label>
                <Select
                  id={`${id}-algo`}
                  controlSize="sm"
                  containerClassName="w-48 max-w-full"
                  value={settings.algorithm}
                  onChange={(e) => patch({ algorithm: e.target.value as Algorithm })}
                >
                  <option value="fast">{t('dialog.fast', { defaultValue: 'Fast' })}</option>
                  <option value="optimal">{t('dialog.optimal', { defaultValue: 'Optimal' })}</option>
                </Select>
                {settings.algorithm === 'optimal' ? (
                  <p className="text-sm text-site-text-muted">
                    {t('dialog.optimalWarning', { defaultValue: 'Optimal is exact and very slow above 64.' })}
                  </p>
                ) : null}
              </div>
            </div>
          ) : null}
        </div>

        <DialogFooter>
          <Button onClick={onClose}>{t('cancel', { defaultValue: 'Cancel' })}</Button>
          <Button variant="primary" disabled={!sourceImage} onClick={onStart} data-testid="mjify-start">
            {t('dialog.start', { defaultValue: 'Start' })}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
