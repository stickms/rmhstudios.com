import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { GlobeBar } from './GlobeBar';
import { GlobeFirstPaint } from './GlobeFirstPaint';
import { GlobeBezel } from './GlobeBezel';
import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { globeKeyAction } from './globe-nav-state';
import { SIDEBAR_NAV, isNavGroup, isNavLeafActive, type NavLeaf } from '@/lib/sidebar-nav';
import { usePathname } from './shell-router-state';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';
import { useSectionLabels } from './use-section-labels';
import { useInboxCount } from './use-inbox-count';
import { useGlobeView } from './use-globe-view';
import { SECTIONS, currentSection, viewerPathFor, type Section } from './sections';
import { pullOffset, pullOpens, swipeStep } from '@/lib/globe/dock-gesture';
import { tempoScale } from '@/lib/tempo';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useIsBareDocument } from '@/lib/static-document';
import { landGlobe } from './globe-home';
import { globeBlackHole, globeSupernova } from './globe-cosmos';
import './globe-nav.css';
import { stripUrlLocale } from '@/lib/i18n/url-locale';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

/** The open globe's diameter and the docked one's, px, phone and desktop (globe-nav.css holds the same numbers). */
const OPEN_D = { phone: 288, desktop: 440 } as const;
const isDesktop = () => window.matchMedia('(min-width: 1024px)').matches;

/**
 * The navigator: the liquid globe (owner, 2026-11-12), drawn since Orbit (2026-12-14) as the studio's signature
 * object, a halftone point planet with one orbit ring, in a degree bezel. One component for phone and desktop.
 *
 *  - DOCKED it is a planet carrying an accent dot for every destination; the dots orbit as it drifts and as the page
 *    scrolls. On a phone it floats 64px above the bottom edge and is the only navigator; on desktop it is the larger
 *    ball at the foot of the sidebar, or in the margin while the sidebar's list needs that room (globe-home.ts).
 *  - A click or tap OPENS it: the same element travels to the middle of the screen and grows (transform only), over a
 *    flat veil, and every destination becomes an icon pin on the sphere: every page the old globe carried
 *    (lib/sidebar-nav), not five words.
 *  - THE GESTURE is the liquid globe's (lib/globe): press anywhere and drag to turn it, release to coast; a pin inside
 *    the reticle is locked and names itself; hold and its ring fills; let go with the ring full and you go there. A
 *    plain tap on a pin is a link, and Tab turns the globe to each one. A press ripples and dents the ball.
 *  - Accessibility (G7): a `<button aria-expanded aria-controls>`; the pins are a `<nav>` of real links; while open,
 *    Tab stays inside and focus returns to the button on close; Escape, the veil (a press off the globe) or a pin closes
 *    it. A tap or click on the open globe itself keeps it open (owner, 2026-11-20): the ball is where you turn it, so
 *    a press that does not travel far enough to count as a drag must not throw the menu away. The button is still a
 *    toggle from the keyboard (Enter or Space, a click with `detail` 0), so its "Close navigation" name stays true.
 *    With scripting off the same place is a link to `/sections`.
 *  - UNDER IT, WHILE OPEN, is the account bar (GlobeBar, G3a): the profile or Sign in, search, settings, the edition,
 *    every section as a list, and Sign out. It replaced the "Write a post" and "All sections" text links.
 *  - ON A PHONE THE DOCKED BALL ANSWERS TWO GESTURES (Orbit; lib/globe/dock-gesture.ts has the maths). PULL it up and it
 *    comes with the finger, growing toward the middle of the screen while the veil rises behind it; let go and it opens
 *    or falls back by where the release was heading, at the speed the finger left it. SWIPE it sideways and the planet
 *    turns as ever, a label at its side names the section that way, and letting go steps there (no wrap at the ends),
 *    as the iPhone's home bar steps between apps. A tap still opens it, and the keyboard path is unchanged.
 *  - It has no canvas, worker or simulation of its own: the one shared renderer (lib/chrome) draws the planet, and the
 *    physics is an idle chunk (`data-globe-live` on the root once it has landed; the pins wait for it).
 */
export function GlobeNav() {
  const bare = useIsBareDocument();
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const { data: session } = useSession();
  const inbox = useInboxCount(Boolean(session));
  const labels = useSectionLabels();
  const isAdmin = Boolean((session?.user as { isAdmin?: boolean } | undefined)?.isAdmin);
  const signedIn = Boolean(session);
  // A self-excluded member does not get the coin games as a pin (W8).
  const riskHidden = useRiskSurfacesHidden();

  // Every destination, flattened, as the liquid globe had them. Placement on the sphere is deterministic from the
  // list, so the same account always finds the same page in the same place.
  const nodes = useMemo<NavLeaf[]>(() => {
    const out: NavLeaf[] = [];
    for (const item of SIDEBAR_NAV) {
      if (isNavGroup(item)) out.push(...item.children);
      else out.push(item);
    }
    return out.filter(
      (leaf) =>
        (!leaf.requiresAuth || signedIn) &&
        (!leaf.requiresAdmin || isAdmin) &&
        !(riskHidden && isRiskSurfacePath(leaf.href)),
    );
  }, [signedIn, isAdmin, riskHidden]);
  const active = nodes.findIndex((n) => isNavLeafActive(pathname, n));
  // Nothing is current on, say, /terms: the first destination faces the viewer without claiming `aria-current`.
  const centreIndex = Math.max(0, active);

  const navId = useId();
  const navigate = useNavigate();
  const [open, setOpen] = useState(false);
  const [live, setLive] = useState(false);
  const [lock, setLock] = useState(-1);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const buttonRef = useRef<HTMLButtonElement | null>(null);
  const veilRef = useRef<HTMLDivElement | null>(null);
  const bezelRef = useRef<SVGSVGElement | null>(null);
  const navRef = useRef<HTMLElement | null>(null);
  const pinRefs = useRef<Array<HTMLAnchorElement | null>>([]);
  const labelRefs = useRef<Array<HTMLElement | null>>([]);
  const wasOpen = useRef(false);
  const nodesRef = useRef(nodes);
  nodesRef.current = nodes;

  // The sections a sideways swipe steps through, in the sidebar's order; "You" only for a signed-in viewer.
  const viewerPath = viewerPathFor(session?.user as { id: string; handle?: string | null } | undefined);
  const ring = useMemo(() => SECTIONS.filter((s) => s.id !== 'you' || signedIn), [signedIn]);
  const here = ring.findIndex((s) => s.id === currentSection(pathname));
  const prev: Section | undefined = here > 0 ? ring[here - 1] : undefined;
  const next: Section | undefined = here < 0 ? ring[0] : ring[here + 1];
  const swipeRef = useRef({ prev, next, viewerPath });
  swipeRef.current = { prev, next, viewerPath };
  const pullRef = useRef<{ travel: number } | null>(null);

  const go = useCallback(
    (leaf: NavLeaf | undefined) => {
      if (!leaf) return;
      if (leaf.external) window.location.assign(leaf.href);
      else void navigate({ to: leaf.href });
    },
    [navigate],
  );

  const globe = useGlobeView(
    () =>
      buttonRef.current
        ? {
            stage: buttonRef.current,
            points: nodesRef.current.length,
            pins: pinRefs.current,
            labels: labelRefs.current,
            reticle: navRef.current,
            surfaces: [veilRef.current, navRef.current],
            bezel: bezelRef.current,
            pinRadius: () => (isDesktop() ? OPEN_D.desktop : OPEN_D.phone) / 2,
            openSize: () => (isDesktop() ? OPEN_D.desktop : OPEN_D.phone),
            onLock: setLock,
            onGo: (i) => {
              go(nodesRef.current[i]);
              setOpenRef.current(false);
            },
            dock: {
              enabled: () => !isDesktop(),
              pull: (dy) => {
                const root = rootRef.current;
                const ball = buttonRef.current;
                const scene = root?.parentElement;
                if (!root || !ball || !scene) return;
                if (!pullRef.current) {
                  const b = ball.getBoundingClientRect();
                  pullRef.current = { travel: Math.max(96, b.top + b.height / 2 - window.innerHeight / 2) };
                  root.setAttribute('data-pulling', '');
                }
                const { travel } = pullRef.current;
                const y = pullOffset(dy, travel);
                scene.style.setProperty('--pull-y', `${y.toFixed(1)}px`);
                scene.style.setProperty('--pull', Math.min(1, Math.max(0, -y / travel)).toFixed(3));
                redraw(120);
              },
              swipe: (dx) => {
                const root = rootRef.current;
                if (!root) return;
                const rtl = document.documentElement.dir === 'rtl';
                const towardNext = dx < 0 !== rtl;
                const target = towardNext ? swipeRef.current.next : swipeRef.current.prev;
                root.style.setProperty('--swipe-x', `${Math.round(dx)}px`);
                if (Math.abs(dx) > 16 && target) root.setAttribute('data-swipe', towardNext ? 'next' : 'prev');
                else root.removeAttribute('data-swipe');
              },
              end: (kind, offset, velocity) => {
                const root = rootRef.current;
                if (!root) return;
                if (kind === 'swipe') {
                  root.removeAttribute('data-swipe');
                  root.style.removeProperty('--swipe-x');
                  const step = swipeStep(offset, velocity, document.documentElement.dir === 'rtl');
                  const { prev: p, next: n, viewerPath: vp } = swipeRef.current;
                  const target = step > 0 ? n : step < 0 ? p : undefined;
                  if (target) void navigate({ to: target.href(vp) });
                  return;
                }
                const scene = root.parentElement;
                const travel = pullRef.current?.travel ?? 320;
                pullRef.current = null;
                const opens = pullOpens(offset, velocity, travel);
                // The rest of the way at the speed the finger left it (the curve starts fast), within 140 to 380ms.
                const at = Math.min(1, Math.max(0, -pullOffset(offset, travel) / travel));
                const rest = (opens ? 1 - at : at) * travel;
                const speed = Math.abs(velocity);
                const ms = Math.round(
                  Math.min(380, Math.max(140, speed > 0.05 ? (rest / speed) * 1.8 : 120 + rest)) * tempoScale(),
                );
                root.style.setProperty('--globe-dur', `${ms}ms`);
                if (opens) root.setAttribute('data-open', '');
                root.removeAttribute('data-pulling');
                scene?.style.removeProperty('--pull-y');
                scene?.style.removeProperty('--pull');
                redraw(ms + 60);
                window.setTimeout(() => root.style.removeProperty('--globe-dur'), ms + 80);
                if (opens) setOpenAnd(true);
              },
            },
          }
        : null,
    () => setLive(true),
    nodes.length,
  );
  useEffect(() => {
    globe.current?.setOpen(open, centreIndex);
  }, [open, live, centreIndex, globe]);

  // The renderer redraws the ball while it moves under a finger, then stops (V9). A dynamic import, never a static one.
  const redraw = (ms: number) => void import('@/lib/chrome').then((m) => m.animateChrome(ms));

  const announce = useCallback(() => {
    // V9: the renderer redraws every frame of the 360 ms move, then stops. A dynamic import, never a static one.
    void import('@/lib/chrome').then((m) => m.animateChrome(360));
  }, []);

  // Opening is a supernova and closing a black hole at the dock (globe-cosmos.ts). Nothing is held: the close happens
  // at once and the hole is decoration over it. Under Still both are instant, as before.
  const openRef = useRef(false);
  const closing = useRef<(() => void) | null>(null);
  const apply = useCallback(
    (next: boolean) => {
      if (next && !openRef.current && buttonRef.current) globeSupernova(buttonRef.current);
      openRef.current = next;
      setOpen((was) => {
        if (was !== next) announce();
        return next;
      });
    },
    [announce],
  );
  const setOpenAnd = useCallback(
    (next: boolean) => {
      if (!next && openRef.current) {
        // The hole is read from the ball while it still stands open, then the globe closes at once: the page takes
        // input again on the first frame and the hole plays over the ordinary close move (globe-cosmos.ts).
        closing.current?.();
        const ball = buttonRef.current;
        const root = rootRef.current;
        closing.current =
          ball && root
            ? globeBlackHole(ball, root, () => {
                closing.current = null;
              })
            : null;
        apply(false);
        return;
      }
      if (next && closing.current) {
        closing.current();
        closing.current = null;
      }
      apply(next);
    },
    [apply],
  );
  const setOpenRef = useRef(setOpenAnd);
  setOpenRef.current = setOpenAnd;

  // A committed navigation brings the globe home.
  useEffect(() => setOpenAnd(false), [pathname, setOpenAnd]);

  // THE STEM AIMS THE PLANET (desktop): a fine pointer resting on a place in the stem, or keyboard focus reaching one,
  // turns the docked globe until that place's destination faces you, so the list and the planet are one instrument.
  // The glide is the globe's own (`face`), and its idle drift takes over again a while after the pointer leaves.
  useEffect(() => {
    const stem = document.querySelector('.site-sidebar');
    if (!stem || open) return;
    let last = -1;
    const aim = (e: Event) => {
      if (!isDesktop()) return;
      const link = (e.target as Element | null)?.closest?.('a[href]');
      const own = link?.getAttribute('href');
      if (!own) return;
      const href = stripUrlLocale(own);
      const i = nodesRef.current.findIndex((n) => !n.external && n.href === href);
      if (i < 0 || i === last) return;
      last = i;
      globe.current?.face(i);
    };
    const leave = () => {
      last = -1;
    };
    stem.addEventListener('pointerover', aim, { passive: true });
    stem.addEventListener('focusin', aim);
    stem.addEventListener('pointerleave', leave, { passive: true });
    return () => {
      stem.removeEventListener('pointerover', aim);
      stem.removeEventListener('focusin', aim);
      stem.removeEventListener('pointerleave', leave);
    };
  }, [open, globe]);

  // Pressed on its way across (globe-home.ts), it is in its place before the opening's first frame.
  useIsoLayoutEffect(() => {
    if (open && rootRef.current) landGlobe(rootRef.current);
  }, [open]);

  // Focus: into the nav on open, back to the button on close (G7).
  useEffect(() => {
    if (open) {
      pinRefs.current[centreIndex]?.focus();
    } else if (wasOpen.current) {
      buttonRef.current?.focus();
    }
    wasOpen.current = open;
  }, [open]);

  // Escape closes; Tab is kept inside the globe button, the pins and the bar while open (globe-nav-state.ts).
  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      const stops = Array.from(
        rootRef.current?.querySelectorAll<HTMLElement>('[data-pin], [data-globe-stop], [data-globe-button]') ?? [],
      );
      const action = globeKeyAction({
        key: event.key,
        shiftKey: event.shiftKey,
        open,
        stops: stops.length,
        active: stops.indexOf(document.activeElement as HTMLElement),
      });
      if (action.type === 'none') return;
      event.preventDefault();
      if (action.type === 'close') setOpenAnd(false);
      else stops[action.index]?.focus();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [open, setOpenAnd]);

  const unreadText = t('shell-unread-count', {
    count: inbox,
    defaultValue_one: '{{count}} unread',
    defaultValue_other: '{{count}} unread',
  });

  return (
    <div
      ref={rootRef}
      className="globe-nav"
      data-open={open ? '' : undefined}
      data-globe-live={live ? '' : undefined}
      // The floating stack (cookie notice, mini-player) lifts clear of the docked globe (comfort-suite.css).
      data-floating="hub"
    >
      <div ref={veilRef} className="globe-nav__veil" onClick={() => setOpenAnd(false)} aria-hidden />

      <div className="globe-nav__dock">
        <GlobeBezel
          bezelRef={(el) => {
            bezelRef.current = el;
          }}
        />
        <button
          ref={buttonRef}
          type="button"
          className="globe-nav__globe"
          style={{ '--d': 'var(--globe-d)' } as CSSProperties}
          data-chrome="ball"
          data-globe-button=""
          aria-expanded={open}
          aria-controls={navId}
          aria-label={
            open
              ? t('shell-globe-close', { defaultValue: 'Close navigation' })
              : t('shell-globe-open', { defaultValue: 'Open navigation' })
          }
          onClick={(event) => {
            // A pointer press on the open globe is a touch of the ball, not a close; the keyboard still toggles.
            if (open && event.detail > 0) return;
            setOpenAnd(!open);
          }}
        >
          <GlobeFirstPaint points={nodes.length} />
        </button>
        {/* The sections either side, named while a swipe heads their way (the label, not the page, is what moves). */}
        <span className="globe-nav__peek" aria-hidden>
          {prev && (
            <span data-side="prev">
              <ChevronLeft />
              {labels[prev.id]}
            </span>
          )}
          {next && (
            <span data-side="next">
              {labels[next.id]}
              <ChevronRight />
            </span>
          )}
        </span>
        {inbox > 0 && (
          <span className="globe-nav__dot">
            <span className="sr-only">{unreadText}</span>
          </span>
        )}
        {bare ? (
          // A page served without the app: scripting is on but nothing will run, so <noscript> would never show.
          // The same link, drawn for real, lies over the globe and opens the sections page.
          <a className="globe-nav__fallback" href="/sections">
            {t('shell-globe-open', { defaultValue: 'Open navigation' })}
          </a>
        ) : (
          <noscript>
            <a className="globe-nav__fallback" href="/sections">
              {t('shell-globe-open', { defaultValue: 'Open navigation' })}
            </a>
          </noscript>
        )}
      </div>

      <nav
        ref={navRef}
        id={navId}
        className="globe-nav__pins"
        // Docked, the pins are a picture on the ball (they orbit with it): not focusable, not read, not pressable.
        inert={!open}
        aria-label={t('shell-sections-label', { defaultValue: 'Sections' })}
      >
        <span className="globe-nav__reticle" aria-hidden />
        {nodes.map((node, i) => {
          const Icon = node.icon;
          const label = node.href === '/' ? labels.front : t(node.tKey, { defaultValue: node.label });
          const count = node.badge === 'inbox' ? inbox : 0;
          const shared = {
            className: 'globe-nav__pin',
            'data-pin': i === active ? 'current' : '',
            draggable: false,
            'aria-current': i === active ? ('page' as const) : undefined,
            onClick: () => setOpenAnd(false),
          };
          const body = (
            <>
              <span className="globe-nav__pin-dot">
                <Icon aria-hidden />
                <svg className="globe-nav__pin-ring" viewBox="0 0 44 44" aria-hidden>
                  <circle cx="22" cy="22" r="20.5" pathLength={1} />
                </svg>
              </span>
              <span
                className="globe-nav__pin-name"
                ref={(el: HTMLElement | null) => {
                  labelRefs.current[i] = el;
                }}
              >
                {label}
              </span>
              {count > 0 && (
                <span className="globe-nav__count">
                  <span aria-hidden>{count > 99 ? '99+' : count}</span>
                  <span className="sr-only">{unreadText}</span>
                </span>
              )}
            </>
          );
          const setRef = (el: HTMLAnchorElement | null) => {
            pinRefs.current[i] = el;
          };
          return node.external ? (
            <a key={node.id} ref={setRef} href={node.href} {...shared}>
              {body}
            </a>
          ) : (
            <Link key={node.id} ref={setRef} to={node.href} {...shared}>
              {body}
            </Link>
          );
        })}
        <span className="sr-only" aria-live="polite">
          {open && lock >= 0 && nodes[lock]
            ? nodes[lock].href === '/'
              ? labels.front
              : t(nodes[lock].tKey, { defaultValue: nodes[lock].label })
            : ''}
        </span>
      </nav>

      <GlobeBar open={open} onClose={() => setOpenAnd(false)} />
    </div>
  );
}
