import { useMemo, useState } from 'react';
import { Download } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Tabs } from '@/components/ui/tabs';
import { FileDrop } from '@/components/toolbox/convert/ui/FileDrop';
import { AreaField, NumberField } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { formatBytes } from '@/lib/toolbox/image-resize';
import { optimizeSvg } from '@/lib/toolbox/svg-optimize';

type Mode = 'encode' | 'decode' | 'svg';

/** Only picture types are shown back: a data URI of anything else is never put in an `<img>`. */
const IMAGE_URI = /^data:image\/(?:png|jpe?g|gif|webp|avif|bmp|svg\+xml)(?:;[^,]*)?,/i;

export function DataUriTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('encode');
  const [uri, setUri] = useState('');
  const [fileInfo, setFileInfo] = useState<{ name: string; bytes: number } | null>(null);
  const [notPicture, setNotPicture] = useState(false);
  const [pasted, setPasted] = useState('');
  const [svg, setSvg] = useState('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24.000 24.000" width="24" height="24">\n  <!-- an icon -->\n  <title>Dot</title>\n  <circle cx="12.000" cy="12.000" r="8.500000" fill="#2563eb"/>\n</svg>');
  const [precision, setPrecision] = useState('2');
  const [keepText, setKeepText] = useState(true);

  const onFile = (file: File | undefined) => {
    if (!file) return;
    // A dropped or pasted file can be of any kind.
    setNotPicture(!file.type.startsWith('image/'));
    if (!file.type.startsWith('image/')) return;
    const reader = new FileReader();
    reader.onload = () => {
      setUri(String(reader.result));
      setFileInfo({ name: file.name, bytes: file.size });
    };
    reader.readAsDataURL(file);
  };

  const optimized = useMemo(() => optimizeSvg(svg, { precision: Math.max(0, Math.min(6, Math.floor(Number(precision) || 0))), keepAccessibleText: keepText }), [svg, precision, keepText]);
  const svgPreview = optimized.ok ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(optimized.svg)}` : '';
  const decoded = IMAGE_URI.test(pasted.trim()) ? pasted.trim() : '';
  const ext = /^data:image\/(\w+)/i.exec(decoded)?.[1]?.replace('jpeg', 'jpg') ?? 'png';

  return (
    <ToolFrame slug="datauri">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('du-mode', { defaultValue: 'What to do' })}
        tabs={[
          { id: 'encode', label: t('du-tab-encode', { defaultValue: 'Picture to data URI' }) },
          { id: 'decode', label: t('du-tab-decode', { defaultValue: 'Data URI to picture' }) },
          { id: 'svg', label: t('du-tab-svg', { defaultValue: 'Optimise SVG' }) },
        ]}
      />
      {mode === 'encode' && (
        <>
          <FileDrop
            multiple={false}
            accept="image/*"
            label={t('du-drop-label', { defaultValue: 'Choose a picture to encode' })}
            hint={t('fx-drop-hint', { defaultValue: 'The file stays on this device. A new file replaces the one here.' })}
            buttonLabel={t('du-file', { defaultValue: 'Choose a picture' })}
            addLabel={t('du-replace', { defaultValue: 'Choose another picture' })}
            compact={fileInfo !== null}
            onFiles={(files) => onFile(files[0])}
          />
          {notPicture && <FieldError>{t('cb-error', { defaultValue: 'That file could not be read as a picture.' })}</FieldError>}
          {uri && fileInfo && (
            <>
              <ToolSection title={t('du-info', { defaultValue: 'Size' })}>
                <div>
                  <ResultRow label={t('du-original', { defaultValue: 'File' })} value={`${fileInfo.name} · ${formatBytes(fileInfo.bytes)}`} />
                  <ResultRow label={t('du-encoded', { defaultValue: 'As a data URI' })} value={formatBytes(uri.length)} />
                </div>
              </ToolSection>
              <AreaField label={t('du-uri', { defaultValue: 'Data URI' })} value={uri} readOnly rows={4} />
              <AreaField label={t('du-img', { defaultValue: 'HTML image' })} value={`<img src="${uri}" alt="">`} readOnly rows={3} />
              <AreaField label={t('du-css', { defaultValue: 'CSS background' })} value={`background-image: url("${uri}");`} readOnly rows={3} />
            </>
          )}
        </>
      )}
      {mode === 'decode' && (
        <>
          <AreaField label={t('du-paste', { defaultValue: 'Data URI' })} value={pasted} onChange={setPasted} rows={5} placeholder="data:image/png;base64,iVBORw0KGgo..." invalid={pasted.trim() !== '' && !decoded} />
          {pasted.trim() !== '' && !decoded && <FieldError>{t('du-decode-error', { defaultValue: 'This is not a data URI for a picture (PNG, JPEG, GIF, WebP, AVIF, BMP or SVG).' })}</FieldError>}
          {decoded && (
            <ToolSection title={t('du-preview', { defaultValue: 'Picture' })}>
              <img src={decoded} alt={t('du-preview-alt', { defaultValue: 'The decoded picture' })} className="h-auto max-w-full self-start rounded-site border border-site-border" />
              <div>
                <Button asChild variant="primary">
                  <a href={decoded} download={`image.${ext === 'svg+xml' ? 'svg' : ext}`}>
                    <Download aria-hidden />
                    {t('du-download', { defaultValue: 'Download' })}
                  </a>
                </Button>
              </div>
            </ToolSection>
          )}
        </>
      )}
      {mode === 'svg' && (
        <>
          <AreaField label={t('svg-input', { defaultValue: 'SVG' })} value={svg} onChange={setSvg} rows={9} invalid={!optimized.ok && svg.trim() !== ''} />
          <div className="grid gap-4 sm:grid-cols-2">
            <NumberField label={t('svg-precision', { defaultValue: 'Decimal places to keep' })} value={precision} onChange={setPrecision} min={0} max={6} step="1" />
            <ToolSwitch label={t('svg-keep-text', { defaultValue: 'Keep title and description' })} checked={keepText} onCheckedChange={setKeepText} />
          </div>
          {!optimized.ok && svg.trim() !== '' && <FieldError>{t('svg-error', { defaultValue: 'This does not look like an SVG.' })}</FieldError>}
          {optimized.ok && (
            <>
              <ToolSection title={t('svg-result', { defaultValue: 'Result' })}>
                <div>
                  <ResultRow label={t('svg-before', { defaultValue: 'Before' })} value={formatBytes(optimized.before)} />
                  <ResultRow label={t('svg-after', { defaultValue: 'After' })} value={`${formatBytes(optimized.after)} (−${Math.max(0, Math.round((1 - optimized.after / optimized.before) * 100))}%)`} />
                </div>
                <img src={svgPreview} alt={t('svg-preview', { defaultValue: 'Preview of the optimised SVG' })} className="h-24 w-auto max-w-full self-start" />
              </ToolSection>
              <AreaField label={t('svg-output', { defaultValue: 'Optimised SVG' })} value={optimized.svg} readOnly rows={7} />
            </>
          )}
        </>
      )}
    </ToolFrame>
  );
}
