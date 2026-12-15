import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { motionStill } from '@/lib/appearance/prefs';
import { isLowEndCapability } from '@/lib/low-end';
import { STATION_COUNT, STATION_EVENT, useStationCopy } from './HomeStations';
import type { LaptopPalette, LaptopScene } from './laptop-scene';
import './home-orbit.css';

/**
 * The hero's object (Home, Orbit 2026-12-14): a modern laptop on a plinth, its screen showing the release the hero
 * names (owner: "you should still integrate 3D objects"). The lid opens once as the page arrives; after that it turns
 * toward a mouse anywhere in the window, up to about 14 degrees. Pointing at a station card below (HomeStations.tsx, `home:station`)
 * puts that station on the screen until the pointer leaves.
 *
 * Progressive, and the box never changes size (no layout shift): the server draws a CSS laptop whose screen is the
 * banner itself. three.js is fetched by a dynamic import after the page is idle, only on a device that can hold it
 * (`lib/low-end.ts`) with a WebGL context; the 3D object fades in over the CSS one on its first frame. Decorative: the
 * hero's words carry everything it shows, so the whole object is hidden from assistive technology.
 *
 * Cost: laptop-scene.ts's header (on demand; a bounded 1.4s opening; nothing at rest). Under Still the lid is open and
 * the object does not turn.
 */

function readStill(): boolean {
  if (typeof window === 'undefined') return false;
  return motionStill() || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** The page's tokens, for the object's materials and its screen. */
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

function loadImage(src: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.decoding = 'async';
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = src;
  });
}

export function HomeObject({ banner }: { banner: string | null }) {
  const { t } = useTranslation('feed');
  const boxRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  // css: the closed stand-in the server draws; gl: the 3D laptop has drawn; flat: no 3D here, the CSS lid opens.
  const [mode, setMode] = useState<'css' | 'gl' | 'flat'>('css');
  const copy = useStationCopy();
  const brand = t('home-st-brand', { defaultValue: 'RMH Studios' });
  const kickers = [0, 1, 2, 3].map((i) =>
    t('home-st-kicker', { defaultValue: 'Station {{n}}', n: String(i + 1).padStart(2, '0') }),
  );
  // The latest words for the screen, read by the loader below (which runs once).
  const screenRef = useRef({ copy, brand, kickers });
  screenRef.current = { copy, brand, kickers };

  useEffect(() => {
    const box = boxRef.current;
    const canvas = canvasRef.current;
    if (!box || !canvas) return;
    if (isLowEndCapability() || !hasWebGL()) {
      setMode('flat');
      return;
    }
    let cancelled = false;
    let scene: LaptopScene | null = null;
    let picture: HTMLImageElement | null = null;
    let themeMo: MutationObserver | null = null;
    let ro: ResizeObserver | null = null;
    let visIo: IntersectionObserver | null = null;
    // The laptop turns toward the mouse wherever it is in the window (owner, 2026-12-15), not only over its own box:
    // the pointer's offset from the laptop's centre, over half the window, so the window's edges are the full turn.
    const onPointer = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse' || !scene) return;
      const r = box.getBoundingClientRect();
      const clamp = (v: number) => Math.max(-1, Math.min(1, v));
      scene.setPointer(
        clamp((e.clientX - (r.left + r.width / 2)) / (window.innerWidth / 2)),
        clamp((e.clientY - (r.top + r.height / 2)) / (window.innerHeight / 2)),
      );
    };
    const onLeave = () => scene?.setPointer(0, 0);
    const onStation = (e: Event) => {
      if (!scene) return;
      const i = (e as CustomEvent<number | null>).detail;
      if (i == null) {
        scene.setImage(picture);
        return;
      }
      const { copy: c, brand: b, kickers: k } = screenRef.current;
      scene.setImage(null);
      scene.setStation({
        index: i,
        total: STATION_COUNT,
        title: c[i].title,
        body: c[i].body,
        cta: c[i].cta,
        rows: [],
        brand: b,
        kicker: k[i],
      });
    };
    const start = async () => {
      try {
        const [{ createLaptopScene }, img] = await Promise.all([
          import('./laptop-scene'),
          banner ? loadImage(banner) : Promise.resolve(null),
          document.fonts?.ready,
        ]);
        if (cancelled) return;
        picture = img;
        const still = readStill();
        const palette = readPalette(box);
        scene = createLaptopScene(canvas, {
          still,
          palette,
          pointerGain: 4,
          // Turned toward the words: from the inline end, so an Arabic page mirrors it.
          restAz: palette.rtl ? 0.42 : -0.42,
          restEl: 0.3,
          air: 1.32,
          onFirstFrame: () => !cancelled && setMode('gl'),
        });
        if (picture) scene.setImage(picture);
        else onStation(new CustomEvent(STATION_EVENT, { detail: 0 }));
        // Closed while the canvas fades in over the closed CSS stand-in (620ms, home-orbit.css), then it opens.
        scene.open(1400, 420);
        ro = new ResizeObserver(() => scene?.resize());
        ro.observe(canvas);
        visIo = new IntersectionObserver(([e]) => scene?.setVisible(e.isIntersecting));
        visIo.observe(box);
        let last = JSON.stringify(readPalette(box));
        themeMo = new MutationObserver(() => {
          const next = readPalette(box);
          const key = JSON.stringify(next);
          if (key === last) return;
          last = key;
          scene?.setPalette(next);
        });
        themeMo.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'dir', 'lang'] });
        if (!still) {
          window.addEventListener('pointermove', onPointer, { passive: true });
          document.documentElement.addEventListener('pointerleave', onLeave);
        }
        window.addEventListener(STATION_EVENT, onStation);
        if (import.meta.env.DEV) (window as unknown as { __homeLaptop?: LaptopScene }).__homeLaptop = scene;
      } catch {
        // No context, or the chunk failed: the CSS laptop stays, and opens.
        scene?.dispose();
        scene = null;
        if (!cancelled) setMode('flat');
      }
    };
    // After the page has settled, so the object never competes with the hero's words or the feed's first posts.
    const ric = typeof window.requestIdleCallback === 'function';
    const idle = ric
      ? window.requestIdleCallback(() => void start(), { timeout: 1500 })
      : window.setTimeout(() => void start(), 600);
    return () => {
      cancelled = true;
      if (ric) window.cancelIdleCallback(idle);
      else window.clearTimeout(idle);
      ro?.disconnect();
      visIo?.disconnect();
      themeMo?.disconnect();
      window.removeEventListener('pointermove', onPointer);
      document.documentElement.removeEventListener('pointerleave', onLeave);
      window.removeEventListener(STATION_EVENT, onStation);
      scene?.dispose();
    };
  }, [banner]);

  return (
    <div ref={boxRef} className="home-object" data-mode={mode} aria-hidden>
      <canvas ref={canvasRef} className="home-object__canvas" />
      <div className="home-laptop-css">
        <div className="home-laptop-css__lid">
          <div className="home-laptop-css__screen">
            {banner ? <OptimizedImage src={banner} alt="" width={640} sizes="260px" priority /> : null}
          </div>
        </div>
        <div className="home-laptop-css__base" />
        <div className="home-laptop-css__plinth" />
      </div>
    </div>
  );
}
