/**
 * The composer: one field that takes a question, and under it the question drawn as a concept. Words search the
 * index; a DOI, PMID, PMCID, arXiv id, OpenAlex id or ORCID is recognised as you type and opens its paper or
 * researcher; type-ahead suggests papers and people from OpenAlex. What is typed is read by `compose.ts` (open
 * access, years, a field after "in", NOT, order words) into conditions, each a branch of the tree with a measured
 * stroke for the works that remain, counted live from `/api/research/count` once typing settles. A count nobody has
 * read is the uncounted stub, never a length.
 *
 * Before hydration it is a plain GET form to the search page (the kept parameters are hidden fields), so it works
 * without script. Variants: `home` (the worked example while empty), `search` (the question band: on a phone the tree
 * folds to one formula line with Edit, and edits change the address) and `bare` (the field alone, for the sheets and
 * the pages that only need a way in).
 */
import { useEffect, useId, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQueries, useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import {
  compose,
  conditionsOf,
  dropCondition,
  filtersOf,
  mergeKept,
  prefixes,
  type Condition,
  type Lexicon,
} from '@/lib/rmh-research/compose';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import { countQueryOptions, suggestQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { FIELDS } from '@/lib/rmh-research/scholar/fields';
import { ConditionTree, useYearsWords, type CountCell, type TreeEdits } from './ComposerTree';
import { useFieldNames } from './labels';
import { formatFigure, Same, Tee } from './notation';
import { paperLink } from './paper-link';

type Variant = 'home' | 'search' | 'bare';

export interface ComposerProps {
  variant?: Variant;
  /** The bare field's smaller size (the sheets). */
  compact?: boolean;
  initial?: string;
  /** Search parameters kept on submit: the search page keeps its filters when the words change. */
  keep?: Omit<ResearchSearch, 'q' | 'page'>;
  /** Called after the composer navigates (a sheet closes itself). */
  onDone?: () => void;
  autoFocus?: boolean;
}

const FILTER_KEYS = ['field', 'from', 'to', 'oa'] as const;

/** The filters among the kept parameters: they are the conditions the page already holds. */
function filtersOfKeep(keep: ComposerProps['keep']): Pick<ResearchSearch, 'field' | 'from' | 'to' | 'oa'> {
  const out: Pick<ResearchSearch, 'field' | 'from' | 'to' | 'oa'> = {};
  if (keep?.field) out.field = keep.field;
  if (keep?.from) out.from = keep.from;
  if (keep?.to) out.to = keep.to;
  if (keep?.oa) out.oa = keep.oa;
  return out;
}

/** The worked example under an empty home composer: crispr, in Medicine, 2020 to 2026, open access. */
const EXAMPLE: ResearchSearch = { q: 'crispr', field: 27, from: 2020, to: 2026, oa: '1' };

/** A value that follows `value` after it has stopped changing for `ms`. */
function useSettled<T>(value: T, ms: number): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), ms);
    return () => clearTimeout(timer);
  }, [value, ms]);
  return settled;
}

/** The words the reader's language adds to the parser's English ones. Every key is a literal `t()`. */
function useLexicon(): Partial<Lexicon> {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  // The names are a fresh object each render; the words change only with the language, which changes `t`.
  const namesRef = useRef(names);
  namesRef.current = names;
  return useMemo(
    () => ({
      openAccess: [t('rr-cp-kw-oa', { defaultValue: 'open access' })],
      mostCited: [t('rr-cp-kw-cited', { defaultValue: 'most cited' })],
      newest: [t('rr-cp-kw-newest', { defaultValue: 'newest' })],
      not: [t('rr-cp-kw-not', { defaultValue: 'not' })],
      fields: Object.fromEntries(FIELDS.map((f) => [f.id, namesRef.current.field(f.id)])),
    }),
    [t],
  );
}

export function Composer({ variant = 'bare', compact = false, initial = '', keep, onDone, autoFocus }: ComposerProps) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const id = useId();
  const listId = `${id}-list`;
  const inputRef = useRef<HTMLInputElement>(null);
  const lexicon = useLexicon();
  const yearsWords = useYearsWords();
  const fig = (n: number) => formatFigure(n, i18n.language);

  const [value, setValue] = useState(initial);
  const [suggestQ, setSuggestQ] = useState('');
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [held, setHeld] = useState(() => filtersOfKeep(keep));
  const [edit, setEdit] = useState(false);
  const [announce, setAnnounce] = useState('');

  useEffect(() => setValue(initial), [initial]);
  const keepFilters = JSON.stringify(filtersOfKeep(keep));
  useEffect(() => setHeld(JSON.parse(keepFilters) as ReturnType<typeof filtersOfKeep>), [keepFilters]);
  useEffect(() => {
    if (autoFocus) inputRef.current?.focus();
  }, [autoFocus]);
  useEffect(() => {
    const timer = setTimeout(() => setSuggestQ(value.trim()), 180);
    return () => clearTimeout(timer);
  }, [value]);

  const authors = keep?.kind === 'authors';
  const live = variant === 'search';
  const showTree = variant !== 'bare' && !authors;

  // What the question says now, and what it said when typing last settled (counts follow the settled one).
  const parsed = useMemo(() => (authors ? null : compose(value, lexicon)), [value, authors, lexicon]);
  const effective: ResearchSearch = useMemo(
    () => (authors ? { q: value.trim() } : mergeKept(parsed?.search ?? {}, held)),
    [authors, parsed, held, value],
  );
  const identifier = parsed?.identifier ?? null;
  const shown: Condition[] = useMemo(() => (identifier ? [] : conditionsOf(effective)), [identifier, effective]);

  const settledValue = useSettled(value, 400);
  const settledSearch: ResearchSearch = useMemo(
    () => (authors ? { q: settledValue.trim() } : mergeKept(compose(settledValue, lexicon).search, held)),
    [authors, settledValue, held, lexicon],
  );
  const counted: Condition[] = useMemo(() => conditionsOf(settledSearch), [settledSearch]);
  const exampleMode = variant === 'home' && value.trim() === '' && !held.field && !held.from && !held.to && !held.oa;
  const conditions = exampleMode ? conditionsOf(EXAMPLE) : shown;
  const forCount = exampleMode ? conditionsOf(EXAMPLE) : counted;
  const settledNow = exampleMode || JSON.stringify(shown) === JSON.stringify(counted);

  const source = keep?.source === 'pubmed' ? 'pubmed' : undefined;
  const typeFilter = keep?.type;
  const wantCounts = showTree && !identifier && forCount.length > 0;
  const results = useQueries({
    queries: prefixes(forCount).map((p) => ({
      ...countQueryOptions({ ...filtersOf(p), ...(source ? { source } : {}), ...(typeFilter ? { type: typeFilter } : {}) }),
      enabled: wantCounts,
    })),
  });

  // A count is drawn only while every earlier condition is counted; the rest are stubs with their words.
  const cells: CountCell[] = [];
  let chain = settledNow;
  conditions.forEach((c, i) => {
    const r = settledNow ? results[i] : undefined;
    if (!settledNow || !r || (r.isPending && r.fetchStatus !== 'idle')) {
      cells.push({ state: 'counting' });
      chain = false;
      return;
    }
    if (!chain) {
      cells.push({ state: 'stub', words: t('rr-cp-on-search', { defaultValue: 'counted on search' }) });
      return;
    }
    const d = r.data;
    if (!d || d.count == null) {
      chain = false;
      cells.push({
        state: 'stub',
        words:
          source === 'pubmed' && c.kind === 'field'
            ? t('rr-cp-no-field-pubmed', { defaultValue: 'PubMed has no field filter' })
            : t('rr-cp-on-search', { defaultValue: 'counted on search' }),
      });
      return;
    }
    cells.push({ state: 'counted', n: d.count });
  });
  const firstCounted = cells[0]?.state === 'counted' ? cells[0].n : 0;
  const base = Math.max(1, firstCounted);
  const lastCounted = [...cells].reverse().find((c): c is Extract<CountCell, { state: 'counted' }> => c.state === 'counted');
  const basisTitles = !!conditions.find((c) => c.kind === 'about') && source !== 'pubmed';
  const basisNote = basisTitles && lastCounted ? t('rr-cp-basis-titles', { defaultValue: 'Words are counted by title. A search reads more than titles.' }) : null;

  // One polite announcement per settle, never while typing.
  const settleKey = `${JSON.stringify(forCount)}|${source ?? ''}`;
  const lastAnnounced = useRef('');
  useEffect(() => {
    if (!wantCounts || !settledNow || exampleMode) return;
    if (results.some((r) => r.isPending && r.fetchStatus !== 'idle')) return;
    if (lastAnnounced.current === settleKey) return;
    lastAnnounced.current = settleKey;
    if (lastCounted) setAnnounce(t('rr-cp-live', { defaultValue: '{{n}} works fall under it.', n: formatFigure(lastCounted.n, i18n.language) }));
    else setAnnounce(t('rr-cp-live-none', { defaultValue: 'The works are counted on search.' }));
  }, [wantCounts, settledNow, exampleMode, results, settleKey, lastCounted, t, i18n.language]);

  // Type-ahead and identifier hints.
  const isId = value.trim().length > 0 && identifier != null;
  const suggest = useQuery({ ...suggestQueryOptions(suggestQ), enabled: open && !isId && suggestQ.length >= 2 });
  const options = isId ? [] : (suggest.data?.suggestions ?? []);
  const showList = open && options.length > 0;

  const extras = useMemo(() => {
    const out: Record<string, string | number> = {};
    for (const [k, v] of Object.entries(keep ?? {})) if (v != null && !(FILTER_KEYS as readonly string[]).includes(k)) out[k] = v as string | number;
    return out;
  }, [keep]);

  const searchWith = (s: ResearchSearch): ResearchSearch => {
    const out: ResearchSearch = { ...(extras as ResearchSearch), ...s };
    if (s.q) out.q = s.q.slice(0, 300);
    for (const k of Object.keys(out) as (keyof ResearchSearch)[]) if (out[k] === undefined) delete out[k];
    return out;
  };

  const go = () => {
    const q = (effective.q ?? '').trim();
    const hasFilters = !!(effective.field || effective.from || effective.to || effective.oa);
    if (!q && !hasFilters) return;
    setOpen(false);
    void navigate({ to: '/rmh-research/search', search: searchWith(effective) });
    onDone?.();
  };

  const pick = (i: number) => {
    const o = options[i];
    if (!o) return;
    setOpen(false);
    if (o.kind === 'author') void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: o.id } });
    else {
      // Every paper address goes through paperLink, so a DOI never lands in the `$paperId` segment.
      const link = paperLink(o.id);
      if (link?.kind === 'external') window.location.assign(link.href);
      else if (link) void navigate({ to: link.to, params: link.params });
    }
    onDone?.();
  };

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (showList && active >= 0) pick(active);
    else go();
  };

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown' && options.length) {
      e.preventDefault();
      setOpen(true);
      setActive((a) => (a + 1) % options.length);
    } else if (e.key === 'ArrowUp' && options.length) {
      e.preventDefault();
      setActive((a) => (a <= 0 ? options.length - 1 : a - 1));
    } else if (e.key === 'Escape') {
      // The list closes first; then the field clears.
      if (showList) {
        e.stopPropagation();
        setOpen(false);
      } else if (value) {
        e.stopPropagation();
        setValue('');
      }
    }
  };

  // Edits made in the tree. On the search page the address is the state, so an edit navigates; elsewhere the
  // conditions move into the held filters and the field keeps only the words.
  const commit = (next: ResearchSearch) => {
    if (live) {
      void navigate({ to: '/rmh-research/search', search: searchWith(next) });
      return;
    }
    const f: typeof held = {};
    if (next.field) f.field = next.field;
    if (next.from) f.from = next.from;
    if (next.to) f.to = next.to;
    if (next.oa) f.oa = next.oa;
    setHeld(f);
    setValue(next.q ?? '');
  };
  const edits: TreeEdits = {
    setField: (fieldId) => {
      const next = { ...effective };
      if (fieldId) next.field = fieldId;
      else delete next.field;
      commit(next);
    },
    setYears: (from, to) => {
      const next = { ...effective };
      delete next.from;
      delete next.to;
      if (from) next.from = from;
      if (to) next.to = to;
      commit(next);
    },
    setOa: (on) => {
      const next = { ...effective };
      if (on) next.oa = '1';
      else delete next.oa;
      commit(next);
    },
    leaveOut: () => {
      setValue((v) => `${v.trim()} not `);
      inputRef.current?.focus();
    },
    drop: (c) => commit(dropCondition(effective, c)),
  };

  const hint = (() => {
    switch (identifier?.kind) {
      case 'doi':
        return t('rr-hint-doi', { defaultValue: 'A DOI. Enter opens the paper.' });
      case 'pmid':
        return t('rr-hint-pmid', { defaultValue: 'A PubMed id. Enter opens the paper.' });
      case 'pmcid':
        return t('rr-hint-pmcid', { defaultValue: 'A PubMed Central id. Enter opens the paper.' });
      case 'arxiv':
        return t('rr-hint-arxiv', { defaultValue: 'An arXiv id. Enter opens the paper.' });
      case 'openalex-work':
        return t('rr-hint-work', { defaultValue: 'An OpenAlex paper id. Enter opens it.' });
      case 'openalex-author':
        return t('rr-hint-author', { defaultValue: 'An OpenAlex researcher id. Enter opens their page.' });
      case 'orcid':
        return t('rr-hint-orcid', { defaultValue: 'An ORCID. Enter opens the researcher.' });
      default:
        return null;
    }
  })();

  // The folded formula of a phone: ⊢ crispr · in Medicine · 2020 to 2026 · open access.
  const names = useFieldNames();
  const formula = conditions
    .map((c) => {
      switch (c.kind) {
        case 'about':
          return c.text;
        case 'not':
          return t('rr-cp-formula-not', { defaultValue: 'not {{text}}', text: c.text.replace(/^"|"$/g, '') });
        case 'field':
          return t('rr-cp-field-what', { defaultValue: 'in {{field}}', field: names.field(c.field) });
        case 'years':
          return yearsWords(c.from, c.to);
        case 'oa':
          return t('rr-cp-oa', { defaultValue: 'open access' });
      }
    })
    .join(' · ');
  const fold = live && showTree && !exampleMode && conditions.length > 0 && !identifier;
  const treeId = `${id}-tree`;

  const bare = variant === 'bare';
  return (
    <form
      className="cp"
      data-variant={variant}
      data-compact={compact ? '' : undefined}
      role="search"
      action="/rmh-research/search"
      method="get"
      onSubmit={onSubmit}
    >
      <div className="cp-row">
        <span className="cp-bar" aria-hidden="true" />
        <span className="cp-stroke" aria-hidden="true" />
        <div className="cp-slot">
          <label className="rr-vh" htmlFor={`${id}-q`}>
            {t('rr-search-label', { defaultValue: 'Search papers and researchers' })}
          </label>
          <input
            ref={inputRef}
            id={`${id}-q`}
            className="cp-input field-bare"
            type="search"
            name="q"
            dir="auto"
            value={value}
            maxLength={300}
            autoComplete="off"
            spellCheck={false}
            placeholder={bare ? t('rr-search-placeholder', { defaultValue: 'Topic, title, DOI, PMID, arXiv id or name' }) : t('rr-cp-placeholder', { defaultValue: 'A topic, title, DOI or name' })}
            role="combobox"
            aria-expanded={showList}
            aria-controls={listId}
            aria-autocomplete="list"
            aria-activedescendant={showList && active >= 0 ? `${id}-o${active}` : undefined}
            onChange={(e) => {
              setValue(e.target.value);
              setOpen(true);
              setActive(-1);
            }}
            onFocus={() => setOpen(true)}
            onBlur={() => setTimeout(() => setOpen(false), 120)}
            onKeyDown={onKeyDown}
          />
          <ul id={listId} role="listbox" className="rr-suggest" hidden={!showList} aria-label={t('rr-suggestions', { defaultValue: 'Suggestions' })}>
            {options.map((o, i) => (
              <li
                key={`${o.kind}-${o.id}`}
                id={`${id}-o${i}`}
                role="option"
                aria-selected={i === active}
                onMouseDown={(e) => {
                  e.preventDefault();
                  pick(i);
                }}
                onMouseEnter={() => setActive(i)}
              >
                <span className="rr-label">
                  {o.kind === 'author' ? t('rr-kind-person', { defaultValue: 'Person' }) : t('rr-kind-paper', { defaultValue: 'Paper' })}
                </span>
                <span>
                  <span className="rr-src">{o.label}</span>
                  {o.hint ? <small className="rr-src">{o.hint}</small> : null}
                </span>
              </li>
            ))}
          </ul>
        </div>
        {/* the page's own filters and options travel with a plain submit, so the form works before hydration */}
        {Object.entries({ ...extras, ...held }).map(([k, v]) => (v == null ? null : <input key={k} type="hidden" name={k} value={String(v)} />))}
        <button type="submit" className="rr-btn rr-btn--ink cp-go">
          {t('rr-search-go', { defaultValue: 'Search' })}
          <span className="rr-kbd cp-kbd" aria-hidden="true">
            ↵
          </span>
        </button>
      </div>

      {bare ? (
        hint ? (
          <p className="cp-hint" aria-live="polite">
            <b>{hint}</b>
          </p>
        ) : null
      ) : identifier ? (
        <div className="cp-ident">
          <p className="cp-ident-row">
            {value.trim() !== identifier.value ? (
              <Same left={value.trim()} right={identifier.value} of={identifier.kind === 'openalex-author' || identifier.kind === 'orcid' ? 'researcher' : 'work'} />
            ) : (
              <bdi dir="auto">{identifier.value}</bdi>
            )}
            <small>{t('rr-cp-one-object', { defaultValue: 'one object' })}</small>
          </p>
          <p className="cp-cap">
            <b>{t('rr-cp-ident-lead', { defaultValue: 'A name, not a concept.' })} </b>
            {hint}
          </p>
        </div>
      ) : showTree && conditions.length > 0 ? (
        <>
          {fold ? (
            <p className="cp-fold">
              <span className="cp-fold-f" dir="auto">
                <Tee size="sm" />
                <span>{formula}</span>
              </span>
              {lastCounted ? (
                <span className="cp-fold-n">{t('rr-cp-fold-n', { defaultValue: '{{n}} works', n: fig(lastCounted.n) })}</span>
              ) : null}
              <button type="button" className="cp-edit" aria-expanded={edit} aria-controls={treeId} onClick={() => setEdit((v) => !v)}>
                {t('rr-cp-edit', { defaultValue: 'Edit' })}
              </button>
            </p>
          ) : null}
          <div id={treeId} className="cp-tree" data-fold={fold ? '' : undefined} data-edit={edit ? '' : undefined}>
            <ConditionTree
              conditions={conditions}
              cells={cells}
              base={base}
              example={exampleMode}
              edits={edits}
              basisNote={basisNote}
              label={t('rr-cp-tree-label', { defaultValue: 'Its conditions' })}
            />
          </div>
        </>
      ) : null}

      <p className="rr-vh" role="status" aria-live="polite">
        {showTree ? announce : ''}
      </p>
    </form>
  );
}
