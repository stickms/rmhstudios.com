/**
 * How the question was read: one line of labelled values over the results, from `readView`. A filter the reading
 * applied can be removed, a name the index knows but nothing cued can be applied, and a name it could not settle on
 * lists what the index has. Every action is a link to the address it makes, so it works before the page hydrates and
 * Back undoes it. The state of each item is said in words, never by ink alone.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import type { TypeFilter } from '@/lib/rmh-research/scholar/sources';
import type { WorkSort } from '@/lib/rmh-research/scholar/types';
import { useYearsWords } from './ComposerTree';
import type { ReadItem, ReadView } from './find-view';
import { useFieldNames } from './labels';
import { formatFigure } from './notation';

const NS = 'c-rmh-research';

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

function useKindLabel(): (it: ReadItem) => string {
  const { t } = useTranslation(NS);
  return (it) => {
    switch (it.kind) {
      case 'institution':
        return t('rr-find-k-institution', { defaultValue: 'Institution' });
      case 'person':
        if (it.role === 'coauthor') return t('rr-find-k-coauthor', { defaultValue: 'Co-author' });
        return it.role === 'head' ? t('rr-find-k-head', { defaultValue: 'Lab head' }) : t('rr-find-k-person', { defaultValue: 'Researcher' });
      case 'venue':
        return t('rr-find-k-venue', { defaultValue: 'Journal' });
      case 'field':
        return t('rr-sr-field', { defaultValue: 'Field' });
      case 'years':
        return t('rr-find-k-years', { defaultValue: 'Years' });
      case 'type':
        return t('rr-sr-type', { defaultValue: 'Type' });
      case 'oa':
        return t('rr-find-k-oa', { defaultValue: 'Access' });
      case 'sort':
        return t('rr-sr-sort', { defaultValue: 'Order' });
      default:
        return t('rr-sr-intro-words', { defaultValue: 'Words' });
    }
  };
}

/** Why a name was not applied, in a sentence. */
function useReason(): (it: ReadItem) => string | null {
  const { t } = useTranslation(NS);
  return (it) => {
    if (it.status === 'keyword') return t('rr-find-s-keyword', { defaultValue: 'searched as a word' });
    if (it.status === 'recognised' || it.status === 'suggested') return t('rr-find-s-offered', { defaultValue: 'not applied' });
    if (it.status !== 'ambiguous' && it.status !== 'unmatched') return null;
    if (it.reason === 'not-at-institution') return t('rr-find-s-elsewhere', { defaultValue: 'Nobody by this name at the institution. Searched as words.' });
    if (it.reason === 'several' || it.status === 'ambiguous') {
      return it.kind === 'person'
        ? t('rr-find-s-several-people', { defaultValue: 'Several researchers have this name. None is applied.' })
        : t('rr-find-s-several', { defaultValue: 'Several match this name. None is applied.' });
    }
    if (it.kind === 'person') return t('rr-find-s-no-person', { defaultValue: 'The index has no researcher by this name. Searched as words.' });
    if (it.kind === 'institution') return t('rr-find-s-no-institution', { defaultValue: 'The index has no institution by this name. Searched as words.' });
    return t('rr-find-s-no-venue', { defaultValue: 'The index has no journal by this name. Searched as words.' });
  };
}

export function FindRead({ view }: { view: ReadView }) {
  const { t, i18n } = useTranslation(NS);
  const label = useKindLabel();
  const reason = useReason();
  const typeName = useFindTypeNames();
  const sortNames = useSortNames();
  const fields = useFieldNames();
  const yearsWords = useYearsWords();
  const fig = (n: number) => formatFigure(n, i18n.language);
  if (!view.items.length && !view.reread) return null;

  const value = (it: ReadItem): string => {
    if (it.kind === 'years' && it.years) return yearsWords(it.years.from, it.years.to);
    if (it.kind === 'type') return typeName(it.value);
    if (it.kind === 'oa') return t('rr-oa', { defaultValue: 'Open access' });
    if (it.kind === 'sort') return it.value in sortNames ? sortNames[it.value as WorkSort] : it.value;
    if (it.kind === 'field' && /^\d+$/.test(it.value)) return fields.field(Number(it.value));
    return it.value;
  };
  // Exact: a link that removes a filter is a part of this address, and must not be marked as the current page.
  const to = (search: ResearchSearch) => ({ to: '/rmh-research/search' as const, search, activeOptions: { exact: true } });

  return (
    <section className="sr-read" aria-labelledby="sr-read-h">
      <h3 className="sr-legend" id="sr-read-h">
        {t('rr-find-read', { defaultValue: 'Read as' })}
      </h3>
      {view.reread ? (
        <p className="sr-read-off">
          <span>{t('rr-find-exact-on', { defaultValue: 'The words exactly as typed.' })}</span>
          <Link {...to(view.reread)} className="rr-xword">
            {t('rr-find-reread', { defaultValue: 'Read the question' })}
          </Link>
        </p>
      ) : null}
      {view.items.length ? (
        <ul className="sr-read-items">
          {view.items.map((it) => {
            const shown = value(it);
            const why = reason(it);
            const wide = it.choices.length > 0 || it.status === 'unmatched' || it.status === 'ambiguous';
            return (
              <li key={it.key} className="sr-read-item" data-status={it.status} data-wide={wide ? '' : undefined}>
                <span className="sr-read-line">
                  <span className="sr-read-k">{label(it)}</span>
                  <bdi dir="auto" className="sr-read-v rr-src">
                    {shown}
                  </bdi>
                  {why ? <span className="sr-read-s">{why}</span> : null}
                  {it.apply ? (
                    <Link {...to(it.apply)} className="rr-xword" aria-label={t('rr-find-apply-x', { defaultValue: 'Apply {{name}}', name: shown })}>
                      {t('rr-sr-apply', { defaultValue: 'Apply' })}
                    </Link>
                  ) : null}
                  {it.remove ? (
                    <Link {...to(it.remove)} className="rr-xword" aria-label={t('rr-find-remove-x', { defaultValue: 'Remove {{name}}', name: shown })}>
                      {t('rr-find-remove', { defaultValue: 'Remove' })}
                    </Link>
                  ) : null}
                </span>
                {it.choices.length ? (
                  <ul className="sr-read-choices" aria-label={t('rr-find-choices', { defaultValue: 'In the index' })}>
                    {it.choices.map((c) => (
                      <li key={c.id}>
                        <Link {...to(c.search)} className="sr-read-choice">
                          <bdi dir="auto" className="sr-read-cn rr-src">
                            {c.name}
                          </bdi>
                          <span className="sr-read-ch">
                            {c.hint ? (
                              <bdi dir="auto" className="rr-src">
                                {c.hint}
                              </bdi>
                            ) : null}
                            <span className="rr-num">{t('rr-works-n', { defaultValue: '{{n}} papers', n: fig(c.works) })}</span>
                            {c.citations != null ? (
                              <span className="rr-num">{t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(c.citations) })}</span>
                            ) : null}
                          </span>
                        </Link>
                      </li>
                    ))}
                  </ul>
                ) : null}
              </li>
            );
          })}
        </ul>
      ) : null}
      {view.exact ? (
        <p className="sr-read-exact">
          <Link {...to(view.exact)} className="rr-xword">
            {t('rr-find-exact', { defaultValue: 'Search these exact words' })}
          </Link>
        </p>
      ) : null}
    </section>
  );
}
