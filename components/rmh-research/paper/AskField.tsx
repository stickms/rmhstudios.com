/**
 * The search field: the one way into the index from any sheet. A `form role="search"` that works as a plain GET to
 * `/rmh-research/search` before the page has hydrated; Enter always goes there with the question. Suggestions of
 * papers and people come from the existing suggest query into a listbox under the line, and a pick opens that paper or
 * researcher.
 *
 * `variant="head"` is the line in a sheet's head: the word Search and a ruled line, and below 640px a word that puts the
 * field across the head (`data-asking` on the head, so its other items step aside). "/" puts the caret in it from
 * anywhere that is not a text field. `variant="page"` is the field set in a sheet's own body (the search sheet's title,
 * the researchers' "Find a researcher"): no collapse.
 */
import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import { suggestQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { paperLink } from '../paper-link';

export interface AskFieldProps {
  initial?: string;
  /** Search parameters kept on submit (the search sheet keeps its filters when the words change). */
  keep?: Omit<ResearchSearch, 'q' | 'page'>;
  autoFocus?: boolean;
  variant?: 'head' | 'page';
  /** The field's name when it is not "Search papers and researchers". */
  label?: string;
  /** Head only: told when the field opens across the head or closes, so the head can step its other items aside. */
  onAsking?: (asking: boolean) => void;
  /** Sends to authors (`kind=authors`) instead of papers. */
  authors?: boolean;
  /** Called after a question is sent or a suggestion opened. */
  onDone?: () => void;
  /** Called with the words in the field and whether it has the focus, as either changes. */
  onText?: (text: string, focused: boolean) => void;
  /** Where a picked researcher opens to (a part of the page, without the `#`). */
  hash?: string;
}

const QUERY_MAX = 300;

export function AskField({ initial = '', keep, autoFocus, variant = 'head', label, onAsking, authors, onDone, onText, hash }: AskFieldProps) {
  const { t } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const id = useId();
  const listId = `${id}-list`;
  const input = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState(initial);
  const [settled, setSettled] = useState('');
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [asking, setAsking] = useState(false);
  const head = variant === 'head';
  const focused = useRef(false);
  const said = (text: string, on: boolean) => {
    focused.current = on;
    onText?.(text, on);
  };

  useEffect(() => setValue(initial), [initial]);
  useEffect(() => {
    if (autoFocus) input.current?.focus();
  }, [autoFocus]);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value.trim()), 180);
    return () => clearTimeout(timer);
  }, [value]);

  const suggest = useQuery({ ...suggestQueryOptions(settled), enabled: open && settled.length >= 2 });
  const options = suggest.data?.suggestions ?? [];
  const showList = open && options.length > 0;

  const narrow = () => typeof window !== 'undefined' && window.matchMedia('(max-width: 640px)').matches;
  const ask = (on: boolean) => {
    setAsking(on);
    onAsking?.(on);
  };

  // "/" puts the caret in the field, from anywhere that is not a text field; on a phone it opens the field first.
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key !== '/' || e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented) return;
      const el = e.target as HTMLElement | null;
      if (el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName))) return;
      if (!input.current) return;
      e.preventDefault();
      // on a phone the open field takes the focus in the effect below once it is drawn
      if (head && narrow()) ask(true);
      else input.current.focus();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [head]);
  useEffect(() => {
    if (asking) input.current?.focus();
  }, [asking]);

  const go = () => {
    const q = value.trim().slice(0, QUERY_MAX);
    if (!q) return;
    setOpen(false);
    const search: Record<string, unknown> = { ...(keep ?? {}), q };
    if (authors) search.kind = 'authors';
    void navigate({ to: '/rmh-research/search', search: search as never });
    if (head) ask(false);
    onDone?.();
  };

  const pick = (i: number) => {
    const o = options[i];
    if (!o) return;
    setOpen(false);
    if (o.kind === 'author') void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: o.id }, hash });
    else {
      const link = paperLink(o.id);
      if (link?.kind === 'external') window.location.assign(link.href);
      else if (link) void navigate({ to: link.to, params: link.params } as never);
    }
    if (head) ask(false);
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
      if (showList) {
        e.stopPropagation();
        setOpen(false);
      } else if (value) {
        e.stopPropagation();
        setValue('');
      } else if (head && asking) {
        e.stopPropagation();
        ask(false);
      }
    }
  };

  const name = label ?? t('rr-search-label', { defaultValue: 'Search papers and researchers' });
  const word = t('rr-nav-search', { defaultValue: 'Search' });
  const hidden = Object.entries(keep ?? {}).filter(([, v]) => v != null && v !== '');
  return (
    <div className="pp-ask-wrap" data-ask="" data-variant={variant}>
      {head ? (
        <a
          className="pp-word pp-ask-open"
          href="/rmh-research/search"
          onClick={(e) => {
            if (narrow()) {
              e.preventDefault();
              ask(true);
            }
          }}
        >
          {word}
        </a>
      ) : null}
      <form className="pp-ask" role="search" action="/rmh-research/search" method="get" onSubmit={onSubmit}>
        {hidden.map(([k, v]) => (
          <input key={k} type="hidden" name={k} value={String(v)} />
        ))}
        {authors ? <input type="hidden" name="kind" value="authors" /> : null}
        <label className="pp-ask-label" htmlFor={`${id}-q`}>
          {head ? word : name}
        </label>
        <span className="pp-ask-line">
          <input
            ref={input}
            id={`${id}-q`}
            data-ask-input=""
            className="pp-ask-input"
            type="search"
            name="q"
            dir="auto"
            value={value}
            maxLength={QUERY_MAX}
            autoComplete="off"
            spellCheck={false}
            aria-label={head ? name : undefined}
            role="combobox"
            aria-expanded={showList}
            aria-controls={listId}
            aria-autocomplete="list"
            aria-activedescendant={showList && active >= 0 ? `${id}-o${active}` : undefined}
            onChange={(e) => {
              setValue(e.target.value);
              said(e.target.value, true);
              setOpen(true);
              setActive(-1);
            }}
            onFocus={(e) => {
              said(e.currentTarget.value, true);
              setOpen(true);
            }}
            onBlur={(e) => {
              said(e.currentTarget.value, false);
              setTimeout(() => setOpen(false), 120);
              if (head && asking && !value.trim()) setTimeout(() => ask(false), 130);
            }}
            onKeyDown={onKeyDown}
          />
          <ul id={listId} role="listbox" className="pp-ask-list" hidden={!showList} aria-label={t('rr-suggestions', { defaultValue: 'Suggestions' })}>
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
                <span className="pp-ask-kind">{o.kind === 'author' ? t('rr-find-k-person', { defaultValue: 'Researcher' }) : t('rr-kind-paper', { defaultValue: 'Paper' })}</span>
                <span>
                  <bdi dir="auto">{o.label}</bdi>
                  {o.hint ? <bdi dir="auto" className="pp-ask-hint">{o.hint}</bdi> : null}
                </span>
              </li>
            ))}
          </ul>
        </span>
        {/* A page's own field has its word to press; the head's is the label before it, and Enter does the rest. */}
        {/* The room's field (onText) is drawn by the title sheet; its submit button is never drawn, so Enter in the field sends and Tab skips it. */}
        <button type="submit" tabIndex={onText ? -1 : undefined} className={head ? 'pp-vh' : 'pp-act pp-ask-go'} data-primary={head ? undefined : ''}>
          {word}
        </button>
      </form>
    </div>
  );
}
