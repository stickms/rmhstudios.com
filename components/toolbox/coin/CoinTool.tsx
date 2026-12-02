import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Tabs } from '@/components/ui/tabs';
import { CopyButton } from '@/components/ui/copy-button';
import { NumberField } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { decide, flipCoins, randomNumbers, tally, type Answer, type Side } from '@/lib/toolbox/coin';

type Mode = 'coin' | 'yesno' | 'number';

export function CoinTool() {
  const { t } = useTranslation('toolbox');
  const [mode, setMode] = useState<Mode>('coin');
  // Every result is made in a handler, never on render, so the server's markup and the browser's agree.
  const [flips, setFlips] = useState<Side[] | null>(null);
  const [count, setCount] = useState('1');
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [maybe, setMaybe] = useState(false);
  const [min, setMin] = useState('1');
  const [max, setMax] = useState('100');
  const [howMany, setHowMany] = useState('1');
  const [unique, setUnique] = useState(false);
  const [numbers, setNumbers] = useState<number[] | null>(null);
  const [numberError, setNumberError] = useState<'range' | 'count' | 'unique' | null>(null);

  const side = (s: Side) => (s === 'heads' ? t('coin-heads', { defaultValue: 'Heads' }) : t('coin-tails', { defaultValue: 'Tails' }));
  const stats = flips ? tally(flips) : null;

  const draw = () => {
    const r = randomNumbers(Number(min), Number(max), Number(howMany), unique);
    if (r.ok) {
      setNumbers(r.numbers);
      setNumberError(null);
    } else {
      setNumbers(null);
      setNumberError(r.reason);
    }
  };

  return (
    <ToolFrame slug="coin">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('coin-mode', { defaultValue: 'What to decide' })}
        tabs={[
          { id: 'coin', label: t('coin-tab-coin', { defaultValue: 'Coin flip' }) },
          { id: 'yesno', label: t('coin-tab-yesno', { defaultValue: 'Yes or no' }) },
          { id: 'number', label: t('coin-tab-number', { defaultValue: 'Random number' }) },
        ]}
      />
      {mode === 'coin' && (
        <>
          <NumberField label={t('coin-count', { defaultValue: 'How many flips' })} value={count} onChange={setCount} min={1} max={1000} step="1" />
          <div>
            <Button variant="primary" onClick={() => setFlips(flipCoins(Number(count) || 1))}>
              {t('coin-flip', { defaultValue: 'Flip' })}
            </Button>
          </div>
          {flips && stats && (
            <ToolSection title={t('coin-result', { defaultValue: 'Result' })}>
              {flips.length === 1 ? (
                <p className="t-title" aria-live="polite">
                  {side(flips[0] as Side)}
                </p>
              ) : (
                <>
                  <div aria-live="polite">
                    <ResultRow label={t('coin-heads', { defaultValue: 'Heads' })} value={stats.heads} />
                    <ResultRow label={t('coin-tails', { defaultValue: 'Tails' })} value={stats.tails} />
                    <ResultRow label={t('coin-run', { defaultValue: 'Longest streak' })} value={stats.longestRun} />
                  </div>
                  <p dir="ltr" className="break-words font-mono text-sm">
                    {flips.slice(0, 200).map((f) => (f === 'heads' ? 'H' : 'T')).join(' ')}
                    {flips.length > 200 ? ' …' : ''}
                  </p>
                </>
              )}
            </ToolSection>
          )}
        </>
      )}
      {mode === 'yesno' && (
        <>
          <ToolSwitch label={t('coin-maybe', { defaultValue: 'Allow “maybe”' })} checked={maybe} onCheckedChange={setMaybe} />
          <div>
            <Button variant="primary" onClick={() => setAnswer(decide(maybe))}>
              {t('coin-decide', { defaultValue: 'Decide for me' })}
            </Button>
          </div>
          {answer && (
            <p className="t-title" aria-live="polite">
              {answer === 'yes' ? t('coin-yes', { defaultValue: 'Yes' }) : answer === 'no' ? t('coin-no', { defaultValue: 'No' }) : t('coin-maybe-answer', { defaultValue: 'Maybe' })}
            </p>
          )}
        </>
      )}
      {mode === 'number' && (
        <>
          <div className="grid gap-4 sm:grid-cols-3">
            <NumberField label={t('num-min', { defaultValue: 'From' })} value={min} onChange={setMin} step="1" />
            <NumberField label={t('num-max', { defaultValue: 'To (included)' })} value={max} onChange={setMax} step="1" />
            <NumberField label={t('num-count', { defaultValue: 'How many' })} value={howMany} onChange={setHowMany} min={1} max={1000} step="1" />
          </div>
          <ToolSwitch label={t('num-unique', { defaultValue: 'No repeats' })} checked={unique} onCheckedChange={setUnique} />
          <div>
            <Button variant="primary" onClick={draw}>
              {t('num-draw', { defaultValue: 'Draw' })}
            </Button>
          </div>
          {numberError && (
            <FieldError>
              {numberError === 'range'
                ? t('num-error-range', { defaultValue: 'Enter whole numbers with the first no larger than the second.' })
                : numberError === 'count'
                  ? t('num-error-count', { defaultValue: 'Draw between 1 and 1,000 numbers.' })
                  : t('num-error-unique', { defaultValue: 'There are not enough different numbers in that range.' })}
            </FieldError>
          )}
          {numbers && (
            <ToolSection title={t('num-result', { defaultValue: 'Result' })} action={<CopyButton value={numbers.join(', ')} />}>
              <p className={numbers.length === 1 ? 't-title font-mono' : 'break-words font-mono text-sm'} dir="ltr" aria-live="polite">
                {numbers.join(', ')}
              </p>
            </ToolSection>
          )}
        </>
      )}
    </ToolFrame>
  );
}
