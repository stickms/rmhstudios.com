import { useState } from 'react';
import { Link, useParams, useRouter } from '@tanstack/react-router';
import { toast } from '@/lib/toast';
import { Lock, MessageSquare, Pin, Star } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { api, errorField } from '@/lib/contract/client';
import { createHubThreadApi } from '@/lib/cards/steam.contract';
import { MAX_POST, MAX_THREAD_BODY, MAX_TITLE } from '@/lib/games/hub-rules';
import type { HubData } from '@/lib/games/hub-types';
import { formatPlaytime } from '@/lib/games/format-playtime';
import { relativeTimeShort } from '@/lib/utils';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { Skeleton } from '@/components/ui/skeleton';
import { getCuratedBuild } from '@/lib/builds/curated';
import { CommunityNav } from './CommunityNav';
import { GroupRow } from './GroupRow';
import { MentionTextarea } from '@/components/feed/MentionTextarea';
import { EmotePicker } from './EmotePicker';
import { MentionHint } from './MentionHint';
import { PersonAvatar } from './SteamPeople';
import { TitleArt } from './TitleArt';
import { hubErrorText } from './hub-errors';
import { RemovedByModerator, ReportItemButton } from './ReportItem';

/** A review's star rating, read-only (the hub's review rows). */
function Stars({ value }: { value: number }) {
  return (
    <span className="stm-stars" aria-hidden>
      {[1, 2, 3, 4, 5].map((n) => (
        <span key={n} className="stm-star" data-on={n <= value}>
          <Star />
        </span>
      ))}
    </span>
  );
}

function NewThread({ gameId, emoteTitles }: { gameId: string; emoteTitles: string[] }) {
  const { t } = useTranslation('games-hub');
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [busy, setBusy] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const data = await api(createHubThreadApi, { body: { gameId, title, body } });
      await router.navigate({
        to: '/games/hub/$gameId/t/$threadId',
        params: { gameId, threadId: data.id },
      });
    } catch (e) {
      toast.error(hubErrorText(errorField<string>(e, 'error'), t));
    } finally {
      setBusy(false);
    }
  }

  if (!open) {
    return (
      <div className="stm-web-pad">
        <button type="button" className="stm-btn stm-btn-blue" onClick={() => setOpen(true)}>
          {t('steam-hub-new', { defaultValue: 'Start a discussion' })}
        </button>
      </div>
    );
  }
  return (
    <form className="stm-hub-form" onSubmit={(e) => void submit(e)}>
      <label>
        <span className="stm-subhead">{t('steam-hub-title', { defaultValue: 'Title' })}</span>
        <input
          className="stm-input"
          value={title}
          maxLength={MAX_TITLE}
          onChange={(e) => setTitle(e.target.value)}
          required
        />
      </label>
      <label>
        <span className="stm-subhead">{t('steam-hub-body', { defaultValue: 'Text' })}</span>
        <MentionTextarea
          className="stm-textarea"
          rows={5}
          value={body}
          maxLength={MAX_THREAD_BODY}
          onChange={setBody}
          atOnly
          aria-describedby="thread-body-hint"
          required
        />
      </label>
      <MentionHint id="thread-body-hint" />
      <div className="stm-write-actions">
        <button type="submit" className="stm-btn stm-btn-blue" disabled={busy}>
          {t('steam-hub-post', { defaultValue: 'Post' })}
        </button>
        <button type="button" className="stm-btn" onClick={() => setOpen(false)}>
          {t('steam-market-cancel', { defaultValue: 'Cancel' })}
        </button>
        <EmotePicker titles={emoteTitles} onPick={(tok) => setBody((b) => (b ? `${b} ${tok}` : tok))} />
      </div>
    </form>
  );
}

/** A title's Community Hub: discussions, with guides, reviews, players and the market beside them. */
export function HubPage({ data }: { data: HubData }) {
  const { t } = useTranslation('games-hub');
  return (
    <div className="stm-web">
      <CommunityNav />
      <header className="stm-group-head">
        <TitleArt build={{ title: data.title, thumbnailUrl: data.image, hue: data.hue }} width={72} height={108} className="stm-art-lg" />
        <div className="stm-group-title">
          <h1>{data.title}</h1>
          <p className="stm-muted">{t('steam-hub-heading', { defaultValue: 'Community Hub' })}</p>
        </div>
        <Link to="/games/$gameId" params={{ gameId: data.gameId }} className="stm-btn">
          {t('steam-hub-library', { defaultValue: 'Library page' })}
        </Link>
      </header>

      <div className="stm-web-cols">
        <div>
          <section className="stm-web-card" aria-labelledby="stm-hub-disc">
            <h2 id="stm-hub-disc" className="stm-web-head">
              {t('steam-hub-discussions', { defaultValue: 'Discussions' })}
            </h2>
            {data.signedIn ? (
              <NewThread gameId={data.gameId} emoteTitles={data.myEmoteTitles} />
            ) : (
              <p className="stm-web-pad stm-muted">
                <a className="stm-link" href={`/login?callbackURL=${encodeURIComponent(`/games/hub/${data.gameId}`)}`}>
                  {t('steam-sign-in', { defaultValue: 'Sign in' })}
                </a>{' '}
                {t('steam-hub-signin-hint', { defaultValue: 'to start or join a discussion.' })}
              </p>
            )}
            {data.threads.length === 0 ? (
              <p className="stm-web-pad stm-muted">
                {t('steam-hub-empty', { defaultValue: 'No discussions yet. Be the first.' })}
              </p>
            ) : (
              <ul className="stm-thread-list">
                {data.threads.map((th) => (
                  <li key={th.id}>
                    <Link
                      to="/games/hub/$gameId/t/$threadId"
                      params={{ gameId: data.gameId, threadId: th.id }}
                      className="stm-thread"
                    >
                      <PersonAvatar src={th.author.image} name={th.author.name} />
                      <span className="stm-thread-body">
                        <span className="stm-thread-title">
                          {th.pinned ? <Pin aria-label={t('steam-hub-pinned', { defaultValue: 'Pinned' })} size={14} /> : null}
                          {th.locked ? <Lock aria-label={t('steam-hub-locked', { defaultValue: 'Locked' })} size={14} /> : null}
                          <span dir="auto">{th.title}</span>
                        </span>
                        <span className="stm-person-sub" dir="auto">
                          {th.snippet}
                        </span>
                        <span className="stm-person-sub">
                          <bdi>{th.author.name}</bdi> · <RelativeTime date={th.lastPostAt} format={relativeTimeShort} />
                        </span>
                      </span>
                      <span className="stm-thread-count" title={t('steam-hub-replies', { defaultValue: 'Replies' })}>
                        <MessageSquare aria-hidden size={14} />
                        {th.replyCount}
                      </span>
                    </Link>
                  </li>
                ))}
              </ul>
            )}
            {data.page > 1 || data.hasMore ? (
              <nav className="stm-pager" aria-label={t('steam-hub-pages', { defaultValue: 'Pages' })}>
                {data.page > 1 ? (
                  <Link to="/games/hub/$gameId" params={{ gameId: data.gameId }} search={{ page: data.page - 1 }} className="stm-link">
                    {t('steam-hub-newer', { defaultValue: 'Newer' })}
                  </Link>
                ) : <span />}
                {data.hasMore ? (
                  <Link to="/games/hub/$gameId" params={{ gameId: data.gameId }} search={{ page: data.page + 1 }} className="stm-link">
                    {t('steam-hub-older', { defaultValue: 'Older' })}
                  </Link>
                ) : null}
              </nav>
            ) : null}
          </section>
        </div>

        <aside>
          <section className="stm-web-card" aria-labelledby="stm-hub-workshop">
            <h2 id="stm-hub-workshop" className="stm-web-head">
              {t('steam-hub-workshop', { defaultValue: 'Workshop' })}
              <span className="stm-count">{data.workshop.length}</span>
            </h2>
            {data.workshop.length === 0 ? (
              <p className="stm-web-pad stm-muted">
                {t('steam-hub-workshop-empty', { defaultValue: 'Nothing here yet. Build something for this game.' })}
              </p>
            ) : (
              <ul className="stm-people">
                {data.workshop.map((w) => (
                  <li key={w.slug}>
                    <Link to="/builds/$slug" params={{ slug: w.slug }} className="stm-person">
                      <span className="stm-person-body">
                        <span className="stm-person-name">{w.title}</span>
                        <span className="stm-person-sub">
                          {w.author.name} · {t('steam-hub-workshop-likes', { defaultValue: 'Likes: {{n}}', n: w.likes })}
                        </span>
                      </span>
                    </Link>
                  </li>
                ))}
              </ul>
            )}
            {data.signedIn ? (
              <p className="stm-web-pad">
                <a className="stm-link" href={`/create/builds/submit?forGame=${encodeURIComponent(data.gameId)}`}>
                  {t('steam-hub-workshop-submit', { defaultValue: 'Submit your own' })}
                </a>
              </p>
            ) : null}
          </section>

          <section className="stm-web-card" aria-labelledby="stm-hub-guides">
            <h2 id="stm-hub-guides" className="stm-web-head">
              {t('steam-hub-guides', { defaultValue: 'Player guides' })}
            </h2>
            {data.guides.length === 0 ? (
              <p className="stm-web-pad stm-muted">{t('steam-hub-no-guides', { defaultValue: 'No guides yet.' })}</p>
            ) : (
              <ul className="stm-people">
                {data.guides.map((g) => (
                  <li key={g.id}>
                    <Link to="/games/$gameId/guides/$guideId" params={{ gameId: data.gameId, guideId: g.id }} className="stm-person">
                      <span className="stm-person-body">
                        <span className="stm-person-name" dir="auto">
                          {g.title}
                        </span>
                      </span>
                    </Link>
                    {g.removed ? (
                      <RemovedByModerator />
                    ) : (
                      <ReportItemButton
                        entityType="game-guide"
                        entityId={g.id}
                        signedIn={data.signedIn}
                        isOwn={!!g.isMine || !g.published}
                      />
                    )}
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="stm-web-card" aria-labelledby="stm-hub-reviews">
            <h2 id="stm-hub-reviews" className="stm-web-head">
              {t('steam-latest-reviews', { defaultValue: 'Latest reviews' })}
            </h2>
            {data.reviews.length === 0 ? (
              <p className="stm-web-pad stm-muted">{t('steam-hub-no-reviews', { defaultValue: 'No reviews yet.' })}</p>
            ) : (
              <ul className="stm-people">
                {data.reviews.map((r) => (
                  <li key={r.id} className="stm-person">
                    <span className="stm-person-body">
                      <span className="stm-person-name">
                        <Stars value={r.stars} />
                      </span>
                      {r.removed ? (
                        <RemovedByModerator />
                      ) : r.body ? (
                        <span className="stm-person-sub" dir="auto">
                          {r.body.slice(0, 90)}
                        </span>
                      ) : null}
                      <ReportItemButton
                        entityType="game-review"
                        entityId={r.id}
                        signedIn={data.signedIn}
                        isOwn={!!r.isMine}
                      />
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </section>

          {data.topPlayers.length > 0 ? (
            <section className="stm-web-card" aria-labelledby="stm-hub-top">
              <h2 id="stm-hub-top" className="stm-web-head">
                {t('steam-most-played-by', { defaultValue: 'Most played by' })}
              </h2>
              <ul className="stm-people">
                {data.topPlayers.slice(0, 5).map((p) => (
                  <li key={p.userId}>
                    <Link to="/games/profile/$id" params={{ id: p.handle ?? p.userId }} className="stm-person">
                      <PersonAvatar src={p.image} name={p.name ?? '?'} />
                      <span className="stm-person-body">
                        <span className="stm-person-name">{p.name ?? p.handle}</span>
                        <span className="stm-person-sub">
                          {t('steam-on-record', { defaultValue: '{{time}} on record', time: formatPlaytime(p.totalSeconds) })}
                        </span>
                      </span>
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}

          {data.communities.length > 0 ? (
            <section className="stm-web-card" aria-labelledby="stm-hub-groups">
              <h2 id="stm-hub-groups" className="stm-web-head">
                {t('steam-groups', { defaultValue: 'Groups' })}
              </h2>
              <ul className="stm-people">
                {data.communities.map((c) => (
                  <GroupRow key={c.slug} group={c} />
                ))}
              </ul>
            </section>
          ) : null}

          <section className="stm-web-card" aria-labelledby="stm-hub-market">
            <h2 id="stm-hub-market" className="stm-web-head">
              {t('steam-market', { defaultValue: 'Community Market' })}
            </h2>
            <p className="stm-web-pad">
              <Link to="/games/market" className="stm-link">
                {t('steam-hub-cards-on-sale', { defaultValue: 'Cards for sale: {{n}}', n: data.cardsOnSale })}
              </Link>
            </p>
          </section>
        </aside>
      </div>
    </div>
  );
}

/** A thread row still on its way (`.stm-thread`: a 32px avatar, the title, a snippet and a byline, the reply count). */
function ThreadRowPending() {
  return (
    <li>
      <div className="stm-thread">
        <Skeleton className="size-8 shrink-0" />
        <span className="stm-thread-body gap-2 py-0.5">
          <Skeleton className="h-4 w-3/5" />
          <Skeleton className="h-3 w-4/5" />
          <Skeleton className="h-3 w-32" />
        </span>
        <Skeleton className="h-3.5 w-8" />
      </div>
    </li>
  );
}

/** A side card's rows still on their way: a name and a line under it, as `.stm-person` draws them. */
function PersonRowsPending({ rows }: { rows: number }) {
  return (
    <ul className="stm-people" aria-hidden>
      {Array.from({ length: rows }, (_, i) => (
        <li key={i}>
          <div className="stm-person">
            <span className="stm-person-body flex-1 gap-1.5 py-0.5">
              <Skeleton className="h-3 w-40 max-w-full" />
              <Skeleton className="h-2.5 w-28 max-w-full" />
            </span>
          </div>
        </li>
      ))}
    </ul>
  );
}

/**
 * `/games/hub/$gameId` while its loader runs (the first visit, or another page of discussions). The community nav, the
 * title's art and name (catalog data), the way to its library page and every card's heading are drawn for real; the
 * threads and the side cards' rows wait in their own shape. The pager is not drawn: it depends on the page's answer.
 */
export function HubPending() {
  const { t } = useTranslation('games-hub');
  const { gameId } = useParams({ strict: false }) as { gameId?: string };
  const title = gameId ? getCuratedBuild(gameId) : undefined;
  return (
    <div className="stm-web" aria-busy="true" data-route-pending="">
      <CommunityNav />
      <span role="status" className="stm-sr">
        {t('steam-hub-loading', { defaultValue: 'Loading the Community Hub…' })}
      </span>
      <header className="stm-group-head">
        {title ? (
          <TitleArt build={title} width={72} height={108} className="stm-art-lg" />
        ) : (
          <div className="stm-art stm-art-lg" aria-hidden />
        )}
        <div className="stm-group-title">
          {title ? (
            <h1>{title.title}</h1>
          ) : (
            <Skeleton className="h-7 w-48" aria-hidden />
          )}
          <p className="stm-muted">{t('steam-hub-heading', { defaultValue: 'Community Hub' })}</p>
        </div>
        {gameId ? (
          <Link to="/games/$gameId" params={{ gameId }} className="stm-btn">
            {t('steam-hub-library', { defaultValue: 'Library page' })}
          </Link>
        ) : null}
      </header>

      <div className="stm-web-cols">
        <div>
          <section className="stm-web-card" aria-labelledby="stm-hub-disc">
            <h2 id="stm-hub-disc" className="stm-web-head">
              {t('steam-hub-discussions', { defaultValue: 'Discussions' })}
            </h2>
            <ul className="stm-thread-list" aria-hidden>
              {Array.from({ length: 6 }, (_, i) => (
                <ThreadRowPending key={i} />
              ))}
            </ul>
          </section>
        </div>
        <aside>
          <section className="stm-web-card" aria-labelledby="stm-hub-workshop">
            <h2 id="stm-hub-workshop" className="stm-web-head">
              {t('steam-hub-workshop', { defaultValue: 'Workshop' })}
            </h2>
            <PersonRowsPending rows={2} />
          </section>
          <section className="stm-web-card" aria-labelledby="stm-hub-guides">
            <h2 id="stm-hub-guides" className="stm-web-head">
              {t('steam-hub-guides', { defaultValue: 'Player guides' })}
            </h2>
            <PersonRowsPending rows={2} />
          </section>
        </aside>
      </div>
    </div>
  );
}

export { MAX_POST };
