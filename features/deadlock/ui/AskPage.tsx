/**
 * `/deadlock/ask`: the build advisor. A member asks for a build, a counter or how to play into a hero; the server reads
 * the game-wide figures for the heroes named and the model answers from those alone. A suggested build comes back
 * checked against the game's items and can be saved to the member's builds or opened in the editor. The conversation
 * lives in the page only; nothing is kept but what the member saves.
 */
import { useRef, useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useSession } from '@/components/session/session-context';
import { deadlockAdvisorApi, deadlockCreateBuildApi } from '@features/deadlock/engine/deadlock.contract';
import { ADVISOR_LIMITS, type AdvisorAnswer, type AdvisorTurn } from '@features/deadlock/engine/advisor';
import { briefingBlocks } from '@features/deadlock/engine/briefing-format';
import type { BuildDraft } from '@features/deadlock/engine/build';
import { Loading } from './parts';
import { HeroIcon, useHeroName } from './assets';
import { useDlFormat } from './format';
import { HeroSelect } from './meta-parts';
import { AbilitySteps, PhaseList, SignInPanel, stashDraft } from './member-builds';

interface Exchange {
  question: string;
  answer: AdvisorAnswer;
}

export function AskPage() {
  const { t } = useTranslation('deadlock');
  const { data: session, isPending } = useSession();
  return (
    <>
      <h1 className="dl-title">{t('ask-title', { defaultValue: 'Ask the advisor' })}</h1>
      <p className="dl-lede">
        {t('ask-lede', {
          defaultValue:
            'Ask for a build, a counter or how to play into a hero. Every number in an answer comes from community match data since the last patch.',
        })}
      </p>
      {isPending ? (
        <Loading rows={2} />
      ) : !session?.user ? (
        <SignInPanel
          title={t('ask-signin-title', { defaultValue: 'Sign in to ask' })}
          body={t('ask-signin-body', {
            defaultValue: 'The advisor is for members, so each one gets a fair share of its time.',
          })}
          back="/deadlock/ask"
        />
      ) : (
        <Advisor />
      )}
    </>
  );
}

function Advisor() {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const refusal = useRefusalText();
  const [heroId, setHeroId] = useState<number | undefined>(undefined);
  const [question, setQuestion] = useState('');
  const [log, setLog] = useState<Exchange[]>([]);
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);

  const examples = [
    t('ask-ex-1', { defaultValue: 'What should I build on Haze?' }),
    t('ask-ex-2', { defaultValue: 'How do I counter Seven as Abrams?' }),
    t('ask-ex-3', { defaultValue: 'Which items beat a team with Lady Geist and Bebop?' }),
    t('ask-ex-4', { defaultValue: 'Which heroes are winning most right now?' }),
  ];

  async function ask(text: string) {
    const q = text.trim().slice(0, ADVISOR_LIMITS.question);
    if (!q || busy) return;
    setBusy(true);
    const history: AdvisorTurn[] = log.slice(-3).flatMap((x) => [
      { role: 'user' as const, content: x.question },
      { role: 'assistant' as const, content: x.answer.answer.slice(0, ADVISOR_LIMITS.turnChars) },
    ]);
    try {
      const answer = await api(deadlockAdvisorApi, {
        body: { question: q, heroId, history, locale: f.locale },
        timeoutMs: 120_000,
      });
      setLog((l) => [...l, { question: q, answer }]);
      setQuestion('');
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(false);
      box.current?.focus();
    }
  }

  return (
    <div className="dl-ask">
      {log.length > 0 && (
        <ol className="dl-ask__log" aria-live="polite">
          {log.map((x, i) => (
            <li key={i} className="dl-ask__turn">
              <p className="dl-ask__q">
                <span className="dl-visually-hidden">{t('ask-you', { defaultValue: 'You asked' })}</span>
                {x.question}
              </p>
              <Answer answer={x.answer} />
            </li>
          ))}
        </ol>
      )}
      {busy && <Loading rows={1} label={t('ask-thinking', { defaultValue: 'Reading the figures' })} />}

      <form
        className="dl-panel dl-ask__form"
        onSubmit={(e) => {
          e.preventDefault();
          void ask(question);
        }}
      >
        <div className="dl-field">
          <label className="dl-label" htmlFor="dl-ask-q">
            {log.length
              ? t('ask-follow', { defaultValue: 'Ask a follow-up' })
              : t('ask-question', { defaultValue: 'Your question' })}
          </label>
          <textarea
            ref={box}
            id="dl-ask-q"
            name="question"
            className="dl-input dl-textarea"
            rows={3}
            value={question}
            maxLength={ADVISOR_LIMITS.question}
            placeholder={t('ask-hint', { defaultValue: 'Build for Haze against Seven and Lady Geist' })}
            onChange={(e) => setQuestion(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
                e.preventDefault();
                void ask(question);
              }
            }}
          />
        </div>
        <div className="dl-form-row">
          <HeroSelect
            id="dl-ask-hero"
            label={t('ask-hero', { defaultValue: 'You play' })}
            value={heroId}
            onChange={setHeroId}
            allLabel={t('ask-hero-any', { defaultValue: 'Read it from the question' })}
          />
          <button type="submit" className="dl-btn dl-btn--brass" disabled={busy || !question.trim()}>
            {busy ? t('ask-asking', { defaultValue: 'Asking' }) : t('ask-go', { defaultValue: 'Ask' })}
          </button>
          {log.length > 0 && (
            <button type="button" className="dl-btn dl-btn--quiet" disabled={busy} onClick={() => setLog([])}>
              {t('ask-reset', { defaultValue: 'Start over' })}
            </button>
          )}
        </div>
        {log.length === 0 && (
          <div className="dl-chips" role="group" aria-label={t('ask-examples', { defaultValue: 'Example questions' })}>
            {examples.map((ex) => (
              <button key={ex} type="button" className="dl-chip" disabled={busy} onClick={() => void ask(ex)}>
                {ex}
              </button>
            ))}
          </div>
        )}
        <p className="dl-muted dl-ask__note">
          {t('ask-note', {
            defaultValue:
              'Answers can be wrong about how the game plays. Check a build against the hero’s page before you lean on it.',
          })}
        </p>
      </form>
    </div>
  );
}

function Answer({ answer }: { answer: AdvisorAnswer }) {
  const heroName = useHeroName();
  return (
    <div className="dl-panel dl-ask__a">
      {answer.heroes.length > 0 && (
        <p className="dl-ask__heroes">
          {answer.heroes.map((h) => (
            <span key={h} className="dl-who">
              <HeroIcon heroId={h} size="sm" />
              {heroName(h)}
            </span>
          ))}
        </p>
      )}
      <div className="dl-briefing__body">
        {briefingBlocks(answer.answer).map((b, i) =>
          b.kind === 'head' ? (
            <h3 key={i} className="dl-briefing__h">
              {b.text}
            </h3>
          ) : b.kind === 'list' ? (
            <ul key={i} className="dl-briefing__list">
              {b.items.map((item, j) => (
                <li key={j}>{item}</li>
              ))}
            </ul>
          ) : (
            <p key={i}>{b.text}</p>
          ),
        )}
      </div>
      {answer.build && <SuggestedBuild draft={answer.build} />}
    </div>
  );
}

function SuggestedBuild({ draft }: { draft: BuildDraft }) {
  const { t } = useTranslation('deadlock');
  const heroName = useHeroName();
  const refusal = useRefusalText();
  const qc = useQueryClient();
  const navigate = useNavigate();
  const [saved, setSaved] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function save() {
    setBusy(true);
    try {
      const b = await api(deadlockCreateBuildApi, { body: { draft, visibility: 'PRIVATE', source: 'advisor' } });
      setSaved(b.slug);
      toast.success(t('ask-saved', { defaultValue: 'Saved to your builds as private' }));
      void qc.invalidateQueries({ queryKey: ['deadlock', 'member-builds'] });
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="dl-ask__build" aria-label={t('ask-build', { defaultValue: 'Suggested build' })}>
      <header className="dl-build__head">
        <HeroIcon heroId={draft.heroId} />
        <div className="dl-build__who">
          <h3 className="dl-build__name">{draft.name}</h3>
          <p className="dl-build__meta">
            <span>{heroName(draft.heroId)}</span>
            <span>{t('ask-build', { defaultValue: 'Suggested build' })}</span>
          </p>
        </div>
      </header>
      <PhaseList phases={draft.phases} />
      <AbilitySteps heroId={draft.heroId} order={draft.abilityOrder} />
      <div className="dl-form-row">
        {saved ? (
          <button
            type="button"
            className="dl-btn dl-btn--brass"
            onClick={() => void navigate({ to: '/deadlock/b/$slug', params: { slug: saved } })}
          >
            {t('ask-open-saved', { defaultValue: 'Open the saved build' })}
          </button>
        ) : (
          <button type="button" className="dl-btn dl-btn--brass" disabled={busy} onClick={() => void save()}>
            {t('ask-save', { defaultValue: 'Save to my builds' })}
          </button>
        )}
        <button
          type="button"
          className="dl-btn"
          onClick={() => {
            stashDraft(draft);
            void navigate({ to: '/deadlock/editor', search: { draft: '1' } });
          }}
        >
          {t('ask-edit', { defaultValue: 'Change it in the editor' })}
        </button>
      </div>
    </section>
  );
}
