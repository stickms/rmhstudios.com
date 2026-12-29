import { Bold, Italic, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { ChoiceGroup } from '@/components/ui/choice-group';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Slider } from '@/components/ui/slider';
import { Textarea } from '@/components/ui/textarea';
import type { InkItem, Item, TextItem } from '@/lib/toolbox/pdf/edits';
import { isRtl } from '@/lib/toolbox/pdf/direction';
import type { Family } from '@/lib/toolbox/pdf/lines';
import { PENS, THICKEST, THINNEST, type Drawing } from './tools';
import type { Pdf } from './use-pdf';

function ColorField({ value, onChange }: { value: string; onChange: (color: string) => void }) {
  const { t } = useTranslation('toolbox');
  return <Input type="color" aria-label={t('pdf-color', { defaultValue: 'Colour' })} value={value} onChange={(e) => onChange(e.target.value)} className="w-14 shrink-0 p-1 pointer-coarse:h-11" />;
}

function Remove({ onClick }: { onClick: () => void }) {
  const { t } = useTranslation('toolbox');
  return <IconButton icon={Trash2} label={t('pdf-remove', { defaultValue: 'Remove' })} onClick={onClick} className="ms-auto" />;
}

function ThicknessField({ value, onChange }: { value: number; onChange: (width: number) => void }) {
  const { t } = useTranslation('toolbox');
  return (
    <div className="min-w-24 flex-1">
      <Slider aria-label={t('pdf-thickness', { defaultValue: 'Thickness' })} min={THINNEST} max={THICKEST} step={0.5} value={[value]} onValueChange={([v]) => onChange(v!)} />
    </div>
  );
}

function FillChoice({ black, onChange }: { black: boolean; onChange: (black: boolean) => void }) {
  const { t } = useTranslation('toolbox');
  return (
    <ChoiceGroup
      className="min-w-48 flex-1"
      aria-label={t('pdf-erase-with', { defaultValue: 'What is left there' })}
      value={black ? 'black' : 'paper'}
      onChange={(v) => onChange(v === 'black')}
      options={[
        { value: 'paper', label: t('pdf-erase-paper', { defaultValue: 'Blank paper' }) },
        { value: 'black', label: t('pdf-erase-black', { defaultValue: 'Black bar' }) },
      ]}
    />
  );
}

/** What a drawing tool draws with. */
export function DrawOptions({ drawing, onChange }: { drawing: Drawing; onChange: (drawing: Drawing) => void }) {
  const { t } = useTranslation('toolbox');
  return (
    <div className="flex flex-col gap-3">
      <ChoiceGroup<InkItem['shape']>
        aria-label={t('pdf-draw-with', { defaultValue: 'Draw with' })}
        value={drawing.shape}
        onChange={(shape) => onChange(PENS[shape])}
        options={[
          { value: 'pen', label: t('pdf-pen', { defaultValue: 'Pen' }) },
          { value: 'marker', label: t('pdf-marker', { defaultValue: 'Marker' }) },
          { value: 'line', label: t('pdf-line', { defaultValue: 'Line' }) },
          { value: 'box', label: t('pdf-box', { defaultValue: 'Box' }) },
        ]}
      />
      <div className="flex items-center gap-3">
        <ColorField value={drawing.color} onChange={(color) => onChange({ ...drawing, color })} />
        <ThicknessField value={drawing.width} onChange={(width) => onChange({ ...drawing, width })} />
      </div>
    </div>
  );
}

export function EraseOptions({ black, onChange }: { black: boolean; onChange: (black: boolean) => void }) {
  const { t } = useTranslation('toolbox');
  return (
    <div className="flex flex-col gap-2">
      <FillChoice black={black} onChange={onChange} />
      <p className="t-meta">{t('pdf-erase-hint', { defaultValue: 'Drag over an area. What was there leaves the saved file too.' })}</p>
    </div>
  );
}

function TextOptions({ pdf, page, item }: { pdf: Pdf; page: string; item: TextItem }) {
  const { t } = useTranslation('toolbox');
  // A run of changes to one thing is one step to undo.
  const set = (change: Partial<TextItem>, key: keyof TextItem) => pdf.put(page, { ...item, ...change }, `${key}:${item.id}`);
  const own = pdf.session?.faces(pdf.selected!.page.source);
  const line = pdf.fresh.get(item.id);
  const original = line?.kind === 'text' && line.own !== null && own?.has(line.own) ? line : null;
  return (
    <div className="flex flex-col gap-3">
      <Textarea
        autosize
        rows={1}
        value={item.text}
        aria-label={t('pdf-text', { defaultValue: 'Text' })}
        className="min-h-11 [--textarea-max-block:7rem]"
        onChange={(e) => {
          const text = e.target.value;
          // An empty box added to the page takes the direction of what is typed into it.
          const rtl = item.replaces ? item.rtl : isRtl(text);
          set(rtl === item.rtl ? { text } : { text, rtl }, 'text');
        }}
      />
      <div className="flex flex-wrap items-center gap-2">
        <div className="min-w-32 flex-1">
          <Select
            aria-label={t('pdf-font', { defaultValue: 'Font' })}
            value={item.own !== null ? 'own' : item.family}
            onChange={(e) => {
              const value = e.target.value as Family | 'own';
              if (value !== 'own') return set({ family: value, own: null, tracking: 0, wordGap: null, stretch: original ? 1 : item.stretch }, 'family');
              if (original) set({ own: original.own, family: original.family, bold: original.bold, italic: original.italic, tracking: original.tracking, wordGap: original.wordGap, stretch: original.stretch }, 'family');
            }}
          >
            {original && <option value="own">{t('pdf-font-own', { defaultValue: 'As on the page' })}</option>}
            <option value="sans">{t('pdf-font-sans', { defaultValue: 'Sans serif' })}</option>
            <option value="serif">{t('pdf-font-serif', { defaultValue: 'Serif' })}</option>
            <option value="mono">{t('pdf-font-mono', { defaultValue: 'Monospace' })}</option>
          </Select>
        </div>
        <Input
          key={item.id}
          type="number"
          inputMode="decimal"
          min={3}
          max={400}
          step={0.5}
          dir="ltr"
          aria-label={t('pdf-size', { defaultValue: 'Text size' })}
          value={Math.round(item.size * 10) / 10}
          onChange={(e) => {
            const size = Number(e.target.value);
            if (size >= 3 && size <= 400) set({ size }, 'size');
          }}
          className="w-20 shrink-0 pointer-coarse:h-11"
        />
        <IconButton icon={Bold} label={t('pdf-bold', { defaultValue: 'Bold' })} aria-pressed={item.bold} variant={item.bold ? 'default' : 'ghost'} onClick={() => set({ bold: !item.bold, own: null }, 'bold')} />
        <IconButton icon={Italic} label={t('pdf-italic', { defaultValue: 'Italic' })} aria-pressed={item.italic} variant={item.italic ? 'default' : 'ghost'} onClick={() => set({ italic: !item.italic, own: null }, 'italic')} />
        <ColorField value={item.color} onChange={(color) => set({ color }, 'color')} />
        <Remove onClick={() => pdf.remove(page, item.id)} />
      </div>
    </div>
  );
}

/** The options of what is selected. */
export function ItemOptions({ pdf }: { pdf: Pdf }) {
  const { page, item } = pdf.selected!;
  if (item.kind === 'text') return <TextOptions pdf={pdf} page={page.id} item={item} />;
  const set = (next: Item, key: string) => pdf.put(page.id, next, `${key}:${item.id}`);
  return (
    <div className="flex flex-wrap items-center gap-3">
      {item.kind === 'ink' && (
        <>
          <ColorField value={item.color} onChange={(color) => set({ ...item, color }, 'color')} />
          <ThicknessField value={item.width} onChange={(width) => set({ ...item, width }, 'width')} />
        </>
      )}
      {item.kind === 'erase' && <FillChoice black={item.black} onChange={(black) => set({ ...item, black }, 'black')} />}
      <Remove onClick={() => pdf.remove(page.id, item.id)} />
    </div>
  );
}

/** What there is to do before anything is selected. */
export function EditHint() {
  const { t } = useTranslation('toolbox');
  return <p className="t-meta flex min-h-11 items-center">{t('pdf-edit-hint', { defaultValue: 'Select a line of text to change it.' })}</p>;
}
