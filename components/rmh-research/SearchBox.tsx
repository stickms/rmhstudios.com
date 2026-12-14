/**
 * The search instrument: one field that takes anything. Words search the index; a DOI, PMID, PMCID, arXiv id,
 * OpenAlex id or ORCID is recognised as you type and opens its paper or researcher directly. Type-ahead suggests
 * papers and people from OpenAlex. Before hydration it is a plain GET form to the search page.
 */
import { useEffect, useId, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { parseQuery } from '@/lib/rmh-research/scholar/ids';
import { suggestQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import { ArrowIcon, SearchIcon } from './icons';
import { paperLink } from './paper-link';

interface SearchBoxProps {
  /** The bar's and the sheet's smaller field. */
  compact?: boolean;
  initial?: string;
  /** Search parameters kept on submit (the search page keeps its filters when the words change). */
  keep?: Omit<ResearchSearch, 'q' | 'page'>;
  /** Called after the box navigates (the find sheet closes itself). */
  onDone?: () => void;
  autoFocus?: boolean;
  /** Show the worked examples under the field. */
  examples?: boolean;
}

export function SearchBox({ compact = false, initial = '', keep, onDone, autoFocus, examples = false }: SearchBoxProps) {
  const { t } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const id = useId();
  const listId = `${id}-list`;
  const inputRef = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState(initial);
  const [debounced, setDebounced] = useState('');
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);

  useEffect(() => setValue(initial), [initial]);
  // The search page with no query focuses the field; the home page leaves the choice to the reader.
  useEffect(() => {
    if (autoFocus) inputRef.current?.focus();
  }, [autoFocus]);
  useEffect(() => {
    const timer = setTimeout(() => setDebounced(value.trim()), 180);
    return () => clearTimeout(timer);
  }, [value]);

  const intent = useMemo(() => parseQuery(value), [value]);
  const isId = value.trim().length > 0 && intent.kind !== 'text';
  const suggest = useQuery({ ...suggestQueryOptions(debounced), enabled: open && !isId && debounced.length >= 2 });
  const options = isId ? [] : (suggest.data?.suggestions ?? []);
  const showList = open && options.length > 0;

  const go = (q: string) => {
    const words = q.trim();
    if (!words) return;
    setOpen(false);
    void navigate({ to: '/rmh-research/search', search: { ...keep, q: words.slice(0, 300) } });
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
      else if (link?.to === '/rmh-research/paper/doi/$') void navigate({ to: link.to, params: link.params });
      else if (link) void navigate({ to: link.to, params: link.params });
    }
    onDone?.();
  };

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (showList && active >= 0) pick(active);
    else go(value);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown' && options.length) {
      e.preventDefault();
      setOpen(true);
      setActive((a) => (a + 1) % options.length);
    } else if (e.key === 'ArrowUp' && options.length) {
      e.preventDefault();
      setActive((a) => (a <= 0 ? options.length - 1 : a - 1));
    } else if (e.key === 'Escape' && showList) {
      e.stopPropagation();
      setOpen(false);
    }
  };

  const hint = (() => {
    switch (intent.kind) {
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

  const EXAMPLES = ['CRISPR base editing', '10.1038/nature14539', 'arXiv 1706.03762', 'Jennifer Doudna'];

  return (
    <form
      className={`rr-search${compact ? ' rr-search--compact' : ''}`}
      role="search"
      action="/rmh-research/search"
      method="get"
      onSubmit={onSubmit}
    >
      <div className="rr-search-box">
        <SearchIcon />
        <label className="rr-vh" htmlFor={`${id}-q`}>
          {t('rr-search-label', { defaultValue: 'Search papers and researchers' })}
        </label>
        <input
          ref={inputRef}
          id={`${id}-q`}
          className="rr-search-input field-bare"
          type="search"
          name="q"
          value={value}
          maxLength={300}
          autoComplete="off"
          spellCheck={false}
          placeholder={t('rr-search-placeholder', { defaultValue: 'Topic, title, DOI, PMID, arXiv id or name' })}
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
        {keep
          ? Object.entries(keep).map(([k, v]) =>
              v == null ? null : <input key={k} type="hidden" name={k} value={String(v)} />,
            )
          : null}
        <button type="submit" className={compact ? 'rr-icon-btn' : 'rr-btn rr-btn--primary'} aria-label={compact ? t('rr-search-go', { defaultValue: 'Search' }) : undefined}>
          {compact ? <ArrowIcon /> : t('rr-search-go', { defaultValue: 'Search' })}
        </button>
      </div>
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
      {!compact ? (
        <div className="rr-search-hint" aria-live="polite">
          {hint ? (
            <b>{hint}</b>
          ) : examples ? (
            <>
              <span>{t('rr-try', { defaultValue: 'Try' })}</span>
              {EXAMPLES.map((ex) => (
                <button key={ex} type="button" className="rr-chip" onClick={() => go(ex)}>
                  {ex}
                </button>
              ))}
            </>
          ) : null}
        </div>
      ) : null}
    </form>
  );
}
