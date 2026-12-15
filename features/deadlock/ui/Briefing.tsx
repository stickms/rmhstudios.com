/**
 * The daily briefing panel: today's (or the latest) AI-written briefing on the stack's games, with the past two weeks
 * a choice away. Labelled as AI-written, in a parody voice, every time it is shown.
 */
import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { deadlockBriefingApi } from '@features/deadlock/engine/deadlock.contract';
import type { StackOverview } from '@features/deadlock/engine/types';
import { useDlFormat } from './format';
import { stackQuery } from './queries';

export function BriefingPanel({ overview, isAdmin }: { overview: StackOverview; isAdmin: boolean }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const refusal = useRefusalText();
  const qc = useQueryClient();
  const [day, setDay] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const shown = overview.briefings.find((b) => b.day === day) ?? overview.briefing;

  async function rewrite() {
    setBusy(true);
    try {
      await api(deadlockBriefingApi, { timeoutMs: 60_000 });
      await qc.invalidateQueries({ queryKey: stackQuery().queryKey });
      setDay(null);
      toast.success(t('briefing-rewritten', { defaultValue: 'Briefing rewritten.' }));
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="dl-briefing" aria-labelledby="dl-briefing">
      <div className="dl-briefing__head">
        <h2 className="dl-h2" id="dl-briefing">
          {t('briefing-title', { defaultValue: 'Daily briefing' })}
          {shown && <small>{f.day(shown.day)}</small>}
        </h2>
        <div className="dl-briefing__tools">
          {overview.briefings.length > 1 && (
            <>
              <label className="dl-visually-hidden" htmlFor="dl-briefing-day">
                {t('briefing-day', { defaultValue: 'Briefing for' })}
              </label>
              <select
                id="dl-briefing-day"
                className="dl-select"
                value={shown?.day ?? ''}
                onChange={(e) => setDay(e.target.value)}
              >
                {overview.briefings.map((b) => (
                  <option key={b.day} value={b.day}>
                    {f.day(b.day)}
                  </option>
                ))}
              </select>
            </>
          )}
          {isAdmin && (
            <button type="button" className="dl-btn dl-btn--sm" onClick={rewrite} disabled={busy}>
              {busy
                ? t('briefing-writing', { defaultValue: 'Writing' })
                : t('briefing-rewrite', { defaultValue: 'Rewrite now' })}
            </button>
          )}
        </div>
      </div>
      {shown ? (
        <div className="dl-briefing__body dl-ink" key={shown.day + shown.updatedAt}>
          {shown.body
            .split(/\n{2,}|\n/)
            .filter((p) => p.trim())
            .map((p, i) => (
              <p key={i}>{p}</p>
            ))}
        </div>
      ) : (
        <p className="dl-briefing__body dl-muted">
          {t('briefing-none', {
            defaultValue: 'No briefing yet. The first one is written after the stack’s first games of the day.',
          })}
        </p>
      )}
      <p className="dl-briefing__note">
        {shown
          ? t('briefing-note', {
              defaultValue:
                'Written by AI from the day’s stored games, in a parody press-briefing voice. Updated {{when}}, and again as the day’s games come in.',
              when: f.relative(Math.floor(shown.updatedAt / 1000)),
            })
          : t('briefing-note-empty', {
              defaultValue: 'Written by AI from the day’s stored games, in a parody press-briefing voice.',
            })}
      </p>
    </section>
  );
}
