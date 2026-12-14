import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { Shuffle } from 'lucide-react';
import { IconButton } from '@/components/ui/icon-button';
import { nextShape, shapeForPath, SPECIMEN_POINTS, type ShapeId } from '@/lib/specimen/shapes';
import type { Specimen } from '@/lib/specimen/engine';
import { usePathname } from './shell-router-state';
import './specimen.css';

/**
 * THE SPECIMEN (owner, 2026-12-14: "play with the sidebars a lot, … more interactivity and fun changing elements like
 * 3D objects or abstract geometries"). At the margin's foot stands a body of points drawn as the globe's halftone, in
 * a form for the place you are in: a sphere on the feed, a torus on Explore, a lattice cube on Games, a ripple on the
 * news, stacked rings in the library, two linked rings in your messages. Move between places and it flows into the
 * next form; rest the pointer on a place in the stem and it shows that place's form before you go, so the stem, the
 * globe and the specimen read as one instrument.
 *
 * Hands on: drag it and it turns and coasts; pass over it and the points part round the pointer; press it (or its
 * shuffle button, the keyboard's way in) and it bursts and gathers as the next form; scroll the page and it spins.
 * The form's name and its point count are the caption, announced politely when the form changes.
 *
 * The engine (lib/specimen/engine.ts) arrives in its own chunk once the page is idle; the frame is the same size
 * before and after, so nothing moves when it lands. Its cost and its rest rules are stated there.
 */
export function MarginSpecimen() {
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const engine = useRef<Specimen | null>(null);
  const place = shapeForPath(pathname);
  const [chosen, setChosen] = useState<ShapeId | null>(null);
  const [preview, setPreview] = useState<ShapeId | null>(null);
  const shape = preview ?? chosen ?? place;
  const shapeRef = useRef(shape);
  shapeRef.current = shape;

  // A new place forgets a form the reader chose on the last one.
  useEffect(() => setChosen(null), [place]);

  // The engine, once the page is idle.
  useEffect(() => {
    let gone = false;
    const load = () =>
      void import('@/lib/specimen/engine').then(({ Specimen: Engine }) => {
        const canvas = canvasRef.current;
        if (gone || !canvas) return;
        engine.current = new Engine(canvas, shapeRef.current, {
          still: () =>
            document.documentElement.getAttribute('data-jelly-motion') === 'still' ||
            window.matchMedia('(prefers-reduced-motion: reduce)').matches,
          tempo: () => Number(getComputedStyle(document.documentElement).getPropertyValue('--tempo')) || 1,
        });
      });
    const idle = (window as { requestIdleCallback?: Window['requestIdleCallback'] }).requestIdleCallback;
    const id = idle ? idle.call(window, load, { timeout: 3000 }) : window.setTimeout(load, 700);
    return () => {
      gone = true;
      if (idle) window.cancelIdleCallback?.(id);
      else window.clearTimeout(id);
      engine.current?.dispose();
      engine.current = null;
    };
  }, []);

  // Each new form: flow into it (a press bursts first; see `next`).
  const burstNext = useRef(false);
  useEffect(() => {
    engine.current?.setShape(shape, burstNext.current);
    burstNext.current = false;
  }, [shape]);

  const next = () => {
    burstNext.current = true;
    setPreview(null);
    setChosen(nextShape(shapeRef.current));
  };

  // A press on the body itself (the engine tells a press from a drag).
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const press = () => next();
    canvas.addEventListener('specimen-press', press);
    return () => canvas.removeEventListener('specimen-press', press);
  });

  // The stem previews: a place under the pointer, or reached by keyboard, shows its form until the pointer leaves.
  useEffect(() => {
    const stem = document.querySelector('.site-sidebar');
    if (!stem) return;
    let last: string | null = null;
    const aim = (e: Event) => {
      const link = (e.target as Element | null)?.closest?.('a.site-sidebar__link[href]');
      const href = link?.getAttribute('href');
      if (!href || !href.startsWith('/') || href === last) return;
      last = href;
      setPreview(shapeForPath(href));
    };
    const leave = () => {
      last = null;
      setPreview(null);
    };
    stem.addEventListener('pointerover', aim, { passive: true });
    stem.addEventListener('focusin', aim);
    stem.addEventListener('pointerleave', leave, { passive: true });
    stem.addEventListener('focusout', leave);
    return () => {
      stem.removeEventListener('pointerover', aim);
      stem.removeEventListener('focusin', aim);
      stem.removeEventListener('pointerleave', leave);
      stem.removeEventListener('focusout', leave);
    };
  }, []);

  const names: Record<ShapeId, string> = {
    sphere: t('shell-specimen-sphere', { defaultValue: 'Sphere' }),
    torus: t('shell-specimen-torus', { defaultValue: 'Torus' }),
    knot: t('shell-specimen-knot', { defaultValue: 'Trefoil knot' }),
    cube: t('shell-specimen-cube', { defaultValue: 'Cube' }),
    helix: t('shell-specimen-helix', { defaultValue: 'Double helix' }),
    icosahedron: t('shell-specimen-icosahedron', { defaultValue: 'Icosahedron' }),
    octahedron: t('shell-specimen-octahedron', { defaultValue: 'Octahedron' }),
    spiral: t('shell-specimen-spiral', { defaultValue: 'Spiral' }),
    stack: t('shell-specimen-stack', { defaultValue: 'Stacked rings' }),
    hyperboloid: t('shell-specimen-hyperboloid', { defaultValue: 'Hyperboloid' }),
    mobius: t('shell-specimen-mobius', { defaultValue: 'Möbius strip' }),
    wave: t('shell-specimen-wave', { defaultValue: 'Wave' }),
    rings: t('shell-specimen-rings', { defaultValue: 'Linked rings' }),
  };

  return (
    <figure className="site-margin__specimen" data-shape={shape} style={{ '--n': SPECIMEN_POINTS } as CSSProperties}>
      <canvas ref={canvasRef} className="site-margin__specimen-body" aria-hidden />
      <figcaption className="site-margin__specimen-caption">
        <span aria-live="polite">
          <span className="site-margin__specimen-name">{names[shape]}</span>
          <span className="site-margin__specimen-count">
            {t('shell-specimen-points', { defaultValue: '{{n}} points', n: SPECIMEN_POINTS })}
          </span>
        </span>
        <IconButton
          icon={Shuffle}
          label={t('shell-specimen-next', { defaultValue: 'Next form' })}
          onClick={next}
        />
      </figcaption>
    </figure>
  );
}
