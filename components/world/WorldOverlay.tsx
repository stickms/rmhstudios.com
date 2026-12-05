import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { useRouter } from '@tanstack/react-router';
import { Box, ChevronDown } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { orFallback } from '@/lib/errors/settle';
import { isWorldRoute } from '@/lib/world/where';
import { collectPage } from './collect';
import type { World } from './engine';
import { newOnly, requestMore } from './more';
import './world.css';

interface Props {
  /** Closing was asked for: play the opening backwards, then call `onClosed`. */
  leaving: boolean;
  /** The world opened on arrival, not because the reader asked: a page with nothing to lay out just closes it. */
  auto: boolean;
  onLeave: () => void;
  /** Back, Escape or `~`: the reader closed the world, so the host reads this page flat. */
  onClosed: () => void;
  /** A link was followed out of the world (or there was nothing to show): close without marking the page. */
  onFollowed: () => void;
}

/**
 * The world, over the page (docs/world.md): the page read into blocks (`collect.ts`) and laid by `engine.ts` on a
 * bent sheet that scrolling slides along, with a 2D canvas over it for rulers and labels. This layer is a modal: the
 * page behind is inert, Escape or Back closes it, and focus returns to where it was. A click on a panel with a link
 * closes the world and follows it.
 */
export default function WorldOverlay({ leaving, auto, onLeave, onClosed, onFollowed }: Props) {
  const { t } = useTranslation('feed');
  const router = useRouter();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const inkRef = useRef<HTMLCanvasElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const worldRef = useRef<World | null>(null);
  const backRef = useRef<HTMLButtonElement>(null);
  const [failed, setFailed] = useState(false);
  const [moved, setMoved] = useState(false);
  const closedRef = useRef(onClosed);
  closedRef.current = onClosed;
  const followedRef = useRef(onFollowed);
  followedRef.current = onFollowed;
  const [empty, setEmpty] = useState(false);

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    const frame = document.querySelector('.site-shell__frame');
    frame?.setAttribute('inert', '');
    document.documentElement.setAttribute('data-world', 'open');
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onLeave();
      }
    };
    window.addEventListener('keydown', onKey);

    let cancelled = false;
    let startRow = -1;
    // A feed on a world route is read to its end as it loads; elsewhere the page keeps the default length cap.
    const maxLength = isWorldRoute(window.location.pathname) ? Infinity : undefined;
    const seen = new WeakSet<Element>();
    const page = collectPage(document, { seen, maxLength });
    const taken = new Set<string>();
    for (const b of page?.blocks ?? []) if (b.key) taken.add(b.key);
    let count = page?.blocks.length ?? 0;
    // Near the end the flat page under the world is asked for its next page, one request at a time. A page that is
    // busy is asked again shortly; one with nothing more, or that keeps growing without new posts, ends the asking
    // until the world reopens.
    const abort = new AbortController();
    let asking = false;
    let drained = false;
    let notBefore = 0;
    let busyTicks = 0;
    let emptyTicks = 0;
    const later = (ms: number) => (notBefore = Date.now() + ms);
    const askMore = async () => {
      const main = document.querySelector('#main-content') ?? document.querySelector('main');
      const column = main?.querySelector('[data-slot="site-main-column"]') ?? main;
      asking = true;
      try {
        const got = column ? await requestMore(column, undefined, abort.signal) : 'done';
        if (cancelled) return;
        if (got === 'done') {
          drained = true;
          return;
        }
        if (got === 'busy') {
          busyTicks++;
          if (busyTicks > 10) drained = true;
          else later(500);
          return;
        }
        busyTicks = 0;
        const next = collectPage(document, { seen, maxLength });
        const blocks = next ? newOnly(next.blocks, taken, count) : [];
        if (!next || !blocks.length) {
          // It grew but gave the world nothing: wait before pressing again, and give up after a few of these.
          emptyTicks++;
          if (emptyTicks >= 3) drained = true;
          else later(1000);
          return;
        }
        emptyTicks = 0;
        count += blocks.length;
        worldRef.current?.extend(blocks, next.length);
      } finally {
        asking = false;
      }
    };
    const follow = (href: string) => {
      followedRef.current();
      if (/^\/(?!\/)/.test(href)) void router.navigate({ href });
      else window.location.assign(href);
    };
    if (!page && auto) {
      // An auto-opened page with nothing to lay out is not a failure: stay out of the way and mark nothing.
      setEmpty(true);
      followedRef.current();
    } else if (!page || !canvasRef.current || !inkRef.current || !rootRef.current) {
      setFailed(true);
    } else {
      import('./engine')
        .then(({ createWorld }) => {
          if (cancelled || !canvasRef.current || !inkRef.current || !rootRef.current) return;
          worldRef.current = createWorld({
            canvas: canvasRef.current,
            ink: inkRef.current,
            host: rootRef.current,
            page,
            onLink: follow,
            onState: ({ row, end }) => {
              if (startRow < 0) startRow = row;
              if (Math.abs(row - startRow) > 40) setMoved(true);
              if (!asking && !drained && Date.now() >= notBefore && end - row < window.innerHeight) {
                void orFallback(askMore(), undefined, { source: 'world-more' });
              }
            },
          });
          backRef.current?.focus();
        })
        .catch(() => !cancelled && setFailed(true));
    }
    return () => {
      cancelled = true;
      abort.abort();
      worldRef.current?.dispose();
      worldRef.current = null;
      window.removeEventListener('keydown', onKey);
      frame?.removeAttribute('inert');
      document.documentElement.removeAttribute('data-world');
      before?.focus?.();
    };
    // The world is built once per opening.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!leaving) return;
    if (worldRef.current) worldRef.current.leave(() => closedRef.current());
    else closedRef.current();
  }, [leaving]);

  if (empty) return null;
  return createPortal(
    <div
      ref={rootRef}
      className="world"
      role="dialog"
      aria-modal="true"
      aria-label={t('world-label', { defaultValue: 'RMH in three dimensions' })}
      style={{ '--world-top': `${window.scrollY}px` } as CSSProperties}
    >
      <canvas ref={canvasRef} className="world__canvas" aria-hidden="true" />
      <canvas ref={inkRef} className="world__canvas world__ink" aria-hidden="true" />

      {failed ? (
        <div className="world__panel">
          <p className="world__big">{t('world-unavailable', { defaultValue: 'The 3D world could not open here.' })}</p>
          <Button variant="primary" onClick={onClosed}>
            {t('world-close', { defaultValue: 'close' })}
          </Button>
        </div>
      ) : (
        <p className="world__hint" data-hidden={moved || leaving || undefined}>
          <span>{t('world-scroll-hint', { defaultValue: 'Scroll to move along the page' })}</span>
          <ChevronDown aria-hidden />
        </p>
      )}

      <Button ref={backRef} variant="ghost" className="world__back" onClick={onLeave}>
        <Box aria-hidden />
        {t('world-back', { defaultValue: 'Back' })}
      </Button>
    </div>,
    document.body,
  );
}
