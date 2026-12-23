import { useId, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { Sparkles } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { AI_TIMEOUT_MS, api } from '@/lib/contract/client';
import { BINGO_AI_LIMITS } from '@/lib/toolbox/bingo-ai';
import { bingoAiApi } from '@/lib/toolbox/bingo-ai.contract';

/** Spare squares past a full card, so cards differ in what is on them and not only in where it sits. */
const SPARE = 12;

interface BingoAiHelperProps {
  items: readonly string[];
  /** Squares one card takes. */
  needed: number;
  onAnswer: (answer: { title: string; items: string[] }, mode: 'add' | 'replace') => void;
}

/** "Write squares about …": sends the topic, and for Add the list as it stands, only when a button is pressed. */
export function BingoAiHelper({ items, needed, onAnswer }: BingoAiHelperProps) {
  const { t } = useTranslation('toolbox');
  const { data: session } = useSession();
  const topicId = useId();
  const [topic, setTopic] = useState('');
  const [busy, setBusy] = useState<'add' | 'replace' | null>(null);
  const [failed, setFailed] = useState(false);
  const [added, setAdded] = useState(0);

  const ask = async (mode: 'add' | 'replace') => {
    setBusy(mode);
    setFailed(false);
    setAdded(0);
    const kept = mode === 'add' ? items : [];
    try {
      const answer = await api(bingoAiApi, {
        body: {
          topic: topic.trim(),
          count: Math.max(BINGO_AI_LIMITS.minCount, Math.min(BINGO_AI_LIMITS.maxCount, needed + SPARE - kept.length)),
          existing: kept.length
            ? kept.filter((s) => s.length <= BINGO_AI_LIMITS.item).slice(0, BINGO_AI_LIMITS.existing)
            : undefined,
        },
        timeoutMs: AI_TIMEOUT_MS,
      });
      onAnswer(answer, mode);
      setAdded(answer.items.length);
    } catch {
      setFailed(true);
    } finally {
      setBusy(null);
    }
  };

  const ready = topic.trim().length >= 3 && busy === null;

  return (
    <div className="flex flex-col gap-3 border-t border-site-border pt-5">
      <h3 className="flex items-center gap-2 text-sm font-semibold">
        <Sparkles aria-hidden className="size-4 text-site-accent" />
        {t('bingo-ai', { defaultValue: 'Write squares with AI' })}
      </h3>
      {!session ? (
        <p className="t-body text-site-text-muted">
          <Link to="/login" className="underline">
            {t('bingo-ai-sign-in', { defaultValue: 'Sign in' })}
          </Link>{' '}
          {t('bingo-ai-sign-in-rest', { defaultValue: 'to have the AI helper fill the list from a topic.' })}
        </p>
      ) : (
        <form
          className="flex flex-col gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            if (ready) void ask(items.length ? 'add' : 'replace');
          }}
        >
          <Label htmlFor={topicId}>{t('bingo-ai-topic', { defaultValue: 'Topic' })}</Label>
          <Input
            id={topicId}
            dir="auto"
            value={topic}
            onChange={(e) => setTopic(e.target.value)}
            maxLength={BINGO_AI_LIMITS.topic}
            autoComplete="off"
            placeholder={t('bingo-ai-placeholder', { defaultValue: 'A family road trip with two small children' })}
          />
          <div className="flex flex-wrap gap-2">
            {items.length > 0 ? (
              <>
                <Button type="submit" variant="primary" loading={busy === 'add'} disabled={!ready}>
                  <Sparkles aria-hidden />
                  {t('bingo-ai-add', { defaultValue: 'Add squares' })}
                </Button>
                <Button
                  type="button"
                  variant="default"
                  loading={busy === 'replace'}
                  disabled={!ready}
                  onClick={() => void ask('replace')}
                >
                  {t('bingo-ai-replace', { defaultValue: 'Replace the list' })}
                </Button>
              </>
            ) : (
              <Button type="submit" variant="primary" loading={busy !== null} disabled={!ready}>
                <Sparkles aria-hidden />
                {t('bingo-ai-write', { defaultValue: 'Write squares' })}
              </Button>
            )}
          </div>
          <p className="t-meta">
            {t('bingo-ai-privacy', {
              defaultValue:
                'Your topic, and your list when adding to it, go to our AI service when you press a button. Nothing is sent otherwise.',
            })}
          </p>
          {failed && (
            <FieldError>
              {t('bingo-ai-error', {
                defaultValue: 'The AI helper could not write any squares. Reword the topic, or try again shortly.',
              })}
            </FieldError>
          )}
          <p className="t-body empty:hidden" role="status">
            {added > 0 &&
              t('bingo-ai-added', {
                defaultValue_one: 'Added {{count}} square. Edit the list as you like.',
                defaultValue: 'Added {{count}} squares. Edit the list as you like.',
                count: added,
              })}
          </p>
        </form>
      )}
    </div>
  );
}
