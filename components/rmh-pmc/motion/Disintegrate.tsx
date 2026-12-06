import { useEffect, useMemo, useRef } from 'react';
import type { ReactNode } from 'react';
import { MEDIA } from '../media';
import type { PmcMediaId } from '../media';
import { ScrollTrigger } from './gsap';
import { Still } from './Still';
import { useWebglEffect } from './useWebglEffect';
import { morphAt } from './webgl/particles-math';
import type { Morph } from './webgl/particles-math';
import type { ParticleParams } from './webgl/particles';

export interface DisintegrateChapter {
  id: string;
  media: PmcMediaId;
  /** The chapter's copy: place, title, paragraphs. Always rendered, in both modes. */
  content: ReactNode;
}

/**
 * The Operations chapters. Server HTML (and no-JS, reduced motion, no WebGL, a lost context): each chapter is its
 * still, opened by the aperture, with its copy under it.
 *
 * When the particle effect is ready the stills go away and a full-screen stage (CSS `position: sticky`, driven for
 * its morph by a ScrollTrigger) holds the particle picture while the same copy scrolls over it, one chapter per
 * screen. The viewport centre passing from one chapter's centre to the next's is the morph: picture A lifts off in a
 * left-to-right wave on noise and settles as picture B.
 */
export function Disintegrate({ chapters, className = '' }: { chapters: DisintegrateChapter[]; className?: string }) {
  const root = useRef<HTMLElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const sources = chapters.map((c) => MEDIA[c.media].poster);
  const sourceKey = sources.join('|');
  const params = useMemo<ParticleParams>(
    () => ({ sources: sourceKey.split('|'), state: { from: 0, to: 1, mix: 0 } as Morph }),
    [sourceKey],
  );

  const status = useWebglEffect<ParticleParams>({
    host: stage,
    watch: root,
    load: () => import('./webgl/particles'),
    params,
    rootMargin: '400px 0px',
    className: 'fx-particles',
  });
  const live = status === 'live';

  useEffect(() => {
    const section = root.current;
    if (!live || !section) return;
    const items = Array.from(section.querySelectorAll<HTMLElement>('.ops-chapter'));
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
    <section ref={root} className={`ops-chapters dis${live ? ' dis-live' : ''} ${className}`.trim()}>
      <div ref={stage} className="dis-stage" aria-hidden="true" />
      <div className="ops-list">
        {chapters.map((c) => (
          <article key={c.id} className="ops-chapter">
            <div className="ops-still">
              <Still media={c.media} ratio="16 / 9" />
            </div>
            <div className="ops-copy">{c.content}</div>
          </article>
        ))}
      </div>
    </section>
  );
}
