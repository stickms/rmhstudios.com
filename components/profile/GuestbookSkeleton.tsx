import { useTranslation } from 'react-i18next';
import { Skeleton } from '@/components/ui/skeleton';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';

/** Body widths for the placeholder entries: a ragged run, like notes people leave. */
const ENTRY_LINES: string[][] = [['90%', '55%'], ['70%'], ['85%', '40%'], ['60%']];

/**
 * The guestbook before its first page arrives (the tab's chunk loading, then the page itself), in the panel's own
 * shape: its `space-y-3 pb-8` column and the entry list's rules (`divide-y`, each entry `flex items-start gap-3 py-3`:
 * the 36px avatar beside a `text-sm` name and date line and the `text-sm` note under it). Whether the owner's settings
 * row and the sign form show depends on the page, so they join when it lands. Its own module, so the profile's tab
 * fallback does not pull in the panel's code.
 */
export function GuestbookSkeleton() {
  const { t } = useTranslation('c-profile-modules');
  return (
    <div className="space-y-3 pb-8" aria-busy="true">
      <LoadingStatus label={t('guestbook-loading', { defaultValue: 'Loading the guestbook…' })} />
      <ul className="divide-y divide-site-border" aria-hidden>
        {ENTRY_LINES.map((lines, i) => (
          <li key={i} className="flex items-start gap-3 py-3">
            <Skeleton className="size-9 shrink-0 rounded-full" />
            <div className="min-w-0 flex-1">
              <div className="flex h-5 items-center">
                <Skeleton className="h-3.5 w-36" />
              </div>
              {lines.map((w, j) => (
                <div key={j} className={j === 0 ? 'mt-0.5 flex h-5 items-center' : 'flex h-5 items-center'}>
                  <Skeleton className="h-3.5" style={{ inlineSize: w }} />
                </div>
              ))}
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
