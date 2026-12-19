/**
 * The papers on a topic, as a place on the silo wall: /rmh-research/topics with a pick in the address. A member's
 * list, so signed out the place is one sheet that leads to sign-in. `topicPlace` (topic-place.ts) makes the `Place`
 * from the answer and `PlaceSheet` draws it as the document and publishes it to the room. The query is the same one
 * the form uses and it is only asked for a member (nothing is asked on a hover or a preload).
 *
 * What only the document has (the room never shows it): the weekly watch on these picks, the sentence that offers the
 * list without a pick that leaves too few papers, and the picks OpenAlex does not hold.
 */
import { useEffect } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { COSCI_MEMBER_CREDITS_PER_DAY } from '@/lib/rmh-research/cosci.contract';
import type { TopicSearch } from '@/lib/rmh-research/params';
import { topicQueryOptions } from '@/lib/rmh-research/topics.queries';
import { useFig } from '../fig';
import { Act, Notice } from '../paper/controls';
import PlaceSheet from '../paper/PlaceSheet';
import { Part } from '../paper/Sheet';
import { useSignInHref } from '../SaveControl';
import { nextUtcMidnight, useLocalTime } from '../shared';
import { WatchControl } from '../Watches';
import { topicPlace, type TopicPlaceInput } from './topic-place';

export default function TopicPlace({ s }: { s: TopicSearch & { pick: string } }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const local = useLocalTime();
  const signIn = useSignInHref();
  const { data: session, isPending } = useSession();
  const navigate = useNavigate();
  const q = useQuery(topicQueryOptions(s, !!session));
  // Signed out, the papers are the ordinary search for the topic's name (the same results the field's topic sheets
  // open); only the name is asked of the picks, and the sign-in sheet stays for a pick OpenAlex does not name.
  const names = useQuery(topicQueryOptions({ pick: s.pick }, !isPending && !session, true));
  const named = names.data?.picks.map((p) => p.name).join(' ') ?? '';
  useEffect(() => {
    if (!isPending && !session && named) void navigate({ to: '/rmh-research/search', search: { q: named, sort: 'cited' }, replace: true });
  }, [isPending, session, named, navigate]);
  const data = q.data;
  const input: TopicPlaceInput = isPending
    ? { state: 'loading' }
    : !session
      ? names.isError || (names.data && !named)
        ? { state: 'signed-out', signInHref: signIn }
        : { state: 'loading' }
      : q.isError
        ? { state: 'failed' }
        : data
          ? { state: 'ready', data }
          : { state: 'loading' };
  const place = topicPlace({ pick: s.pick, order: s.order, page: s.page }, input, {
    topics: t('rr-wk-topics', { defaultValue: 'Topics' }),
    lobby: t('lk-crumb-home', { defaultValue: 'RMH Research' }),
    fields: t('rr-nav-fields', { defaultValue: 'Fields' }),
    page: t('rr-tp-topic', { defaultValue: 'Topic' }),
    paper: t('rr-kind-paper', { defaultValue: 'Paper' }),
    order: t('pp-sr-sort', { defaultValue: 'Sort' }),
    orderCited: t('rr-tp-order-cited', { defaultValue: 'Most cited' }),
    orderNewest: t('rr-tp-order-newest', { defaultValue: 'Newest' }),
    untitled: t('rr-untitled', { defaultValue: 'Untitled' }),
    etAl: t('rr-et-al', { defaultValue: 'et al.' }),
    count: (n) => t('rr-tp-count', { defaultValue: '{{n}} papers carry every pick.', n: fig(n) }),
    range: (from, to) => t('pp-pl-topic-range', { defaultValue: 'Papers {{from}} to {{to}}', from: fig(from), to: fig(to) }),
    facts: (r) =>
      [
        r.work.retracted ? t('rr-row-retracted', { defaultValue: 'Retracted' }) : null,
        t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(r.work.citedBy) }),
        r.work.locations.isOpenAccess ? t('pp-open-access-line', { defaultValue: 'open access' }) : null,
        r.saved ? t('rr-tp-in-library', { defaultValue: 'In your library' }) : null,
        r.citesSaved ? t('rr-tp-cites-saved', { defaultValue: 'Cites {{n}} of your saved papers', n: fig(r.citesSaved) }) : null,
      ]
        .filter(Boolean)
        .join(' · '),
    resting: (status, untilIso) => {
      const until = local(untilIso ?? nextUtcMidnight());
      return status === 'shut'
        ? t('rr-nb-shut', { defaultValue: "The site's OpenAlex allowance for today is low, so lists wait until {{time}}.", time: until })
        : status === 'lane-spent'
          ? t('rr-nb-lane-spent', { defaultValue: "Today's share of OpenAlex lists for these tools is spent. It resets at {{time}}.", time: until })
          : t('rr-nb-member-spent', { defaultValue: "You have used today's {{n}} OpenAlex lists. They reset at {{time}}.", n: fig(COSCI_MEMBER_CREDITS_PER_DAY), time: until });
    },
    none: t('pp-tp-none', { defaultValue: 'No papers carry every pick.' }),
    failed: t('pp-tp-failed', { defaultValue: 'OpenAlex did not answer, so the topics are missing.' }),
    signIn: t('pp-tp-signed-out', { defaultValue: 'Sign in to list the papers OpenAlex files under a topic.' }),
    missing: (ids) => t('rr-tp-missing', { defaultValue: 'OpenAlex holds no keyword or topic {{ids}}.', ids: ids.join(', ') }),
  });
  const list = data?.list;
  const narrow = list?.narrow;
  return (
    <PlaceSheet
      place={place}
      kind={t('pp-tp-kind', { defaultValue: 'Topics' })}
      listLabel={t('pp-tp-papers', { defaultValue: 'Papers' })}
      retry={() => void q.refetch()}
      extra={
        data ? (
          <>
            <Part label={t('pp-tp-papers', { defaultValue: 'Papers' })}>
              {data.picks.length ? <WatchControl picks={data.picks} /> : null}
              {narrow ? (
                <Notice>
                  <p dir="auto">
                    {t('rr-tp-count', { defaultValue: '{{n}} papers carry every pick.', n: fig(list?.total ?? 0) })}{' '}
                    <Act to="/rmh-research/topics" search={{ pick: data.picks.filter((p) => p.id !== narrow.drop.id).map((p) => p.id).join(',') || s.pick }}>
                      {t('rr-tp-drop', { defaultValue: 'List without {{name}}', name: narrow.drop.name })}
                    </Act>
                  </p>
                </Notice>
              ) : null}
            </Part>
          </>
        ) : null
      }
    />
  );
}
