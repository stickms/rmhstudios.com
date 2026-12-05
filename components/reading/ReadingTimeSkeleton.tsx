import { useTranslation } from 'react-i18next';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/**
 * Reading time (`ReadingTimeSection`) before the member's summary arrives, and while its chunk loads: the section's
 * heading, hint and switch label are real, and only the switch and the one line under them wait. Tracking is off by
 * default, so that line (the "Tracking is off" note) is what most members get; the section sits above the "My reading"
 * tabs, and a 128px block there made the tabs jump up when it landed. Kept in its own module so the lazy section's
 * fallback does not pull the section in.
 */
export function ReadingTimeSkeleton() {
  const { t } = useTranslation('reading-time');
  return (
    <section className="space-y-4 border-b border-site-border pb-6" aria-busy="true">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-64 flex-1">
          <h3 className="t-heading">
            {t('title', {
              defaultValue: 'Reading time',
            })}
          </h3>
          <p className="t-body mt-1 text-site-text-muted">
            {t('hint', {
              defaultValue:
                'Counted from scrolling, keys and page turns while a book or article is open. Only you can see it.',
            })}
          </p>
        </div>
        <span className="flex shrink-0 items-center gap-2">
          <span className="t-label">
            {t('track-label', {
              defaultValue: 'Keep track of my reading time',
            })}
          </span>
          <Skeleton aria-hidden className="h-4 w-11 rounded-site" />
        </span>
      </div>
      <SkeletonText variant="t-meta" widths={['18rem']} />
    </section>
  );
}
