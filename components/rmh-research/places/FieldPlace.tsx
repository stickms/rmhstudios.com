/**
 * /rmh-research/fields/$fieldId: one field, as a place on the silo wall. The wall hangs what the field has cited most
 * (papers, each a leaf), its busiest topics (each the results of a search inside the field) and the way to its
 * researchers. `fieldPlace` (field-place.ts) makes the `Place` from the field feed and `PlaceSheet` draws it as
 * the document and publishes it to the room.
 *
 * What only the document has (the room never shows it): the note that the feed is the short list while the full one
 * is out of reach, and the acts that search inside the field and open its researchers.
 */
import { getRouteApi } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { fieldFeedQueryOptions, pulseQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { fieldBySlug } from '@/lib/rmh-research/scholar/fields';
import { Act } from '../paper/controls';
import { figureLocale } from '../paper/figures';
import PlaceSheet from '../paper/PlaceSheet';
import { Part } from '../paper/Sheet';
import { useFig } from '../fig';
import { useFieldNames } from '../labels';
import { fieldPlace, type FieldFeedState } from './field-place';
import { paperEntry } from '../silo/silo-data';
import { useSiloContent } from '../silo/silo-content';
import { nextUtcMidnight, useLocalTime } from '../shared';

const route = getRouteApi('/rmh-research/fields/$fieldId');

export default function FieldPlace() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const { fieldId } = route.useParams();
  const names = useFieldNames();
  const fig = useFig();
  const local = useLocalTime();
  const { words } = useSiloContent({ quiet: true });
  const field = fieldBySlug(fieldId);
  const feed = useQuery(fieldFeedQueryOptions(fieldId));
  // The count is the pulse's, the one Fields hangs, so the same field shows the same figure in both places.
  const pulse = useQuery(pulseQueryOptions());
  if (!field) return null;
  const name = names.field(field.id);
  const domain = names.domain(field.domain);
  // A date or a name in the reader's script, set inside a line written in another, keeps its own order (the Unicode isolates).
  const isolate = (v: string) => `\u2068${v}\u2069`;
  const articles = pulse.data?.fields.find((f) => f.id === field.id)?.count;
  const since = pulse.data
    ? new Intl.DateTimeFormat(figureLocale(i18n.language), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(pulse.data.since))
    : '';
  const typed = articles
    ? t('pp-pl-field-typed', {
        defaultValue_one: '{{domain}} · {{n}} article since {{since}}',
        defaultValue: '{{domain}} · {{n}} articles since {{since}}',
        count: articles,
        domain: isolate(domain),
        n: fig(articles),
        since: isolate(since),
      })
    : domain;
  const state: FieldFeedState = feed.data
    ? {
        status: 'ready',
        papers: feed.data.results.flatMap((w) => paperEntry('fields', w, words) ?? []),
        topics: feed.data.topTopics,
      }
    : feed.isError
      ? { status: 'failed' }
      : { status: 'loading' };
  const place = fieldPlace({ id: field.id, slug: field.slug }, state, {
    title: name,
    line: typed,
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
    topic: t('rr-tp-topic', { defaultValue: 'Topic' }),
    researcher: t('pp-rs-kind', { defaultValue: 'Researcher' }),
    researchers: t('pp-field-people-act', { defaultValue: 'Researchers in {{field}}', field: name }),
    works: (n) => t('pp-works-count', { defaultValue: '{{n}} works', n: fig(n) }),
    failed: t('pp-field-failed', { defaultValue: 'OpenAlex did not answer, so the field’s papers are missing.' }),
    none: t('pp-field-none', { defaultValue: 'No papers in this field have been counted yet.' }),
  });

  return (
    <PlaceSheet
      place={place}
      kind={t('pp-field-kind', { defaultValue: 'Field' })}
      listLabel={t('pp-field-top', { defaultValue: 'Most cited' })}
      retry={() => void feed.refetch()}
      extra={
        <>
          {feed.data?.mode === 'top' ? (
            <p className="pp-note" suppressHydrationWarning>
              {t('rr-rs-works-top', {
                defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                time: local(feed.data.until ?? nextUtcMidnight()),
              })}
            </p>
          ) : null}
          <Part label={name}>
            <Act primary to="/rmh-research/search" search={{ field: field.id }}>
              {t('pp-field-search', { defaultValue: 'Search in {{field}}', field: name })}
            </Act>
          </Part>
        </>
      }
    />
  );
}
