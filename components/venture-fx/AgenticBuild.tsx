import type { CSSProperties, ReactNode, RefObject } from 'react';
import { assignParts, buildSchedule, entryPoint } from './build-math';
import { isRtl } from './prefers';
import { useGsapScope } from './useGsapScope';

export interface BuildAgent {
  /** Shown on the cursor's tag. */
  name: string;
  /** Cursor and selection colour (any CSS colour). */
  color: string;
  /** Tag text colour on `color`. Default white. */
  ink?: string;
}

export interface AgenticBuildProps {
  agents: readonly BuildAgent[];
  /**
   * The section. Mark each piece to assemble with `data-fx-build` (empty, or an agent's name to give it to that
   * agent). Pieces build in document order.
   */
  children: ReactNode;
  /** Cap on the whole build, seconds. Default 5. */
  maxDuration?: number;
  /** Where the build starts, as a ScrollTrigger position for the section's top. Default `top 72%`. */
  start?: string;
  className?: string;
  style?: CSSProperties;
}

const PART = '[data-fx-build]';

/**
 * Agentic build (saai.pro, Joel Califa's Swarm): a swarm of labelled cursors flies in and assembles a section.
 *
 * Each cursor flies to its next `data-fx-build` piece, presses, and drags from the piece's inline-start corner to the
 * opposite one while the piece opens behind it (a clip-path that follows the drag) inside a dashed selection in the
 * agent's colour; when the swarm is done the cursors fly out. The pieces' hidden start state comes from the
 * stylesheet (motion allowed, scripting enabled), with a 3s CSS failsafe that shows them if the script never runs.
 * Server HTML, no JS and reduced motion: the finished section, with no cursors. Focus moving into an unbuilt piece
 * finishes the build at once, so keyboard users never land on something invisible.
 */
export function AgenticBuild({ agents, children, maxDuration = 5, start = 'top 72%', className = '', style }: AgenticBuildProps) {
  const agentKey = agents.map((a) => `${a.name}:${a.color}`).join('|');
  const ref: RefObject<HTMLDivElement | null> = useGsapScope<HTMLDivElement>(
    ({ gsap, reduced }) => {
      const root = ref.current;
      if (!root) return;
      root.classList.add('vfx-build-armed');
      const parts = Array.from(root.querySelectorAll<HTMLElement>(PART));
      const cursors = Array.from(root.querySelectorAll<HTMLElement>(':scope > .vfx-build-cursors > .vfx-build-cursor'));
      const finish = () => {
        root.classList.add('vfx-build-done');
        gsap.set(parts, { clearProps: 'opacity,clipPath,transform' });
        parts.forEach((p) => p.classList.remove('vfx-build-active'));
        gsap.set(cursors, { autoAlpha: 0 });
      };
      if (reduced || parts.length === 0 || cursors.length === 0) {
        finish();
        return () => root.classList.remove('vfx-build-armed', 'vfx-build-done');
      }

      const rtl = isRtl(root);
      const assignment = assignParts(
        parts.map((p) => p.getAttribute('data-fx-build')),
        agents,
      );
      const steps = buildSchedule(assignment, cursors.length, { maxTotal: maxDuration });
      // Closed: a sliver at the inline-start top corner.
      const closed = rtl ? 'inset(0% 0% 100% 100%)' : 'inset(0% 100% 100% 0%)';
      const open = 'inset(0% 0% 0% 0%)';
      gsap.set(parts, { opacity: 0, clipPath: closed });
      gsap.set(cursors, { autoAlpha: 0, x: 0, y: 0 });

      const tl = gsap.timeline({
        paused: true,
        onComplete: finish,
      });
      let built = false;

      const run = () => {
        if (built) return;
        built = true;
        const box = root.getBoundingClientRect();
        const w = box.width;
        const h = box.height;
        cursors.forEach((c, i) => {
          const p = entryPoint(i, cursors.length, w, h);
          tl.set(c, { x: p.x, y: p.y, autoAlpha: 1 }, 0);
        });
        for (const s of steps) {
          const part = parts[s.part]!;
          const cursor = cursors[s.agent]!;
          const r = part.getBoundingClientRect();
          const x0 = (rtl ? r.right : r.left) - box.left;
          const x1 = (rtl ? r.left : r.right) - box.left;
          const y0 = r.top - box.top;
          const y1 = r.bottom - box.top;
          const travel = s.arrive - s.depart;
          const work = s.done - s.arrive;
          const colour = agents[s.agent]?.color ?? 'currentColor';
          // Arcs: x and y take different eases, so the flight curves instead of running on a ruler.
          tl.to(cursor, { x: x0, duration: travel, ease: 'power1.inOut' }, s.depart)
            .to(cursor, { y: y0, duration: travel, ease: 'power3.inOut' }, s.depart)
            .to(cursor, { scale: 0.82, duration: 0.08, ease: 'power2.out' }, s.arrive)
            .call(
              () => {
                part.style.setProperty('--vfx-build-c', colour);
                part.classList.add('vfx-build-active');
              },
              undefined,
              s.arrive,
            )
            .to(part, { opacity: 1, duration: Math.min(0.25, work * 0.4), ease: 'none' }, s.arrive)
            .to(part, { clipPath: open, duration: work, ease: 'power2.inOut' }, s.arrive)
            .to(cursor, { x: x1, y: y1, duration: work, ease: 'power2.inOut' }, s.arrive)
            .to(cursor, { scale: 1, duration: 0.12, ease: 'power2.out' }, s.done)
            .call(() => part.classList.remove('vfx-build-active'), undefined, s.done + 0.35);
        }
        cursors.forEach((c, i) => {
          const p = entryPoint(i + 2, cursors.length, w, h);
          const last = steps.filter((s) => s.agent === i).reduce((m, s) => Math.max(m, s.done), 0);
          tl.to(c, { x: p.x, y: p.y, duration: 0.7, ease: 'power2.in' }, Math.max(last + 0.15, 0)).to(
            c,
            { autoAlpha: 0, duration: 0.25 },
            Math.max(last + 0.6, 0),
          );
        });
        tl.play(0);
      };

      const trigger = gsap.timeline({
        scrollTrigger: { trigger: root, start, once: true, onEnter: run },
      });
      const onFocus = (e: FocusEvent) => {
        if (root.classList.contains('vfx-build-done')) return;
        if (!(e.target as Element).closest(PART)) return;
        run();
        tl.progress(1);
      };
      root.addEventListener('focusin', onFocus);
      return () => {
        root.removeEventListener('focusin', onFocus);
        trigger.scrollTrigger?.kill();
        tl.kill();
        root.classList.remove('vfx-build-armed', 'vfx-build-done');
        parts.forEach((p) => {
          p.classList.remove('vfx-build-active');
          p.style.removeProperty('--vfx-build-c');
        });
      };
    },
    [agentKey, maxDuration, start],
  );

  return (
    <div ref={ref} className={`vfx-build ${className}`.trim()} style={style} data-vfx="build">
      {children}
      <div className="vfx-build-cursors" aria-hidden="true">
        {agents.map((a) => (
          <div
            key={a.name}
            className="vfx-build-cursor"
            style={{ '--vfx-build-c': a.color, '--vfx-build-ink': a.ink ?? '#ffffff' } as CSSProperties}
          >
            <svg className="vfx-build-arrow" viewBox="0 0 16 20" width="16" height="20" focusable="false">
              <path d="M1 1 L1 16 L5 12 L8 19 L11 17.6 L8 11 L14 11 Z" />
            </svg>
            <span className="vfx-build-tag">{a.name}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
