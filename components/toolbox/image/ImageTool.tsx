import { useEffect, useRef, useState } from 'react';
import { Download } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Slider } from '@/components/ui/slider';
import { LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { fitWithin, formatBytes, outputName, type ImageFormat, type Size } from '@/lib/toolbox/image-resize';

interface Source {
  file: File;
  url: string;
  size: Size;
}

interface Output {
  url: string;
  bytes: number;
  size: Size;
}

export function ImageTool() {
  const { t } = useTranslation('toolbox');
  const [source, setSource] = useState<Source | null>(null);
  const [error, setError] = useState(false);
  const [format, setFormat] = useState<ImageFormat>('image/webp');
  const [quality, setQuality] = useState(80);
  const [maxW, setMaxW] = useState('1600');
  const [maxH, setMaxH] = useState('0');
  const [output, setOutput] = useState<Output | null>(null);
  const image = useRef<HTMLImageElement | null>(null);

  const onFile = (file: File | undefined) => {
    setError(false);
    if (!file) return;
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      image.current = img;
      setSource((prev) => {
        if (prev) URL.revokeObjectURL(prev.url);
        return { file, url, size: { width: img.naturalWidth, height: img.naturalHeight } };
      });
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      setError(true);
    };
    img.src = url;
  };

  // Re-encode whenever a setting changes; a newer run wins and the older one's result is dropped.
  useEffect(() => {
    const img = image.current;
    if (!source || !img) return;
    let cancelled = false;
    const size = fitWithin(source.size, Number(maxW) || 0, Number(maxH) || 0);
    const canvas = document.createElement('canvas');
    canvas.width = size.width;
    canvas.height = size.height;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    if (format === 'image/jpeg') {
      ctx.fillStyle = '#ffffff';
      ctx.fillRect(0, 0, size.width, size.height);
    }
    ctx.drawImage(img, 0, 0, size.width, size.height);
    canvas.toBlob(
      (blob) => {
        if (cancelled || !blob) return;
        const url = URL.createObjectURL(blob);
        setOutput((prev) => {
          if (prev) URL.revokeObjectURL(prev.url);
          return { url, bytes: blob.size, size };
        });
      },
      format,
      quality / 100,
    );
    return () => {
      cancelled = true;
    };
  }, [source, format, quality, maxW, maxH]);

  useEffect(
    () => () => {
      // Release the pictures when the tool closes.
      if (source) URL.revokeObjectURL(source.url);
      if (output) URL.revokeObjectURL(output.url);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  const saved = source && output ? Math.round((1 - output.bytes / source.file.size) * 100) : 0;

  return (
    <ToolFrame slug="image">
      <div className="flex flex-col gap-2">
        <Label htmlFor="image-file">{t('image-file', { defaultValue: 'Choose a picture' })}</Label>
        <Input id="image-file" type="file" accept="image/*" onChange={(e) => onFile(e.target.files?.[0])} />
        <p className="t-meta">{t('image-private', { defaultValue: 'The picture is processed in your browser and never uploaded.' })}</p>
      </div>
      {error && <FieldError>{t('image-error', { defaultValue: 'That file could not be read as a picture.' })}</FieldError>}
      {source && (
        <>
          <ToolSection title={t('image-settings', { defaultValue: 'Settings' })}>
            <div className="grid gap-4 sm:grid-cols-3">
              <LabeledSelect
                label={t('image-format', { defaultValue: 'Format' })}
                value={format}
                onChange={setFormat}
                options={[
                  { value: 'image/webp', label: 'WebP' },
                  { value: 'image/jpeg', label: 'JPEG' },
                  { value: 'image/png', label: t('image-png', { defaultValue: 'PNG (lossless)' }) },
                ]}
              />
              <NumberField label={t('image-max-width', { defaultValue: 'Widest (px, 0 for none)' })} value={maxW} onChange={setMaxW} min={0} step="1" />
              <NumberField label={t('image-max-height', { defaultValue: 'Tallest (px, 0 for none)' })} value={maxH} onChange={setMaxH} min={0} step="1" />
            </div>
            <div className="flex flex-col gap-2">
              <span id="image-quality-label" className="t-label">
                {t('image-quality', { defaultValue: 'Quality: {{q}}', q: quality })}
              </span>
              <Slider value={[quality]} onValueChange={([v]) => setQuality(v ?? 80)} min={10} max={100} step={1} disabled={format === 'image/png'} aria-labelledby="image-quality-label" />
            </div>
          </ToolSection>
          {output && (
            <ToolSection title={t('image-result', { defaultValue: 'Result' })}>
              <div>
                <ResultRow label={t('image-before', { defaultValue: 'Before' })} value={`${source.size.width} × ${source.size.height} · ${formatBytes(source.file.size)}`} />
                <ResultRow label={t('image-after', { defaultValue: 'After' })} value={`${output.size.width} × ${output.size.height} · ${formatBytes(output.bytes)}`} />
                <ResultRow label={t('image-saved', { defaultValue: 'Change in size' })} value={saved >= 0 ? `−${saved}%` : `+${-saved}%`} />
              </div>
              <img src={output.url} alt={t('image-preview', { defaultValue: 'Preview of the result' })} className="h-auto max-w-full self-start rounded-site border border-site-border" />
              <div>
                <Button asChild variant="primary">
                  <a href={output.url} download={outputName(source.file.name, output.size, format)}>
                    <Download aria-hidden />
                    {t('image-download', { defaultValue: 'Download' })}
                  </a>
                </Button>
              </div>
            </ToolSection>
          )}
        </>
      )}
    </ToolFrame>
  );
}
