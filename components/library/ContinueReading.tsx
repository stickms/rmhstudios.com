import { useEffect, useSyncExternalStore } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { useSession } from '@/components/Providers';
import type { ContinueBook } from '@/lib/library/reader-sync.contract';
import { continueReadingQuery } from '@/lib/library/reader-sync.queries';
import { cn } from '@/lib/utils';

type Load =
  | {
      status: 'loading';
    }
  | {
      status: 'error';
    }
  | {
      status: 'ready';
      books: ContinueBook[];
    };

/**
 * The "Continue reading" row on /library: up to six of the signed-in member's books by
 * latest synced place, as covers with the percent read. It exists for members who have a
 * synced place; for a signed-out visitor, an account with none, or a book list that is
 * empty it renders nothing at all (a labelled, permanently empty row would only say the
 * library is broken). A failed load says so and offers a retry.
 *
 * The route loader (app/routes/_site/library/index.tsx) fetches the row with the page and seeds this query, so for a
 * signed-in member it is in the server render, before the reading challenge below it, with nothing to wait for. Covers
 * never gate it: each sits in a reserved box and fades in when its picture arrives.
 *
 * Only when the loader could not seed it (a failed read) does it load after hydration. While it loads it draws
 * cover-shaped placeholders only for a member this device has seen with
 * books (`rmh-continue-reading`, written each time the list lands). For a member with none, or
 * on a first visit, it reserves nothing and the row arrives with its own fade if there are books:
 * placeholders that then gave way to nothing pulled everything below them up about 256px in the
 * middle of the page's arrival.
 */
const HAS_BOOKS_KEY = 'rmh-continue-reading';

function readHasBooks(): boolean {
  try {
    return window.localStorage.getItem(HAS_BOOKS_KEY) === '1';
  } catch {
    return false;
  }
}

function rememberHasBooks(has: boolean) {
  try {
    const value = has ? '1' : '0';
    if (window.localStorage.getItem(HAS_BOOKS_KEY) !== value) window.localStorage.setItem(HAS_BOOKS_KEY, value);
  } catch {
    // Storage blocked: the row reserves nothing while it loads.
  }
}

const subscribe = () => () => undefined;

export function ContinueReading() {
  const { t, i18n } = useTranslation('reading-sync');
  const { data: session } = useSession();
  const signedIn = Boolean(session);
  const query = useQuery({
    ...continueReadingQuery(),
    enabled: signedIn,
  });
  const load: Load = query.data
    ? {
        status: 'ready',
        books: query.data.books,
      }
    : query.isError
      ? {
          status: 'error',
        }
      : {
          status: 'loading',
        };
  const arrival = useArrival(load.status !== 'loading');
  const hadBooks = useSyncExternalStore(subscribe, readHasBooks, () => false);
  const count = load.status === 'ready' ? load.books.length : null;
  useEffect(() => {
    if (count !== null) rememberHasBooks(count > 0);
  }, [count]);
  // One fade per arrival: the placeholders' row fades its content in; a row that was not reserved fades whole.
  const fetchBooks = () => {
    void query.refetch();
  };

  if (!signedIn) return null;
  if (load.status === 'ready' && load.books.length === 0) return null;
  if (load.status === 'loading' && !hadBooks) return null;

  const percent = new Intl.NumberFormat(i18n.language, {
    style: 'percent',
  });

  return (
    <section aria-labelledby="continue-reading-heading" className={cn('mb-6 w-full', !hadBooks && arrival)}>
      <h2 id="continue-reading-heading" className="t-heading">
        {t('continue-heading', {
          defaultValue: 'Continue reading',
        })}
      </h2>
      {load.status === 'loading' ? (
        // A book's whole tile: the bordered cover, then its title and percent lines, so the row keeps its height
        // when the covers land (the covers alone were about 40px short).
        <ul className="mt-3 flex gap-4 pb-1" aria-hidden="true">
          {[0, 1, 2].map((i) => (
            <li key={i} className="w-28 shrink-0">
              <Skeleton className="aspect-[3/4] w-full rounded-site border border-site-border" />
              <SkeletonText variant="t-label" widths={[i % 2 ? '70%' : '90%']} className="mt-2" />
              <SkeletonText variant="t-meta" widths={['3.5rem']} />
            </li>
          ))}
        </ul>
      ) : load.status === 'error' ? (
        <div className={cn('mt-3 flex items-center gap-3', hadBooks && arrival)}>
          <p role="alert" className="t-meta">
            {t('continue-error', {
              defaultValue: 'Could not load your books.',
            })}
          </p>
          <Button variant="ghost" size="sm" onClick={fetchBooks}>
            {t('continue-retry', {
              defaultValue: 'Try again',
            })}
          </Button>
        </div>
      ) : (
        <ul className={cn('mt-3 flex gap-4 overflow-x-auto pb-1', hadBooks && arrival)}>
          {load.books.map((b) => (
            <li key={b.slug} className="w-28 shrink-0">
              <Link
                to="/library/$slug"
                params={{
                  slug: b.slug,
                }}
                className="block"
              >
                {/* The cover's box is reserved at its final size and tinted, so the row is whole before any picture
                    arrives; each picture then fades in on its own (lib/media-reveal.ts). Eager: the row is at the top
                    of the page, and `lazy` held covers in the row's scrolled-off end until they were scrolled to. */}
                <span className="block aspect-[3/4] overflow-hidden rounded-site border border-site-border bg-site-bg-subtle">
                  {b.coverUrl ? (
                    <OptimizedImage
                      src={b.coverUrl}
                      alt=""
                      width={112}
                      height={149}
                      sizes="112px"
                      loading="eager"
                      className="size-full object-cover"
                    />
                  ) : null}
                </span>
                <span className="t-label mt-2 block truncate text-site-text" title={b.title}>
                  {b.title}
                </span>
                <span className="t-meta block">
                  {t('continue-progress', {
                    defaultValue: '{{percent}} read',
                    percent: percent.format(b.percent / 100),
                  })}
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
