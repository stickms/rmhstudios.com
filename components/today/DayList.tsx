import type { ReactNode } from 'react';
import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { Check } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { deskModeText } from '@/components/daily-puzzles/mode-labels';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { claimQuestApi, type QuestView } from '@/lib/battlepass/battlepass.contract';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/toast';
import type { TodaySummary } from '@/lib/today.contract';
import { refreshToday } from '@/lib/today.queries';

/** A mark for each daily puzzle, drawn from what you do in it. 32 units, in the ink around it. */
const MARKS: Record<string, ReactNode> = {
  'lights-out': (
    <>
      {[8, 16, 24].flatMap((y, r) =>
        [8, 16, 24].map((x, c) => (
          <circle key={`${x}${y}`} cx={x} cy={y} r={2.6} fill={(r + c) % 2 ? 'none' : 'currentColor'} />
        )),
      )}
    </>
  ),
  alibi: (
    <>
      <circle cx={16} cy={16} r={10} />
      <path d="M16 9.5V16l4.5 3" />
    </>
  ),
  spectrum: <path d="M6.5 25v-4M11.25 25v-7.5M16 25V14M20.75 25V10.5M25.5 25V7" />,
  outcast: (
    <>
      <circle cx={10.5} cy={10.5} r={4} />
      <circle cx={21.5} cy={10.5} r={4} />
      <circle cx={10.5} cy={21.5} r={4} />
      <rect x={17.5} y={17.5} width={8} height={8} fill="currentColor" />
    </>
  ),
  chainlink: (
    <>
      <rect x={5} y={12} width={13} height={8} rx={4} />
      <rect x={14} y={12} width={13} height={8} rx={4} />
    </>
  ),
  impostor: (
    <>
      <path d="M6 11c3-2 17-2 20 0 0 7-3 11-6.5 11-2 0-2.5-2-3.5-2s-1.5 2-3.5 2C9 22 6 18 6 11Z" />
      <path d="M10.5 14.5h3M18.5 14.5h3" />
    </>
  ),
  globeset: (
    <>
      <circle cx={16} cy={16} r={10} />
      <path d="M6 16h20M16 6c-6 5.5-6 14.5 0 20M16 6c6 5.5 6 14.5 0 20" />
    </>
  ),
};

/** Where each daily quest is done. The check-in has none: the pad above it is where it is done. */
const PLACES: Record<string, string> = {
  'd.post': '/',
  'd.like': '/',
  'd.comment': '/',
  'd.game': '/games',
  'd.study': '/study',
};

/** What is left of the day: the seven puzzles as marks, and the quests as rules that fill in as they are done. */
export function DayList({ puzzles, quests }: { puzzles: TodaySummary['puzzles']; quests: readonly QuestView[] }) {
  const { t } = useTranslation(['f-discovery', 'c-daily-puzzles']);
  const fmt = useLocaleFormat();
  const queryClient = useQueryClient();
  const refusalText = useRefusalText();
  const [claiming, setClaiming] = useState<string | null>(null);
  const names = deskModeText(t);
  const solved = puzzles.filter((p) => p.done).length;
  const shown = quests.filter((q) => q.period === 'daily' && (q.id in PLACES || q.completed));

  const claim = async (id: string) => {
    setClaiming(id);
    try {
      await api(claimQuestApi, { params: { id } });
      void refreshToday(queryClient);
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('quest-claim-failed', { defaultValue: 'That claim did not reach us. Try again.' }));
    } finally {
      setClaiming(null);
    }
  };

  return (
    <>
      <section className="td-block" aria-labelledby="td-puzzles-title">
        <div className="td-block__head">
          <h2 className="t-heading" id="td-puzzles-title">
            {t('today-puzzles-title', { defaultValue: 'Seven puzzles' })}
          </h2>
          <span className="t-meta">{t('today-puzzles-solved', { defaultValue: '{{done}} of {{all}} solved', done: fmt.number(solved), all: fmt.number(puzzles.length) })}</span>
        </div>
        <ul className="td-puzzles">
          {puzzles.map((p) => (
            <li key={p.mode}>
              <Link to={`/daily/${p.mode}` as string} className="td-puzzle" data-done={p.done || undefined}>
                <span className="td-puzzle__tile">
                  <svg viewBox="0 0 32 32" aria-hidden="true">
                    {MARKS[p.mode]}
                  </svg>
                  {p.done && <Check className="td-puzzle__check" aria-hidden />}
                </span>
                <span className="td-puzzle__name">{names[p.mode]?.title ?? p.mode}</span>
                {p.done && <span className="sr-only">{t('today-solved', { defaultValue: 'Solved' })}</span>}
              </Link>
            </li>
          ))}
        </ul>
      </section>
      {shown.length > 0 && (
        <section className="td-block" aria-labelledby="td-quests-title">
          <h2 className="t-heading" id="td-quests-title">
            {t('today-quests-title', { defaultValue: 'Quests' })}
          </h2>
          <ul className="td-quests">
            {shown.map((q) => (
              <li key={q.id} className="td-quest" data-done={q.claimed || undefined}>
                <div className="td-quest__words">
                  {q.id in PLACES && !q.completed ? (
                    <Link to={PLACES[q.id]!} className="td-quest__name">
                      {q.name}
                    </Link>
                  ) : (
                    <span className="td-quest__name">{q.name}</span>
                  )}
                  <span className="t-body text-site-text-muted">{q.description}</span>
                </div>
                {q.claimed ? (
                  <span className="td-quest__end">
                    <Check aria-hidden />
                    {t('today-quest-claimed', { defaultValue: 'Claimed' })}
                  </span>
                ) : q.completed ? (
                  <Button size="sm" loading={claiming === q.id} onClick={() => void claim(q.id)}>
                    {t('today-quest-claim', {
                      defaultValue_one: 'Claim {{formatted}} coin',
                      defaultValue_other: 'Claim {{formatted}} coins',
                      count: q.coins,
                      formatted: fmt.number(q.coins),
                    })}
                  </Button>
                ) : (
                  <span className="td-quest__end">
                    {fmt.number(Math.min(q.progress, q.target))}/{fmt.number(q.target)}
                  </span>
                )}
                <span
                  className="td-quest__rule"
                  style={{ '--done': Math.min(1, q.progress / q.target) } as React.CSSProperties}
                  aria-hidden="true"
                />
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
