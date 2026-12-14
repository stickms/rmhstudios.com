import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ArrowRight, Gamepad2, Newspaper, ShoppingBag, Users, type LucideIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { motionStill } from '@/lib/appearance/prefs';
import { clamp } from '@/lib/core/math';
import { isLowEndCapability } from '@/lib/low-end';
import type { LaptopPalette, LaptopScene, ScreenStation } from './laptop-scene';
import './home-orbit.css';

/**
 * Stations (Home, Orbit 2026-12-14): a scroll-pinned section. A tall section holds a sticky stage; while the reader
 * scrolls through it, a laptop on a plinth stays in place, its lid opens, and its screen steps through four stations
 * (Games & Apps, News, Communities, Store). Under the laptop a card names the station (number, title, one sentence, a
 * link); progress dots (real 44px buttons) jump to each station, and a line shows how far through the section the
 * reader is.
 *
 * Progressive: the server renders the whole section, the four cards and a CSS-drawn laptop whose screen shows the
 * station in DOM text. three.js is fetched by a dynamic import only once the section nears the viewport, and only on a
 * device that can hold it (`lib/low-end.ts`) with a WebGL context; until its first frame (or forever, on a weak device)
 * the CSS laptop stands in. The 3D scene (`laptop-scene.ts`, cost in its header) renders on demand.
 *
 * Still (`html[data-jelly-motion='still']`) and reduced motion: the section is not pinned; one frame is drawn with the
 * lid open, and the four cards are laid out side by side as a static grid (home-orbit.css). Keyboard: tabbing into a card's
 * link scrolls the page to that station, so every card is reachable and seen when it has focus.
 */

/** The share of the section's scroll that opens the lid before the first station. */
const OPEN_SHARE = 0.12;
const STATION_COUNT = 4;
const SPAN = (1 - OPEN_SHARE) / STATION_COUNT;

interface StationDef {
  id: 'games' | 'news' | 'communities' | 'store';
  href: '/games' | '/news' | '/communities' | '/store';
  Icon: LucideIcon;
}

const STATIONS: readonly StationDef[] = [
  { id: 'games', href: '/games', Icon: Gamepad2 },
  { id: 'news', href: '/news', Icon: Newspaper },
  { id: 'communities', href: '/communities', Icon: Users },
  { id: 'store', href: '/store', Icon: ShoppingBag },
];

/** Is the page still: the Still motion setting or the system's reduced motion. Client only. */
function readStill(): boolean {
  if (typeof window === 'undefined') return false;
  return motionStill() || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** The page's tokens, for the 3D object's materials and its screen. */
function readPalette(el: HTMLElement): LaptopPalette {
  const cs = getComputedStyle(el);
  const v = (name: string) => cs.getPropertyValue(name).trim();
  const bg = v('--site-bg') || '#ffffff';
  return {
    dark: luminance(bg) < 0.4,
    bg,
    surface: v('--site-surface') || bg,
    subtle: v('--site-bg-subtle') || bg,
    border: v('--site-border'),
    text: v('--site-text'),
    muted: v('--site-text-muted'),
    accent: v('--site-accent'),
    accentFg: v('--site-accent-fg'),
    font: cs.fontFamily,
    mono: v('--site-font-mono') || 'monospace',
    rtl: (el.closest('[dir]')?.getAttribute('dir') ?? document.documentElement.dir) === 'rtl',
  };
}

/** Relative luminance of a CSS colour, through a 1px canvas so any syntax the browser accepts works. */
function luminance(color: string): number {
  const c = document.createElement('canvas');
  c.width = c.height = 1;
  const g = c.getContext('2d');
  if (!g) return 1;
  g.fillStyle = color;
  g.fillRect(0, 0, 1, 1);
  const [r, gr, b] = g.getImageData(0, 0, 1, 1).data;
  return (0.2126 * r + 0.7152 * gr + 0.0722 * b) / 255;
}

function hasWebGL(): boolean {
  try {
    const c = document.createElement('canvas');
    return !!(c.getContext('webgl2') ?? c.getContext('webgl'));
  } catch {
    return false;
  }
}

export function HomeStations({ gameTitles }: { gameTitles: readonly string[] }) {
  const { t } = useTranslation('feed');
  const id = useId();
  const sectionRef = useRef<HTMLElement | null>(null);
  const stageRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const sceneRef = useRef<LaptopScene | null>(null);
  const [active, setActive] = useState(0);
  const [still, setStill] = useState(false);
  // 'css' until the 3D object has drawn its first frame; 'gl' after; 'css' for good on a weak device or without WebGL.
  const [mode, setMode] = useState<'css' | 'gl'>('css');

  const copy = useMemo(
    () => [
      {
        title: t('home-st-games', { defaultValue: 'Games & Apps' }),
        body: t('home-st-games-body', {
          defaultValue: 'Party games, puzzles and stories you play in the browser, alone or with friends.',
        }),
        cta: t('home-st-games-cta', { defaultValue: 'Open Games & Apps' }),
      },
      {
        title: t('home-st-news', { defaultValue: 'News' }),
        body: t('home-st-news-body', { defaultValue: "The day's stories and the studio's own notes, in one place." }),
        cta: t('home-st-news-cta', { defaultValue: 'Open News' }),
      },
      {
        title: t('home-st-communities', { defaultValue: 'Communities' }),
        body: t('home-st-communities-body', {
          defaultValue: 'Groups around a game, a city or a craft, each with its own feed.',
        }),
        cta: t('home-st-communities-cta', { defaultValue: 'Open Communities' }),
      },
      {
        title: t('home-st-store', { defaultValue: 'Store' }),
        body: t('home-st-store-body', {
          defaultValue: 'Themes, frames and badges for your profile, bought with coins.',
        }),
        cta: t('home-st-store-cta', { defaultValue: 'Open Store' }),
      },
    ],
    [t],
  );
  const brand = t('home-st-brand', { defaultValue: 'RMH Studios' });
  const kicker = useCallback(
    (i: number) => t('home-st-kicker', { defaultValue: 'Station {{n}}', n: String(i + 1).padStart(2, '0') }),
    [t],
  );

  const screenFor = useCallback(
    (i: number): ScreenStation => ({
      index: i,
      total: STATION_COUNT,
      title: copy[i].title,
      body: copy[i].body,
      cta: copy[i].cta,
      rows: i === 0 ? gameTitles.slice(0, 3) : [],
      brand,
      kicker: kicker(i),
    }),
    [copy, gameTitles, brand, kicker],
  );

  // The latest station and screen builder, for the 3D loader below (which runs once).
  const activeRef = useRef(active);
  activeRef.current = active;
  const screenForRef = useRef(screenFor);
  screenForRef.current = screenFor;

  // Still is read after mount (the server cannot know it) and followed when the setting changes.
  useEffect(() => {
    const sync = () => setStill(readStill());
    sync();
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    mq.addEventListener('change', sync);
    const mo = new MutationObserver(sync);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    return () => {
      mq.removeEventListener('change', sync);
      mo.disconnect();
    };
  }, []);

  // Scroll: one layout read per animation frame, only while the section is near the viewport. Writes the progress as a
  // custom property (the line and the CSS laptop's lid read it) and the station as state (four values, so React renders
  // at most four times through the whole section).
  useEffect(() => {
    const section = sectionRef.current;
    const stage = stageRef.current;
    if (!section || !stage || still) {
      section?.style.removeProperty('--home-st-p');
      return;
    }
    let near = false;
    let ticking = false;
    let raf = 0;
    const read = () => {
      ticking = false;
      raf = 0;
      const span = section.offsetHeight - stage.offsetHeight;
      if (span <= 0) return;
      const p = clamp(-section.getBoundingClientRect().top / span, 0, 1);
      section.style.setProperty('--home-st-p', p.toFixed(4));
      const f = (p - OPEN_SHARE) / SPAN;
      setActive(clamp(Math.floor(f), 0, STATION_COUNT - 1));
      sceneRef.current?.setProgress(p, clamp(f - 0.5, 0, STATION_COUNT - 1));
    };
    const onScroll = () => {
      if (!near || ticking) return;
      ticking = true;
      raf = requestAnimationFrame(read);
    };
    const io = new IntersectionObserver(
      ([e]) => {
        near = e.isIntersecting;
        if (near) onScroll();
      },
      { rootMargin: '25% 0px' },
    );
    io.observe(section);
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll, { passive: true });
    return () => {
      if (raf) cancelAnimationFrame(raf);
      io.disconnect();
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onScroll);
    };
  }, [still]);

  // The 3D object: fetched when the section is within a screen of the viewport, on a device that can hold it.
  useEffect(() => {
    const section = sectionRef.current;
    const stage = stageRef.current;
    const canvas = canvasRef.current;
    if (!section || !stage || !canvas) return;
    if (isLowEndCapability() || !hasWebGL()) return;
    let cancelled = false;
    let scene: LaptopScene | null = null;
    let visIo: IntersectionObserver | null = null;
    let themeMo: MutationObserver | null = null;
    let ro: ResizeObserver | null = null;
    const onPointer = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse') return;
      const r = stage.getBoundingClientRect();
      scene?.setPointer(((e.clientX - r.left) / r.width) * 2 - 1, ((e.clientY - r.top) / r.height) * 2 - 1);
    };
    const start = async () => {
      try {
        const [{ createLaptopScene }] = await Promise.all([import('./laptop-scene'), document.fonts?.ready]);
        if (cancelled) return;
        const stillNow = readStill();
        scene = createLaptopScene(canvas, {
          still: stillNow,
          palette: readPalette(stage),
          onFirstFrame: () => !cancelled && setMode('gl'),
        });
        sceneRef.current = scene;
        scene.setStation(screenForRef.current(stillNow ? 0 : activeRef.current));
        // Kick one read so the lid matches the current scroll before the first frame.
        window.dispatchEvent(new Event('scroll'));
        visIo = new IntersectionObserver(([e]) => scene?.setVisible(e.isIntersecting));
        visIo.observe(stage);
        ro = new ResizeObserver(() => scene?.resize());
        ro.observe(canvas);
        let last = JSON.stringify(readPalette(stage));
        themeMo = new MutationObserver(() => {
          const next = readPalette(stage);
          const key = JSON.stringify(next);
          if (key === last) return;
          last = key;
          scene?.setPalette(next);
        });
        themeMo.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'dir', 'lang'] });
        stage.addEventListener('pointermove', onPointer, { passive: true });
        if (import.meta.env.DEV) (window as unknown as { __homeLaptop?: LaptopScene }).__homeLaptop = scene;
      } catch {
        // No context, or the chunk failed: the CSS laptop stays.
        scene?.dispose();
        scene = null;
        sceneRef.current = null;
      }
    };
    const io = new IntersectionObserver(
      ([e]) => {
        if (!e.isIntersecting) return;
        io.disconnect();
        void start();
      },
      { rootMargin: '100% 0px' },
    );
    io.observe(section);
    return () => {
      cancelled = true;
      io.disconnect();
      visIo?.disconnect();
      themeMo?.disconnect();
      ro?.disconnect();
      stage.removeEventListener('pointermove', onPointer);
      scene?.dispose();
      sceneRef.current = null;
    };
  }, []);

  // The screen follows the station (and the language).
  useEffect(() => {
    sceneRef.current?.setStation(screenFor(still ? 0 : active));
  }, [active, still, screenFor]);

  /** Scroll the page so station `i` is the one in view. */
  const goTo = useCallback(
    (i: number) => {
      const section = sectionRef.current;
      const stage = stageRef.current;
      if (!section || !stage) return;
      if (still) {
        document.getElementById(`${id}-card-${i}`)?.scrollIntoView({ block: 'center' });
        return;
      }
      const span = section.offsetHeight - stage.offsetHeight;
      const top = section.getBoundingClientRect().top + window.scrollY;
      window.scrollTo({ top: top + (OPEN_SHARE + SPAN * (i + 0.5)) * span, behavior: 'smooth' });
    },
    [id, still],
  );

  // A card's link taking keyboard focus brings its station into view.
  const onCardFocus = (i: number) => {
    if (!still && i !== active) goTo(i);
  };

  return (
    <section
      ref={sectionRef}
      className="home-stations"
      aria-labelledby={`${id}-h`}
      data-slot="home-stations"
      data-mode={mode}
    >
      <div ref={stageRef} className="home-stations__stage">
        <div className="home-stations__head">
          <h2 id={`${id}-h`} className="home-h2">
            {t('home-st-title', { defaultValue: 'Stations' })}
          </h2>
          <p className="home-muted">{t('home-st-lede', { defaultValue: 'Four places that keep the studio turning.' })}</p>
        </div>
        <div className="home-stations__object">
          <canvas ref={canvasRef} className="home-stations__canvas" aria-hidden />
          <div className="home-laptop-css" aria-hidden>
            <div className="home-laptop-css__lid">
              <div className="home-laptop-css__screen">
                <span className="home-mono">{kicker(still ? 0 : active)}</span>
                <span className="home-laptop-css__title">{copy[still ? 0 : active].title}</span>
                <span className="home-laptop-css__cta">{copy[still ? 0 : active].cta}</span>
              </div>
            </div>
            <div className="home-laptop-css__base" />
            <div className="home-laptop-css__plinth" />
          </div>
        </div>
        <ol className="home-stations__cards">
          {STATIONS.map((s, i) => (
            <li
              key={s.id}
              id={`${id}-card-${i}`}
              className="home-st-card"
              data-home-spot
              data-on={i === active ? '' : undefined}
              data-past={i < active ? '' : undefined}
            >
              <p className="home-st-card__idx home-mono">
                <span className="home-st-card__n">{String(i + 1).padStart(2, '0')}</span>
                <span aria-hidden> / {String(STATION_COUNT).padStart(2, '0')}</span>
              </p>
              <h3 className="home-st-card__title">
                <s.Icon aria-hidden className="home-st-card__icon" />
                {copy[i].title}
              </h3>
              <p className="home-st-card__body">{copy[i].body}</p>
              <Button asChild variant="default" className="home-btn home-btn--sm">
                <Link to={s.href} onFocus={() => onCardFocus(i)}>
                  {copy[i].cta}
                  <ArrowRight aria-hidden className="flip" />
                </Link>
              </Button>
            </li>
          ))}
        </ol>
        <div className="home-stations__nav">
          <div className="home-stations__progress" aria-hidden>
            <span />
          </div>
          <ol className="home-stations__dots" aria-label={t('home-st-dots', { defaultValue: 'Go to a station' })}>
            {STATIONS.map((s, i) => (
              <li key={s.id}>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  data-affordance="none"
                  className="home-dot"
                  aria-current={i === active ? 'step' : undefined}
                  onClick={() => goTo(i)}
                >
                  <span className="home-dot__mark" aria-hidden />
                  <span className="home-dot__label">{copy[i].title}</span>
                </Button>
              </li>
            ))}
          </ol>
        </div>
      </div>
    </section>
  );
}
