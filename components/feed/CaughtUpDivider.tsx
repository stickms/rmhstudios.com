import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { SpineItem } from '@/components/ui/spine';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

/**
 * The feed's ripple (Meniscus, direction "Caught-up"): a drop landing in still water, three concentric hairline rings
 * (120 / 80 / 44px at 6 / 11 / 20% ink) around a 12px ink droplet. Static: nothing moves, so it costs one paint. `one`
 * draws a single ring (an empty feed); `dashed` draws it broken (an error), so the two never read as the same state.
 */
export function Ripple({ rings = 3, dashed = false }: { rings?: 1 | 3; dashed?: boolean }) {
  return (
    <span className="lq-ripple" data-rings={rings} data-dashed={dashed || undefined} aria-hidden>
      <i />
      {rings === 3 ? (
        <>
          <i />
          <i />
        </>
      ) : null}
      <b />
    </span>
  );
}

/**
 * "9:12 AM" (or "09:12" where the locale keeps a 24-hour clock) today, "Mon 9:12 AM" within the week, else the date:
 * when the previous visit ended, in the reader's locale. `hour: 'numeric'`, so a 12-hour clock has no leading zero.
 */
export function useVisitTime(since: string | null): string | null {
  const fmt = useLocaleFormat();
  if (!since) return null;
  const at = new Date(since);
  if (Number.isNaN(at.getTime())) return null;
  const now = new Date();
  const sameDay = at.toDateString() === now.toDateString();
  const withinWeek = now.getTime() - at.getTime() < 6 * 24 * 3600_000;
  if (sameDay) return fmt.time(at, { hour: 'numeric', minute: '2-digit' });
  if (withinWeek) return fmt.dateTime(at, { weekday: 'short', hour: 'numeric', minute: '2-digit' });
  return fmt.date(at, { day: 'numeric', month: 'short' });
}

/**
 * "Since your visit at 9:12 AM · 14 new posts": the one line the head and the divider share (spec decisions 4 and 8).
 * One sentence in one key, so a language can put the count before the time. Drawn only when there is something new
 * since a visit whose time is known: "Since your visit" with nothing after it says nothing.
 */
export function VisitLine({ since, newCount, className }: { since: string | null; newCount: number; className?: string }) {
  const { t } = useTranslation('f-feed-plus');
  const fmt = useLocaleFormat();
  const time = useVisitTime(since);
  if (!time || newCount < 1) return null;
  // Isolated (FSI … PDI): an Arabic "05:24 ص" inside an English line, or the reverse, keeps its own order and does not
  // pull the count after it into its run.
  return (
    <p className={className}>
      {t('visit-line', {
        when: `\u2068${time}\u2069`,
        count: newCount,
        formatted: fmt.number(newCount),
        defaultValue_one: 'Since your visit at {{when}} · {{formatted}} new post',
        defaultValue_other: 'Since your visit at {{when}} · {{formatted}} new posts',
      })}
    </p>
  );
}

/**
 * X7: drawn in the home timeline where the previous visit's posts begin, with the older posts continuing below it.
 * Scrolling past it means everything new has been seen. It is the feed's peak-end moment (Kahneman), so it is designed:
 * the ripple, "You're all caught up" and the visit line. A separator (it is not a post), named for a screen reader.
 */
export function CaughtUpDivider({ since = null, newCount = 0 }: { since?: string | null; newCount?: number }) {
  const { t } = useTranslation('f-feed-plus');
  return (
    <SpineItem
      dot={false}
      className="lq-caught"
      role="separator"
      aria-label={t('caught-up-aria', { defaultValue: 'You are caught up. Older posts follow.' })}
    >
      <Ripple />
      <span className="lq-caught__title">{t('caught-up', { defaultValue: "You're all caught up" })}</span>
      <VisitLine since={since} newCount={newCount} className="lq-caught__line" />
      {/* The boundary, not an ending: a hairline label says the column goes on. */}
      <span className="lq-caught__earlier" aria-hidden>
        {t('caught-up-earlier', { defaultValue: 'Earlier posts' })}
      </span>
    </SpineItem>
  );
}

/** The true end of the feed (no more pages): a quiet ripple, so the column ends on purpose instead of just stopping. */
export function FeedEnd() {
  const { t } = useTranslation('f-feed-plus');
  return (
    <div className="lq-caught lq-caught--end" role="status">
      <Ripple />
      <span className="lq-caught__title">{t('feed-end', { defaultValue: "That's everything for now" })}</span>
      <p className="lq-caught__line">{t('feed-end-line', { defaultValue: 'New posts will land at the top.' })}</p>
    </div>
  );
}

/**
 * The feed's empty and error states, in the ripple's language: one ring (dashed for an error) at two-thirds height,
 * one plain line of what happened, one of what to do, and one control. An error never shows a stack trace.
 */
export function FeedState({
  kind,
  following = false,
  onRetry,
}: {
  kind: 'empty' | 'error';
  following?: boolean;
  onRetry?: () => void;
}) {
  const { t } = useTranslation('f-feed-plus');
  const error = kind === 'error';
  return (
    <div className="lq-caught lq-caught--state" role={error ? 'alert' : 'status'}>
      <Ripple rings={1} dashed={error} />
      <span className="lq-caught__title">
        {error
          ? t('feed-error-title', { defaultValue: "The feed didn't load" })
          : t('feed-empty-title', { defaultValue: 'Nothing here yet' })}
      </span>
      <p className="lq-caught__line">
        {error
          ? t('feed-error-line', { defaultValue: 'Check your connection, then try again.' })
          : following
            ? t('feed-empty-following', { defaultValue: 'Posts from people you follow will show up here.' })
            : t('feed-empty-line', { defaultValue: 'Follow a few people and their posts will show up here.' })}
      </p>
      {error ? (
        <Button size="sm" onClick={onRetry}>
          {t('feed-retry', { defaultValue: 'Try again' })}
        </Button>
      ) : (
        <Button asChild variant="primary" size="sm">
          <Link to="/explore" search={{ q: '', tab: 'top' }}>{t('feed-find-people', { defaultValue: 'Find people to follow' })}</Link>
        </Button>
      )}
    </div>
  );
}
