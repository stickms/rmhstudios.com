import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { FileDrop } from '@/components/toolbox/convert/ui/FileDrop';
import { AreaField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { VISIONS, simulate, simulateImageData, type Vision } from '@/lib/toolbox/colorblind';
import { parseColor, toHex } from '@/lib/toolbox/contrast';

const MAX_EDGE = 1000;

export function ColorBlindTool() {
  const { t } = useTranslation('toolbox');
  const [vision, setVision] = useState<Vision>('deuteranopia');
  const [error, setError] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [colors, setColors] = useState('#d62728, #2ca02c, #1f77b4, #ff7f0e');
  const original = useRef<HTMLCanvasElement>(null);
  const simulated = useRef<HTMLCanvasElement>(null);

  const visionName = (v: Vision): string => {
    switch (v) {
      case 'protanopia':
        return t('cb-protanopia', { defaultValue: 'Protanopia (no red cones)' });
      case 'deuteranopia':
        return t('cb-deuteranopia', { defaultValue: 'Deuteranopia (no green cones)' });
      case 'tritanopia':
        return t('cb-tritanopia', { defaultValue: 'Tritanopia (no blue cones)' });
      case 'achromatopsia':
        return t('cb-achromatopsia', { defaultValue: 'Achromatopsia (no colour)' });
    }
  };

  const draw = () => {
    const a = original.current;
    const b = simulated.current;
    if (!a || !b || !a.width) return;
    b.width = a.width;
    b.height = a.height;
    const ctxA = a.getContext('2d');
    const ctxB = b.getContext('2d');
    if (!ctxA || !ctxB) return;
    const data = ctxA.getImageData(0, 0, a.width, a.height);
    simulateImageData(data.data, vision);
    ctxB.putImageData(data, 0, 0);
  };

  useEffect(draw, [vision, loaded]);

  const onFile = (file: File | undefined) => {
    setError(false);
    if (!file) return;
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const canvas = original.current;
      if (canvas) {
        const scale = Math.min(1, MAX_EDGE / Math.max(img.naturalWidth, img.naturalHeight));
        canvas.width = Math.max(1, Math.round(img.naturalWidth * scale));
        canvas.height = Math.max(1, Math.round(img.naturalHeight * scale));
        canvas.getContext('2d')?.drawImage(img, 0, 0, canvas.width, canvas.height);
        setLoaded(true);
        draw();
      }
      URL.revokeObjectURL(url);
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      setError(true);
    };
    img.src = url;
  };

  const swatches = colors
    .split(/[\s,;]+/)
    .map((c) => c.trim())
    .filter(Boolean)
    .slice(0, 12)
    .map((c) => ({ text: c, rgb: parseColor(c) }));

  return (
    <ToolFrame slug="colorblind">
      <LabeledSelect label={t('cb-type', { defaultValue: 'See it as' })} value={vision} onChange={setVision} options={VISIONS.map((v) => ({ value: v, label: visionName(v) }))} />
      <ToolSection title={t('cb-colors', { defaultValue: 'Your colours' })}>
        <AreaField label={t('cb-colors-input', { defaultValue: 'Colours, separated by commas' })} value={colors} onChange={setColors} rows={2} />
        <ul className="grid grid-cols-2 gap-3 sm:grid-cols-4">
          {swatches.map((s, i) => {
            const sim = s.rgb ? toHex(simulate(s.rgb, vision)) : null;
            return (
              <li key={i} className="flex min-w-0 flex-col gap-1">
                {s.rgb && sim ? (
                  <>
                    <span className="flex h-12 gap-1" aria-hidden>
                      <span className="flex-1 rounded-site border border-site-border" style={{ backgroundColor: toHex(s.rgb) }} />
                      <span className="flex-1 rounded-site border border-site-border" style={{ backgroundColor: sim }} />
                    </span>
                    <span className="font-mono text-xs" dir="ltr">
                      {toHex(s.rgb)} → {sim}
                    </span>
                  </>
                ) : (
                  <span className="t-meta">{t('cb-not-color', { defaultValue: '“{{text}}” is not a colour', text: s.text })}</span>
                )}
              </li>
            );
          })}
        </ul>
      </ToolSection>
      <ToolSection title={t('cb-picture', { defaultValue: 'A picture' })}>
        <FileDrop
          multiple={false}
          accept="image/*"
          label={t('cb-drop-label', { defaultValue: 'Choose a picture to check' })}
          hint={t('fx-drop-hint', { defaultValue: 'The file stays on this device. A new file replaces the one here.' })}
          buttonLabel={t('du-file', { defaultValue: 'Choose a picture' })}
          addLabel={t('du-replace', { defaultValue: 'Choose another picture' })}
          compact={loaded}
          onFiles={(files) => onFile(files[0])}
        />
        {error && <FieldError>{t('cb-error', { defaultValue: 'That file could not be read as a picture.' })}</FieldError>}
        <div className="grid gap-4 sm:grid-cols-2" hidden={!loaded}>
          <figure className="flex min-w-0 flex-col gap-2">
            <canvas ref={original} className="h-auto max-w-full bg-site-bg-subtle" role="img" aria-label={t('cb-original', { defaultValue: 'The picture as you uploaded it' })} />
            <figcaption className="t-meta">{t('cb-original-caption', { defaultValue: 'Original' })}</figcaption>
          </figure>
          <figure className="flex min-w-0 flex-col gap-2">
            <canvas ref={simulated} className="h-auto max-w-full bg-site-bg-subtle" role="img" aria-label={t('cb-simulated', { defaultValue: 'The picture as seen with {{type}}', type: visionName(vision) })} />
            <figcaption className="t-meta">{visionName(vision)}</figcaption>
          </figure>
        </div>
        <p className="t-meta">{t('cb-note', { defaultValue: 'An approximation of dichromatic vision, for checking designs. Nothing is uploaded.' })}</p>
      </ToolSection>
    </ToolFrame>
  );
}
