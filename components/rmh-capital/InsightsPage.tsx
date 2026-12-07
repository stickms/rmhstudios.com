/**
 * RMH Capital, letters and insights. x is the date a piece was published, newest first: every piece sits at its own
 * date on the axis, month ticks along the foot, and the rail prints the date under the marker. The headline's size
 * follows the piece's reading time, the way a front page ranks its stories. Filtering by subject is a client nicety:
 * the server renders every piece, and each one opens its own page.
 */
import { useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { formatDate } from '@/lib/core/format';
import { useAxes } from './chrome/axes';
import { INSIGHT_CATEGORIES, INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import type { InsightCategory } from './content/insights';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { SatireNotice } from './ui/SatireNotice';

const DAY = 86_400_000;
/** The axis value of a date: whole days since 1970 (UTC). */
const dayOf = (iso: string) => Math.floor(Date.parse(`${iso}T00:00:00Z`) / DAY);
/** How much room a piece gets: the longer the read, the larger the headline. */
const weightOf = (minutes: number) => (minutes >= 8 ? 'major' : minutes >= 6 ? 'mid' : 'brief');

export default function InsightsPage() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const [shelf, setShelf] = useState<InsightCategory | 'all'>('all');
  const all = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((a, b) => b.iso.localeCompare(a.iso));
  const shown = all.filter((a) => shelf === 'all' || a.category === shelf);
  /** Said to a screen reader after a filter is chosen: the list changes far from the chip that changed it. */
  const [announce, setAnnounce] = useState(false);
  const choose = (next: InsightCategory | 'all') => {
    setShelf(next);
    setAnnounce(true);
  };
  const result = !announce
    ? ''
    : shown.length === 0
      ? t('hb-ins-empty', { defaultValue: 'Nothing on this shelf yet.' })
      : shelf === 'all'
        ? t('ax-insights-result-all', {
            count: shown.length,
            defaultValue_one: '{{count}} piece, all subjects.',
            defaultValue: '{{count}} pieces, all subjects.',
          })
        : t('ax-insights-result', {
            count: shown.length,
            shelf: categoryLabel(t, shelf),
            defaultValue_one: '{{count}} piece in {{shelf}}.',
            defaultValue: '{{count}} pieces in {{shelf}}.',
          });

  const lng = i18n?.language || 'en';
  const readout = (x: number) =>
    formatDate(Math.round(x) * DAY, lng, { year: 'numeric', month: 'long', day: 'numeric', timeZone: 'UTC' });
  const monthOf = (iso: string) => formatDate(`${iso}T00:00:00Z`, lng, { year: 'numeric', month: 'long', timeZone: 'UTC' });

  const newest = dayOf(all[0]!.iso);
  let lastMonth = '';

  return (
    <Tape axis={{ label: axes.insights, readout }}>
      <Panel
        size="lead"
        className="rc-ins-lead"
        labelledBy="rc-ins-title"
        tick={t('ax-insights-tick-lead', { defaultValue: 'Newest' })}
        x={newest}
      >
        <h1 id="rc-ins-title" className="rc-t-display rc-shift rc-ins-h1">
          {t('hb-ins-title', { defaultValue: 'Letters and insights.' })}
        </h1>
        <div className="rc-ins-intro">
          <p className="rc-t-body">
            {t('hb-ins-lede', {
              defaultValue:
                'The Chair’s letters to our partners, and notes from the teams doing the work. We do not publish forecasts. We publish how we work, and why.',
            })}
          </p>
          <p className="rc-t-small rc-ins-how">
            {t('ax-insights-how', {
              defaultValue:
                'Newest first. Each piece sits at the date it was published, and the longer the read, the larger its headline.',
            })}
          </p>
        </div>
        <div
          className="rc-ins-shelves rc-end"
          role="group"
          aria-label={t('hb-ins-shelves', { defaultValue: 'Filter by subject' })}
        >
          <button type="button" className="rc-ins-chip" aria-pressed={shelf === 'all'} onClick={() => choose('all')}>
            {t('hb-ins-all', { defaultValue: 'All' })}
          </button>
          {INSIGHT_CATEGORIES.map((c) => (
            <button
              key={c}
              type="button"
              className="rc-ins-chip"
              aria-pressed={shelf === c}
              onClick={() => choose(c)}
            >
              {categoryLabel(t, c)}
            </button>
          ))}
        </div>
        <p className="rc-visually-hidden" role="status">
          {result}
        </p>
      </Panel>

      {shown.length === 0 ? (
        <Panel size="auto" tick={t('ax-insights-tick-empty', { defaultValue: 'Nothing here' })}>
          <p className="rc-t-title rc-ins-empty">{t('hb-ins-empty', { defaultValue: 'Nothing on this shelf yet.' })}</p>
        </Panel>
      ) : null}

      {shown.map((a) => {
        const month = a.iso.slice(0, 7);
        const tick = month === lastMonth ? undefined : monthOf(a.iso);
        lastMonth = month;
        const style = { '--rc-ins-mag': Math.min(1, a.minutes / 9) } as CSSProperties;
        return (
          <Panel
            key={a.slug}
            as="article"
            size="auto"
            x={dayOf(a.iso)}
            tick={tick}
            stop
            labelledBy={`rc-ins-${a.slug}`}
            className={`rc-ins-piece rc-ins-piece--${weightOf(a.minutes)}`}
            style={style}
          >
            <h2 id={`rc-ins-${a.slug}`} className="rc-ins-title">
              <CapLink to={`/rmh-capital/insights/${a.slug}`} className="rc-ins-link">
                {a.title}
              </CapLink>
            </h2>
            <p className="rc-ins-dek">{a.dek}</p>
            <p className="rc-ins-meta rc-t-small">
              <time dateTime={a.iso}>{a.date}</time>
              <span className="rc-ins-cat">{categoryLabel(t, a.category)}</span>
            </p>
            <p className="rc-ins-by rc-t-small rc-end">
              <span className="rc-ins-author">{a.author.name}</span>
              <span className="rc-ins-role">{a.author.title}</span>
              <span className="rc-ins-min">{t('hb-ins-minutes', { defaultValue: '{{n}} min read', n: a.minutes })}</span>
            </p>
          </Panel>
        );
      })}

      <Panel
        size="read"
        tone="tint"
        className="rc-ins-close"
        tick={t('ax-insights-tick-close', { defaultValue: 'Next letter' })}
        labelledBy="rc-ins-close-title"
      >
        <h2 id="rc-ins-close-title" className="rc-t-title">
          {t('hb-ins-close', { defaultValue: 'Want the letter when it is written?' })}
        </h2>
        <p className="rc-t-body rc-ins-close-line">
          {t('hb-ins-close-line', {
            defaultValue: 'Partners and clients receive the Chair’s letter on the first of December. Ask us to add you.',
          })}
        </p>
        <div className="rc-actions">
          <Cta to="/rmh-capital/contact" search={{ type: 'General Inquiry' }}>
            {t('hb-ins-close-cta', { defaultValue: 'Ask for the letter' })}
          </Cta>
        </div>
        <SatireNotice className="rc-end" />
      </Panel>
    </Tape>
  );
}
