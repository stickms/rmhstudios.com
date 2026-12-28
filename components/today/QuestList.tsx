import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { Check } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { claimQuestApi, type QuestView } from '@/lib/battlepass/battlepass.contract';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/toast';
import { refreshToday } from '@/lib/today.queries';

/** Where each quest is done. */
const PLACES: Record<string, { to: string; search?: Record<string, string> }> = {
  'd.post': { to: '/' },
  'd.like': { to: '/' },
  'd.comment': { to: '/' },
  'd.game': { to: '/games' },
  'd.study': { to: '/study' },
  'd.checkin': { to: '/progress', search: { tab: 'today' } },
  'w.posts': { to: '/' },
  'w.games': { to: '/games' },
  'w.likes': { to: '/' },
};

/** Quests as rules that ink in as they are done. */
export function QuestList({
  quests,
  xp = false,
}: {
  quests: readonly QuestView[];
  /** Say what each is worth in XP, where that is what the page is about. */
  xp?: boolean;
}) {
  const { t } = useTranslation('f-discovery');
  const fmt = useLocaleFormat();
  const queryClient = useQueryClient();
  const refusalText = useRefusalText();
  const [claiming, setClaiming] = useState<string | null>(null);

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
    <ul className="td-quests">
      {quests.map((q) => (
        <li key={q.id} className="td-quest" data-done={q.claimed || undefined}>
          <div className="td-quest__words">
            {q.id in PLACES && !q.completed ? (
              <Link {...(PLACES[q.id] as { to: string })} className="td-quest__name">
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
              {xp && (
                <span className="td-quest__worth">
                  {t('quest-worth', { defaultValue: '+{{xp}} XP', xp: fmt.number(q.xp) })}
                </span>
              )}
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
  );
}
