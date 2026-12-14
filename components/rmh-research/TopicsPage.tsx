/**
 * Papers on a topic (PR3, F8), for members, in any field. Words go to OpenAlex's free keyword and topic
 * autocompletes; the ones named with every word are offered as the member's ("exact"), the rest only as near, and a
 * match that came by another name says so ("also called"). Up to three picks list the papers OpenAlex tags with all of
 * them (one list call, kept a day), most cited or newest, each row saying whether it is in the member's library and
 * how many of their saved papers it cites.
 *
 * The picks live in the address, so a list can be shared and the paper page can link to one; the boxes ticked before
 * "List the papers" are only this page's state, so ticking costs nothing.
 */
import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import type { TopicSearch } from '@/lib/rmh-research/params';
import type { TopicList, TopicMatch, TopicPick, TopicResponse } from '@/lib/rmh-research/topics.contract';
import { topicQueryOptions } from '@/lib/rmh-research/topics.queries';
import { useArrival } from './arrive';
import { useFig } from './fig';
import { useSpendReason } from './NeighboursPanel';
import { Branch, KindMark, Therefore, Tree } from './notation';
import { PaperA, SourceError } from './rows';
import { useSignInHref } from './SaveControl';

const NS = 'c-rmh-research';
const route = getRouteApi('/rmh-research/topics');
const EXAMPLES = ['medieval trade', 'constitutional review', 'quantum error correction'] as const;
const MAX_PICKS = 3;

function useKindName() {
  const { t } = useTranslation(NS);
  return (kind: TopicMatch['kind']) => (kind === 'keyword' ? t('rr-tp-keyword', { defaultValue: 'Keyword' }) : t('rr-tp-topic', { defaultValue: 'Topic' }));
}

function Head() {
  const { t } = useTranslation(NS);
  return (
    <header className="tp-head">
      <KindMark kind="concept" detail={t('rr-tp-kind', { defaultValue: 'filed by OpenAlex' })} />
      <h1 className="tp-title">{t('rr-tp-h', { defaultValue: 'Papers on a topic' })}</h1>
      <p className="tp-lede" dir="auto">
        {t('rr-tp-lede', {
          defaultValue:
            'Type a few words in any field. OpenAlex offers the keywords and topics it files papers under, and you list the papers that carry the ones you pick.',
        })}
      </p>
    </header>
  );
}

function Find({ s }: { s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate({ from: '/rmh-research/topics' });
  const [draft, setDraft] = useState(s.q ?? '');
  useEffect(() => setDraft(s.q ?? ''), [s.q]);
  return (
    <form
      className="tp-find"
      role="search"
      onSubmit={(e) => {
        e.preventDefault();
        const q = draft.trim();
        if (q.length >= 2) void navigate({ search: (prev: TopicSearch) => ({ ...prev, q, page: undefined }) });
      }}
    >
      <label htmlFor="tp-q" className="tp-find-label">
        {t('rr-tp-find-label', { defaultValue: 'Words for a topic' })}
      </label>
      <div className="tp-find-row">
        <input
          id="tp-q"
          className="rr-input tp-find-input"
          type="search"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          placeholder={t('rr-tp-find-hint', { defaultValue: 'judicial review, medieval trade, protein folding' })}
          minLength={2}
          maxLength={120}
        />
        <button type="submit" className="rr-btn">
          {t('rr-tp-find-go', { defaultValue: 'Find topics' })}
        </button>
      </div>
    </form>
  );
}

function Examples() {
  const { t } = useTranslation(NS);
  return (
    <p className="tp-examples" dir="auto">
      <span className="rr-label">{t('rr-tp-examples', { defaultValue: 'For example' })}</span>{' '}
      {EXAMPLES.map((q, i) => (
        <span key={q}>
          {i > 0 ? ' · ' : ''}
          <Link to="/rmh-research/topics" search={{ q }} className="rr-word">
            {q}
          </Link>
        </span>
      ))}
    </p>
  );
}

function MatchRow({ m, checked, disabled, onToggle }: { m: TopicMatch; checked: boolean; disabled: boolean; onToggle: () => void }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const kind = useKindName();
  const id = `tp-m-${m.kind}-${m.id}`;
  return (
    <li className="tp-match">
      <label className="rr-check tp-match-check" htmlFor={id}>
        <input id={id} type="checkbox" checked={checked} disabled={disabled && !checked} onChange={onToggle} />
        <span className="tp-match-name">
          <span className="tp-match-kind">{kind(m.kind)}</span> <bdi className="rr-src">{m.name}</bdi>
        </span>
        <span className="tp-match-meta" dir="auto">
          {m.alias ? <>{t('rr-tp-also', { defaultValue: 'also called {{alias}}', alias: m.alias })} · </> : null}
          <span className="rr-num">{t('rr-tp-works', { defaultValue: '{{n}} papers', n: fig(m.works) })}</span>
        </span>
      </label>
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
    <ul className="tp-matches">
      {list.map((x) => (
        <MatchRow key={`${x.kind}-${x.id}`} m={x} checked={chosen.includes(x.id)} disabled={full} onToggle={() => toggle(x.id)} />
      ))}
    </ul>
  );
  return (
    <form
      className="tp-choose"
      onSubmit={(e) => {
        e.preventDefault();
        if (chosen.length) void navigate({ search: (prev: TopicSearch) => ({ ...prev, pick: chosen.join(','), page: undefined }) });
      }}
    >
      {m.exact.length ? (
        <fieldset className="tp-set">
          <legend className="tp-set-h">{t('rr-tp-exact-h', { defaultValue: 'Named with your words' })}</legend>
          {rows(m.exact)}
        </fieldset>
      ) : (
        <p className="tp-none" dir="auto">
          {t('rr-tp-no-exact', { defaultValue: 'OpenAlex has no keyword or topic named with all of these words.' })}{' '}
          <Link to="/rmh-research/search" search={{ q: data.query ?? '' }} className="rr-link">
            {t('rr-tp-search-instead', { defaultValue: 'Search the open indexes instead' })}
          </Link>
        </p>
      )}
      {m.nearest.length ? (
        <fieldset className="tp-set tp-set--near">
          <legend className="tp-set-h">{t('rr-tp-nearest-h', { defaultValue: 'Nearest, not named with all of your words' })}</legend>
          {rows(m.nearest)}
        </fieldset>
      ) : null}
      {m.exact.length || m.nearest.length ? (
        <p className="tp-acts">
          <button type="submit" className="rr-btn rr-btn--primary" disabled={!chosen.length || same}>
            {t('rr-tp-list', { defaultValue: 'List the papers' })}
          </button>
          <span className="tp-acts-note" dir="auto">
            {t('rr-tp-pick-note', { defaultValue: 'Pick up to three. A paper must carry every one you pick.' })}
          </span>
        </p>
      ) : null}
    </form>
  );
}

function PickNames({ picks }: { picks: TopicPick[] }) {
  const kind = useKindName();
  return (
    <>
      {picks.map((p, i) => (
        <span key={p.id}>
          {i > 0 ? ' + ' : ''}
          <span className="tp-match-kind">{kind(p.kind)}</span> <bdi className="rr-src">{p.name}</bdi>
        </span>
      ))}
    </>
  );
}

function Rows({ list }: { list: TopicList }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  return (
    <Tree as="ol" className="tp-rows" lead aria-label={t('rr-tp-rows', { defaultValue: 'The papers' })}>
      {list.rows.map((r) => (
        <Branch key={r.work.id} className="tp-row">
          <div className="tp-row-main">
            <PaperA id={r.work.id} landing={r.work.locations.landingUrl} className="tp-row-title rr-src">
              <bdi>{r.work.title}</bdi>
            </PaperA>
            <span className="tp-row-meta">
              {r.work.authors[0]?.name ? (
                <>
                  <bdi>{r.work.authors[0].name}</bdi>
                  {r.work.authors.length > 1 || r.work.moreAuthors ? ` ${t('rr-tp-et-al', { defaultValue: 'and others' })}` : null}
                  {' · '}
                </>
              ) : null}
              {r.work.year ? <span className="rr-num">{r.work.year}</span> : null}
              {r.work.venue ? (
                <>
                  {' · '}
                  <bdi className="rr-src">{r.work.venue}</bdi>
                </>
              ) : null}
              {' · '}
              <span className="rr-num">{t('rr-xrow-cited', { defaultValue: 'cited by {{n}}', n: fig(r.work.citedBy) })}</span>
            </span>
            {r.saved || r.citesSaved ? (
              <span className="tp-row-yours rr-hand-worked" dir="auto">
                <Therefore silent />{' '}
                {[
                  r.saved ? t('rr-tp-in-library', { defaultValue: 'In your library' }) : null,
                  r.citesSaved ? t('rr-tp-cites-saved', { defaultValue: 'Cites {{n}} of your saved papers', n: fig(r.citesSaved) }) : null,
                ]
                  .filter(Boolean)
                  .join(' · ')}
              </span>
            ) : null}
          </div>
        </Branch>
      ))}
    </Tree>
  );
}

function ListPart({ data, s }: { data: TopicResponse; s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const reason = useSpendReason();
  const list = data.list!;
  const order = s.order ?? 'cited';
  const pages = list.total ? Math.min(4, Math.ceil(list.total / 25)) : 0;
  return (
    <section className="tp-list" aria-labelledby="tp-list-h">
      <h2 id="tp-list-h" className="tp-list-h">
        <PickNames picks={data.picks} />
      </h2>
      {list.status !== 'ok' ? (
        <p className="tp-none" role="status" dir="auto">
          {reason(list.status, list.until)}{' '}
          <Link to="/rmh-research/search" search={{ q: data.picks.map((p) => p.name).join(' ') }} className="rr-link">
            {t('rr-tp-search-instead', { defaultValue: 'Search the open indexes instead' })}
          </Link>
        </p>
      ) : (
        <>
          <p className="tp-count" dir="auto">
            {t('rr-tp-count', { defaultValue: '{{n}} papers carry every pick.', n: fig(list.total ?? 0) })}{' '}
            {list.narrow ? (
              <Link
                to="/rmh-research/topics"
                search={(prev: TopicSearch) => ({
                  ...prev,
                  pick: data.picks.filter((p) => p.id !== list.narrow!.drop.id).map((p) => p.id).join(','),
                  page: undefined,
                })}
                className="rr-link"
              >
                {t('rr-tp-drop', { defaultValue: 'List without {{name}}', name: list.narrow.drop.name })}
              </Link>
            ) : null}
          </p>
          <nav className="tp-words" aria-label={t('rr-tp-order', { defaultValue: 'Order' })}>
            {(['cited', 'newest'] as const).map((o) => (
              <Link
                key={o}
                to="/rmh-research/topics"
                search={(prev: TopicSearch) => ({ ...prev, order: o === 'newest' ? ('newest' as const) : undefined, page: undefined })}
                activeOptions={{ explicitUndefined: true }}
                className="rr-tab"
                aria-current={order === o ? 'page' : undefined}
                replace
              >
                {o === 'cited' ? t('rr-tp-order-cited', { defaultValue: 'Most cited' }) : t('rr-tp-order-newest', { defaultValue: 'Newest' })}
              </Link>
            ))}
          </nav>
          <Rows list={list} />
          {pages > 1 ? (
            <nav className="tp-words tp-pages" aria-label={t('rr-tp-pages', { defaultValue: 'Pages' })}>
              {Array.from({ length: pages }, (_, i) => i + 1).map((p) => (
                <Link
                  key={p}
                  to="/rmh-research/topics"
                  search={(prev: TopicSearch) => ({ ...prev, page: p === 1 ? undefined : (p as 2 | 3 | 4) })}
                  activeOptions={{ explicitUndefined: true }}
                  className="rr-tab rr-num"
                  aria-current={(s.page ?? 1) === p ? 'page' : undefined}
                  aria-label={t('rr-tp-page', { defaultValue: 'Page {{n}}', n: fig(p) })}
                >
                  {fig(p)}
                </Link>
              ))}
            </nav>
          ) : null}
        </>
      )}
      <p className="tp-method rr-hand-worked" dir="auto">
        <Therefore silent />{' '}
        {t('rr-tp-method', {
          defaultValue:
            'Listed by OpenAlex: the papers it files under every pick, 25 a page, up to four pages. Whether a paper is in your library, and which of your saved papers it cites, is worked out here and kept nowhere.',
        })}
      </p>
    </section>
  );
}

function Member({ s }: { s: TopicSearch }) {
  const { t } = useTranslation(NS);
  const asked = !!(s.q || s.pick);
  const q = useQuery(topicQueryOptions(s, asked));
  const ready = !!q.data && !q.isFetching;
  const arrive = useArrival(ready);
  return (
    <>
      <Find s={s} />
      {!asked ? <Examples /> : null}
      {asked && q.isError ? <SourceError onRetry={() => void q.refetch()} /> : null}
      {asked && !q.isError && !ready ? (
        <div className="tp-wait" aria-busy="true" aria-label={t('rr-loading', { defaultValue: 'Loading' })}>
          {[0, 1, 2].map((i) => (
            <span key={i} className="rr-skel" style={{ width: `${70 - i * 15}%`, height: 20 }} />
          ))}
        </div>
      ) : null}
      {ready && q.data ? (
        <div className={arrive || undefined}>
          {q.data.missing.length ? (
            <p className="tp-none" role="status" dir="auto">
              {t('rr-tp-missing', { defaultValue: 'OpenAlex holds no keyword or topic {{ids}}.', ids: q.data.missing.join(', ') })}
            </p>
          ) : null}
          {q.data.matches ? <Matches data={q.data} s={s} /> : null}
          {q.data.list ? <ListPart data={q.data} s={s} /> : null}
        </div>
      ) : null}
    </>
  );
}

function SignedOut() {
  const { t } = useTranslation(NS);
  const signIn = useSignInHref();
  return (
    <p className="tp-signin" dir="auto">
      {t('rr-tp-signed-out', {
        defaultValue: 'Members can list the papers OpenAlex tags with a topic, in any field, and see which cite papers in their library.',
      })}{' '}
      <a className="rr-link" href={signIn}>
        {t('rr-sign-in', { defaultValue: 'Sign in' })}
      </a>
    </p>
  );
}

export default function TopicsPage() {
  const s = route.useSearch();
  const { data: session, isPending } = useSession();
  return (
    <div className="rr-wrap tp">
      <Head />
      {session ? <Member s={s} /> : isPending ? <span className="rr-skel" style={{ width: '40%', height: 44, marginTop: 28 }} /> : <SignedOut />}
    </div>
  );
}
