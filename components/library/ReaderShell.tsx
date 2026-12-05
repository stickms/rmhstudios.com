/**
 * The reader's first paint: the bar, a still cover where the book will stand, and the empty scrubber strip.
 *
 * The book itself is slow (a lazy chunk with three.js, then pdf.js, then the file's first bytes), so the page it sits
 * in must not wait for it. `ReaderShell` is the route's Suspense fallback and `ReaderStagePlaceholder` is what the
 * stage shows while the file opens; both use the real reader's classes and dimensions, so when the book arrives it
 * replaces the cover in place and nothing around it moves. Still blocks only (R5, M6): no spinner, no pulse.
 */
import { Link } from '@tanstack/react-router';
import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { LibraryBook } from '@/lib/library/library';

type ShellBook = Pick<LibraryBook, 'title' | 'coverUrl'>;

/** The cover at page proportions, where the open book will stand. */
export function ReaderStagePlaceholder({ book, status }: { book: ShellBook; status?: string }) {
  const { t } = useTranslation('c-library');
  return (
    <>
      <div className="lib-reader__viewport">
        <div className="lib-reader__cover" aria-hidden="true">
          {book.coverUrl && <img src={book.coverUrl} alt="" decoding="async" />}
        </div>
      </div>
      <p className="lib-reader__loading t-meta" role="status" aria-live="polite">
        {status ?? t('opening-book', { defaultValue: 'Opening book…' })}
      </p>
      <div className="lib-reader__scrub" aria-hidden="true" />
    </>
  );
}

/** The whole reader frame, for the moment before the reader's own code has arrived. */
export function ReaderShell({ book }: { book: ShellBook }) {
  const { t } = useTranslation('c-library');
  return (
    <main className="lib-reader" aria-busy="true">
      <header className="lib-reader__bar">
        <Link
          to="/library"
          aria-label={t('back-to-library', { defaultValue: 'Back to library' })}
          className="lib-reader__btn"
        >
          <ArrowLeft size={17} />
        </Link>
        <div className="lib-reader__identity">
          <span className="lib-reader__title" title={book.title}>
            {book.title}
          </span>
        </div>
      </header>
      <div className="lib-reader__stage">
        <ReaderStagePlaceholder book={book} />
      </div>
    </main>
  );
}
