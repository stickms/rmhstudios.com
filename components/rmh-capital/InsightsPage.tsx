/**
 * RMH Capital, insights (`/rmh-capital/insights`), newest first. The lead holds the heading, one sentence, a drawing
 * of every piece on a line of dates (a link each, at the height of its subject), and a chip per subject; the newest
 * piece follows, large, with the opening of its text, then the rest four to a column (three on a short screen or a
 * phone), each column sized to its cards. The link to the Chair's letter takes the last column's free place. The
 * rail names the panel on screen (the page, then the piece the panel opens with), never a date.
 *
 * A chip hides nothing. It travels the tape to the first piece in its subject (eased, instant under reduced motion),
 * marks every piece in that subject, says how many there are and moves focus to the first one. "All insights"
 * travels back to the start and clears the marks. The server renders every piece, unmarked.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { formatDate } from '@/lib/core/format';
import { useAxes } from './chrome/axes';
import { INSIGHT_CATEGORIES, INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import type { Insight, InsightCategory } from './content/insights';
import { useGlass } from './glass/useGlass';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { gsap } from './tape/gsap';
import { matches, prefersReducedMotion } from './tape/prefers';
import { tapeStore } from './tape/store';
import { clampTravel, dirSign, stopTarget, toLogical, toPhysical, travelDuration } from './tape/tape-math';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';

const DAY = 86_400_000;
/** The axis value of a date: whole days since 1970 (UTC). */
const dayOf = (iso: string) => Math.floor(Date.parse(`${iso}T00:00:00Z`) / DAY);
/** Pieces to a column after the newest on a tall desktop screen, and on a short screen or a phone. */
export const PER_COLUMN = 4;
export const SHORT_COLUMN = 3;
/** Pieces to a phone screen: three on a tall one, two on a short one. */
export const PHONE_ROWS = 3;
export const PHONE_SHORT_ROWS = 2;

type Shelf = InsightCategory | 'all';

/** The pieces after the newest, `per` to a column, in order. */
export function columnsOf<T>(pieces: readonly T[], per = PER_COLUMN): T[][] {
  const out: T[][] = [];
  for (let i = 0; i < pieces.length; i += per) out.push(pieces.slice(i, i + per));
  return out;
}

/**
 * Eases the page's tape so the panel holding `el` rests where the tape's own stop for it would (power3.inOut, the
 * journey's travel timing; instant under reduced motion; the browser's smooth scroll on touch, so snapping holds),
 * then calls `done`. A wheel, key or pointer press on the way stops it, and `done` is not called.
 */
function travelTo(el: HTMLElement | null, done: () => void) {
  const tape = el?.closest<HTMLElement>('.rc-tape');
  const scroller = tape?.querySelector<HTMLElement>('[data-rc-scroller]');
  const track = tape?.querySelector<HTMLElement>('[data-rc-track]');
  if (!el || !tape || !scroller || !track) return;
  const sign = dirSign(getComputedStyle(scroller).direction);
  const viewport = scroller.clientWidth;
  const max = Math.max(0, scroller.scrollWidth - viewport);
  const sr = scroller.getBoundingClientRect();
  const mr = tape.querySelector<HTMLElement>('[data-rc-mark]')?.getBoundingClientRect();
  const mark = mr ? (sign > 0 ? mr.left - sr.left : sr.right - mr.right) : viewport * 0.3;
  const panel = el.closest<HTMLElement>('[data-rc-panel]') ?? el;
  const pr = panel.getBoundingClientRect();
  const tr = track.getBoundingClientRect();
  const start = sign > 0 ? pr.left - tr.left : tr.right - pr.right;
  const pad = parseFloat(getComputedStyle(panel).paddingInlineStart) || 0;
  const coarse = matches('(pointer: coarse)');
  const from = toLogical(scroller.scrollLeft, sign);
  // A piece already whole on screen stays where it is: moving a few dozen pixels would only cut the panels beside it.
  const inView = start >= from && start + pr.width <= from + viewport;
  // The engine's own stops are the places the rail counts: the last that shows the panel whole and starts at or before
  // its padding, else the last one at or before it. Only a tape that has not measured yet falls back to the plain rule.
  const stops = tapeStore.get().map?.stops ?? [];
  const latest = [...stops].reverse();
  const whole = latest.find((s) => s <= start + pad + 1 && s + viewport >= start + pr.width - 1);
  const before = latest.find((s) => s <= start + pad + 1);
  const known = whole ?? before;
  const dest = inView
    ? from
    : clampTravel(known ?? stopTarget(start, pr.width, viewport, coarse ? 0 : mark, pad), 0, max);
  const reduced = prefersReducedMotion();

  if (coarse && !reduced && Math.abs(dest - from) > 1) {
    let finished = false;
    const finish = () => {
      if (finished) return;
      finished = true;
      scroller.removeEventListener('scrollend', finish);
      done();
    };
    scroller.addEventListener('scrollend', finish, { once: true });
    window.setTimeout(finish, 1200);
    scroller.scrollTo({ left: toPhysical(dest, sign), behavior: 'smooth' });
    return;
  }
  const seconds = reduced ? 0 : travelDuration(dest - from, viewport);
  if (!seconds) {
    scroller.scrollLeft = toPhysical(dest, sign);
    done();
    return;
  }
  const proxy = { pos: from };
  const interrupts = ['wheel', 'pointerdown', 'touchstart', 'keydown'] as const;
  const off = () => {
    for (const type of interrupts) window.removeEventListener(type, cancel, true);
    delete tape.dataset.moving;
  };
  const tween = gsap.to(proxy, {
    pos: dest,
    duration: seconds,
    ease: 'power3.inOut',
    overwrite: true,
    onUpdate: () => {
      scroller.scrollLeft = toPhysical(proxy.pos, sign);
    },
    onComplete: () => {
      off();
      done();
    },
  });
  function cancel() {
    tween.kill();
    off();
  }
  tape.dataset.moving = '';
  for (const type of interrupts) window.addEventListener(type, cancel, { capture: true, passive: true });
}

/**
 * The lead's one drawing: every piece as a stem on a line of dates, oldest at the inline start and newest at the end, each
 * stem as tall as its subject's place in the list of subjects, and a link to the piece (named by its title). Once
 * the page is live the line draws on and the stems rise from it in date order (CSS transitions keyed to
 * `data-rc-drawn`, set a moment after mount); pointing at or focusing a chip, and choosing it, raises its subject's
 * stems in emerald and lets the others recede. Without script, under reduced motion and under Still it is whole.
 */
function Timeline({ pieces, shelf, label }: { pieces: readonly Insight[]; shelf: Shelf; label: string }) {
  const days = pieces.map((a) => dayOf(a.iso));
  const hi = Math.max(...days);
  const lo = Math.min(...days);
  const span = Math.max(1, hi - lo);
  const base = 104;
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const id = window.setTimeout(() => ref.current?.setAttribute('data-rc-drawn', ''), 120);
    return () => window.clearTimeout(id);
  }, []);
  return (
    <div ref={ref} className="rc-ins-time-draw">
      <svg className="rc-ins-time-svg" viewBox="0 0 600 112" role="group" aria-label={label} focusable="false">
        <path className="rc-ins-time-base" pathLength={1} d={`M0 ${base}H600`} />
        {pieces.map((a, i) => {
          const x = 12 + ((days[i]! - lo) / span) * 576;
          const top = base - 18 - INSIGHT_CATEGORIES.indexOf(a.category) * 10;
          const state = shelf === 'all' ? undefined : a.category === shelf ? 'on' : 'off';
          return (
            <g
              key={a.slug}
              className="rc-ins-time-piece"
              data-rc-match={state}
              style={{ '--rc-i': pieces.length - 1 - i } as CSSProperties}
            >
              <CapLink to={`/rmh-capital/insights/${a.slug}`} className="rc-ins-time-link" aria-label={a.title}>
                <title>{a.title}</title>
                <path className="rc-ins-time-stem" d={`M${x} ${base}V${top}`} />
                <circle className="rc-ins-time-dot" cx={x} cy={top} r="5" />
                <circle className="rc-ins-time-hit" cx={x} cy={top} r="11" />
              </CapLink>
            </g>
          );
        })}
      </svg>
    </div>
  );
}

/** One subject chip: glass, pressed while its subject is marked. */
function Chip({
  label,
  count,
  pressed,
  onChoose,
  onPreview,
}: {
  label: string;
  count: number;
  pressed: boolean;
  onChoose: (el: HTMLButtonElement) => void;
  /** Pointer over or focus on the chip (true), or gone (false): the drawing previews its subject. */
  onPreview: (on: boolean) => void;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  useGlass(ref, 'chip');
  return (
    <button
      ref={ref}
      type="button"
      className="rc-glass rc-glass--chip rc-ins-chip"
      aria-pressed={pressed}
      onClick={(e) => onChoose(e.currentTarget)}
      onPointerEnter={() => onPreview(true)}
      onPointerLeave={() => onPreview(false)}
      onFocus={() => onPreview(true)}
      onBlur={() => onPreview(false)}
    >
      <span className="rc-ins-chip-label">{label}</span>
      <span className="rc-ins-chip-n">{count}</span>
    </button>
  );
}

export default function InsightsPage() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const [shelf, setShelf] = useState<Shelf>('all');
  const [preview, setPreview] = useState<Shelf | null>(null);
  const previewOf = (c: Shelf) => (on: boolean) => setPreview((p) => (on ? c : p === c ? null : p));
  const [said, setSaid] = useState('');
  // On a phone the lead and the newest letter are two screens, so the letter is a stop; beside each other they are one.
  // A tall desktop screen holds four cards to a column, a short one or a phone three; two columns fill a screen
  // (three from 1800px, one on a phone), and a stop is every screen's worth of columns.
  const [apart, setApart] = useState(false);
  const [rows, setRows] = useState(PER_COLUMN);
  const [across, setAcross] = useState(2);
  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return;
    const phone = window.matchMedia('(max-width: 819px)');
    const tall = window.matchMedia('(min-width: 820px) and (min-height: 760px)');
    const wide = window.matchMedia('(min-width: 1800px)');
    const roomy = window.matchMedia('(min-height: 760px)');
    const on = () => {
      setApart(phone.matches);
      // A phone shows whole rows: three to a screen on a tall one, two on a short one (375x667).
      setRows(phone.matches ? (roomy.matches ? PHONE_ROWS : PHONE_SHORT_ROWS) : tall.matches ? PER_COLUMN : SHORT_COLUMN);
      setAcross(phone.matches ? 1 : wide.matches ? 3 : 2);
    };
    on();
    for (const q of [phone, tall, wide, roomy]) q.addEventListener('change', on);
    return () => {
      for (const q of [phone, tall, wide, roomy]) q.removeEventListener('change', on);
    };
  }, []);
  const all = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((a, b) => b.iso.localeCompare(a.iso));
  const [newest, ...rest] = all as [Insight, ...Insight[]];
  const columns = columnsOf(rest, rows);
  const countOf = (c: InsightCategory) => all.filter((a) => a.category === c).length;

  const lng = i18n?.language || 'en';
  const monthOf = (iso: string) =>
    formatDate(`${iso}T00:00:00Z`, lng, { year: 'numeric', month: 'long', timeZone: 'UTC' });

  const choose = (next: Shelf, chip: HTMLElement) => {
    setShelf(next);
    setSaid('');
    if (next === 'all') {
      travelTo(chip.closest<HTMLElement>('[data-rc-panel]'), () =>
        setSaid(
          t('ax-insights-found-all-r3', {
            count: all.length,
            defaultValue_one: '{{count}} article',
            defaultValue: '{{count}} articles',
          }),
        ),
      );
      return;
    }
    const first = all.find((a) => a.category === next);
    if (!first) return;
    const target = document.getElementById(`rc-ins-${first.slug}`);
    const n = countOf(next);
    travelTo(target, () => {
      setSaid(
        t('ax-insights-found-r3', {
          count: n,
          defaultValue_one: '{{count}} article',
          defaultValue: '{{count}} articles',
        }),
      );
      target?.querySelector<HTMLElement>('.rc-ins-link')?.focus({ preventScroll: true });
    });
  };

  /** A piece's state while a subject is chosen: marked when it is in it, quieter when not. */
  const markOf = (a: Insight) => (shelf === 'all' ? undefined : a.category === shelf ? 'on' : 'off');

  const card = (a: Insight) => (
    <article
      key={a.slug}
      id={`rc-ins-${a.slug}`}
      className="rc-ins-card"
      data-rc-match={markOf(a)}
      aria-labelledby={`rc-ins-${a.slug}-h`}
    >
      <h2 id={`rc-ins-${a.slug}-h`} className="rc-t-name rc-ins-title">
        <CapLink to={`/rmh-capital/insights/${a.slug}`} className="rc-ins-link">
          {a.title}
        </CapLink>
      </h2>
      <p className="rc-ins-dek">{a.dek}</p>
      <p className="rc-ins-by rc-t-small">
        <span className="rc-ins-author">{a.author.name}</span>
        <span className="rc-ins-cat">{categoryLabel(t, a.category)}</span>
        <time dateTime={a.iso}>{a.date}</time>
      </p>
    </article>
  );

  const letter = (
    <section className="rc-ins-card rc-ins-letter" aria-labelledby="rc-ins-letter-h">
      <h2 id="rc-ins-letter-h" className="rc-t-name rc-ins-title">
        {t('ax-insights-letter-title', { defaultValue: 'The Chair’s letter' })}
      </h2>
      <p className="rc-ins-dek">
        {t('ax-insights-letter-line-r3', {
          defaultValue: 'Partners and clients receive it each December.',
        })}
      </p>
      <div className="rc-actions rc-ins-letter-cta">
        <Cta to="/rmh-capital/insights/letter-to-partners-2026" variant="line">
          {t('ax-insights-letter-cta-r4', { defaultValue: 'Read the letter' })}
        </Cta>
      </div>
    </section>
  );
  const [openFirst, openSecond] = newest.sections;
  const subjects = t('ax-insights-chips', { defaultValue: 'Subjects' });

  return (
    <Tape axis={{ label: axes.insights }} className="rc-ins">
      <Panel
        size="auto"
        className="rc-ins-lead"
        labelledBy="rc-ins-title"
        tick={t('ax-insights-title', { defaultValue: 'Insights' })}
      >
        <Ink as="h1" id="rc-ins-title" className="rc-t-display rc-ins-h1">
          {t('ax-insights-title', { defaultValue: 'Insights' })}
        </Ink>
        <p className="rc-t-body rc-ins-lede">
          {t('ax-insights-lede-2-r3', {
            defaultValue: 'Letters from the Chair and views from our bankers.',
          })}
        </p>
        <div className="rc-ins-time">
          <Timeline
            pieces={all}
            shelf={preview ?? shelf}
            label={t('ax-insights-time-r4', { defaultValue: 'Every insight, by date' })}
          />
          <p className="rc-ins-time-ends rc-t-small" aria-hidden="true">
            <span>{monthOf(all[all.length - 1]!.iso)}</span>
            <span>{monthOf(newest.iso)}</span>
          </p>
        </div>
        <div className="rc-ins-chips" role="group" aria-label={subjects}>
          <Chip
            label={t('ax-insights-all', { defaultValue: 'All insights' })}
            count={all.length}
            pressed={shelf === 'all'}
            onChoose={(el) => choose('all', el)}
            onPreview={previewOf('all')}
          />
          {INSIGHT_CATEGORIES.map((c) => (
            <Chip
              key={c}
              label={categoryLabel(t, c)}
              count={countOf(c)}
              pressed={shelf === c}
              onChoose={(el) => choose(c, el)}
              onPreview={previewOf(c)}
            />
          ))}
        </div>
        <p className="rc-visually-hidden" role="status" aria-live="polite">
          {said}
        </p>
      </Panel>

      <Panel as="div" size="auto" className="rc-ins-feature" tick={newest.short} stop={apart}>
        <article
          id={`rc-ins-${newest.slug}`}
          className="rc-ins-card rc-ins-card--lead"
          data-rc-match={markOf(newest)}
          aria-labelledby={`rc-ins-${newest.slug}-h`}
        >
          <h2 id={`rc-ins-${newest.slug}-h`} className="rc-t-title rc-ins-title">
            <CapLink to={`/rmh-capital/insights/${newest.slug}`} className="rc-ins-link">
              {newest.title}
            </CapLink>
          </h2>
          <p className="rc-ins-dek rc-t-body">{newest.dek}</p>
          <p className="rc-ins-by rc-t-small">
            <span className="rc-ins-author">{newest.author.name}</span>
            <span className="rc-ins-role">{newest.author.title}</span>
            <span className="rc-ins-cat">{categoryLabel(t, newest.category)}</span>
            <time dateTime={newest.iso}>{newest.date}</time>
          </p>
          <div className="rc-ins-open rc-t-body">
            {openFirst?.paras[0] ? <p>{openFirst.paras[0]}</p> : null}
            {openSecond?.heading ? (
              <div className="rc-ins-open-more">
                <h3 className="rc-t-head">{openSecond.heading}</h3>
                {openSecond.paras.map((para, i) => (
                  <p key={i}>{para}</p>
                ))}
              </div>
            ) : null}
          </div>
        </article>
      </Panel>

      {columns.map((col, k) => {
        const head = col[0]!;
        // The Chair's letter takes the last column's free place; when that column is full it gets one more row.
        const last = k === columns.length - 1;
        return (
          <Panel
            key={head.slug}
            as="div"
            size="auto"
            className="rc-ins-col"
            style={{ '--rc-rows': last && col.length >= rows ? rows + 1 : rows } as CSSProperties}
            tick={head.short}
            stop={k % across === 0}
            rest="edge"
          >
            {col.map(card)}
            {last ? letter : null}
          </Panel>
        );
      })}
    </Tape>
  );
}
