/**
 * Explore over the page being read (docs/flyover.md, "Explore over any page"): Explore's landing view, the hero
 * (`ExploreIndex`: the sideways name, the numbered index, the stat cards and the web on its navy panel) under a search
 * field, in a dialog on the overlay tier. `~` opens and closes it; so do Escape, the close button and Back
 * (`./ExploreModalHost`, which owns the history entry). It is the index, not the whole page: the sections and the
 * zoom stay on `/explore`, which the "Open Explore" link and every row of the index lead to.
 *
 * Every link in it closes the modal and then navigates (`onFollow`), and a search goes to `/explore?q=…`. The index
 * comes from `/api/explore/map` when the modal first opens (`./explore-map-cache`, kept five minutes), with a skeleton
 * in the hero's own grid until it lands, so the sheet never opens blank and nothing moves when the map arrives.
 *
 * Default export: the chunk `ExploreModalHost` loads with `lazy()`.
 */
import { useCallback, useEffect, useState, type CSSProperties, type FormEvent, type MouseEvent } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowUpRight } from 'lucide-react';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { SearchField } from '@/components/ui/search-field';
import { Skeleton } from '@/components/ui/skeleton';
import { Button } from '@/components/ui/button';
import { useArrival } from '@/components/ui/arrive';
import { HUB_IDS, type ExploreIndexModel } from '@/lib/explore-index';
import { ExploreIndex } from './ExploreIndex';
import { loadExploreMap, peekExploreMap } from './explore-map-cache';
import './explore-modal.css';

export type ExploreMapState =
  { status: 'loading' } | { status: 'ready'; model: ExploreIndexModel } | { status: 'error' };

/** Where a search from the modal goes: Explore's results for it, or Explore itself for an empty field. */
export function exploreSearchHref(query: string): string {
  const q = query.trim();
  return q ? `/explore?q=${encodeURIComponent(q)}` : '/explore';
}

/**
 * The address a plain click on a link inside the modal should follow in the app, or `null` to let the browser have it:
 * a modified or non-primary click, a link that opens elsewhere, an address on another origin.
 */
export function followableHref(
  anchor: { href: string; target?: string; hasAttribute?: (name: string) => boolean } | null,
  click: { button: number; metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; altKey: boolean },
  origin: string,
): string | null {
  if (!anchor || click.button !== 0 || click.metaKey || click.ctrlKey || click.shiftKey || click.altKey) return null;
  if ((anchor.target && anchor.target !== '_self') || anchor.hasAttribute?.('download')) return null;
  let url: URL;
  try {
    url = new URL(anchor.href, origin);
  } catch {
    return null;
  }
  if (url.origin !== origin) return null;
  return `${url.pathname}${url.search}${url.hash}`;
}

/** The hero in its own grid, with still blocks where the index, the cards and the web will be (Steel M6: no shimmer). */
export function ExploreIndexSkeleton() {
  const { t } = useTranslation('site');
  return (
    <section className="xi xm-skeleton" aria-busy="true" aria-labelledby="explore-modal-loading">
      <p className="xi-title" aria-hidden="true">
        {t('explore-title', { defaultValue: 'Explore' })}
      </p>
      <h2 id="explore-modal-loading" className="xi-kicker">
        {t('explore-modal-loading', { defaultValue: 'Loading the map of the site' })}
      </h2>
      <ol className="xi-index" aria-hidden="true">
        {HUB_IDS.map((id, i) => (
          <li key={id} style={{ '--i': i } as CSSProperties}>
            <div className="xi-index__row">
              <Skeleton className="h-3" style={{ inlineSize: `${44 + ((i * 17) % 36)}%` }} />
              <span className="xi-index__num">{String(i + 1).padStart(2, '0')}</span>
            </div>
          </li>
        ))}
      </ol>
      <div className="xi-map" aria-hidden="true" />
      <ul className="xi-stats" aria-hidden="true">
        {[0, 1, 2].map((i) => (
          <li key={i} className="xi-stat">
            <Skeleton className="h-3 w-3/4" />
            <Skeleton className="h-9 w-1/2" />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The sheet's contents, without the dialog: the header (title, search, the way to the full page) and the hero. */
export function ExploreModalBody({
  state,
  onSearch,
  onRetry,
}: {
  state: ExploreMapState;
  onSearch: (query: string) => void;
  onRetry: () => void;
}) {
  const { t } = useTranslation(['site', 'feed']);
  const [query, setQuery] = useState('');
  // What replaces the skeleton fades in (Steel M9); a reopening with the index in hand shows it at once.
  const arrived = useArrival(state.status !== 'loading');
  const submit = (event: FormEvent) => {
    event.preventDefault();
    onSearch(query);
  };
  return (
    <>
      <header className="xm-head">
        <DialogTitle className="xm-title">{t('explore-title', { ns: 'site', defaultValue: 'Explore' })}</DialogTitle>
        <form role="search" className="xm-search" onSubmit={submit}>
          <SearchField
            value={query}
            onValueChange={setQuery}
            enterKeyHint="search"
            aria-label={t('explore-modal-search', { ns: 'site', defaultValue: 'Search RMH Studios' })}
            placeholder={t('explore-modal-search', { ns: 'site', defaultValue: 'Search RMH Studios' })}
          />
        </form>
        <Link to="/explore" search={{ q: '', tab: 'top' }} className="xm-open">
          {t('explore-modal-open', { ns: 'site', defaultValue: 'Open Explore' })}
          <ArrowUpRight aria-hidden className="size-4" />
        </Link>
        {/* The shortcut's help row (lib/shortcuts/registry.ts) is declared here, where the extractor can see it. */}
        <kbd
          className="xm-key t-meta"
          title={t('explore-shortcut', { ns: 'feed', defaultValue: 'Open or close Explore' })}
        >
          ~
        </kbd>
      </header>
      <div className="xm-body">
        {state.status === 'ready' && state.model.hubs.length > 0 ? (
          <div className={arrived}>
            <ExploreIndex model={state.model} sectionsHref="/explore" />
          </div>
        ) : state.status === 'ready' ? (
          <p className={arrived ? `xm-error t-body ${arrived}` : 'xm-error t-body'}>
            {t('explore-modal-empty', { ns: 'site', defaultValue: 'Nothing to map yet. Explore has the rest.' })}
          </p>
        ) : state.status === 'error' ? (
          <div className={arrived ? `xm-error ${arrived}` : 'xm-error'} role="alert">
            <p className="t-body">
              {t('explore-modal-error', { ns: 'site', defaultValue: 'The map of the site could not load.' })}
            </p>
            <Button variant="default" size="sm" onClick={onRetry}>
              {t('explore-modal-retry', { ns: 'site', defaultValue: 'Try again' })}
            </Button>
          </div>
        ) : (
          <ExploreIndexSkeleton />
        )}
      </div>
    </>
  );
}

export interface ExploreModalProps {
  open: boolean;
  /** This opening began in the host's frame, while this chunk loaded: the sheet is already up, so it does not fade in. */
  instant?: boolean;
  onClose: () => void;
  /** Close the modal, then navigate in the app to `href`. */
  onFollow: (href: string) => void;
  /** Give focus back to what had it when the modal opened, without scrolling the page to it. */
  onReturnFocus?: () => void;
}

export default function ExploreModal({ open, instant = false, onClose, onFollow, onReturnFocus }: ExploreModalProps) {
  const [state, setState] = useState<ExploreMapState>(() => {
    const model = peekExploreMap();
    return model ? { status: 'ready', model } : { status: 'loading' };
  });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (!open) return;
    let live = true;
    const model = peekExploreMap();
    if (model) setState({ status: 'ready', model });
    else setState((s) => (s.status === 'ready' ? s : { status: 'loading' }));
    loadExploreMap().then(
      (next) => {
        if (live) setState({ status: 'ready', model: next });
      },
      () => {
        if (live) setState((s) => (s.status === 'ready' ? s : { status: 'error' }));
      },
    );
    return () => {
      live = false;
    };
  }, [open, attempt]);

  // Every link in the sheet, router link or plain anchor: close first, then follow it in the app.
  const onClickCapture = useCallback(
    (event: MouseEvent<HTMLDivElement>) => {
      if (event.defaultPrevented) return;
      const anchor = (event.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
      const href = followableHref(anchor, event, window.location.origin);
      if (href === null) return;
      event.preventDefault();
      onFollow(href);
    },
    [onFollow],
  );

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent
        className={instant ? 'xm xm--instant' : 'xm'}
        overlayClassName={instant ? 'xm-scrim xm-scrim--instant' : 'xm-scrim'}
        aria-modal="true"
        aria-describedby={undefined}
        onClickCapture={onClickCapture}
        // The page keeps its scroll: focus goes back to what had it without bringing it into view.
        onCloseAutoFocus={(event) => {
          if (!onReturnFocus) return;
          event.preventDefault();
          onReturnFocus();
        }}
        // A keyboard reader lands in the search field, ready to type. On a touch screen that would raise the keyboard
        // over the map, so focus stays on the sheet itself.
        onOpenAutoFocus={(event) => {
          if (!window.matchMedia?.('(pointer: coarse)').matches) return;
          event.preventDefault();
          (event.currentTarget as HTMLElement | null)?.focus({ preventScroll: true });
        }}
      >
        <ExploreModalBody
          state={state}
          onSearch={(query) => onFollow(exploreSearchHref(query))}
          onRetry={() => setAttempt((n) => n + 1)}
        />
      </DialogContent>
    </Dialog>
  );
}
