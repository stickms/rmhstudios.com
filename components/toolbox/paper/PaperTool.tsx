import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { NumberField, LabeledSelect } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { PAPER_SIZES, aspectRatio, mmToInches, mmToPixels, scaleHeight, scaleWidth } from '@/lib/toolbox/paper';

export function PaperTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [w, setW] = useState('1920');
  const [h, setH] = useState('1080');
  const [newW, setNewW] = useState('1280');
  const [newH, setNewH] = useState('');
  const [dpi, setDpi] = useState('300');

  const width = Number(w);
  const height = Number(h);
  const ratio = aspectRatio(width, height);
  const heightForWidth = newW.trim() !== '' && ratio ? scaleHeight(width, height, Number(newW)) : Number.NaN;
  const widthForHeight = newH.trim() !== '' && ratio ? scaleWidth(width, height, Number(newH)) : Number.NaN;
  const fmt = (n: number, d = 2) => new Intl.NumberFormat(locale, { maximumFractionDigits: d }).format(n);
  const dpiValue = Number(dpi) > 0 ? Number(dpi) : 300;

  return (
    <ToolFrame slug="paper">
      <ToolSection title={t('paper-ratio', { defaultValue: 'Aspect ratio' })}>
        <div className="grid gap-4 sm:grid-cols-2">
          <NumberField label={t('paper-width', { defaultValue: 'Width' })} value={w} onChange={setW} min={0} />
          <NumberField label={t('paper-height', { defaultValue: 'Height' })} value={h} onChange={setH} min={0} />
        </div>
        <ResultRow
          label={t('paper-ratio-result', { defaultValue: 'Ratio' })}
          value={ratio ? `${ratio[0]}:${ratio[1]}` : '—'}
          action={ratio ? <CopyButton value={`${ratio[0]}:${ratio[1]}`} /> : undefined}
        />
        <div className="grid gap-4 sm:grid-cols-2">
          <NumberField
            label={t('paper-new-width', { defaultValue: 'Resize to width' })}
            value={newW}
            onChange={(v) => {
              setNewW(v);
              setNewH('');
            }}
            min={0}
          />
          <NumberField
            label={t('paper-new-height', { defaultValue: 'Resize to height' })}
            value={newH}
            onChange={(v) => {
              setNewH(v);
              setNewW('');
            }}
            min={0}
          />
        </div>
        {Number.isFinite(heightForWidth) && <ResultRow label={t('paper-height-result', { defaultValue: 'New height' })} value={fmt(heightForWidth)} action={<CopyButton value={String(heightForWidth)} />} />}
        {Number.isFinite(widthForHeight) && <ResultRow label={t('paper-width-result', { defaultValue: 'New width' })} value={fmt(widthForHeight)} action={<CopyButton value={String(widthForHeight)} />} />}
      </ToolSection>
      <ToolSection title={t('paper-sizes', { defaultValue: 'Paper sizes' })}>
        <LabeledSelect
          label={t('paper-dpi', { defaultValue: 'Pixels per inch (dpi)' })}
          value={String(dpiValue)}
          onChange={setDpi}
          options={[72, 96, 150, 300, 600].map((d) => ({ value: String(d), label: String(d) }))}
        />
        <div className="overflow-x-auto">
          <table className="w-full border-collapse text-start text-sm">
            <thead>
              <tr>
                <th scope="col" className="t-label px-2 py-2 text-start">{t('paper-col-size', { defaultValue: 'Size' })}</th>
                <th scope="col" className="t-label px-2 py-2 text-start">{t('paper-col-mm', { defaultValue: 'Millimetres' })}</th>
                <th scope="col" className="t-label px-2 py-2 text-start">{t('paper-col-in', { defaultValue: 'Inches' })}</th>
                <th scope="col" className="t-label px-2 py-2 text-start">{t('paper-col-px', { defaultValue: 'Pixels' })}</th>
              </tr>
            </thead>
            <tbody>
              {PAPER_SIZES.map((p) => (
                <tr key={p.id} className="border-b border-site-border font-mono">
                  <th scope="row" className="px-2 py-1.5 text-start font-medium">{p.id}</th>
                  <td className="px-2 py-1.5">{fmt(p.mm[0], 1)} × {fmt(p.mm[1], 1)}</td>
                  <td className="px-2 py-1.5">{fmt(mmToInches(p.mm[0]))} × {fmt(mmToInches(p.mm[1]))}</td>
                  <td className="px-2 py-1.5">{mmToPixels(p.mm[0], dpiValue)} × {mmToPixels(p.mm[1], dpiValue)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ToolSection>
    </ToolFrame>
  );
}
