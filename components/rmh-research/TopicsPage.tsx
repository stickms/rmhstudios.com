/**
 * Papers on a topic (PR3, F8), for members, in any field, on paper. Words go to OpenAlex's free keyword and topic
 * autocompletes; the ones named with every word are offered as the member's ("exact"), the rest only as near, and a
 * match that came by another name says so ("also called"). Up to three picks list the papers OpenAlex tags with all of
 * them (one list call, kept a day), most cited or newest, each row saying whether it is in the member's library and
 * how many of their saved papers it cites.
 *
 * The picks live in the address, so a list can be shared and the paper page can link to one; the boxes ticked before
 * "List the papers" are only this page's state, so ticking costs nothing. A list's picks can be watched weekly
 * (`Watches.tsx`), and the page before any words lists what the member watches. Signed out, the sheet offers sign-in.
 */
import { useQuery } from '@tanstack/react-query';
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { COSCI_MEMBER_CREDITS_PER_DAY } from '@/lib/rmh-research/cosci.contract';
import type { TopicSearch } from '@/lib/rmh-research/params';
import type { TopicList, TopicMatch, TopicResponse } from '@/lib/rmh-research/topics.contract';
import { topicQueryOptions } from '@/lib/rmh-research/topics.queries';
import { Act, Check, Choice, Field, Notice } from './paper/controls';
import { Empty, Failed, Loading, Pager, PaperRow, Rows } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { useFig } from './fig';
import { paperTarget, readTarget, useWorkLine } from './labels';
import { KeepButton, useSignInHref } from './SaveControl';
import { nextUtcMidnight, useLocalTime } from './shared';
import { PickNames, useKindName } from './topic-names';
import { WatchControl, WatchList } from './Watches';

const NS = 'c-rmh-research';
const route = getRouteApi('/rmh-research/topics');
const EXAMPLES = ['medieval trade', 'constitutional review', 'quantum error correction'] as const;
const MAX_PICKS = 3;

function Find({ s }: { s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate({ from: '/rmh-research/topics' });
  const [draft, setDraft] = useState(s.q ?? '');
  useEffect(() => setDraft(s.q ?? ''), [s.q]);
  return (
    <form
      className="pp-tp-find"
      role="search"
      onSubmit={(e) => {
        e.preventDefault();
        const q = draft.trim();
        if (q.length >= 2) void navigate({ search: (prev: TopicSearch) => ({ ...prev, q, page: undefined }) });
      }}
    >
      <Field
        label={t('rr-tp-find-label', { defaultValue: 'Words for a topic' })}
        type="search"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        placeholder={t('rr-tp-find-hint', { defaultValue: 'judicial review, medieval trade, protein folding' })}
        minLength={2}
        maxLength={120}
      />
      <button type="submit" className="pp-act">
        {t('rr-tp-find-go', { defaultValue: 'Find topics' })}
      </button>
    </form>
  );
}

function Examples() {
  const { t } = useTranslation(NS);
  return (
    <div className="pp-tp-examples">
      <span className="pp-data">{t('rr-tp-examples', { defaultValue: 'For example' })}</span>
      {EXAMPLES.map((q) => (
        <Act key={q} to="/rmh-research/topics" search={{ q }}>
          {q}
        </Act>
      ))}
    </div>
  );
}

function MatchRow({ m, checked, disabled, onToggle }: { m: TopicMatch; checked: boolean; disabled: boolean; onToggle: () => void }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const kind = useKindName();
  return (
    <li className="pp-tp-match">
      <Check
        checked={checked}
        disabled={disabled && !checked}
        onChange={onToggle}
        label={
          <>
            <span className="pp-data">{kind(m.kind)}</span> <bdi dir="auto">{m.name}</bdi>
          </>
        }
        count={t('rr-tp-works', { defaultValue: '{{n}} papers', n: fig(m.works) })}
      />
      {m.alias ? <p className="pp-note pp-tp-alias">{t('rr-tp-also', { defaultValue: 'also called {{alias}}', alias: m.alias })}</p> : null}
    </li>
  );
}

function Matches({ data, s }: { data: TopicResponse; s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate({ from: '/rmh-research/topics' });
  const current = (s.pick ?? '').split(',').filter(Boolean);
  const [chosen, setChosen] = useState<string[]>(current);
  useEffect(() => setChosen((s.pick ?? '').split(',').filter(Boolean)), [s.pick]);
  const m = data.matches!;
  const toggle = (id: string) => setChosen((c) => (c.includes(id) ? c.filter((x) => x !== id) : c.length < MAX_PICKS ? [...c, id] : c));
  const full = chosen.length >= MAX_PICKS;
  const same = chosen.length === current.length && chosen.every((c) => current.includes(c));
  const rows = (list: TopicMatch[]) => (
    <ul className="pp-tp-matches">
      {list.map((x) => (
        <MatchRow key={`${x.kind}-${x.id}`} m={x} checked={chosen.includes(x.id)} disabled={full} onToggle={() => toggle(x.id)} />
      ))}
    </ul>
  );
  return (
    <form
      className="pp-tp-choose"
      onSubmit={(e) => {
        e.preventDefault();
        if (chosen.length) void navigate({ search: (prev: TopicSearch) => ({ ...prev, pick: chosen.join(','), page: undefined }) });
      }}
    >
      {m.exact.length ? (
        <fieldset className="pp-tp-set">
          <legend className="pp-tp-legend">{t('rr-tp-exact-h', { defaultValue: 'Named with your words' })}</legend>
          {rows(m.exact)}
        </fieldset>
      ) : (
        <p className="pp-note" dir="auto">
          {t('rr-tp-no-exact', { defaultValue: 'OpenAlex has no keyword or topic named with all of these words.' })}{' '}
          <Act to="/rmh-research/search" search={{ q: data.query ?? '' }}>
            {t('rr-tp-search-instead', { defaultValue: 'Search the open indexes instead' })}
          </Act>
        </p>
      )}
      {m.nearest.length ? (
        <fieldset className="pp-tp-set">
          <legend className="pp-tp-legend">{t('pp-tp-near-h', { defaultValue: 'Near matches' })}</legend>
          {rows(m.nearest)}
        </fieldset>
      ) : null}
      {m.exact.length || m.nearest.length ? (
        <div className="pp-tp-acts">
          <button type="submit" className="pp-act" data-primary="" disabled={!chosen.length || same} aria-disabled={!chosen.length || same}>
            {t('pp-tp-list', { defaultValue: 'List the papers' })}
          </button>
          <p className="pp-note" dir="auto">
            {t('pp-tp-pick-note', { defaultValue: 'Up to three. A paper must carry each one.' })}
          </p>
        </div>
      ) : null}
    </form>
  );
}

function useReason() {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const local = useLocalTime();
  return (status: TopicList['status'], untilIso: string | null): string | null => {
    const until = local(untilIso ?? nextUtcMidnight());
    return status === 'shut'
      ? t('rr-nb-shut', { defaultValue: "The site's OpenAlex allowance for today is low, so lists wait until {{time}}.", time: until })
      : status === 'lane-spent'
        ? t('rr-nb-lane-spent', { defaultValue: "Today's share of OpenAlex lists for these tools is spent. It resets at {{time}}.", time: until })
        : status === 'member-spent'
          ? t('rr-nb-member-spent', { defaultValue: "You have used today's {{n}} OpenAlex lists. They reset at {{time}}.", n: fig(COSCI_MEMBER_CREDITS_PER_DAY), time: until })
          : null;
  };
}

function ListPart({ data, s }: { data: TopicResponse; s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const line = useWorkLine();
  const reason = useReason();
  const list = data.list!;
  const order = s.order ?? 'cited';
  const page = s.page ?? 1;
  const pages = list.total ? Math.min(4, Math.ceil(list.total / 25)) : 0;
  const at = (p: number): { to: string; search: Record<string, unknown> } => ({
    to: '/rmh-research/topics',
    search: { ...s, page: p === 1 ? undefined : p },
  });
  return (
    <Part label={t('pp-tp-papers', { defaultValue: 'Papers' })} id="papers" wide>
      <h3 className="pp-tp-picks">
        <PickNames picks={data.picks} />
      </h3>
      <WatchControl picks={data.picks} />
      {list.status !== 'ok' ? (
        <Notice stamp={t('pp-tp-resting', { defaultValue: 'Resting' })}>
          <p role="status" dir="auto">
            {reason(list.status, list.until)}{' '}
            <Act to="/rmh-research/search" search={{ q: data.picks.map((p) => p.name).join(' ') }}>
              {t('rr-tp-search-instead', { defaultValue: 'Search the open indexes instead' })}
            </Act>
          </p>
        </Notice>
      ) : list.rows.length === 0 ? (
        <Empty>{t('pp-tp-none', { defaultValue: 'No papers carry every pick.' })}</Empty>
      ) : (
        <>
          <p className="pp-tp-count" dir="auto">
            {t('rr-tp-count', { defaultValue: '{{n}} papers carry every pick.', n: fig(list.total ?? 0) })}{' '}
            {list.narrow ? (
              <Act
                to="/rmh-research/topics"
                search={{ ...s, pick: data.picks.filter((p) => p.id !== list.narrow!.drop.id).map((p) => p.id).join(','), page: undefined }}
              >
                {t('rr-tp-drop', { defaultValue: 'List without {{name}}', name: list.narrow.drop.name })}
              </Act>
            ) : null}
          </p>
          <Choice
            label={t('rr-tp-order', { defaultValue: 'Order' })}
            value={order}
            options={[
              { value: 'cited', label: t('rr-tp-order-cited', { defaultValue: 'Most cited' }), link: { to: '/rmh-research/topics', search: { ...s, order: undefined, page: undefined }, replace: true } },
              { value: 'newest', label: t('rr-tp-order-newest', { defaultValue: 'Newest' }), link: { to: '/rmh-research/topics', search: { ...s, order: 'newest', page: undefined }, replace: true } },
            ]}
          />
          <Rows ordered numbered label={t('rr-tp-rows', { defaultValue: 'The papers' })}>
            {list.rows.map((r, i) => (
              <PaperRow
                key={r.work.id || `${r.work.title}-${i}`}
                n={fig((page - 1) * 25 + i + 1)}
                title={r.work.title || t('rr-untitled', { defaultValue: 'Untitled' })}
                link={paperTarget(r.work.id, r.work.locations.landingUrl)}
                authors={r.work.authors.map((a) => a.name)}
                moreAuthors={r.work.moreAuthors}
                line={[
                  line(r.work),
                  r.saved ? t('rr-tp-in-library', { defaultValue: 'In your library' }) : null,
                  r.citesSaved ? t('rr-tp-cites-saved', { defaultValue: 'Cites {{n}} of your saved papers', n: fig(r.citesSaved) }) : null,
                ]
                  .filter(Boolean)
                  .join(' · ')}
                read={readTarget(r.work)}
                keep={r.work.id ? <KeepButton workId={r.work.id} /> : null}
              />
            ))}
          </Rows>
          {pages > 1 ? <Pager page={page} pages={pages} previous={page > 1 ? at(page - 1) : null} next={page < pages ? at(page + 1) : null} /> : null}
        </>
      )}
    </Part>
  );
}

function Member({ s }: { s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const asked = !!(s.q || s.pick);
  const q = useQuery(topicQueryOptions(s, asked));
  const ready = !!q.data && !q.isFetching;
  return (
    <>
      <Part label={t('pp-tp-words', { defaultValue: 'Words' })} id="words">
        <Find s={s} />
        {!asked ? <Examples /> : null}
      </Part>
      {!asked ? (
        <Part label={t('pp-tp-watches', { defaultValue: 'Your watches' })} id="watches" wide>
          <WatchList />
        </Part>
      ) : null}
      {asked && q.isError ? (
        <Part label={t('pp-tp-topics', { defaultValue: 'Topics' })}>
          <Failed onRetry={() => void q.refetch()}>{t('pp-tp-failed', { defaultValue: 'OpenAlex did not answer, so the topics are missing.' })}</Failed>
        </Part>
      ) : null}
      {asked && !q.isError && !ready ? (
        <Part label={t('pp-tp-topics', { defaultValue: 'Topics' })}>
          <Loading lines={3} />
        </Part>
      ) : null}
      {ready && q.data ? (
        <>
          {q.data.missing.length ? (
            <Part label={t('pp-tp-missing-label', { defaultValue: 'Not found' })}>
              <p className="pp-note" role="status" dir="auto">
                {t('rr-tp-missing', { defaultValue: 'OpenAlex holds no keyword or topic {{ids}}.', ids: q.data.missing.join(', ') })}
              </p>
            </Part>
          ) : null}
          {q.data.matches ? (
            <Part label={t('pp-tp-topics', { defaultValue: 'Topics' })} id="topics">
              <Matches data={q.data} s={s} />
            </Part>
          ) : null}
          {q.data.list ? <ListPart data={q.data} s={s} /> : null}
        </>
      ) : null}
    </>
  );
}

function SignedOut() {
  const { t } = useTranslation(NS);
  const signIn = useSignInHref();
  return (
    <Part label={t('pp-tp-members', { defaultValue: 'Members' })}>
      <Notice>
        <p dir="auto">{t('pp-tp-signed-out', { defaultValue: 'Sign in to list the papers OpenAlex files under a topic.' })}</p>
        <Act primary href={signIn}>
          {t('rr-sign-in', { defaultValue: 'Sign in' })}
        </Act>
      </Notice>
    </Part>
  );
}

export default function TopicsPage() {
  const { t } = useTranslation(NS);
  const s = route.useSearch();
  const { data: session, isPending } = useSession();
  return (
    <SheetBody>
      <SheetRecord kind={t('pp-tp-kind', { defaultValue: 'Topics' })} title={t('rr-tp-h', { defaultValue: 'Papers on a topic' })} />
      {session ? (
        <Member s={s} />
      ) : isPending ? (
        <Part label={t('pp-tp-members', { defaultValue: 'Members' })}>
          <Loading lines={2} />
        </Part>
      ) : (
        <SignedOut />
      )}
    </SheetBody>
  );
}
