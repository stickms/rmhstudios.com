/**
 * How the question was read, on paper: one line saying what was read ("Papers by Geoffrey Hinton at the University of
 * Toronto since 2020"), each understood part as a ticked check (unticking removes it, in one navigation), and a note
 * for every name the index could not settle. All of it comes from `readView`; every action is the address it leads to,
 * so Back undoes it. The state of a part is in the tick and the weight of its words, never in ink alone.
 */
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import type { TypeFilter } from '@/lib/rmh-research/scholar/sources';
import type { WorkSort } from '@/lib/rmh-research/scholar/types';
import { useFig } from './fig';
import type { ReadItem, ReadView } from './find-view';
import { useFieldNames } from './labels';
import { Act, Check, Choice, Notice } from './paper/controls';

const NS = 'c-rmh-research';
const SEARCH = '/rmh-research/search';

/** The names of the types a search can be narrowed to, reviews included. */
export function useFindTypeNames(): (type: string) => string {
  const { t } = useTranslation(NS);
  const names: Record<TypeFilter | 'review', string> = {
    any: t('rr-type-any', { defaultValue: 'Any type' }),
    article: t('rr-type-article', { defaultValue: 'Articles' }),
    review: t('rr-find-type-review', { defaultValue: 'Reviews' }),
    preprint: t('rr-type-preprint', { defaultValue: 'Preprints' }),
    book: t('rr-type-book', { defaultValue: 'Books' }),
    dataset: t('rr-type-dataset', { defaultValue: 'Datasets' }),
    software: t('rr-type-software', { defaultValue: 'Software' }),
  };
  return (type) => (type in names ? names[type as TypeFilter | 'review'] : type);
}

export function useSortNames(): Record<WorkSort, string> {
  const { t } = useTranslation(NS);
  return {
    relevance: t('rr-sr-relevance', { defaultValue: 'Relevance' }),
    cited: t('rr-sr-cited', { defaultValue: 'Most cited' }),
    newest: t('rr-sr-newest', { defaultValue: 'Newest' }),
  };
}

/** A year range as words: "since 2020", "2015 to 2020", "in 2020", "until 2019". */
export function useYearsWords() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  return (from: number | null, to: number | null): string => {
    const f = from != null ? fig(from).replace(/[\s,.\u00a0\u202f]/g, '') : '';
    const e = to != null ? fig(to).replace(/[\s,.\u00a0\u202f]/g, '') : '';
    if (from != null && to != null) {
      return from === to
        ? t('rr-cp-years-in', { defaultValue: 'in {{year}}', year: f })
        : t('rr-cp-years-range', { defaultValue: '{{from}} to {{to}}', from: f, to: e });
    }
    if (from != null) return t('rr-cp-years-since', { defaultValue: 'since {{from}}', from: f });
    return t('rr-cp-years-until', { defaultValue: 'until {{to}}', to: e });
  };
}

/** What one understood part is called, as the reader's words or the index's own name. */
function useValue() {
  const { t } = useTranslation(NS);
  const typeName = useFindTypeNames();
  const sortNames = useSortNames();
  const fields = useFieldNames();
  const yearsWords = useYearsWords();
  return (it: ReadItem): string => {
    if (it.kind === 'years' && it.years) return yearsWords(it.years.from, it.years.to);
    if (it.kind === 'type') return typeName(it.value);
    if (it.kind === 'oa') return t('pp-sr-free-only', { defaultValue: 'Free to read only' });
    if (it.kind === 'sort') return it.value in sortNames ? sortNames[it.value as WorkSort] : it.value;
    if (it.kind === 'field' && /^\d+$/.test(it.value)) return fields.field(Number(it.value));
    return it.value;
  };
}

/** The parts the reading applied, and the ones it offers, as the checks the reader can untick or tick. */
function shownAsChecks(view: ReadView): ReadItem[] {
  return view.items.filter((it) => (it.status === 'applied' && it.remove) || ((it.status === 'recognised' || it.status === 'suggested') && it.apply));
}

/** "Papers by Geoffrey Hinton at the University of Toronto since 2020", or null when nothing but words was read. */
export function useReadLine(): (view: ReadView) => string | null {
  const { t } = useTranslation(NS);
  const typeName = useFindTypeNames();
  const value = useValue();
  return (view) => {
    const applied = view.items.filter((it) => it.status === 'applied');
    if (!applied.some((it) => it.kind !== 'topic')) return null;
    const type = applied.find((it) => it.kind === 'type');
    const subject = type ? typeName(type.value) : t('pp-sr-read-papers', { defaultValue: 'Papers' });
    const words: string[] = [];
    for (const it of applied) {
      const v = value(it);
      if (it.kind === 'topic') words.push(t('pp-sr-read-on', { defaultValue: 'on {{name}}', name: v }));
      else if (it.kind === 'person') {
        words.push(
          it.role === 'coauthor'
            ? t('pp-sr-read-with', { defaultValue: 'with {{name}}', name: v })
            : t('pp-sr-read-by', { defaultValue: 'by {{name}}', name: v }),
        );
      } else if (it.kind === 'institution') words.push(t('pp-sr-read-at', { defaultValue: 'at {{name}}', name: v }));
      else if (it.kind === 'venue' || it.kind === 'field') words.push(t('pp-sr-read-in', { defaultValue: 'in {{name}}', name: v }));
      else if (it.kind === 'years') words.push(v);
    }
    const tail: string[] = [];
    if (applied.some((it) => it.kind === 'oa')) tail.push(t('pp-sr-read-free', { defaultValue: 'free to read' }));
    const sort = applied.find((it) => it.kind === 'sort');
    if (sort?.value === 'cited') tail.push(t('pp-sr-read-cited', { defaultValue: 'most cited first' }));
    if (sort?.value === 'newest') tail.push(t('pp-sr-read-newest', { defaultValue: 'newest first' }));
    return [[subject, ...words].join(' '), ...tail].join(', ');
  };
}

/** The understood parts as ticked checks. Unticking one removes it; an offered one is ticked to apply it. */
export function ReadChecks({ view }: { view: ReadView }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate();
  const value = useValue();
  const items = shownAsChecks(view);
  if (!items.length) return null;
  const go = (search: ResearchSearch) => void navigate({ to: SEARCH, search });
  return (
    <span className="pp-sr-checks" role="group" aria-label={t('rr-find-read', { defaultValue: 'Read as' })}>
      {items.map((it) => {
        const on = it.status === 'applied';
        const next = on ? it.remove : it.apply;
        return (
          <Check
            key={it.key}
            checked={on}
            onChange={() => next && go(next)}
            label={
              <bdi dir="auto" className="pp-sr-part">
                {value(it)}
              </bdi>
            }
          />
        );
      })}
    </span>
  );
}

/** One note for a name the index could not settle on, an id it does not know, or a name it was slow to confirm. */
function Note({ it }: { it: ReadItem }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const text = it.text ?? it.value;

  if (it.reason === 'unknown-id') {
    const body =
      it.kind === 'institution'
        ? t('pp-sr-id-unknown-institution', { defaultValue: 'No institution has the id {{id}}. It was left out.', id: text })
        : it.kind === 'person'
          ? t('pp-sr-id-unknown-researcher', { defaultValue: 'No researcher has the id {{id}}. It was left out.', id: text })
          : t('pp-sr-id-unknown-journal', { defaultValue: 'No journal has the id {{id}}. It was left out.', id: text });
    return (
      <Notice tone="stamp" stamp={t('pp-sr-not-found', { defaultValue: 'Not found' })}>
        <p>{body}</p>
        {it.remove ? (
          <div>
            <Act to={SEARCH} search={it.remove}>
              {t('pp-sr-remove-it', { defaultValue: 'Remove it' })}
            </Act>
          </div>
        ) : null}
      </Notice>
    );
  }

  if (it.status === 'keyword') {
    return (
      <Notice>
        <p>
          {t('pp-sr-slow', { defaultValue: 'The index was slow to name {{text}}. It was searched as words.', text })}
        </p>
      </Notice>
    );
  }

  let body: string;
  if (it.reason === 'not-at-institution') {
    body = t('rr-find-s-elsewhere', { defaultValue: 'Nobody by this name at the institution. Searched as words.' });
  } else if (it.reason === 'several' || it.status === 'ambiguous') {
    body =
      it.kind === 'person'
        ? t('rr-find-s-several-people', { defaultValue: 'Several researchers have this name. None is applied.' })
        : t('rr-find-s-several', { defaultValue: 'Several match this name. None is applied.' });
  } else if (it.kind === 'institution') {
    body = t('pp-sr-none-institution', { defaultValue: 'No institution named {{text}} was found. It was searched as words.', text });
  } else if (it.kind === 'person') {
    body = t('pp-sr-none-researcher', { defaultValue: 'No researcher named {{text}} was found. It was searched as words.', text });
  } else {
    body = t('pp-sr-none-journal', { defaultValue: 'No journal named {{text}} was found. It was searched as words.', text });
  }
  const label = t('rr-find-choices', { defaultValue: 'In the index' });
  return (
    <Notice>
      <p>{body}</p>
      {it.choices.length ? (
        <Choice
          label={label}
          layout="column"
          value=""
          options={it.choices.map((c) => ({
            value: c.id,
            link: { to: SEARCH, search: c.search },
            label: (
              <>
                <bdi dir="auto">{c.name}</bdi>
                {c.hint ? (
                  <>
                    {' · '}
                    <bdi dir="auto" className="pp-sr-hint">
                      {c.hint}
                    </bdi>
                  </>
                ) : null}
              </>
            ),
            count: [
              t('rr-works-n', { defaultValue: '{{n}} papers', n: fig(c.works) }),
              c.citations != null ? t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(c.citations) }) : null,
            ]
              .filter(Boolean)
              .join(' · '),
          }))}
        />
      ) : null}
    </Notice>
  );
}

/** What the reading could not do, in a note each; and the way back to the words as typed, or to the reading. */
export function FindNotes({ view }: { view: ReadView }) {
  const { t } = useTranslation(NS);
  const notes = view.items.filter(
    (it) =>
      it.reason === 'unknown-id' ||
      it.status === 'ambiguous' ||
      it.status === 'unmatched' ||
      (it.status === 'keyword' && (it.kind === 'person' || it.kind === 'institution' || it.kind === 'venue')),
  );
  if (!notes.length && !view.reread && !view.exact) return null;
  return (
    <div className="pp-sr-notes">
      {notes.map((it) => (
        <Note key={it.key} it={it} />
      ))}
      {view.reread ? (
        <p className="pp-sr-exact">
          {t('rr-find-exact-on', { defaultValue: 'The words exactly as typed.' })}{' '}
          <Act to={SEARCH} search={view.reread}>
            {t('rr-find-reread', { defaultValue: 'Read the question' })}
          </Act>
        </p>
      ) : null}
      {view.exact && notes.length ? (
        <p className="pp-sr-exact">
          <Act to={SEARCH} search={view.exact}>
            {t('rr-find-exact', { defaultValue: 'Search these exact words' })}
          </Act>
        </p>
      ) : null}
    </div>
  );
}
