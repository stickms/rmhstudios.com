import { useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { NumberField } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { addPercent, beforePercentAdded, percentChange, percentOf, round, takePercent, whatPercent } from '@/lib/toolbox/percent';

function Pair({
  title,
  aLabel,
  bLabel,
  a,
  b,
  setA,
  setB,
  compute,
  suffix = '',
  resultLabel,
}: {
  title: string;
  aLabel: string;
  bLabel: string;
  a: string;
  b: string;
  setA: (v: string) => void;
  setB: (v: string) => void;
  compute: (a: number, b: number) => number;
  suffix?: string;
  resultLabel: ReactNode;
}) {
  const result = a.trim() !== '' && b.trim() !== '' ? round(compute(Number(a), Number(b))) : Number.NaN;
  const text = Number.isFinite(result) ? `${result}${suffix}` : '—';
  return (
    <ToolSection title={title}>
      <div className="grid gap-4 sm:grid-cols-2">
        <NumberField label={aLabel} value={a} onChange={setA} />
        <NumberField label={bLabel} value={b} onChange={setB} />
      </div>
      <ResultRow
        label={resultLabel}
        value={text}
        action={Number.isFinite(result) ? <CopyButton value={String(result)} /> : undefined}
      />
    </ToolSection>
  );
}

export function PercentTool() {
  const { t } = useTranslation('toolbox');
  const [of1, setOf1] = useState('15');
  const [of2, setOf2] = useState('240');
  const [is1, setIs1] = useState('30');
  const [is2, setIs2] = useState('120');
  const [ch1, setCh1] = useState('80');
  const [ch2, setCh2] = useState('100');
  const [ad1, setAd1] = useState('200');
  const [ad2, setAd2] = useState('10');
  const [bf1, setBf1] = useState('110');
  const [bf2, setBf2] = useState('10');
  const result = t('percent-result', { defaultValue: 'Result' });

  return (
    <ToolFrame slug="percent">
      <Pair
        title={t('percent-of', { defaultValue: 'A percentage of a number' })}
        aLabel={t('percent-percent', { defaultValue: 'Percent' })}
        bLabel={t('percent-number', { defaultValue: 'Of' })}
        a={of1}
        b={of2}
        setA={setOf1}
        setB={setOf2}
        compute={percentOf}
        resultLabel={result}
      />
      <Pair
        title={t('percent-what', { defaultValue: 'What percent one number is of another' })}
        aLabel={t('percent-part', { defaultValue: 'Number' })}
        bLabel={t('percent-whole', { defaultValue: 'Out of' })}
        a={is1}
        b={is2}
        setA={setIs1}
        setB={setIs2}
        compute={whatPercent}
        suffix="%"
        resultLabel={result}
      />
      <Pair
        title={t('percent-change', { defaultValue: 'Percent change' })}
        aLabel={t('percent-from', { defaultValue: 'From' })}
        bLabel={t('percent-to', { defaultValue: 'To' })}
        a={ch1}
        b={ch2}
        setA={setCh1}
        setB={setCh2}
        compute={percentChange}
        suffix="%"
        resultLabel={t('percent-change-result', { defaultValue: 'Change (negative is a decrease)' })}
      />
      <Pair
        title={t('percent-add', { defaultValue: 'Add a percentage' })}
        aLabel={t('percent-number', { defaultValue: 'Of' })}
        bLabel={t('percent-percent-add', { defaultValue: 'Percent to add (negative to take off)' })}
        a={ad1}
        b={ad2}
        setA={setAd1}
        setB={setAd2}
        compute={(v, p) => (p >= 0 ? addPercent(v, p) : takePercent(v, -p))}
        resultLabel={result}
      />
      <Pair
        title={t('percent-before', { defaultValue: 'The number before a percentage was added' })}
        aLabel={t('percent-total', { defaultValue: 'Total after' })}
        bLabel={t('percent-percent-added', { defaultValue: 'Percent that was added' })}
        a={bf1}
        b={bf2}
        setA={setBf1}
        setB={setBf2}
        compute={beforePercentAdded}
        resultLabel={result}
      />
    </ToolFrame>
  );
}
