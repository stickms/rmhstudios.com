/**
 * /rmh-research/fields/$fieldId: one field, on paper. The placard names the field, its domain and how many works the
 * field feed counts since the window opened; its acts search inside the field, open its topics and its researchers.
 * Parts: what the field has cited most in that window, its busiest topics (each a search inside the field), and the
 * researchers measured in it. The same page for every field.
 */
import { getRouteApi } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { fieldFeedQueryOptions, registerQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { fieldBySlug } from '@/lib/rmh-research/scholar/fields';
import { Act } from './paper/controls';
import { figureLocale } from './paper/figures';
import { Empty, Failed, Loading, PaperRow, PersonRow, Row, Rows } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { useFig } from './fig';
import { paperTarget, readTarget, useFieldNames, useWorkLine } from './labels';
import { KeepButton } from './SaveControl';
import { nextUtcMidnight, useLocalTime } from './shared';

const route = getRouteApi('/rmh-research/fields/$fieldId');

export default function FieldPage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const { fieldId } = route.useParams();
  const names = useFieldNames();
  const fig = useFig();
  const line = useWorkLine();
  const local = useLocalTime();
  const field = fieldBySlug(fieldId);
  const feed = useQuery(fieldFeedQueryOptions(fieldId));
  const people = useQuery({ ...registerQueryOptions(field?.id, 1), enabled: !!field });
  if (!field) return null;
  const name = names.field(field.id);
  const topics = feed.data?.topTopics ?? [];
  const since = feed.data
    ? new Intl.DateTimeFormat(figureLocale(i18n.language), { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(
        new Date(feed.data.since),
      )
    : '';
  const domain = names.domain(field.domain);
  const typed =
    feed.data && feed.data.mode !== 'top'
      ? t('pp-field-typed', { defaultValue: '{{domain}} · {{n}} works since {{since}}', domain, n: fig(feed.data.total), since })
      : domain;
  const first = (
    <Act primary to="/rmh-research/search" search={{ field: field.id }}>
      {t('pp-field-search', { defaultValue: 'Search in {{field}}', field: name })}
    </Act>
  );

  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-field-kind', { defaultValue: 'Field' })}
        title={<bdi dir="auto">{name}</bdi>}
        typed={typed}
        first={first}
        actions={
          <>
            <Act to="/rmh-research/topics" search={{ q: name }}>
              {t('pp-field-topics-act', { defaultValue: 'Topics in {{field}}', field: name })}
            </Act>
            <Act to="/rmh-research/authors" search={{ field: field.id }}>
              {t('pp-field-people-act', { defaultValue: 'Researchers in {{field}}', field: name })}
            </Act>
          </>
        }
      />

      <Part label={t('pp-field-top', { defaultValue: 'Most cited' })} id="most-cited" wide>
        {feed.isPending ? (
          <Loading lines={5} />
        ) : feed.isError ? (
          <Failed onRetry={() => void feed.refetch()}>{t('pp-field-failed', { defaultValue: 'OpenAlex did not answer, so the field’s papers are missing.' })}</Failed>
        ) : feed.data.results.length === 0 ? (
          <Empty>{t('pp-field-none', { defaultValue: 'No papers in this field have been counted yet.' })}</Empty>
        ) : (
          <>
            {feed.data.mode === 'top' ? (
              <p className="pp-note" suppressHydrationWarning>
                {t('rr-rs-works-top', {
                  defaultValue: 'The ten most cited papers. The full list returns after {{time}}.',
                  time: local(feed.data.until ?? nextUtcMidnight()),
                })}
              </p>
            ) : null}
            <Rows ordered numbered>
              {feed.data.results.map((w, i) => (
                <PaperRow
                  key={w.id || `${w.title}-${i}`}
                  n={fig(i + 1)}
                  title={w.title || t('rr-untitled', { defaultValue: 'Untitled' })}
                  link={paperTarget(w.id, w.locations.landingUrl)}
                  authors={w.authors.map((a) => a.name)}
                  moreAuthors={w.moreAuthors}
                  line={line(w)}
                  read={readTarget(w)}
                  keep={w.id ? <KeepButton workId={w.id} /> : null}
                />
              ))}
            </Rows>
          </>
        )}
      </Part>

      {topics.length ? (
        <Part label={t('pp-field-topics', { defaultValue: 'Topics' })} id="topics">
          <Rows>
            {topics.map((tp) => (
              <Row key={tp.name}>
                <div className="pp-fl-topic">
                  <Act to="/rmh-research/search" search={{ q: tp.name, field: field.id, sort: 'cited' }}>
                    <bdi dir="auto">{tp.name}</bdi>
                  </Act>
                  <span className="pp-data pp-fl-n">{fig(tp.count)}</span>
                </div>
              </Row>
            ))}
          </Rows>
        </Part>
      ) : null}

      <Part label={t('pp-field-people', { defaultValue: 'Researchers' })} id="researchers" wide>
        {people.isPending ? (
          <Loading lines={3} />
        ) : people.isError ? (
          <Failed onRetry={() => void people.refetch()}>{t('pp-field-people-failed', { defaultValue: 'The researchers did not load.' })}</Failed>
        ) : people.data.entries.length === 0 ? (
          <Empty>{t('pp-field-people-none', { defaultValue: 'Nobody is measured in this field yet.' })}</Empty>
        ) : (
          <>
            <Rows ordered numbered>
              {people.data.entries.slice(0, 5).map((e, i) => (
                <PersonRow
                  key={e.id}
                  n={fig(i + 1)}
                  name={e.name}
                  link={{ to: '/rmh-research/authors/$authorId', params: { authorId: e.id } }}
                  institution={e.institution}
                  line={[`r ${fig(e.r)}`, e.h != null ? `h ${fig(e.h)}` : null, t('pp-works-count', { defaultValue: '{{n}} works', n: fig(e.works) })]
                    .filter(Boolean)
                    .join(' · ')}
                />
              ))}
            </Rows>
            <p className="pp-fl-more">
              <Act to="/rmh-research/authors" search={{ field: field.id }}>
                {t('pp-field-people-all', { defaultValue: 'All researchers in {{field}}', field: name })}
              </Act>
            </p>
          </>
        )}
      </Part>
    </SheetBody>
  );
}
