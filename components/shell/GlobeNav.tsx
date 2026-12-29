import { useEffect, useId, useMemo, useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';
import { SIDEBAR_NAV, SIDEBAR_PINNABLE, isNavGroup, isNavLeafActive, type NavLeaf } from '@/lib/sidebar-nav';
import { GlobeBar } from './GlobeBar';
import { SECTIONS, currentSection, viewerPathFor, type SectionId } from './sections';
import { usePathname } from './shell-router-state';
import { useSidebarArrangement } from './use-layout-prefs';
import { useInboxCount } from './use-inbox-count';
import { useSectionLabels } from './use-section-labels';
import './globe-nav.css';

/** The places in a phone's chain, two each side of the moon, by their id in lib/sidebar-nav.ts, and their section. */
const CHAIN: readonly (readonly [string, SectionId])[] = [
  ['/', 'front'],
  ['/search', 'explore'],
  ['/create', 'create'],
  ['/games', 'games'],
];

const LEAVES: readonly NavLeaf[] = SIDEBAR_NAV.flatMap((item) => (isNavGroup(item) ? item.children : [item]));

/**
 * The planet (docs/design/navigation.md), as plain markup: the still body, a phone's chain of places, the moon that opens
 * it all, every place as a link in orbit, and the account's bar. globe-nav.css draws it at rest and lib/planet moves it;
 * this component holds no state of it, and writes none of the attributes that file owns. Rust draws the same markup
 * (web-rs/crates/ui/src/shell/globe.rs).
 *
 * Without the script the moon is a link to `/sections`, and the chain and the sidebar work as they are.
 */
export function GlobeNav() {
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const { data: session } = useSession();
  const inbox = useInboxCount(Boolean(session));
  const labels = useSectionLabels();
  const signedIn = Boolean(session);
  const isAdmin = Boolean((session?.user as { isAdmin?: boolean } | undefined)?.isAdmin);
  // A self-excluded member does not get the coin games (W8).
  const riskHidden = useRiskSurfacesHidden();
  const { pinned } = useSidebarArrangement();
  const places = useMemo(
    () =>
      // The Toolbox, for a viewer who pinned it, comes after Developer.
      LEAVES.flatMap((leaf) =>
        leaf.id === '/developer' ? [leaf, ...SIDEBAR_PINNABLE.filter((p) => pinned.includes(p.id))] : [leaf],
      ).filter(
        (leaf) =>
          (!leaf.requiresAuth || signedIn) &&
          (!leaf.requiresAdmin || isAdmin) &&
          !(riskHidden && isRiskSurfacePath(leaf.href)),
      ),
    [signedIn, isAdmin, riskHidden, pinned],
  );
  const section = currentSection(pathname);

  // The sections a sideways swipe on the moon steps through; "You" only for a signed-in viewer.
  const viewerPath = viewerPathFor(session?.user as { id: string; handle?: string | null } | undefined);
  const ring = SECTIONS.filter((s) => s.id !== 'you' || signedIn);
  const at = ring.findIndex((s) => s.id === section);
  const prev = at > 0 ? ring[at - 1] : undefined;
  const next = ring[at + 1];

  const navId = useId();
  const rootRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void import('@/lib/planet/planet').then(({ mountPlanet }) => {
      if (!gone && rootRef.current) stop = mountPlanet(rootRef.current);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, []);

  const open = t('shell-globe-open', { defaultValue: 'Open navigation' });
  const unread = t('shell-unread-count', {
    count: inbox,
    defaultValue_one: '{{count}} unread',
    defaultValue_other: '{{count}} unread',
  });

  return (
    // The floating stack (cookie notice, mini-player) lifts clear of it (comfort-suite.css).
    <div ref={rootRef} className="globe-nav" data-floating="hub">
      <div className="globe-nav__veil" aria-hidden />
      <div className="globe-nav__sky" aria-hidden>
        <div className="globe-nav__planet" />
      </div>
      <nav className="globe-nav__tabs" aria-label={t('shell-sections-label', { defaultValue: 'Sections' })}>
        {CHAIN.map(([id, own]) => {
          const { icon: Icon, href } = LEAVES.find((leaf) => leaf.id === id)!;
          return (
            <Link
              key={id}
              to={href}
              className="globe-nav__tab"
              data-place={id}
              aria-current={section === own ? 'page' : undefined}
            >
              <Icon aria-hidden />
              <span>{labels[own]}</span>
            </Link>
          );
        })}
      </nav>
      <div className="globe-nav__dock">
        <button
          type="button"
          className="globe-nav__globe"
          data-globe-button=""
          data-close={t('shell-globe-close', { defaultValue: 'Close navigation' })}
          aria-expanded={false}
          aria-controls={navId}
          aria-label={open}
        />
        {/* The sections either side, named while a swipe heads their way. */}
        <span className="globe-nav__peek" aria-hidden>
          {prev && (
            <Link to={prev.href(viewerPath)} data-side="prev" tabIndex={-1}>
              <ChevronLeft />
              {labels[prev.id]}
            </Link>
          )}
          {next && (
            <Link to={next.href(viewerPath)} data-side="next" tabIndex={-1}>
              {labels[next.id]}
              <ChevronRight />
            </Link>
          )}
        </span>
        {inbox > 0 && (
          <span className="globe-nav__dot">
            <span className="sr-only">{unread}</span>
          </span>
        )}
        <a className="globe-nav__fallback" href="/sections">
          {open}
        </a>
      </div>
      <nav
        id={navId}
        className="globe-nav__pins"
        inert
        aria-label={t('shell-sections-label', { defaultValue: 'Sections' })}
      >
        {places.map((place) => {
          const Icon = place.icon;
          const here = isNavLeafActive(pathname, place);
          const count = place.badge === 'inbox' ? inbox : 0;
          return (
            <Link
              key={place.id}
              to={place.href}
              className="globe-nav__pin"
              data-place={place.id}
              draggable={false}
              aria-current={here ? 'page' : undefined}
            >
              <span className="globe-nav__pin-dot">
                <Icon aria-hidden />
              </span>
              <span className="globe-nav__pin-name">
                {place.href === '/' ? labels.front : t(place.tKey, { defaultValue: place.label })}
              </span>
              {count > 0 && (
                <span className="globe-nav__count">
                  <span aria-hidden>{count > 99 ? '99+' : count}</span>
                  <span className="sr-only">{unread}</span>
                </span>
              )}
            </Link>
          );
        })}
      </nav>
      {/* The place pointed at, written across the planet; readers hear the links themselves. */}
      <div className="globe-nav__word" aria-hidden />
      <GlobeBar />
    </div>
  );
}
