/**
 * The argument place of r(ξ): the researcher the function is read for, in the reader's blue pencil. It is a
 * combobox over the type-ahead (`suggestQueryOptions`, people only, 180ms after typing stops); choosing a person, or
 * typing an OpenAlex author id, changes `?id=` and so the value. Before hydration it is a plain GET form that looks
 * the words up among researchers.
 */
import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { suggestQueryOptions } from '@/lib/rmh-research/scholar.queries';

const AUTHOR_ID = /^A\d{4,12}$/;

export function RIndexArg({ name, inputId }: { name: string; inputId: string }) {
  const { t } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const uid = useId();
  const listId = `${uid}-list`;
  const inputRef = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState(name);
  const [debounced, setDebounced] = useState('');
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);

  // A new argument (Back, a picked suggestion) writes its name into the place.
  useEffect(() => setValue(name), [name]);
  useEffect(() => {
    const timer = setTimeout(() => setDebounced(value.trim()), 180);
    return () => clearTimeout(timer);
  }, [value]);

  const typed = value.trim();
  const isId = AUTHOR_ID.test(typed);
  const changed = typed !== name.trim();
  const suggest = useQuery({ ...suggestQueryOptions(debounced), enabled: open && changed && !isId && debounced.length >= 2 });
  const options = (suggest.data?.suggestions ?? []).filter((s) => s.kind === 'author' && AUTHOR_ID.test(s.id)).slice(0, 8);
  const showList = open && changed && !isId && options.length > 0;

  const choose = (id: string) => {
    setOpen(false);
    setActive(-1);
    void navigate({ to: '/rmh-research/r-index', search: { id } });
  };

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    const picked = showList ? options[active >= 0 ? active : 0] : undefined;
    if (picked) choose(picked.id);
    else if (isId) choose(typed);
    else if (typed && changed) void navigate({ to: '/rmh-research/search', search: { q: typed.slice(0, 300), kind: 'authors' } });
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
      // First Escape closes the list; the next puts the current argument back.
      e.stopPropagation();
      if (showList) setOpen(false);
      else setValue(name);
    }
  };

  // The width follows the name where `field-sizing` is not supported.
  const size = Math.min(40, Math.max(8, value.length + 1));

  return (
    <form className="rx-arg" role="search" action="/rmh-research/search" method="get" onSubmit={onSubmit}>
      <input type="hidden" name="kind" value="authors" />
      <label className="rr-vh" htmlFor={inputId}>
        {t('rr-rx-arg-label', { defaultValue: 'Researcher' })}
      </label>
      <span className="rx-arg-place">
        <input
          ref={inputRef}
          id={inputId}
          className="rx-arg-input field-bare"
          type="text"
          dir="auto"
          name="q"
          value={value}
          size={size}
          maxLength={120}
          autoComplete="off"
          spellCheck={false}
          placeholder={t('rr-rx-arg-placeholder', { defaultValue: 'a researcher' })}
          role="combobox"
          aria-expanded={showList}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={showList && active >= 0 ? `${uid}-o${active}` : undefined}
          onChange={(e) => {
            setValue(e.target.value);
            setOpen(true);
            setActive(-1);
          }}
          onFocus={(e) => {
            setOpen(true);
            e.currentTarget.select();
          }}
          onBlur={() => setTimeout(() => setOpen(false), 120)}
          onKeyDown={onKeyDown}
        />
        <span className="rr-arg-caret" aria-hidden="true" />
      </span>
      <ul id={listId} role="listbox" className="rx-arg-list" hidden={!showList} aria-label={t('rr-rx-arg-list', { defaultValue: 'Researchers' })}>
        {options.map((o, i) => (
          <li
            key={o.id}
            id={`${uid}-o${i}`}
            role="option"
            aria-selected={i === active}
            onMouseDown={(e) => {
              e.preventDefault();
              choose(o.id);
            }}
            onMouseEnter={() => setActive(i)}
          >
            <bdi className="rx-arg-name">{o.label}</bdi>
            {o.hint ? <bdi className="rx-arg-hint">{o.hint}</bdi> : null}
          </li>
        ))}
      </ul>
    </form>
  );
}
