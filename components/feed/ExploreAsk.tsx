import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { Spinner } from '@/components/ui/spinner';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

import { AI_TIMEOUT_MS, api } from '@/lib/contract/client';
import { askFeedApi, aiSearchApi } from '@/lib/feed/compose-assist.contract';
import { Input } from '@/components/ui/input';
import { isolateText } from '@/lib/i18n/user-text';
import { Sparkles } from 'lucide-react';
/**
 * The Explore page's AI slot — one place, directly under the search field, in
 * two forms.
 *
 * Explore and Search used to be two destinations with one name, and each had
 * grown its own AI affordance: `/explore` had "Ask the feed" (a free-form
 * question, answered from the timeline) and `/search` had "Ask AI about …" (a
 * summary of the results you are looking at). Merging the pages could have put
 * both on screen at once, which reads as two competing answer boxes. They are
 * the same slot instead, because they are never wanted at the same moment: with
 * nothing typed there is no query to summarise, and with a query on screen the
 * question has already been asked in the field.
 *
 * Both are opt-in — a button press, not a keystroke — so neither spends a model
 * call while somebody is still typing.
 */
export function ExploreAsk({ query }: { query: string }) {
  return query ? <AskAboutQuery query={query} /> : <AskTheFeed />;
}

/** Shared shell so the two forms are visibly one feature in one place. */
function AskShell({ children }: { children: React.ReactNode }) {
  return <div className="pb-4">{children}</div>;
}

/** Shared answer body: the heading, the spinner, the error and the prose. */
function Answer({
  loading,
  error,
  answer,
  footer,
  onRetry,
  working,
}: {
  /**
   * What the request is actually doing while it waits. Labor illusion (Buell &
   * Norton, 2011): people value a result more when they can see the work that
   * went into it — so name the real steps, never invented ones.
   */
  working?: string;
  loading: boolean;
  error: boolean;
  answer: string | null;
  footer?: React.ReactNode;
  onRetry: () => void;
}) {
  const { t } = useTranslation('feed');
  // Steel M9: the answer (or the error) replaces "Reading the results…".
  const arrival = useArrival(!loading);

  return (
    <div className="border-t border-site-border pt-3">
      <div className="t-label mb-2">{t('ai-answer', { defaultValue: 'AI answer' })}</div>
      {loading ? (
        <div className="flex items-center gap-2 py-1 text-sm text-site-text-muted">
          <Spinner size={14} /> {working ?? t('ai-thinking', { defaultValue: 'Reading the results…' })}
        </div>
      ) : error ? (
        <p className={cn('text-sm text-site-text-muted', arrival)}>
          {t('ai-error', { defaultValue: 'Could not generate an answer. Try again.' })}{' '}
          <Button variant="ghost" size="sm" onClick={onRetry}>
            {t('retry', { defaultValue: 'Try again' })}
          </Button>
        </p>
      ) : (
        <div className={arrival}>
          <p className="whitespace-pre-wrap text-sm leading-relaxed text-site-text">{answer}</p>
          {footer}
        </div>
      )}
    </div>
  );
}

/**
 * No query: ask the feed a question of your own. Hidden from signed-out
 * visitors — the endpoint requires a session, so offering it would be a button
 * whose only outcome is a 401.
 */
function AskTheFeed() {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const [question, setQuestion] = useState('');
  const [answer, setAnswer] = useState<string | null>(null);
  const [sourceCount, setSourceCount] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState(false);
  const [open, setOpen] = useState(false);

  const ask = useCallback(async () => {
    const q = question.trim();
    if (q.length < 3) return;
    setLoading(true);
    setError(false);
    setAnswer(null);
    try {
      const data = await api(askFeedApi, { body: { question: q }, timeoutMs: AI_TIMEOUT_MS });
      setAnswer(typeof data.answer === 'string' ? data.answer : '');
      setSourceCount(typeof data.sourceCount === 'number' ? data.sourceCount : 0);
    } catch {
      setError(true);
    } finally {
      setLoading(false);
    }
  }, [question]);

  if (!session) return null;

  // At rest the slot is one quiet pill under the search capsule, not a second field stacked on it (Explore's head is
  // the search capsule, then the page); pressing it opens the question field.
  if (!open && answer === null && !loading && !error) {
    return (
      <AskShell>
        <Button variant="ghost" size="sm" onClick={() => setOpen(true)} aria-expanded={false} aria-controls="ask-feed">
          <Sparkles aria-hidden />
          {t('ask-the-feed', { defaultValue: 'Ask the feed' })}
        </Button>
      </AskShell>
    );
  }

  return (
    <AskShell>
      <label htmlFor="ask-feed" className="t-label mb-2 block">
        {t('ask-the-feed', { defaultValue: 'Ask the feed' })}
      </label>
      {/* `min-w-0` on the input and `shrink-0` on the button: a flex child's
          default min-width is its CONTENT, so this ~250px placeholder forced the
          row wider than its container and pushed the Ask button off screen at
          320px. Below 360px the two stack, where a full-width button is the
          better shape anyway. */}
      <div className="flex flex-col gap-2 min-[360px]:flex-row">
        <Input
     id="ask-feed"
     value={question}
     onChange={(e) => setQuestion(e.target.value)}
     onKeyDown={(e) => e.key === 'Enter' && ask()}
     placeholder={t('ask-placeholder', { defaultValue: "What's everyone talking about?" })}
     className="h-11 w-full min-w-0 flex-1"
     // Opened by the reader's own press, so the field takes the focus it was opened for.
     autoFocus
    />
        <Button
          variant="default"
          onClick={ask}
          loading={loading}
          disabled={question.trim().length < 3}
          className="h-11 shrink-0"
        >
          {t('ask-button', { defaultValue: 'Ask' })}
        </Button>
      </div>
      {(loading || error || answer !== null) && (
        <div className="mt-3">
          <Answer
            loading={loading}
            error={error}
            answer={answer}
            onRetry={ask}
            working={t('ai-working-feed', {
              defaultValue: 'Searching public posts for your question and reading up to 60 of them…',
            })}
            footer={
              sourceCount > 0 ? (
                <p className="mt-2 text-xs text-site-text-muted">
                  {t('ai-read-posts', {
                    count: sourceCount,
                    defaultValue_one: 'Written from {{count}} post',
                    defaultValue: 'Written from {{count}} posts',
                  })}
                </p>
              ) : null
            }
          />
        </div>
      )}
    </AskShell>
  );
}

/**
 * With a query: summarise the results below, grounded server-side in the same
 * corpus the tabs search.
 */
function AskAboutQuery({ query }: { query: string }) {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const [answer, setAnswer] = useState<string | null>(null);
  const [sourceCount, setSourceCount] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState(false);

  // The in-flight ask, aborted when the query changes (or the panel unmounts)
  // so a slow answer for the previous query never lands under the new one.
  const abortRef = useRef<AbortController | null>(null);

  // A new query invalidates any previous answer so the button reappears.
  useEffect(() => {
    abortRef.current?.abort();
    abortRef.current = null;
    setAnswer(null);
    setError(false);
    setLoading(false);
  }, [query]);
  useEffect(() => () => abortRef.current?.abort(), []);

  const ask = useCallback(async () => {
    abortRef.current?.abort();
    const abort = new AbortController();
    abortRef.current = abort;
    setLoading(true);
    setError(false);
    try {
      const data = await api(aiSearchApi, {
        body: { q: query },
        signal: abort.signal,
        timeoutMs: AI_TIMEOUT_MS,
      });
      if (abort.signal.aborted) return;
      setAnswer(typeof data.answer === 'string' ? data.answer : '');
      setSourceCount(typeof data.sourceCount === 'number' ? data.sourceCount : 0);
    } catch {
      if (!abort.signal.aborted) setError(true);
    } finally {
      if (abortRef.current === abort) {
        abortRef.current = null;
        setLoading(false);
      }
    }
  }, [query]);

  if (!session) return null;

  // The resting link's `dir="auto"`: an English fallback on an Arabic page keeps its quotes the right way round; the
  // query is isolated.
  return (
    <AskShell>
      {answer === null && !loading && !error ? (
        <Button variant="ghost" size="sm" onClick={ask}>
          <span className="truncate" dir="auto">
            {t('ask-ai-about', { query: isolateText(query), defaultValue: 'Ask AI about “{{query}}”' })}
          </span>
        </Button>
      ) : (
        <Answer
          loading={loading}
          error={error}
          answer={answer}
          onRetry={ask}
          footer={
            sourceCount > 0 ? (
              <p className="mt-2 text-xs text-site-text-muted">
                {t('ai-based-on', {
                  count: sourceCount,
                  defaultValue_one: 'Based on {{count}} result below', defaultValue: 'Based on {{count}} results below',
                })}
              </p>
            ) : null
          }
        />
      )}
    </AskShell>
  );
}
