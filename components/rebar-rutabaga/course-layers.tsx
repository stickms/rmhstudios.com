/**
 * The course pages' second pass (owner, 2026-12-17: "way more assets ... never a wall of text ... vary the way the
 * text is shown ... fill all available space"; spec "Second pass"). The pieces CoursePage lays out:
 *
 *   - three layers of picture: `Backdrop` (large toned pictures under the ground), `Mid` (a picture on two colour
 *     cut-outs beside the text) and `Cut` (a foreground cut-out over a slip's edge, never over a word);
 *   - shapes from organic.ts's straight steps (`Shape`): starbursts, splats, tape, bolts, ribbons, scribbles, arrows
 *     and cut-paper confetti;
 *   - text treatments: `Frags` (a long passage broken into fragments of different widths and faces), `Ransom` (each
 *     letter its own face and colour), `Wavy` (words along a wobbling path), plus the stamps, tags, balloons, index
 *     card, margin notes and picture-filled letters that are CSS on CoursePage's own elements.
 *
 * Everything decorative is `aria-hidden` and takes no pointer events; every word stays in the DOM, in reading order,
 * through `t()`.
 */
import { Fragment, useMemo, type CSSProperties, type ReactNode } from 'react';
import type { CourseId } from '@/lib/rebar-rutabaga/course-ids';
import { pictureSrc, type WorldPicture } from '@/lib/rebar-rutabaga/course-field';
import { arrowPath, blobPoints, boltPath, polygonCss, ribbonPath, rng, scribblePath, splatCss, starburstCss, tapeCss, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { lumpPath } from '@/lib/rebar-rutabaga/specimen';

/** A picture of the course's world at its own widths: a cut-out floats free, anything else is masked to a lump. */
export function WorldImg({ id, p, seed, eager, className, style, sizes }: { id: CourseId; p: WorldPicture; seed: number; eager?: boolean; className?: string; style?: CSSProperties; sizes?: string }) {
  const base = p.base ?? 320;
  const src = pictureSrc(id, p.name, base, p.single);
  const mask = p.cut ? undefined : polygonCss({ seed, points: 110, roughness: 0.18, spikes: 0.035 });
  return (
    <img
      className={className}
      src={src}
      srcSet={p.single ? undefined : `${src} ${base}w, ${pictureSrc(id, p.name, base * 2)} ${base * 2}w`}
      sizes={sizes ?? '(max-width: 820px) 34vw, 18vw'}
      width={p.w}
      height={p.h}
      alt=""
      aria-hidden="true"
      loading={eager ? 'eager' : 'lazy'}
      decoding="async"
      suppressHydrationWarning
      style={{ ...style, ...(mask ? { clipPath: mask } : null) }}
    />
  );
}

/**
 * The ground's pictures: large, toned into the course's palette, each placed once down the page (never tiled), under
 * the drifting colour lumps. Only the first loads eagerly; they move by transform in the full tier only.
 */
export function Backdrop({ id, back, seed }: { id: CourseId; back: readonly WorldPicture[]; seed: number }) {
  const clips = useMemo(() => back.map((_, i) => polygonCss({ seed: seed + i * 13, points: 140, roughness: 0.07, spikes: 0.015 })), [back, seed]);
  return (
    <>
      {back.map((p, i) => (
        <span key={p.name} className={`rc-back rc-back-${i}`}>
          <WorldImg id={id} p={{ ...p, cut: true }} seed={seed + i} eager={i === 0} className="rc-back-img" sizes="100vw" style={{ clipPath: clips[i] }} />
        </span>
      ))}
    </>
  );
}

/** A middle picture: a picture of the course's world standing on two drifting cut-paper shapes. */
export function Mid({ id, p, seed, className, shapes = ['splat', 'starburst'] }: { id: CourseId; p: WorldPicture; seed: number; className: string; shapes?: readonly [ShapeKind, ShapeKind] }) {
  return (
    <div className={`rc-fill ${className}`} aria-hidden="true">
      <Shape kind={shapes[0]} seed={seed} className="rc-fill-lump rc-fill-lump-a" />
      <Shape kind={shapes[1]} seed={seed + 31} className="rc-fill-lump rc-fill-lump-b" />
      <WorldImg id={id} p={p} seed={seed + 7} className="rc-fill-img" />
    </div>
  );
}

/** A foreground cut-out, pinned over the edge of a slip (its place is the class's CSS). */
export function Cut({ id, p, seed, className }: { id: CourseId; p: WorldPicture; seed: number; className: string }) {
  return (
    <span className={`rc-cut ${className}`} aria-hidden="true">
      <WorldImg id={id} p={p} seed={seed} className="rc-cut-img" sizes="160px" />
    </span>
  );
}

export type ShapeKind = 'starburst' | 'splat' | 'tape' | 'lump' | 'bolt' | 'ribbon' | 'scribble' | 'arrow' | 'confetti';

/** A shape cut from paper or drawn by hand, all straight steps. Colour and place come from the class. */
export function Shape({ kind, seed, className, style }: { kind: ShapeKind; seed: number; className: string; style?: CSSProperties }) {
  const d = useMemo(() => {
    switch (kind) {
      case 'starburst':
        return { clip: starburstCss({ seed, rays: 9 + (seed % 7), inner: 0.5, jitter: 0.3 }) };
      case 'splat':
        return { clip: splatCss({ seed, fingers: 6 + (seed % 4) }) };
      case 'tape':
        return { clip: tapeCss({ seed }) };
      case 'lump':
        return { clip: polygonCss({ seed, points: 110, roughness: 0.26, spikes: 0.05 }) };
      case 'bolt':
        return { path: boltPath({ seed, x1: 8, y1: 50, x2: 192, y2: 50, w: 9, teeth: 6 }), box: '0 0 200 100' };
      case 'ribbon':
        return { path: ribbonPath({ seed, x1: 6, y1: 30, x2: 294, y2: 30, w: 26, amp: 12 }), box: '0 0 300 60' };
      case 'scribble':
        return { line: scribblePath({ seed, x: 6, y: 6, w: 188, h: 68, loops: 10 }), box: '0 0 200 80' };
      case 'arrow':
        return { path: arrowPath({ seed, x1: 8, y1: 50, x2: 190, y2: 30, w: 5, head: 3 }), box: '0 0 200 80' };
      case 'confetti': {
        const r = rng(seed);
        return {
          bits: Array.from({ length: 22 }, (_, i) => lumpPath(8 + r() * 284, 8 + r() * 184, 3 + r() * 6, seed + i * 7, 7, 0.45)),
          box: '0 0 300 200',
        };
      }
    }
  }, [kind, seed]);
  if ('clip' in d) return <span className={`rc-shape rc-shape-${kind} ${className}`} aria-hidden="true" style={{ ...style, clipPath: d.clip }} />;
  return (
    <svg className={`rc-shape rc-shape-${kind} ${className}`} viewBox={d.box} aria-hidden="true" preserveAspectRatio="none" style={style}>
      {'path' in d ? <path d={d.path} /> : null}
      {'line' in d ? <path d={d.line} fill="none" /> : null}
      {'bits' in d ? d.bits!.map((b, i) => <path key={i} d={b} className={`rc-bit rc-bit-${i % 5}`} />) : null}
    </svg>
  );
}

/** The sentences of a passage (a full stop, question or exclamation mark, or the Arabic question mark, then space). */
export function sentences(text: string): string[] {
  return text.split(/(?<=[.!?؟…])\s+/u).filter(Boolean);
}

/**
 * A long passage as a column broken into fragments (spec, "a column split into fragments of different widths and
 * faces"): sentences grouped up to about 28 words, each fragment its own face, width and slip. The words, their order
 * and their single `t()` key stay; only the line breaks between sentences change.
 */
export function Frags({ text, className = '', max = 28, lead, between }: { text: string; className?: string; max?: number; lead?: ReactNode; between?: readonly ReactNode[] }) {
  const groups: string[] = [];
  let cur = '';
  for (const s of sentences(text)) {
    const words = (cur + ' ' + s).trim().split(/\s+/).length;
    if (cur && words > max) {
      groups.push(cur);
      cur = s;
    } else cur = (cur + ' ' + s).trim();
  }
  if (cur) groups.push(cur);
  return (
    <div className={`rc-frags ${className}`}>
      {lead}
      {groups.map((g, i) => (
        <Fragment key={i}>
          {/* a small picture of the course's world set into the column before every fragment but the first */}
          {i > 0 && between?.[i - 1] ? between[i - 1] : null}
          <p className={`rc-frag rc-frag-${i % 4}`}>{g}</p>
        </Fragment>
      ))}
    </div>
  );
}

/**
 * A ransom note: every letter its own face and colour, the words kept whole so a line never breaks inside one. A
 * joined script (Arabic, Hebrew) is cut by word instead, so its letters stay joined, and the run takes the direction
 * of its own words.
 */
export function Ransom({ text }: { text: string }) {
  const rtl = /[\u0590-\u08ff]/.test(text);
  let k = 0;
  return (
    <span dir={rtl ? 'rtl' : 'ltr'} className="rc-rn-run">
      {text.split(/(\s+)/).map((w, i) => {
        if (/^\s+$/.test(w)) return w;
        if (rtl) {
          k += 1;
          return (
            <span key={i} className={`rc-rn-w rc-rn rc-rn-${(k * 7) % 6}`}>
              {w}
            </span>
          );
        }
        return (
          <span key={i} className="rc-rn-w">
            {Array.from(w).map((ch) => {
              k += 1;
              return (
                <span key={k} className={`rc-rn rc-rn-${(k * 7) % 6}`}>
                  {ch}
                </span>
              );
            })}
          </span>
        );
      })}
    </span>
  );
}

/**
 * Words along a wobbling path. The visible words are SVG text on a `textPath` (selectable, decorative to a screen
 * reader); the same words sit beside it, visually hidden, for assistive technology.
 */
export function Wavy({ text, seed, uid, className = '' }: { text: string; seed: number; uid: string; className?: string }): ReactNode {
  const path = useMemo(() => wobbleLine({ seed, x1: 6, y1: 34, x2: 594, y2: 30, amp: 14, step: 6 }), [seed]);
  return (
    <span className={`rc-wavy ${className}`}>
      <span className="rc-vh">{text}</span>
      <svg viewBox="0 0 600 60" aria-hidden="true" preserveAspectRatio="xMinYMid meet">
        <path id={uid} d={path} fill="none" />
        <text>
          <textPath href={`#${uid}`}>{text}</textPath>
        </text>
      </svg>
    </span>
  );
}

const pctOf = (pts: readonly (readonly [number, number])[]) => `polygon(${pts.map(([x, y]) => `${x.toFixed(1)}% ${y.toFixed(1)}%`).join(', ')})`;

/**
 * A speech balloon: a lumpy outline filling most of the box, with a tail cut down to the bottom inline-start corner
 * (`tail` 0 to 100 along the bottom edge). Straight steps only, like every other shape here.
 */
export function balloonCss(seed: number, tail = 14): string {
  const pts = blobPoints({ seed, cx: 50, cy: 44, r: 45, points: 96, roughness: 0.08, spikes: 0.012, aspect: 1.1 }).map(([x, y]) => [Math.min(100, Math.max(0, x)), Math.min(88, Math.max(0, y)) * 1.0] as const);
  // the point at the bottom nearest the tail's root becomes the tail
  let k = 0;
  let best = Infinity;
  pts.forEach(([x, y], i) => {
    const d = Math.abs(x - (tail + 12)) + Math.abs(y - 88) * 2;
    if (d < best) {
      best = d;
      k = i;
    }
  });
  const [x, y] = pts[k]!;
  const out = [...pts.slice(0, k), [x + 7, y] as const, [tail, 100] as const, [x - 3, y] as const, ...pts.slice(k + 1)];
  return pctOf(out);
}

/** A luggage tag: a torn-edged card whose inline-start end is cut to a point, with a lumpy hole punched in it. */
export function tagCss(seed: number): string {
  const r = rng(seed);
  const j = () => (r() - 0.5) * 1.6;
  const pts: [number, number][] = [[0, 50], [9 + j(), 2]];
  for (let i = 1; i <= 8; i++) pts.push([9 + i * 11.3 + j(), 1 + r() * 2]);
  for (let i = 1; i <= 6; i++) pts.push([99 - r() * 2, (i / 6) * 98]);
  for (let i = 8; i >= 1; i--) pts.push([9 + i * 11.3 + j(), 98 + r() * 2]);
  pts.push([9 + j(), 98]);
  return pctOf(pts);
}
