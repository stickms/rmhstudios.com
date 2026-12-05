import { useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { Label } from '@/components/ui/label';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { useTicker } from '@/components/toolbox/useTicker';
import { cn } from '@/lib/utils';
import { PASSAGES, charStates, randomWords, typingResult } from '@/lib/toolbox/typing';

export function TypingTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [target, setTarget] = useState(PASSAGES[0] as string);
  const [typed, setTyped] = useState('');
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [finishedAt, setFinishedAt] = useState<number | null>(null);
  const now = useTicker(500, startedAt !== null && finishedAt === null);
  const field = useRef<HTMLTextAreaElement>(null);
  const states = useMemo(() => charStates(target, typed), [target, typed]);
  const end = finishedAt ?? now ?? startedAt ?? 0;
  const result = startedAt !== null && typed.length > 0 ? typingResult(target, typed, end - startedAt) : null;
  const one = (n: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(n);

  const onType = (value: string) => {
    const clipped = value.slice(0, target.length);
    const t0 = startedAt ?? (clipped ? Date.now() : null);
    if (startedAt === null && t0 !== null) setStartedAt(t0);
    setTyped(clipped);
    if (clipped.length >= target.length && finishedAt === null) setFinishedAt(Date.now());
  };

  const restart = (text: string) => {
    setTarget(text);
    setTyped('');
    setStartedAt(null);
    setFinishedAt(null);
    field.current?.focus();
  };
  // Random choices are made on a press, never on render, so the server and the browser agree on the first text.
  const newPassage = () => restart(PASSAGES[Math.floor(Math.random() * PASSAGES.length)] as string);
  const newWords = () => restart(randomWords(30, Math.random));

  return (
    <ToolFrame slug="typing">
      <p dir="ltr" className="t-prose font-mono leading-8" aria-label={t('typing-text', { defaultValue: 'Text to type' })}>
        {[...target].map((ch, i) => (
          <span
            key={i}
            className={cn(
              states[i] === 'correct' && 'text-site-text',
              states[i] === 'wrong' && 'text-site-danger underline',
              states[i] === 'current' && 'bg-site-bg-subtle underline',
              states[i] === 'pending' && 'text-site-text-muted',
            )}
          >
            {ch}
          </span>
        ))}
      </p>
      <div className="flex flex-col gap-2">
        <Label htmlFor="typing-input">{t('typing-input', { defaultValue: 'Type here' })}</Label>
        <Textarea
          id="typing-input"
          ref={field}
          value={typed}
          onChange={(e) => onType(e.target.value)}
          rows={3}
          readOnly={finishedAt !== null}
          spellCheck={false}
          autoComplete="off"
          autoCapitalize="off"
          autoCorrect="off"
          dir="ltr"
          className="font-mono"
        />
      </div>
      <div className="flex flex-wrap gap-2">
        <Button variant="default" onClick={newPassage}>
          {t('typing-new-passage', { defaultValue: 'New passage' })}
        </Button>
        <Button variant="default" onClick={newWords}>
          {t('typing-new-words', { defaultValue: 'Random words' })}
        </Button>
        <Button variant="default" onClick={() => restart(target)}>
          {t('typing-restart', { defaultValue: 'Try again' })}
        </Button>
      </div>
      {result && (
        <ToolSection title={finishedAt !== null ? t('typing-result', { defaultValue: 'Result' }) : t('typing-so-far', { defaultValue: 'So far' })}>
          <p className="t-title font-mono" aria-live="polite">
            {t('typing-wpm', { defaultValue: '{{wpm}} WPM', wpm: one(result.wpm) })}
          </p>
          <div>
            <ResultRow label={t('typing-accuracy', { defaultValue: 'Accuracy' })} value={`${one(result.accuracy)}%`} />
            <ResultRow label={t('typing-raw', { defaultValue: 'Raw speed (every key)' })} value={t('typing-wpm', { defaultValue: '{{wpm}} WPM', wpm: one(result.rawWpm) })} />
            <ResultRow label={t('typing-errors', { defaultValue: 'Mistakes' })} value={result.errors} />
          </div>
        </ToolSection>
      )}
    </ToolFrame>
  );
}
