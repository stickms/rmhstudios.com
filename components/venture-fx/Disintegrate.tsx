import { useEffect, useMemo, useRef } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { parseRgb } from './color';
import { ScrollTrigger } from './gsap';
import { useWebglEffect } from './useWebglEffect';
import { morphAt } from './webgl/particles-math';
import type { ParticleParams } from './webgl/particles';

export interface DisintegrateChapter {
  id: string;
  /** Same-origin picture URL. Sampled for the particles; shown as an `<img>` in the fallback. */
  image: string;
  /** Alt text for the picture in the fallback (`''` for decoration). */
  alt: string;
  /** The chapter's copy. Always rendered, in both modes. */
  content: ReactNode;
}

export interface DisintegrateProps {
  /** Two or more chapters, top to bottom. */
  chapters: DisintegrateChapter[];
  /** Ground colour behind the particles (hex or rgb()). Default black. */
  background?: string;
  /** Aspect (width / height) the pictures are cropped to. Default 16 / 9. */
  aspect?: number;
  /** Particle budget multiplier, 0.25..1.5. Default 1 (40k desktop, 12k phone). */
  density?: number;
  /** Point size multiplier. Default 1. */
  size?: number;
  /** How far particles fly mid-morph, multiplier. Default 1. */
  scatter?: number;
  /** `end` pushes the picture toward the inline end on wide screens, leaving the start for copy. Default `end`. */
  align?: 'center' | 'end';
  /** Rendered in place of the default `<img>` in the fallback layout (e.g. wrap it in a `ClipReveal` or a frame). */
  renderStill?: (chapter: DisintegrateChapter) => ReactNode;
  className?: string;
  /** Extra class on each chapter's copy box (both modes): give it the site's panel look. */
  copyClassName?: string;
  style?: CSSProperties;
}

/**
 * Particle disintegration (igloo.inc): a picture breaks into particles and re-forms as the next one on scroll.
 *
 * Server HTML (and no JS, reduced motion, no WebGL, a failed picture, a lost context): each chapter is its still with
 * its copy under it. When the particles are ready the stills go and a full-screen stage (CSS `position: sticky`)
 * holds the particle picture while the same copy scrolls over it, one chapter per screen. The viewport centre passing
 * from one chapter's centre to the next's is the morph.
 */
export function Disintegrate({
  chapters,
  background = '#000000',
  aspect = 16 / 9,
  density = 1,
  size = 1,
  scatter = 1,
  align = 'end',
  renderStill,
  className = '',
  copyClassName = '',
  style,
}: DisintegrateProps) {
  const root = useRef<HTMLElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const key = `${chapters.map((c) => c.image).join('|')}#${background}#${aspect}#${density}#${size}#${scatter}#${align}`;
  const params = useMemo<ParticleParams>(
    () => ({
      sources: chapters.map((c) => c.image),
      state: { from: 0, to: 1, mix: 0 },
      aspect,
      background: parseRgb(background),
      density,
      size,
      scatter,
      shift: align === 'end' ? 1 : 0,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- key captures every input
    [key],
  );

  const status = useWebglEffect<ParticleParams>({
    host: stage,
    watch: root,
    load: () => import('./webgl/particles'),
    params,
    resetKey: key,
    enabled: chapters.length >= 2,
    rootMargin: '400px 0px',
    className: 'vfx-dis-canvas',
  });
  const live = status === 'live';

  useEffect(() => {
    const section = root.current;
    if (!live || !section) return;
    const items = Array.from(section.querySelectorAll<HTMLElement>(':scope > .vfx-dis-list > .vfx-dis-chapter'));
    const centers = new Float64Array(items.length);
    const update = () => {
      for (let i = 0; i < items.length; i++) {
        const r = items[i]!.getBoundingClientRect();
        centers[i] = r.top + r.height / 2;
      }
      morphAt(centers, window.innerHeight / 2, params.state);
    };
    const trigger = ScrollTrigger.create({
      trigger: section,
      start: 'top bottom',
      end: 'bottom top',
      onUpdate: update,
      onRefresh: update,
    });
    update();
    // The stills left and the stage arrived: every trigger below this one has moved.
    ScrollTrigger.refresh();
    return () => trigger.kill();
  }, [live, params]);

  return (
    <section
      ref={root}
      className={`vfx-dis${live ? ' vfx-is-live' : ''} ${className}`.trim()}
      style={{ '--vfx-dis-bg': background, ...style } as CSSProperties}
      data-vfx="disintegrate"
    >
      <div ref={stage} className="vfx-dis-stage" aria-hidden="true" />
      <div className="vfx-dis-list">
        {chapters.map((c) => (
          <article key={c.id} className="vfx-dis-chapter">
            <div className="vfx-dis-still">
              {renderStill ? renderStill(c) : <img src={c.image} alt={c.alt} loading="lazy" decoding="async" suppressHydrationWarning />}
            </div>
            <div className={`vfx-dis-copy ${copyClassName}`.trim()}>{c.content}</div>
          </article>
        ))}
      </div>
    </section>
  );
}
