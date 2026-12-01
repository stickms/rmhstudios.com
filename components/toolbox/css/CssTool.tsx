import { useState } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Tabs } from '@/components/ui/tabs';
import { AreaField, LabeledInput, LabeledSelect, NumberField } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import {
  borderRadius,
  boxShadow,
  flexCss,
  fluidClamp,
  gradient,
  type Corners,
  type FlexOptions,
  type GradientKind,
  type GradientStop,
  type ShadowLayer,
} from '@/lib/toolbox/css-gen';

type Mode = 'shadow' | 'gradient' | 'radius' | 'flex' | 'fluid';

const n = (v: string) => Number(v) || 0;

function Preview({ style, children }: { style: React.CSSProperties; children?: React.ReactNode }) {
  return (
    <div className="flex min-h-40 items-center justify-center p-6" aria-hidden>
      <div className="flex size-28 items-center justify-center bg-site-surface" style={style}>
        {children}
      </div>
    </div>
  );
}

function Shadow() {
  const { t } = useTranslation('toolbox');
  const [layers, setLayers] = useState<ShadowLayer[]>([{ x: 0, y: 8, blur: 24, spread: 0, color: '#000000', opacity: 20, inset: false }]);
  const css = boxShadow(layers);
  const set = (i: number, patch: Partial<ShadowLayer>) => setLayers((prev) => prev.map((l, j) => (j === i ? { ...l, ...patch } : l)));
  return (
    <>
      <Preview style={{ boxShadow: css, borderRadius: 12 }} />
      {layers.map((l, i) => (
        <ToolSection
          key={i}
          title={t('css-layer', { defaultValue: 'Layer {{n}}', n: i + 1 })}
          action={layers.length > 1 ? <IconButton icon={Trash2} label={t('css-remove-layer', { defaultValue: 'Remove layer {{n}}', n: i + 1 })} variant="ghost" onClick={() => setLayers(layers.filter((_, j) => j !== i))} /> : undefined}
        >
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
            <NumberField label={t('css-x', { defaultValue: 'Across (px)' })} value={String(l.x)} onChange={(v) => set(i, { x: n(v) })} step="1" />
            <NumberField label={t('css-y', { defaultValue: 'Down (px)' })} value={String(l.y)} onChange={(v) => set(i, { y: n(v) })} step="1" />
            <NumberField label={t('css-blur', { defaultValue: 'Blur (px)' })} value={String(l.blur)} onChange={(v) => set(i, { blur: Math.max(0, n(v)) })} min={0} step="1" />
            <NumberField label={t('css-spread', { defaultValue: 'Spread (px)' })} value={String(l.spread)} onChange={(v) => set(i, { spread: n(v) })} step="1" />
            <LabeledInput label={t('css-color', { defaultValue: 'Colour' })} value={l.color} onChange={(v) => set(i, { color: v })} type="color" />
            <NumberField label={t('css-opacity', { defaultValue: 'Opacity (%)' })} value={String(l.opacity)} onChange={(v) => set(i, { opacity: Math.max(0, Math.min(100, n(v))) })} min={0} max={100} step="1" />
          </div>
          <ToolSwitch label={t('css-inset', { defaultValue: 'Inset' })} checked={l.inset} onCheckedChange={(v) => set(i, { inset: v })} />
        </ToolSection>
      ))}
      {layers.length < 4 && (
        <div>
          <Button variant="default" onClick={() => setLayers([...layers, { x: 0, y: 2, blur: 4, spread: 0, color: '#000000', opacity: 15, inset: false }])}>
            <Plus aria-hidden />
            {t('css-add-layer', { defaultValue: 'Add a layer' })}
          </Button>
        </div>
      )}
      <AreaField label={t('css-output', { defaultValue: 'CSS' })} value={`box-shadow: ${css};`} readOnly rows={3} />
    </>
  );
}

function Gradient() {
  const { t } = useTranslation('toolbox');
  const [kind, setKind] = useState<GradientKind>('linear');
  const [angle, setAngle] = useState('135');
  const [stops, setStops] = useState<GradientStop[]>([
    { color: '#2563eb', position: 0 },
    { color: '#ff5c7a', position: 100 },
  ]);
  const css = gradient(kind, n(angle), stops);
  const set = (i: number, patch: Partial<GradientStop>) => setStops((prev) => prev.map((s, j) => (j === i ? { ...s, ...patch } : s)));
  return (
    <>
      <Preview style={{ background: css, borderRadius: 12 }} />
      <div className="grid gap-4 sm:grid-cols-2">
        <LabeledSelect
          label={t('css-gradient-kind', { defaultValue: 'Type' })}
          value={kind}
          onChange={setKind}
          options={[
            { value: 'linear', label: t('css-linear', { defaultValue: 'Linear' }) },
            { value: 'radial', label: t('css-radial', { defaultValue: 'Radial' }) },
            { value: 'conic', label: t('css-conic', { defaultValue: 'Conic' }) },
          ]}
        />
        {kind !== 'radial' && <NumberField label={t('css-angle', { defaultValue: 'Angle (degrees)' })} value={angle} onChange={setAngle} step="1" />}
      </div>
      {stops.map((s, i) => (
        <div key={i} className="grid grid-cols-[1fr_1fr_auto] items-end gap-3">
          <LabeledInput label={t('css-stop-color', { defaultValue: 'Colour {{n}}', n: i + 1 })} value={s.color} onChange={(v) => set(i, { color: v })} type="color" />
          <NumberField label={t('css-stop-position', { defaultValue: 'Position {{n}} (%)', n: i + 1 })} value={String(s.position)} onChange={(v) => set(i, { position: Math.max(0, Math.min(100, n(v))) })} min={0} max={100} step="1" />
          {stops.length > 2 && <IconButton icon={Trash2} label={t('css-remove-stop', { defaultValue: 'Remove colour {{n}}', n: i + 1 })} variant="ghost" onClick={() => setStops(stops.filter((_, j) => j !== i))} />}
        </div>
      ))}
      {stops.length < 6 && (
        <div>
          <Button variant="default" onClick={() => setStops([...stops, { color: '#ffffff', position: 50 }])}>
            <Plus aria-hidden />
            {t('css-add-stop', { defaultValue: 'Add a colour' })}
          </Button>
        </div>
      )}
      <AreaField label={t('css-output', { defaultValue: 'CSS' })} value={`background: ${css};`} readOnly rows={3} />
    </>
  );
}

function Radius() {
  const { t } = useTranslation('toolbox');
  const [c, setC] = useState({ topLeft: '24', topRight: '24', bottomRight: '4', bottomLeft: '4' });
  const [unit, setUnit] = useState<'px' | '%'>('px');
  const corners: Corners = { topLeft: n(c.topLeft), topRight: n(c.topRight), bottomRight: n(c.bottomRight), bottomLeft: n(c.bottomLeft) };
  const css = borderRadius(corners, unit);
  return (
    <>
      <Preview style={{ borderRadius: css, border: '2px solid currentColor' }} />
      <div className="grid grid-cols-2 gap-4 sm:grid-cols-5">
        <NumberField label={t('css-tl', { defaultValue: 'Top left' })} value={c.topLeft} onChange={(v) => setC({ ...c, topLeft: v })} min={0} step="1" />
        <NumberField label={t('css-tr', { defaultValue: 'Top right' })} value={c.topRight} onChange={(v) => setC({ ...c, topRight: v })} min={0} step="1" />
        <NumberField label={t('css-br', { defaultValue: 'Bottom right' })} value={c.bottomRight} onChange={(v) => setC({ ...c, bottomRight: v })} min={0} step="1" />
        <NumberField label={t('css-bl', { defaultValue: 'Bottom left' })} value={c.bottomLeft} onChange={(v) => setC({ ...c, bottomLeft: v })} min={0} step="1" />
        <LabeledSelect label={t('css-unit', { defaultValue: 'Unit' })} value={unit} onChange={setUnit} options={[{ value: 'px', label: 'px' }, { value: '%', label: '%' }]} />
      </div>
      <AreaField label={t('css-output', { defaultValue: 'CSS' })} value={`border-radius: ${css};`} readOnly rows={2} />
    </>
  );
}

function Flex() {
  const { t } = useTranslation('toolbox');
  const [o, setO] = useState<FlexOptions>({ direction: 'row', wrap: 'nowrap', justify: 'space-between', align: 'center', gap: 8 });
  const [items, setItems] = useState('4');
  const count = Math.max(1, Math.min(12, Math.floor(n(items)) || 1));
  const css = flexCss(o);
  const pick = <K extends keyof FlexOptions>(key: K) => (v: FlexOptions[K]) => setO({ ...o, [key]: v });
  return (
    <>
      <div className="flex h-48 overflow-hidden p-2" aria-hidden>
        <div className="size-full" style={{ display: 'flex', flexDirection: o.direction, flexWrap: o.wrap, justifyContent: o.justify, alignItems: o.align, gap: o.gap }}>
          {Array.from({ length: count }, (_, i) => (
            <div key={i} className="flex min-h-8 min-w-8 items-center justify-center bg-site-bg-subtle font-mono text-xs" style={{ height: 24 + (i % 3) * 16, width: 40 + (i % 4) * 12 }}>
              {i + 1}
            </div>
          ))}
        </div>
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <LabeledSelect label="flex-direction" value={o.direction} onChange={pick('direction')} options={(['row', 'row-reverse', 'column', 'column-reverse'] as const).map((v) => ({ value: v, label: v }))} />
        <LabeledSelect label="flex-wrap" value={o.wrap} onChange={pick('wrap')} options={(['nowrap', 'wrap', 'wrap-reverse'] as const).map((v) => ({ value: v, label: v }))} />
        <LabeledSelect label="justify-content" value={o.justify} onChange={pick('justify')} options={(['flex-start', 'center', 'flex-end', 'space-between', 'space-around', 'space-evenly'] as const).map((v) => ({ value: v, label: v }))} />
        <LabeledSelect label="align-items" value={o.align} onChange={pick('align')} options={(['stretch', 'flex-start', 'center', 'flex-end', 'baseline'] as const).map((v) => ({ value: v, label: v }))} />
        <NumberField label={t('css-gap', { defaultValue: 'Gap (px)' })} value={String(o.gap)} onChange={(v) => setO({ ...o, gap: Math.max(0, n(v)) })} min={0} step="1" />
        <NumberField label={t('css-items', { defaultValue: 'Items in the preview' })} value={items} onChange={setItems} min={1} max={12} step="1" />
      </div>
      <AreaField label={t('css-output', { defaultValue: 'CSS' })} value={css} readOnly rows={6} />
    </>
  );
}

function Fluid() {
  const { t, i18n } = useTranslation('toolbox');
  const [min, setMin] = useState('16');
  const [max, setMax] = useState('24');
  const [minVp, setMinVp] = useState('320');
  const [maxVp, setMaxVp] = useState('1280');
  const [root, setRoot] = useState('16');
  const css = fluidClamp({ minPx: n(min), maxPx: n(max), minViewport: n(minVp), maxViewport: n(maxVp), rootPx: n(root) });
  const at = (vp: number) => {
    const slope = (n(max) - n(min)) / (n(maxVp) - n(minVp));
    const value = n(min) + slope * (vp - n(minVp));
    return Math.min(Math.max(n(min), n(max)), Math.max(Math.min(n(min), n(max)), value));
  };
  const fmt = new Intl.NumberFormat(i18n.language || 'en', { maximumFractionDigits: 1 });
  return (
    <>
      <div className="grid gap-4 sm:grid-cols-2">
        <NumberField label={t('css-fluid-min', { defaultValue: 'Smallest size (px)' })} value={min} onChange={setMin} min={0} />
        <NumberField label={t('css-fluid-max', { defaultValue: 'Largest size (px)' })} value={max} onChange={setMax} min={0} />
        <NumberField label={t('css-fluid-min-vp', { defaultValue: 'At viewport width (px)' })} value={minVp} onChange={setMinVp} min={0} />
        <NumberField label={t('css-fluid-max-vp', { defaultValue: 'Up to viewport width (px)' })} value={maxVp} onChange={setMaxVp} min={0} />
        <NumberField label={t('css-fluid-root', { defaultValue: 'Root font size (px)' })} value={root} onChange={setRoot} min={1} />
      </div>
      {css ? (
        <>
          <AreaField label={t('css-output', { defaultValue: 'CSS' })} value={`font-size: ${css};`} readOnly rows={2} />
          <ToolSection title={t('css-fluid-table', { defaultValue: 'Size at common widths' })}>
            <div>
              {[320, 480, 768, 1024, 1280, 1920].map((vp) => (
                <ResultRow key={vp} label={`${vp}px`} value={`${fmt.format(at(vp))}px`} />
              ))}
            </div>
          </ToolSection>
        </>
      ) : (
        <p className="t-body text-site-text-muted">{t('css-fluid-error', { defaultValue: 'The larger width must be greater than the smaller one.' })}</p>
      )}
    </>
  );
}

export function CssTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('shadow');
  return (
    <ToolFrame slug="css">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('css-mode', { defaultValue: 'Generator' })}
        tabs={[
          { id: 'shadow', label: t('css-tab-shadow', { defaultValue: 'Shadow' }) },
          { id: 'gradient', label: t('css-tab-gradient', { defaultValue: 'Gradient' }) },
          { id: 'radius', label: t('css-tab-radius', { defaultValue: 'Corners' }) },
          { id: 'flex', label: t('css-tab-flex', { defaultValue: 'Flexbox' }) },
          { id: 'fluid', label: t('css-tab-fluid', { defaultValue: 'Fluid size' }) },
        ]}
      />
      {mode === 'shadow' ? <Shadow /> : mode === 'gradient' ? <Gradient /> : mode === 'radius' ? <Radius /> : mode === 'flex' ? <Flex /> : <Fluid />}
    </ToolFrame>
  );
}
