import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSuspenseArrival } from '@/components/ui/arrive';
import ChallengePanel from './ChallengePanel';

/**
 * The library page's reading strip: the yearly challenge, plus a way into My reading (L3/L7/L1).
 *
 * It replaces ReadingStripReserve (./LibraryReadingMount.tsx), which has the same shape, so it takes no fade: the
 * heading and the links line are static text and land solid where their skeleton bars were (a fade from nothing there
 * blanked the heading for the long frame that mounts the strip). The one fade is the goal's, in ChallengePanel, when
 * it replaces the skeleton; `arrival` hands it the strip's fade for a goal that was already loaded.
 */
export default function LibraryReadingStrip() {
  const { t } = useTranslation('f-reading');
  const arrival = useSuspenseArrival();
  return (
    <div className="mb-4 w-full space-y-2">
      <ChallengePanel compact arrival={arrival} />
      <p className="text-sm text-site-text-muted">
        <Link
          to="/library"
          search={{
            view: 'reading',
            tab: 'shelves',
          }}
          className="text-site-accent underline-offset-4 hover:underline"
        >
          {t('library-shelves-link', {
            defaultValue: 'Your shelves',
          })}
        </Link>
        {' · '}
        <Link
          to="/library"
          search={{
            view: 'reading',
            tab: 'highlights',
          }}
          className="text-site-accent underline-offset-4 hover:underline"
        >
          {t('library-highlights-link', {
            defaultValue: 'Your highlights',
          })}
        </Link>
      </p>
    </div>
  );
}
