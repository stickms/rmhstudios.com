/**
 * /rmh-research/r-index, a function page (kind f(ξ)). The answer comes first: the equation r( name ) = value, its
 * argument a combobox in the reader's pencil. With `?id=A…` the page reads that researcher's stored r-index
 * (`rIndexApi`): its course of values, the sieve and where its citations come from; measuring is the researcher
 * page's flow (`RIndexPanel`, without its own equation line). Without an argument it demonstrates the definition in geometric
 * order, after Spinoza's Ethics, on an anonymised example the rules in `lib/rmh-research/r-index.ts` compute in the
 * browser, reading `GRACE_YEARS` and `CARRIED_WEIGHT` from there.
 */
import { useCallback, useEffect, useRef, useState, type CSSProperties, type FocusEvent as ReactFocusEvent, type MouseEvent as ReactMouseEvent, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { getRouteApi, Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { analyseCitations, CARRIED_WEIGHT, classifyCitation, GRACE_YEARS, indexCut, isIndependent, type CitationKind } from '@/lib/rmh-research/r-index';
import { researcherQueryOptions, rIndexQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { fieldById } from '@/lib/rmh-research/scholar/fields';
import type { RIndexState } from '@/lib/rmh-research/scholar/types';
import type { Paper } from '@/lib/rmh-research/types';
import { useFieldNames } from './labels';
import { Address, Branch, figureLocale, formatFigure, KindMark, Measure, sectionId, Tee, Therefore, Tree } from './notation';
import { RIndexArg } from './RIndexArg';
import { RIndexPanel } from './RIndexPanel';
import { Plate } from './Plate';

const route = getRouteApi('/rmh-research/r-index');

/** The longest course of values drawn: the stored core keeps up to 60, the page shows the first 25. */
const COURSE_ROWS = 25;
const ARG_ID = 'rx-arg';

const p = (id: string, year: number, authors: string[], field: string, refs: string[] = []): Paper => ({ id, year, authors, field, refs });

/**
 * One paper, P0, and the seven papers that cite it, with the papers that cite those. Labels only: the example is
 * about the rules, not about anyone.
 */
const EXAMPLE: Paper[] = [
  p('P0', 2016, ['a', 'b'], 'biology'),
  p('C1', 2018, ['b'], 'biology', ['P0']),
  p('C2', 2018, ['c'], 'biology', ['P0']),
  p('C3', 2017, ['d'], 'biology', ['P0']),
  p('C4', 2019, ['f'], 'physics', ['P0']),
  p('C5', 2026, ['h'], 'biology', ['P0']),
  p('C6', 2019, ['i'], 'economics', ['P0']),
  p('C7', 2020, ['a', 'k'], 'biology', ['P0']),
  p('D1', 2020, ['e'], 'biology', ['C2']),
  p('D2', 2021, ['g'], 'physics', ['C4']),
  p('D3', 2022, ['i'], 'economics', ['C6']),
];

/** The worked example, computed: every citing paper with its verdict, and P0's resonance. */
function workExample() {
  const analysis = analyseCitations(EXAMPLE);
  const root = EXAMPLE[0] as Paper;
  const citing = (analysis.citedBy.get(root.id) ?? []).slice().sort((x, y) => x.id.localeCompare(y.id));
  const rows = citing.map((c) => ({ paper: c, kind: classifyCitation(c, root, analysis) }));
  const res = analysis.resonance.get(root.id) ?? { raw: 0, independent: 0, live: 0, carried: 0, score: 0 };
  const ids = (k: CitationKind) => rows.filter((r) => r.kind === k).map((r) => r.paper.id);
  // Live only by the grace years: never independently cited, but too recent to have been.
  const graced = rows
    .filter((r) => (r.kind === 'live' || r.kind === 'carried') && !(analysis.citedBy.get(r.paper.id) ?? []).some((q) => isIndependent(q, r.paper)))
    .map((r) => r.paper.id);
  return { root, rows, res, self: ids('self'), dead: ids('dead'), carried: ids('carried'), graced, horizon: analysis.horizon };
}

function useFig() {
  const { i18n } = useTranslation();
  return (n: number) => formatFigure(n, i18n.language);
}

function useList() {
  const { i18n } = useTranslation();
  const fmt = new Intl.ListFormat(figureLocale(i18n.language), { style: 'long', type: 'conjunction' });
  return (items: readonly string[]) => fmt.format(items);
}

function useLongDate() {
  const { i18n } = useTranslation();
  const fmt = new Intl.DateTimeFormat(figureLocale(i18n.language), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });
  return (iso: string) => fmt.format(new Date(iso));
}

/** A section with its decimal address in the start margin and its heading. */
function Numbered({ n, title, side, children }: { n: string; title: string; side?: ReactNode; children: ReactNode }) {
  const hid = `${sectionId(n)}-h`;
  return (
    <section id={sectionId(n)} className="rr-wrap rx-section" aria-labelledby={hid}>
      <div className="rx-two">
        <header className="rx-side">
          <div className="rr-addressed">
            <Address n={n} title={title} />
            <h2 id={hid} className="rr-h2">
              {title}
            </h2>
          </div>
          {side}
        </header>
        <div className="rx-body">{children}</div>
      </div>
    </section>
  );
}

// ── the equation ─────────────────────────────────────────────────────────

function Equation({ name, value, words }: { name: string; value: number | null; words?: string }) {
  const fig = useFig();
  return (
    // An equation reads left to right in every language, as the kind marks do; the name inside keeps its own direction.
    // `data-rr-judge` is the running head's copy once the equation has passed under it (effects.ts, E6).
    <div className="rx-eq" dir="ltr" data-rr-judge={name && value != null ? `r(${name}) = ${fig(value)}` : undefined}>
      <span className="rr-formula rx-var" aria-hidden="true">
        r
      </span>
      <span className="rr-formula rx-paren" aria-hidden="true">
        (
      </span>
      <RIndexArg name={name} inputId={ARG_ID} />
      <span className="rr-formula rx-paren" aria-hidden="true">
        )
      </span>
      {value != null ? (
        <>
          <span className="rr-formula rx-eqs" aria-hidden="true">
            =
          </span>
          <span className="rx-val rr-num" aria-hidden="true">
            {fig(value)}
          </span>
        </>
      ) : name && words ? (
        <span className="rx-unvalued">
          <span className="rr-formula rx-eqs" aria-hidden="true">
            =
          </span>
          <span className="rr-stub" aria-hidden="true" />
          <span className="rx-unvalued-words">{words}</span>
        </span>
      ) : null}
    </div>
  );
}

// ── with an argument ─────────────────────────────────────────────────────

/**
 * E4, the rank probe (effects.css): point at, focus or tap paper k and a pencil line stands at score k across rows 1
 * to k; every row whose score falls short of k takes the tick for "not", and the readout says why r is or is not k.
 * It acts out the definition: r is the largest k with papers 1 to k each scoring at least k. Geometry is read once per
 * layout (cached, dropped on resize), so a hover only sets state; no frame loop.
 */
function useRankProbe(scores: readonly number[], max: number) {
  const listRef = useRef<HTMLOListElement>(null);
  const geo = useRef<{ x0: number; w: number; bottoms: number[] } | null>(null);
  const [k, setKState] = useState(0);
  const [pos, setPos] = useState<{ x: number; h: number }>({ x: 0, h: 1 });
  const [viaKeys, setViaKeys] = useState(false);

  const measure = useCallback(() => {
    const ol = listRef.current;
    const track = ol?.querySelector('.rx-cv-strokes');
    if (!ol || !track) return null;
    const o = ol.getBoundingClientRect();
    const tr = track.getBoundingClientRect();
    const rtl = getComputedStyle(ol).direction === 'rtl';
    geo.current = {
      x0: rtl ? o.right - tr.right : tr.left - o.left,
      w: tr.width,
      bottoms: [...ol.querySelectorAll(':scope > li')].map((li) => li.getBoundingClientRect().bottom - o.top),
    };
    return geo.current;
  }, []);

  const setK = useCallback(
    (next: number, keys = false) => {
      setKState(next);
      setViaKeys(keys);
      if (!next) return;
      const g = geo.current ?? measure();
      if (g) setPos({ x: g.x0 + Math.min(1, next / max) * g.w, h: g.bottoms[next - 1] ?? 1 });
    },
    [max, measure],
  );

  useEffect(() => {
    const drop = () => {
      geo.current = null;
    };
    addEventListener('resize', drop);
    void document.fonts?.ready.then(drop);
    return () => removeEventListener('resize', drop);
  }, []);

  // A tapped probe must not outlive the list: a tap elsewhere clears it, and so does the list leaving the view, so the
  // phone's readout bar never stays over the rest of the page.
  useEffect(() => {
    const ol = listRef.current;
    if (!k || !ol) return;
    const onDown = (e: PointerEvent) => {
      if (!ol.contains(e.target as Node)) setK(0);
    };
    document.addEventListener('pointerdown', onDown, { passive: true });
    const io = 'IntersectionObserver' in window ? new IntersectionObserver(([e]) => !e.isIntersecting && setK(0)) : null;
    io?.observe(ol);
    return () => {
      document.removeEventListener('pointerdown', onDown);
      io?.disconnect();
    };
  }, [k, setK]);

  const rowOf = (target: EventTarget | null) => {
    const li = (target as Element | null)?.closest?.('.rx-cv > li');
    const ol = listRef.current;
    if (!li || !ol || li.parentElement !== ol) return 0;
    return [...ol.children].indexOf(li) + 1;
  };
  const listProps = {
    ref: listRef,
    onPointerOver: (e: ReactPointerEvent) => {
      if (e.pointerType === 'touch') return;
      const n = rowOf(e.target);
      if (n) setK(n);
    },
    onPointerLeave: (e: ReactPointerEvent) => {
      if (e.pointerType !== 'touch' && !listRef.current?.contains(document.activeElement)) setK(0);
    },
    onFocus: (e: ReactFocusEvent) => setK(rowOf(e.target), true),
    onBlur: (e: ReactFocusEvent) => {
      if (!listRef.current?.contains(e.relatedTarget as Node | null)) setK(0);
    },
    // touch has no hover: a tap on a row's rank, stroke or score (not its title link) tests that row; again clears it
    onClick: (e: ReactMouseEvent) => {
      if ((e.target as Element).closest('a')) return;
      const n = rowOf(e.target);
      if (n) setK(n === k ? 0 : n);
    },
  };
  const fails = (j: number) => k > 0 && j < k && (scores[j] ?? 0) < k;
  return { k, pos, viaKeys, listProps, fails };
}

function CourseOfValues({ state }: { state: RIndexState }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const date = useLongDate();
  const rows = state.core.slice(0, COURSE_ROWS);
  const r = state.r;
  const max = Math.max(1, ...rows.map((x) => x.score), rows.length);
  const v = (n: number) => String(Math.min(1, Math.max(0, Math.round((n / max) * 10_000) / 10_000)));
  const title = t('rr-rx-cv-title', { defaultValue: 'Its course of values' });
  const probe = useRankProbe(
    rows.map((x) => x.score),
    max,
  );
  const k = probe.k;
  const readout = !k
    ? ''
    : rows.slice(0, k).some((_, j) => probe.fails(j))
      ? t('rr-fx-probe-not', {
          defaultValue: 'Paper {{k}} scores {{score}}, less than {{k}}. So r is not {{k}}. It is {{r}}.',
          k: fig(k),
          score: fig(rows[k - 1]?.score ?? 0),
          r: fig(r),
        })
      : k === 1
        ? t('rr-fx-probe-one', { defaultValue: 'Paper 1 scores at least 1. So r is at least 1.' })
        : t('rr-fx-probe-yes', { defaultValue: 'Papers 1 to {{k}} each score at least {{k}}. So r is at least {{k}}.', k: fig(k) });
  return (
    <Numbered
      n="1"
      title={title}
      side={
      <div className="rx-cv-key">
        <p className="rr-lede">
          {rows.length > r
            ? t('rr-rx-cv-lede', {
                defaultValue: 'Papers ranked by score. The rank line crosses the scores at {{r}}. Paper {{r}} scores at least {{r}}, paper {{next}} does not.',
                r: fig(r),
                next: fig(r + 1),
              })
            : t('rr-rx-cv-lede-all', {
                defaultValue: 'Papers ranked by score. Paper {{r}} scores at least {{r}}.',
                r: fig(r),
              })}
        </p>
        <ul className="rr-legend">
          <li>
            <span className="rr-stroke rr-stroke--key" aria-hidden="true" />
            {t('rr-rx-key-live', { defaultValue: 'live citations' })}
          </li>
          <li>
            <span className="rr-stroke rr-stroke--key rr-stroke--dashed" aria-hidden="true" />
            {t('rr-rx-key-carried', { defaultValue: 'carried into other fields' })}
          </li>
          <li>
            <span className="rx-key-rank" aria-hidden="true" />
            {t('rr-rx-key-rank', { defaultValue: 'score = rank' })}
          </li>
        </ul>
        <p className="rx-src">
          {t('rr-rx-cv-src', {
            defaultValue: '{{n}} papers measured, {{live}} live and {{carried}} carried citations. OpenAlex, measured {{date}}.',
            n: fig(state.progress.done),
            live: fig(state.totals.live),
            carried: fig(state.totals.carried),
            date: state.computedAt ? date(state.computedAt) : '',
          })}
        </p>
        <p className="rr-fx-cv-read" aria-hidden="true">
          {readout}
        </p>
        {/* the probe's words for a screen reader, only when it was moved from the keyboard */}
        <p className="rr-vh" aria-live="polite">
          {probe.viaKeys ? readout : ''}
        </p>
      </div>
      }
    >
      <ol className="rx-cv rr-draw" aria-label={title} data-rr-fx-k={k || undefined} {...probe.listProps}>
        {rows.map((x, i) => {
          const rank = i + 1;
          const live = Math.max(0, x.score - x.carried);
          return (
            <li
              key={x.id}
              className="rx-cv-row"
              data-in={rank <= r ? '' : undefined}
              data-cut={rank === r + 1 ? '' : undefined}
              data-rr-fx-fail={probe.fails(i) ? '' : undefined}
              data-rr-fx-k={rank === k ? '' : undefined}
              style={{ '--i': String(i) } as CSSProperties}
            >
              <span className="rx-cv-rank rr-num" aria-hidden="true">
                {fig(rank)}
              </span>
              <Link to="/rmh-research/paper/$paperId" params={{ paperId: x.id }} className="rx-cv-title" title={x.title} dir="auto">
                <span className="rr-vh">{fig(rank)}. </span>
                {x.title || t('rr-untitled', { defaultValue: 'Untitled' })}
              </Link>
              <span className="rx-cv-strokes" aria-hidden="true">
                <i className="rx-cv-live" style={{ '--v': v(live) } as CSSProperties} />
                <i className="rx-cv-carried" style={{ '--v': v(x.carried), '--o': v(live) } as CSSProperties} />
                <i className="rx-cv-tick" style={{ '--v': v(rank) } as CSSProperties} />
              </span>
              <span className="rx-cv-score rr-num">
                <span aria-hidden="true">{fig(x.score)}</span>
                <span className="rr-vh">
                  {t('rr-rx-cv-row', {
                    defaultValue: 'score {{score}}, live {{live}}, carried {{carried}}',
                    score: fig(x.score),
                    live: fig(live),
                    carried: fig(x.carried),
                  })}
                </span>
              </span>
            </li>
          );
        })}
        <li
          className="rr-fx-probe"
          aria-hidden="true"
          role="presentation"
          style={{ '--rr-fx-x': `${probe.pos.x}px`, '--rr-fx-h': String(probe.pos.h) } as CSSProperties}
        />
      </ol>
      <p className="rr-vh">
        {t('rr-rx-cv-cut', { defaultValue: '{{r}} papers score at least {{r}}.', r: fig(r) })}
      </p>
    </Numbered>
  );
}

function Sieve({ state }: { state: RIndexState }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const { raw, live, carried, score } = state.totals;
  const aside = Math.max(0, raw - live);
  const title = t('rr-rx-sieve-title', { defaultValue: 'Which citations count' });
  return (
    <Numbered
      n="2"
      title={title}
      side={<p className="rr-lede">{t('rr-rx-sieve-lede', { defaultValue: 'Every citation of the {{n}} papers measured, sieved by the definition.', n: fig(state.progress.done) })}</p>}
    >
      <div className="rx-mtree">
        <p className="rx-mtree-head">
          <Tee />
          <span>{t('rr-rx-sieve-all', { defaultValue: 'All citations' })}</span>
          <span className="rr-num rx-mtree-n">{fig(raw)}</span>
        </p>
        <Tree className="rx-sieve" aria-label={title}>
          <Branch order={0}>
            <span className="rr-tick" aria-hidden="true" />
            <span className="rx-mrow">
              <span className="rx-mrow-name">
                {t('rr-rx-sieve-aside', { defaultValue: 'not counted, own authors or never built on' })}
              </span>
              <Measure value={aside} base={raw} label={t('rr-rx-sieve-aside-sr', { defaultValue: 'set aside' })} showValue={false} order={0} />
              <span className="rr-num rx-mrow-n">{fig(aside)}</span>
            </span>
          </Branch>
          <Branch order={1}>
            <span className="rx-mrow">
              <span className="rx-mrow-name">{t('rr-rx-sieve-live', { defaultValue: 'live, counted once' })}</span>
              <Measure value={live} base={raw} label={t('rr-rx-key-live', { defaultValue: 'live citations' })} showValue={false} order={1} />
              <span className="rr-num rx-mrow-n">{fig(live)}</span>
            </span>
          </Branch>
          <Branch order={2}>
            <span className="rx-mrow">
              <span className="rx-mrow-name">
                {t('rr-rx-sieve-carried', { defaultValue: 'carried into other fields, counted {{w}} times', w: fig(CARRIED_WEIGHT) })}
              </span>
              <Measure value={carried} base={raw} label={t('rr-rx-key-carried', { defaultValue: 'carried into other fields' })} showValue={false} order={2} />
              <span className="rr-num rx-mrow-n">{fig(carried)}</span>
            </span>
          </Branch>
        </Tree>
        <p className="rr-hand-worked rx-worked">
          <Therefore />{' '}
          {t('rr-rx-sieve-sum', {
            defaultValue: 'Resonance over these papers is {{live}} live citations with {{carried}} counted {{w}} times, {{score}} in all.',
            live: fig(live),
            carried: fig(carried),
            w: fig(CARRIED_WEIGHT),
            score: fig(score),
          })}
        </p>
      </div>
    </Numbered>
  );
}

function Reach({ state }: { state: RIndexState }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const names = useFieldNames();
  const rows = state.reach.slice(0, 12);
  const total = state.reach.reduce((n, r) => n + r.count, 0);
  if (!rows.length || total === 0) return null;
  const base = Math.max(1, ...rows.map((r) => r.count));
  const title = t('rr-rx-reach-title', { defaultValue: 'Where its citations come from' });
  return (
    <Numbered n="3" title={title} side={<p className="rr-lede">{t('rr-rx-reach-lede', { defaultValue: 'Live citations by the citing work’s field.' })}</p>}>
      <div className="rx-mtree">
        <p className="rx-mtree-head">
          <Tee />
          <span>{t('rr-rx-reach-all', { defaultValue: 'All live citations' })}</span>
          <span className="rr-num rx-mtree-n">{fig(total)}</span>
        </p>
        <Tree className="rr-draw" aria-label={title}>
          {rows.map((r, i) => {
            const f = fieldById(r.field.id);
            const name = names.field(r.field);
            const body = (
              <>
                <bdi className="rx-mrow-name" dir="auto">
                  {name}
                </bdi>
                <Measure value={r.count} base={base} label={name} showValue={false} order={i} />
                <span className="rr-num rx-mrow-n">{fig(r.count)}</span>
              </>
            );
            return (
              <Branch key={r.field.id} order={i}>
                {f ? (
                  <Link to="/rmh-research/fields/$fieldId" params={{ fieldId: f.slug }} className="rx-mrow rx-mrow--link">
                    {body}
                  </Link>
                ) : (
                  <span className="rx-mrow">{body}</span>
                )}
              </Branch>
            );
          })}
        </Tree>
      </div>
    </Numbered>
  );
}

function Definition() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <div className="rr-hand-stated rx-def">
      <p>
        <b>{t('rr-rx-def-label', { defaultValue: 'Definition.' })}</b>{' '}
        {t('rr-rx-def', {
          defaultValue: 'A paper scores its live citations plus the citations it carried into other fields. r is the largest number such that r papers each score at least r.',
        })}{' '}
        <Link to="/rmh-research/r-index" className="rr-link">
          {t('rr-rx-def-how', { defaultValue: 'Worked out step by step' })}
        </Link>
      </p>
    </div>
  );
}

function WithArgument({ id }: { id: string }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const date = useLongDate();
  const loaded = route.useLoaderData();
  const person = useQuery(researcherQueryOptions(id));
  const rq = useQuery(rIndexQueryOptions(id));
  const state = rq.data?.state ?? null;
  const name = person.data?.researcher.name ?? loaded?.name ?? '';
  const done = state?.status === 'done';
  const value = done ? state.r : null;
  const missing = person.isError && !name;
  const h = state?.h ?? person.data?.researcher.h ?? null;
  const where = person.data?.researcher.institution?.name ?? null;

  return (
    <>
      <section className="rr-wrap rx-top" aria-labelledby="rx-h">
        <KindMark kind="function" detail={t('rr-rx-kind', { defaultValue: 'the r-index' })} />
        <h1 id="rx-h" className="rr-vh">
          {value != null && name
            ? t('rr-rx-h1-value', { defaultValue: 'The r-index of {{name}} is {{r}}', name, r: fig(value) })
            : name
              ? t('rr-rx-h1-name', { defaultValue: 'The r-index of {{name}}', name })
              : t('rr-rx-h1', { defaultValue: 'The r-index' })}
        </h1>
        <Equation
          name={name}
          value={value}
          words={
            rq.isPending
              ? t('rr-rx-reading', { defaultValue: 'reading' })
              : state?.status === 'queued' || state?.status === 'running'
                ? t('rr-rx-measuring', { defaultValue: 'measuring' })
                : t('rr-rx-unmeasured', { defaultValue: 'not yet measured' })
          }
        />
        {missing ? (
          <p className="rx-sub" role="status">
            <span className="rr-tick" aria-hidden="true" /> {t('rr-rx-missing', { defaultValue: 'OpenAlex knows no researcher by this id.' })}
          </p>
        ) : (
          <p className="rx-sub">
            {where ? (
              <>
                <bdi dir="auto">{where}</bdi>
                {' · '}
              </>
            ) : null}
            {h != null ? (
              <bdi dir="ltr" className="rx-nowrap">
                <span className="rr-formula">h</span> = <span className="rr-num">{fig(h)}</span>
              </bdi>
            ) : null}
            {done && state.computedAt ? (
              <>
                {h != null ? ' · ' : ''}
                {t('rr-rx-measured', { defaultValue: 'measured {{date}}, kept 30 days', date: date(state.computedAt) })}
              </>
            ) : null}
            {' · '}
            <Link to="/rmh-research/authors/$authorId" params={{ authorId: id }} className="rr-link">
              {t('rr-rx-their-page', { defaultValue: 'Their page' })}
            </Link>
          </p>
        )}
        {done ? <Definition /> : null}
        <Plate placement="r-index" className="rx-plate" />
      </section>

      {!done && !missing && !rq.isPending && !rq.isError && name ? (
        // Not measured, measuring or failed: the function line's controls (start, polling every two seconds,
        // progress). When it finishes the shared query turns done and the figures below replace it.
        <div className="rr-wrap rx-measure">
          <RIndexPanel authorId={id} name={name} bare />
        </div>
      ) : null}
      {rq.isError ? (
        <div className="rr-wrap rx-measure">
          <p className="rx-sub" role="alert">
            <span className="rr-tick" aria-hidden="true" />{' '}
            {t('rr-rx-read-error', { defaultValue: 'The r-index could not be read. Try again in a minute.' })}{' '}
            <button type="button" className="rr-btn rr-btn--sm" onClick={() => void rq.refetch()}>
              {t('rr-retry', { defaultValue: 'Try again' })}
            </button>
          </p>
        </div>
      ) : null}

      {done ? (
        <>
          <CourseOfValues state={state} />
          <Sieve state={state} />
          <Reach state={state} />
        </>
      ) : null}
    </>
  );
}

// ── without an argument: the definition in geometric order ───────────────

function GeometricOrder() {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const list = useList();
  const ex = workExample();
  const field = (f: string) => {
    switch (f) {
      case 'biology':
        return t('rr-rx-f-bio', { defaultValue: 'Biology' });
      case 'physics':
        return t('rr-rx-f-phys', { defaultValue: 'Physics' });
      default:
        return t('rr-rx-f-econ', { defaultValue: 'Economics' });
    }
  };
  const verdict = (k: CitationKind) => {
    switch (k) {
      case 'self':
        return t('rr-rx-v-self', { defaultValue: 'not counted, shares an author (Def. 2)' });
      case 'dead':
        return t('rr-rx-v-dead', { defaultValue: 'not counted, never built on (Def. 3)' });
      case 'live':
        return t('rr-rx-v-live', { defaultValue: 'live, counts once' });
      case 'carried':
        return t('rr-rx-v-carried', { defaultValue: 'carried, counts {{w}} times (Def. 4)', w: fig(CARRIED_WEIGHT) });
    }
  };
  const { res, root } = ex;
  const r = indexCut([res.score]);
  const defs = [
    t('rr-rx-def1', { defaultValue: 'A citation of a paper is a work that lists it among its references.' }),
    t('rr-rx-def2', { defaultValue: 'A citation is independent when the citing work shares no author with the cited one.' }),
    t('rr-rx-def3', { defaultValue: 'An independent citation is live when the citing work has itself been independently cited at least once.' }),
    t('rr-rx-def4', { defaultValue: 'A live citation is carried when the citing work belongs to another field.' }),
    t('rr-rx-def5', { defaultValue: 'A paper’s resonance is its number of live citations, each carried one counted at its worth (Ax. 2).' }),
  ];
  const steps = [
    t('rr-rx-step1', { defaultValue: '{{p}} is cited by {{n}} works, {{ids}} (Def. 1).', p: root.id, n: fig(res.raw), ids: list(ex.rows.map((x) => x.paper.id)) }),
    t('rr-rx-step2', { defaultValue: '{{ids}} share an author with {{p}}, so {{n}} citations are independent (Def. 2).', ids: list(ex.self), p: root.id, n: fig(res.independent) }),
    t('rr-rx-step3', {
      defaultValue: '{{ids}} were never independently cited and are older than {{g}} years, so they are not live (Def. 3, Ax. 1).',
      ids: list(ex.dead),
      g: fig(GRACE_YEARS),
    }),
    t('rr-rx-step4', {
      defaultValue: '{{ids}} is from the last {{g}} years of the record, so it counts as live. That leaves {{n}} live citations (Ax. 1).',
      ids: list(ex.graced),
      g: fig(GRACE_YEARS),
      n: fig(res.live),
    }),
    t('rr-rx-step5', {
      defaultValue: '{{ids}} comes from another field, so it is carried and counts {{w}} times (Def. 4, Ax. 2).',
      ids: list(ex.carried),
      w: fig(CARRIED_WEIGHT),
    }),
    t('rr-rx-step6', {
      defaultValue: 'So the resonance of {{p}} is {{live}} live citations with {{carried}} counted {{w}} times, {{score}} in all (Def. 5). A researcher whose only paper is {{p}} has r = {{r}}.',
      p: root.id,
      live: fig(res.live),
      carried: fig(res.carried),
      w: fig(CARRIED_WEIGHT),
      score: fig(res.score),
      r: fig(r),
    }),
  ];

  return (
    <>
      <Numbered n="1" title={t('rr-rx-defs-title', { defaultValue: 'Definitions' })}>
        <ol className="rx-geo">
          {defs.map((d, i) => (
            <li key={i}>
              <b>{t('rr-rx-def-n', { defaultValue: 'Def. {{n}}.', n: fig(i + 1) })}</b> {d}
            </li>
          ))}
        </ol>
      </Numbered>
      <Numbered n="2" title={t('rr-rx-axioms-title', { defaultValue: 'Axioms' })}>
        <ol className="rx-geo">
          <li>
            <b>{t('rr-rx-ax-n', { defaultValue: 'Ax. {{n}}.', n: fig(1) })}</b>{' '}
            {t('rr-rx-ax1', { defaultValue: 'Work from the last {{g}} years of the record counts as live.', g: fig(GRACE_YEARS) })}
          </li>
          <li>
            <b>{t('rr-rx-ax-n', { defaultValue: 'Ax. {{n}}.', n: fig(2) })}</b>{' '}
            {t('rr-rx-ax2', { defaultValue: 'A carried citation is worth {{w}}.', w: fig(CARRIED_WEIGHT) })}
          </li>
        </ol>
      </Numbered>
      <Numbered n="3" title={t('rr-rx-prop-title', { defaultValue: 'Proposition' })}>
        <div className="rr-hand-stated rx-def">
          <p>
            {t('rr-rx-prop', {
              defaultValue: 'A researcher’s r-index is the largest r such that r of their papers each have resonance at least r.',
            })}
          </p>
        </div>
      </Numbered>
      <Numbered
        n="4"
        title={t('rr-rx-demo-title', { defaultValue: 'Demonstration' })}
        side={<p className="rr-lede">{t('rr-rx-demo-lede', { defaultValue: 'One paper, {{p}}, and the works that cite it. Labels only, no one real.', p: root.id })}</p>}
      >
        <div className="rx-mtree rx-demo-fig">
          <p className="rx-mtree-head">
            <Tee />
            <span>{t('rr-rx-demo-all', { defaultValue: 'Citations of {{p}}', p: root.id })}</span>
            <span className="rr-num rx-mtree-n">{fig(res.raw)}</span>
          </p>
          <Tree as="ol" className="rr-draw" aria-label={t('rr-rx-demo-fig', { defaultValue: 'The works that cite {{p}}, and what each is worth', p: root.id })}>
            {ex.rows.map(({ paper, kind }, i) => (
              <Branch key={paper.id} order={i} className="rx-demo-row">
                {kind === 'self' || kind === 'dead' ? <span className="rr-tick" aria-hidden="true" /> : null}
                <span className="rx-demo-id rr-num">{paper.id}</span>
                <span className="rx-demo-meta">
                  <span className="rr-num">{paper.year}</span> · {field(paper.field)}
                </span>
                <span className="rx-demo-verdict">{verdict(kind)}</span>
              </Branch>
            ))}
          </Tree>
        </div>
        <ol className="rx-steps">
          {steps.map((s, i) => (
            <li key={i} className="rr-hand-worked">
              {s}
            </li>
          ))}
        </ol>
        <p className="rx-qed">
          <Therefore />
          {t('rr-rx-qed', { defaultValue: 'Q.E.D.' })}
        </p>
      </Numbered>
      <Numbered n="5" title={t('rr-rx-scholium-title', { defaultValue: 'Scholium' })}>
        <div className="rr-prose rx-scholium">
          <p>
            {t('rr-rx-scholium', {
              defaultValue:
                'Over h it buys three things. Citing yourself, or a ring of friends citing each other, adds nothing. A pile of citations from work nobody built on adds nothing. Reaching another field counts more.',
            })}
          </p>
          <p>
            {t('rr-rx-live-1', {
              defaultValue:
                'For each paper, OpenAlex counts the citing papers that share none of its authors, split by the citing paper’s field. It adds two counts, citing papers that have themselves been cited and recent ones still in their grace years. Papers are read most cited first, and the run stops when no remaining paper could raise r.',
            })}
          </p>
          <p>
            {t('rr-rx-live-2', {
              defaultValue:
                'One rule is looser than in the example. A citing paper counts as built on when anyone has cited it, since OpenAlex cannot cheaply tell whether that later citation was independent too. Results are kept for 30 days.',
            })}
          </p>
        </div>
        <p className="rx-next">
          <Link to="/rmh-research/authors" className="rr-link">
            {t('rr-rx-register', { defaultValue: 'Everyone measured so far' })}
          </Link>
        </p>
      </Numbered>
    </>
  );
}

function WithoutArgument() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <section className="rr-wrap rx-top" aria-labelledby="rx-h">
      <KindMark kind="function" detail={t('rr-rx-kind', { defaultValue: 'the r-index' })} />
      <h1 id="rx-h" className="rr-vh">
        {t('rr-rx-h1', { defaultValue: 'The r-index' })}
      </h1>
      <Equation name="" value={null} />
      <div className="rr-hand-stated rx-def">
        <p>
          <b>{t('rr-rx-def-label', { defaultValue: 'Definition.' })}</b>{' '}
          {t('rr-rx-def', {
            defaultValue: 'A paper scores its live citations plus the citations it carried into other fields. r is the largest number such that r papers each score at least r.',
          })}
        </p>
      </div>
      <Plate placement="r-index" className="rx-plate" />
    </section>
  );
}

export default function RIndexPage() {
  const { id } = route.useSearch();
  return (
    <div className="rx" key={id ?? ''}>
      {id ? (
        <WithArgument id={id} />
      ) : (
        <>
          <WithoutArgument />
          <GeometricOrder />
        </>
      )}
    </div>
  );
}
