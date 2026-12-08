/**
 * Split-flap cells for the board. A cell is a fixed number of character tiles: the text is upper-cased, cut to the
 * width (an ellipsis marks the cut) and padded with blank tiles, so columns line up like a Solari board. The tiles are
 * aria-hidden; the cell's full text is in a screen-reader span, so nothing is lost to the cut.
 *
 * The server prints every tile with its final character. On the client, `useBoardFlip` re-reads the board once as it
 * scrolls into view: each tile shuffles through a few glyphs of its own kind, left to right and top to bottom, then
 * lands. Nothing is hidden before the script runs, and with reduced motion (or the site's "still" choice) nothing
 * moves at all.
 */
import { useEffect } from 'react';
import type { RefObject } from 'react';
import { calm } from './calm';

export function fit(text: string, width: number, lines = 1): string[][] {
  const t = text.toUpperCase().replace(/\s+/g, ' ').trim();
  const out: string[] = [];
  let rest = t;
  while (out.length < lines && rest.length > 0) {
    if (rest.length <= width) {
      out.push(rest);
      rest = '';
      break;
    }
    // break at the last space that fits; a single word longer than the width is cut
    const at = rest.lastIndexOf(' ', width);
    const cut = at > 0 ? at : width;
    out.push(rest.slice(0, cut).trim());
    rest = rest.slice(cut).trim();
  }
  if (rest.length > 0 && out.length > 0) {
    const last = out[out.length - 1]!;
    out[out.length - 1] = `${last.slice(0, Math.max(0, width - 1)).trimEnd()}…`;
  }
  if (out.length === 0) out.push('');
  return out.map((l) => l.padEnd(width, ' ').split(''));
}

export function Cell({
  text,
  width,
  lines = 1,
  className = '',
  full,
  plain,
}: {
  text: string;
  width: number;
  /** How many rows of tiles the text may fill before an ellipsis marks the cut. */
  lines?: number;
  className?: string;
  /** What a screen reader hears when it differs from the printed text (the uncut name). */
  full?: string;
  /** Narrow screens set this cell as plain wrapping text instead of tiles (see index.css). */
  plain?: boolean;
}) {
  return (
    <>
      <span className={`lxb-cell ${className}`} dir="ltr" aria-hidden data-plain={plain ? '' : undefined}>
        {fit(text, width, lines).map((row, r) => (
          <span key={r} className="lxb-cell__row">
            {row.map((ch, i) => (
              <span key={i} className="lxb-fl" data-blank={ch === ' ' ? '' : undefined}>
                {ch === ' ' ? ' ' : ch}
              </span>
            ))}
          </span>
        ))}
      </span>
      {plain ? (
        <span className="lxb-plain" aria-hidden>
          {text}
        </span>
      ) : null}
      <span className="sr-only">{full ?? text}</span>
    </>
  );
}

/** Edit the tile's own text node, so React's reference to it stays valid for later data changes. */
function setGlyph(el: HTMLElement, ch: string) {
  if (el.firstChild) (el.firstChild as Text).data = ch;
}

const LETTERS = 'ABCDEFGHIJKLMNOPRSTUVWXYZ';
const DIGITS = '0123456789';

/** Shuffle the tiles of a board once, the first time it is mostly in view. */
export function useBoardFlip(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const root = ref.current;
    if (!root || calm() || typeof IntersectionObserver === 'undefined') return;
    let raf = 0;
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        io.disconnect();
        const rows = Array.from(root.querySelectorAll<HTMLElement>('[data-flip-row]'));
        const plan: { el: HTMLElement; final: string; start: number; ticks: number; pool: string }[] = [];
        rows.forEach((row, r) => {
          Array.from(row.querySelectorAll<HTMLElement>('.lxb-fl:not([data-blank])')).forEach((el, k) => {
            const final = el.textContent ?? '';
            if (!/[A-Z0-9]/.test(final)) return;
            plan.push({
              el,
              final,
              start: r * 40 + k * 12,
              ticks: 3 + ((r + k) % 4),
              pool: /[0-9]/.test(final) ? DIGITS : LETTERS,
            });
          });
        });
        const t0 = performance.now();
        let left = plan.length;
        const frame = (now: number) => {
          const t = now - t0;
          for (const p of plan) {
            if (p.ticks < 0 || t < p.start) continue;
            const step = Math.floor((t - p.start) / 55);
            if (step >= p.ticks) {
              setGlyph(p.el, p.final);
              p.el.removeAttribute('data-turn');
              p.ticks = -1;
              left--;
            } else {
              setGlyph(p.el, p.pool[Math.floor(Math.random() * p.pool.length)]!);
              p.el.setAttribute('data-turn', String(step % 2));
            }
          }
          if (left > 0 && !document.hidden) raf = requestAnimationFrame(frame);
          else for (const p of plan) if (p.ticks >= 0) setGlyph(p.el, p.final);
        };
        raf = requestAnimationFrame(frame);
      },
      { threshold: 0.15 },
    );
    io.observe(root);
    return () => {
      io.disconnect();
      cancelAnimationFrame(raf);
    };
  }, [ref]);
}
