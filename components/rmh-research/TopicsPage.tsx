/**
 * Topics (PR3, F8), for members, in any field, on paper. This page is the form: words go to OpenAlex's free keyword
 * and topic autocompletes; the ones named with every word are offered as the member's ("exact"), the rest only as near,
 * and a match that came by another name says so ("also called"). Up to three ticked make the picks, and "List the
 * papers" goes to the place that hangs their papers (`places/TopicPlace.tsx`, a list on the silo wall, most cited or
 * newest, each row saying whether it is in the member's library and how many of their saved papers it cites).
 *
 * The picks live in the address, so a list can be shared and the paper page can link to one; the boxes ticked before
 * "List the papers" are only this page's state, so ticking costs nothing. A list's picks can be watched weekly
 * (`Watches.tsx`), and the form before any words lists what the member watches. Signed out, the sheet offers sign-in.
 */
import { useQuery } from '@tanstack/react-query';
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useEffect, useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import type { TopicSearch } from '@/lib/rmh-research/params';
import type { TopicMatch, TopicResponse } from '@/lib/rmh-research/topics.contract';
import { topicQueryOptions } from '@/lib/rmh-research/topics.queries';
import { Act, Check, Field, Notice } from './paper/controls';
import { Failed, Loading } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { useFig } from './fig';
import TopicPlace from './places/TopicPlace';
import { useSignInHref } from './SaveControl';
import { useKindName } from './topic-names';
import { WatchList } from './Watches';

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

function Matches({ data }: { data: TopicResponse }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate({ from: '/rmh-research/topics' });
  const [chosen, setChosen] = useState<string[]>([]);
  const m = data.matches!;
  const toggle = (id: string) => setChosen((c) => (c.includes(id) ? c.filter((x) => x !== id) : c.length < MAX_PICKS ? [...c, id] : c));
  const full = chosen.length >= MAX_PICKS;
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
        if (chosen.length) void navigate({ search: (prev: TopicSearch) => ({ ...prev, pick: chosen.join(','), page: undefined, order: undefined }) });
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
          <button type="submit" className="pp-act" data-primary="" disabled={!chosen.length} aria-disabled={!chosen.length}>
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

function Member({ s }: { s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const asked = !!s.q;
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
              <Matches data={q.data} />
            </Part>
          ) : null}
        </>
      ) : null}
    </>
  );
}

function SignedOut() {
  const { t } = useTranslation(NS);
  const signIn = useSignInHref();
  return (
    <>
      <Part label={t('rr-nav-fields', { defaultValue: 'Fields' })}>
        <Notice>
          <p dir="auto">{t('pp-pl-topics-by-field', { defaultValue: 'Every field lists its busiest topics. Pick a field, then a topic, to read its papers.' })}</p>
          <Act primary to="/rmh-research/fields">
            {t('rr-nav-fields', { defaultValue: 'Fields' })}
          </Act>
        </Notice>
      </Part>
      <Part label={t('pp-tp-members', { defaultValue: 'Members' })}>
        <Notice>
          <p dir="auto">{t('pp-tp-signed-out', { defaultValue: 'Sign in to list the papers OpenAlex files under a topic.' })}</p>
          <Act href={signIn}>{t('rr-sign-in', { defaultValue: 'Sign in' })}</Act>
        </Notice>
      </Part>
    </>
  );
}

export default function TopicsPage(): ReactElement {
  const s: TopicSearch = route.useSearch();
  // A pick makes the list of papers a place on the wall; without one this is the form, a sheet to read and fill in.
  return s.pick ? <TopicPlace s={{ ...s, pick: s.pick }} /> : <TopicsForm s={s} />;
}

function TopicsForm({ s }: { s: TopicSearch }) {
  const { t } = useTranslation(NS);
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
