import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { Select } from '@/components/ui/select';
import { NumberField, LabeledSelect } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { UNIT_CATEGORIES, UNITS, convertUnit, unitName, type UnitCategory } from '@/lib/toolbox/units';

type Side = 'from' | 'to';

/** Two linked fields: type in either and the other follows. */
export function UnitsTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [category, setCategory] = useState<UnitCategory>('length');
  const [fromId, setFromId] = useState('km');
  const [toId, setToId] = useState('mi');
  const [source, setSource] = useState<Side>('from');
  const [text, setText] = useState('1');

  const categoryLabel = (c: UnitCategory): string => {
    switch (c) {
      case 'length':
        return t('units-cat-length', { defaultValue: 'Length' });
      case 'mass':
        return t('units-cat-mass', { defaultValue: 'Mass' });
      case 'volume':
        return t('units-cat-volume', { defaultValue: 'Volume and cooking' });
      case 'temperature':
        return t('units-cat-temperature', { defaultValue: 'Temperature' });
      case 'speed':
        return t('units-cat-speed', { defaultValue: 'Speed' });
      case 'area':
        return t('units-cat-area', { defaultValue: 'Area' });
      case 'data':
        return t('units-cat-data', { defaultValue: 'Digital storage' });
      case 'time':
        return t('units-cat-time', { defaultValue: 'Time' });
    }
  };

  const defs = UNITS[category];
  const label = (id: string) => {
    const def = defs.find((u) => u.id === id);
    if (!def) return id;
    const name = unitName(locale, def);
    return name === def.symbol ? def.symbol : `${name} (${def.symbol})`;
  };

  const changeCategory = (next: UnitCategory) => {
    const list = UNITS[next];
    setCategory(next);
    setFromId((list[0] as { id: string }).id);
    setToId((list[Math.min(1, list.length - 1)] as { id: string }).id);
    setSource('from');
  };

  const entered = Number(text);
  const valid = text.trim() !== '' && Number.isFinite(entered);
  const sourceId = source === 'from' ? fromId : toId;
  const otherId = source === 'from' ? toId : fromId;
  const converted = valid ? convertUnit(category, entered, sourceId, otherId) : Number.NaN;
  const fromValue = source === 'from' ? text : Number.isFinite(converted) ? String(converted) : '';
  const toValue = source === 'to' ? text : Number.isFinite(converted) ? String(converted) : '';

  const all = useMemo(
    () =>
      valid
        ? defs.map((u) => ({ id: u.id, value: convertUnit(category, entered, sourceId, u.id) }))
        : [],
    [valid, defs, category, entered, sourceId],
  );
  const fmt = (n: number) => new Intl.NumberFormat(locale, { maximumSignificantDigits: 12 }).format(n);

  const unitSelect = (id: string, onChange: (id: string) => void, aria: string) => (
    <Select aria-label={aria} value={id} onChange={(e) => onChange(e.target.value)}>
      {defs.map((u) => (
        <option key={u.id} value={u.id}>
          {label(u.id)}
        </option>
      ))}
    </Select>
  );

  return (
    <ToolFrame slug="units">
      <LabeledSelect
        label={t('units-category', { defaultValue: 'Convert' })}
        value={category}
        onChange={changeCategory}
        options={UNIT_CATEGORIES.map((c) => ({ value: c, label: categoryLabel(c) }))}
      />
      <div className="grid gap-4 sm:grid-cols-2">
        <div className="flex flex-col gap-2">
          <NumberField
            label={t('units-from', { defaultValue: 'From' })}
            value={fromValue}
            onChange={(v) => {
              setSource('from');
              setText(v);
            }}
            invalid={source === 'from' && text.trim() !== '' && !valid}
          />
          {unitSelect(fromId, setFromId, t('units-from-unit', { defaultValue: 'From unit' }))}
        </div>
        <div className="flex flex-col gap-2">
          <NumberField
            label={t('units-to', { defaultValue: 'To' })}
            value={toValue}
            onChange={(v) => {
              setSource('to');
              setText(v);
            }}
            invalid={source === 'to' && text.trim() !== '' && !valid}
          />
          {unitSelect(toId, setToId, t('units-to-unit', { defaultValue: 'To unit' }))}
        </div>
      </div>
      {all.length > 0 && (
        <ToolSection title={t('units-all', { defaultValue: 'In every {{category}} unit', category: categoryLabel(category).toLowerCase() })}>
          <div>
            {all.map((row) => (
              <ResultRow
                key={row.id}
                label={label(row.id)}
                value={fmt(row.value)}
                action={<CopyButton value={String(row.value)} />}
              />
            ))}
          </div>
        </ToolSection>
      )}
    </ToolFrame>
  );
}
