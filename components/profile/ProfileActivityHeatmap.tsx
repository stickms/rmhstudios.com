import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { HEATMAP_WEEKS, heatLevel, postingStreaks, windowDays } from '@/lib/profile/activity';
import { api } from '@/lib/contract/client';
import { getProfileActivityApi } from '@/lib/profile/profile-extras.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

/** Opacity of the accent per shade; 0 is the empty-cell wash. */
// Ink, not the accent (the accent is for links, tags, the live dot and focus only): poured at five strengths, the empty
// day the ground's own pool-2.
// The empty day is the faintest pour, so the grid reads as a few marks on the pool rather than a checkerboard.
const LEVEL_MIX = [5, 22, 42, 66, 90] as const;

/**
 * Posts-per-day grid for a profile (last 26 weeks). Decorative cells are
 * aria-hidden; the summary line carries the information for assistive tech.
 */
export default function ProfileActivityHeatmap({
  userId,
  initial,
}: {
  userId: string;
  /** The grid's data from the profile route loader: drawn on the first paint, with no fetch. */
  initial?: { days: Record<string, number>; total: number } | null;
}) {
  const { t } = useTranslation('feed');
  const [data, setData] = useState<{
    days: Record<string, number>;
    total: number;
  } | null>(initial ?? null);
  const arrival = useArrival(data !== null);
  const seeded = initial != null;

  useEffect(() => {
    if (seeded) return;
    let active = true;
    api(getProfileActivityApi, {
      params: {
        id: userId,
      },
      retries: 0,
    })
      .then((json) => {
        if (active && json && typeof json.days === 'object') setData(json);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [userId, seeded]);

  const { weeks, streaks } = useMemo(() => {
    if (!data)
      return {
        weeks: [],
        streaks: {
          current: 0,
          longest: 0,
        },
      };
    const days = windowDays(data.days, new Date());
    const max = Math.max(0, ...days.map((d) => d.count));
    const cols: Array<
      Array<{
        date: string;
        count: number;
        level: number;
      }>
    > = [];
    for (let i = 0; i < days.length; i += 7) {
      cols.push(
        days.slice(i, i + 7).map((d) => ({
          ...d,
          level: heatLevel(d.count, max),
        })),
      );
    }
    return {
      weeks: cols,
      streaks: postingStreaks(days),
    };
  }, [data]);

  if (!data || data.total === 0) return null;

  return (
    <section
      data-slot="profile-activity"
      className={cn('lq-activity', arrival)}
      aria-label={t('activity-title', {
        defaultValue: 'Posting activity',
      })}
    >
      <p className="lq-activity__line">
        {t('activity-summary', {
          count: Number(HEATMAP_WEEKS),
          defaultValue_one: 'Posts in the last {{weeks}} week: {{total}}',
          defaultValue: 'Posts in the last {{weeks}} weeks: {{total}}',
          total: data.total,
          weeks: HEATMAP_WEEKS,
        })}
      </p>
      {streaks.longest > 1 ? (
        <p className="lq-activity__line">
          {t('activity-streak', {
            defaultValue: 'Current streak: {{current}} days · Longest: {{longest}} days',
            current: streaks.current,
            longest: streaks.longest,
          })}
        </p>
      ) : null}
      <div aria-hidden className="lq-activity__chart">
        <div
          className="lq-activity__grid"
          style={{
            gridTemplateColumns: `repeat(${weeks.length || 1}, minmax(0, 14px))`,
          }}
        >
          {weeks.map((week, wi) => (
            <div key={wi} className="grid gap-0.5">
              {week.map((cell) => (
                <div
                  key={cell.date}
                  className="lq-activity__cell aspect-square w-full"
                  style={{
                    background: `color-mix(in oklab, var(--site-text) ${LEVEL_MIX[cell.level]}%, transparent)`,
                  }}
                  title={`${cell.date}: ${cell.count}`}
                />
              ))}
            </div>
          ))}
        </div>
        <div className="lq-activity__legend">
          <span>
            {t('activity-legend-less', {
              defaultValue: 'Less',
            })}
          </span>
          {LEVEL_MIX.map((mix) => (
            <span
              key={mix}
              className="lq-activity__cell size-2.5"
              style={{
                background: `color-mix(in oklab, var(--site-text) ${mix}%, transparent)`,
              }}
            />
          ))}
          <span>
            {t('activity-legend-more', {
              defaultValue: 'More',
            })}
          </span>
        </div>
      </div>
    </section>
  );
}
