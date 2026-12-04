import { useRefusalText } from '@/components/errors/useRefusalText';
import { useEffect, useState, useCallback, useRef } from'react';
import { useTranslation } from'react-i18next';
import { tierName } from '@/components/feed/tier-names';
import { useQueryClient } from '@tanstack/react-query';
import { RankedStanding, RANKED_STANDING_QUERY_KEY } from './RankedStanding';
import { Swords, Trophy, Check, X, Flag } from'lucide-react';
import { Button } from'@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { EmptyState } from'@/components/ui/empty-state';
import { Spinner } from'@/components/ui/spinner';
import { toast } from '@/lib/toast';
import { Select } from'@/components/ui/select';
import { UserAvatar } from'./UserAvatar';
import { HandleInput } from'./HandleInput';
import { ColumnHeader } from'./ColumnHeader';
import type { RankTier } from'@/lib/ranked/tiers';
import { api } from'@/lib/contract/client';
import {
 actOnRankedChallengeApi,
 createRankedChallengeApi,
 getRankedLadderApi,
 getRankedOverviewApi,
 type RankedChallengeAction,
} from'@/lib/ranked/ranked.contract';
import { useArrival } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

interface Rating {
 game: string;
 rating: number;
 tier?: RankTier;
 wins: number;
 losses: number;
 draws: number;
}
interface ChallengeRow {
 id: string;
 game: string;
 status: string;
 user: { id: string; name: string | null; handle: string | null; image: string | null };
}
interface GameDef {
 id: string;
 name: string;
}
interface LbRow {
 rank: number;
 rating: number;
 tier?: RankTier;
 wins: number;
 losses: number;
 draws: number;
 user: { id: string; name: string | null; handle: string | null; image: string | null };
}

/** Small colored pill for a ranked tier (Bronze → Master). */
function TierBadge({ tier }: { tier?: RankTier }) {
 const { t } = useTranslation('ranked-standing');
 if (!tier) return null;
 return (
 <span
 className="inline-flex items-center rounded-full px-2 py-0.5 text-xs font-semibold"
 style={{
 color: tier.color,
 backgroundColor: `${tier.color}1a`,
 border: `1px solid ${tier.color}40`,
 }}
 >
 {tierName(t, tier.key, tier.label)}
 </span>
 );
}

export function RankedColumn({
 initialData,
 hideHeader = false,
}: {
 /** Embedded in the Ranked tab of `/compete`, whose page title and tab strip are the header. */
 hideHeader?: boolean;
 /** Primary Ranked payload prefetched by the route loader. */
 initialData?: {
 games: GameDef[];
 signedIn: boolean;
 ratings: Rating[];
 incoming: ChallengeRow[];
 outgoing: ChallengeRow[];
 } | null;
} = {}) { const fmt = useLocaleFormat().number; 
 // Seed from the loader when provided so the page paints immediately.
 const seeded = useRef(initialData !== undefined && initialData !== null);
 const [games, setGames] = useState<GameDef[]>(initialData?.games ?? []);
 const [ratings, setRatings] = useState<Rating[]>(initialData?.ratings ?? []);
 const [incoming, setIncoming] = useState<ChallengeRow[]>(initialData?.incoming ?? []);
 const [outgoing, setOutgoing] = useState<ChallengeRow[]>(initialData?.outgoing ?? []);
 const [signedIn, setSignedIn] = useState(!!initialData?.signedIn);
 const [loading, setLoading] = useState(!initialData);
 const [busy, setBusy] = useState<string | null>(null);

 const { t } = useTranslation('feed');
 const refusalText = useRefusalText();
 const queryClient = useQueryClient();

 // Challenge form
 const [game, setGame] = useState(initialData?.games?.[0]?.id ??'');
 const [opponent, setOpponent] = useState('');
 const [formMsg, setFormMsg] = useState<string | null>(null);

 // Leaderboard
 const [lbGame, setLbGame] = useState(initialData?.games?.[0]?.id ??'');
 const [lb, setLb] = useState<LbRow[]>([]);
 const [lbLoading, setLbLoading] = useState(false);
 // Steel M9: the overview (when fetched here) and each game's ladder replace their spinners.
 const arrival = useArrival(!loading);
 const lbArrival = useArrival(!lbLoading);

 const load = useCallback(async () => {
 try {
 const data = await api(getRankedOverviewApi, { retries: 0 });
 setGames(data.games ?? []);
 setRatings(data.ratings ?? []);
 setIncoming(data.incoming ?? []);
 setOutgoing(data.outgoing ?? []);
 setSignedIn(!!data.signedIn);
 if (!game && data.games?.[0]) setGame(data.games[0].id);
 if (!lbGame && data.games?.[0]) setLbGame(data.games[0].id);
 } catch {
 // A failed read keeps what was on screen.
 }
 }, [game, lbGame]);

 useEffect(() => {
 if (seeded.current) return;
 let active = true;
 (async () => {
 try {
 await load();
 } finally {
 if (active) setLoading(false);
 }
 })();
 return () => {
 active = false;
 };
 // eslint-disable-next-line react-hooks/exhaustive-deps
 }, []);

 const loadLb = useCallback(async (g: string) => {
 if (!g) return;
 setLbLoading(true);
 try {
 // `scope: 'season'` is the route's own default, spelled out for the contract.
 const data = await api(getRankedLadderApi, {
 params: { game: g },
 query: { scope:'season'},
 retries: 0,
 });
 setLb(data.leaderboard ?? []);
 } catch {
 // A failed read keeps the previous ladder.
 } finally {
 setLbLoading(false);
 }
 }, []);

 useEffect(() => {
 if (lbGame) loadLb(lbGame);
 }, [lbGame, loadLb]);

 async function sendChallenge() {
 if (!game || !opponent.trim()) return;
 if (busy !== null) return;
 setBusy('send');
 setFormMsg(null);
 try {
 try {
 await api(createRankedChallengeApi, {
 body: { game, opponent: opponent.trim().replace(/^@/,'') },
 });
 } catch (e) {
 setFormMsg(refusalText.maybe(e) ?? t('could-not-send', { defaultValue:'Could not send'}));
 return;
 }
 setOpponent('');
 setFormMsg(t('challenge-sent', { defaultValue:'Challenge sent!'}));
 await load();
 } finally {
 setBusy(null);
 }
 }

 async function act(id: string, body: RankedChallengeAction, key: string) {
 if (busy !== null) return;
 setBusy(key);
 try {
 try {
 await api(actOnRankedChallengeApi, { params: { id }, body });
 } catch (e) {
 const message = refusalText.maybe(e);
 if (message) toast.error(message);
 return;
 }
 // A reported result moves ratings and places: read the standing again.
 if (body.action ==='report') void queryClient.invalidateQueries({ queryKey: RANKED_STANDING_QUERY_KEY });
 await load();
 } finally {
 setBusy(null);
 }
 }

 const nameOf = (id: string) => games.find((g) => g.id === id)?.name ?? id;

 // The column's own title is there from the first frame; only its body waits.
 if (loading) {
 return (
 <>
 {!hideHeader && <ColumnHeader icon={Swords} title={t('ranked', { defaultValue:'Ranked'})} />}
 <div className="flex justify-center px-4 pt-4 pb-12">
 <Spinner />
 </div>
 </>
 );
 }

 return (
 <div className={arrival}>
 {!hideHeader && <ColumnHeader icon={Swords} title={t('ranked', { defaultValue:'Ranked'})} />}

 <div className="space-y-6 py-4">
 {signedIn && (
 <>
 {/* Issue a challenge */}
 <section className={`py-5`}>
 <h2 id="ranked-challenge-heading"className="site-section-label mb-3">
 {t('challenge-a-player', { defaultValue:'Challenge a player'})}
 </h2>
 <div className="flex flex-wrap items-center gap-2">
 <Select
 aria-labelledby="ranked-challenge-heading"
 controlSize="sm"
 value={game}
 onChange={(e) => setGame(e.target.value)}
 >
 {games.map((g) => (
 <option key={g.id} value={g.id}>
 {g.name}
 </option>
 ))}
 </Select>
 <div className="flex-1">
 <HandleInput aria-label={t('field-handle', { defaultValue: 'Handle' })}
 value={opponent}
 onChange={setOpponent}
 placeholder={t('handle-placeholder', { defaultValue:'@handle'})}
 className="surface-field h-11 w-full rounded-[var(--site-control-radius)] px-3 py-2 text-sm text-site-text placeholder:text-site-text-muted focus-visible:border-site-accent focus-visible:outline-none"
 />
 </div>
 <Button
 size="sm"
 variant="default"
 loading={busy ==='send'}
 disabled={!opponent.trim() || busy !== null}
 onClick={sendChallenge}
 >
 {t('challenge-btn', { defaultValue:'Challenge'})}
 </Button>
 </div>
 {formMsg && <p className="mt-3 text-xs text-site-text-muted">{formMsg}</p>}
 </section>

 {/* Incoming challenges */}
 {incoming.length > 0 && (
 <section>
 <h2 className="site-section-label mb-3">
 {t('challenges-for-you', { defaultValue:'Challenges for you'})}
 </h2>
 <div>
 {incoming.map((c) => (
 <div
 key={c.id}
 className={`flex items-center gap-2 rule-row py-3`}
 >
 <UserAvatar user={c.user} />
 <div className="min-w-0 flex-1">
 <p className="truncate text-sm font-semibold text-site-text">
 {c.user.name ||
 c.user.handle ||
 t('player-fallback', { defaultValue:'Player'})}
 </p>
 <p className="text-xs text-site-text-muted">
 {nameOf(c.game)} · {c.status}
 </p>
 </div>
 {c.status ==='pending'? (
 <div className="flex gap-2">
 <Button
 size="sm"
 variant="default"
 disabled={busy !== null}
 onClick={() => act(c.id, { action:'accept'}, `a:${c.id}`)}
 >
 <Check className="h-3.5 w-3.5"aria-hidden />{''}
 {t('accept', { defaultValue:'Accept'})}
 </Button>
 <IconButton
 icon={X}
 size="icon-sm"
 disabled={busy !== null}
 onClick={() => act(c.id, { action:'decline'}, `a:${c.id}`)}
 className="text-site-text-muted hover:text-site-danger"
 label={t('decline-challenge', { defaultValue:'Decline challenge'})}
 />
 </div>
 ) : (
 <ReportButtons id={c.id} busy={busy} act={act} />
 )}
 </div>
 ))}
 </div>
 </section>
 )}

 {/* Outgoing challenges */}
 {outgoing.length > 0 && (
 <section>
 <h2 className="site-section-label mb-3">
 {t('your-challenges', { defaultValue:'Your challenges'})}
 </h2>
 <div>
 {outgoing.map((c) => (
 <div
 key={c.id}
 className={`flex items-center gap-2 rule-row py-3`}
 >
 <UserAvatar user={c.user} />
 <div className="min-w-0 flex-1">
 <p className="truncate text-sm font-semibold text-site-text">
 {c.user.name ||
 c.user.handle ||
 t('player-fallback', { defaultValue:'Player'})}
 </p>
 <p className="text-xs text-site-text-muted">
 {nameOf(c.game)} · {c.status}
 </p>
 </div>
 {c.status ==='accepted'&& <ReportButtons id={c.id} busy={busy} act={act} />}
 </div>
 ))}
 </div>
 </section>
 )}

 {/* Your ratings */}
 {ratings.length > 0 && (
 <section>
 <h2 className="site-section-label mb-3">
 {t('your-ratings', { defaultValue:'Your ratings'})}
 </h2>
 <div>
 {ratings.map((r) => (
 <div
 key={r.game}
 className={`flex items-center justify-between gap-2 rule-row py-3`}
 >
 <span className="flex min-w-0 items-center gap-2">
 <span className="truncate text-sm font-medium text-site-text">
 {nameOf(r.game)}
 </span>
 <TierBadge tier={r.tier} />
 </span>
 <span className="shrink-0 text-sm text-site-text-muted">
 <strong className="text-site-text">{fmt(r.rating)}</strong> · {r.wins}W{' '}
 {r.losses}L {r.draws}D
 </span>
 </div>
 ))}
 </div>
 </section>
 )}
 </>
 )}

 <RankedStanding signedIn={signedIn} />

 {/* Leaderboard */}
 <section>
 <div className="mb-3 flex items-center justify-between gap-2">
 <h2 id="ranked-leaderboard-heading"className="site-section-label flex items-center gap-2">
 <Trophy className="h-3.5 w-3.5"aria-hidden /> {t('leaderboard', { defaultValue:'Leaderboard'})}
 </h2>
 <Select
 aria-labelledby="ranked-leaderboard-heading"
 controlSize="sm"
 value={lbGame}
 onChange={(e) => setLbGame(e.target.value)}
 >
 {games.map((g) => (
 <option key={g.id} value={g.id}>
 {g.name}
 </option>
 ))}
 </Select>
 </div>
 {lbLoading ? (
 <div className="flex justify-center py-8">
 <Spinner size={20} />
 </div>
 ) : lb.length === 0 ? (
 <EmptyState className={lbArrival} icon={Trophy} title={t('no-ranked-players', { defaultValue:'No ranked players yet.'})} />
 ) : (
 <div className={lbArrival}>
 {lb.map((row) => (
 <div
 key={row.user.id}
 className={`flex items-center gap-3 rule-row py-3`}
 >
 <span className="w-5 text-center text-xs font-semibold text-site-text-muted">
 {row.rank}
 </span>
 <UserAvatar user={row.user} />
 <div className="min-w-0 flex-1">
 <p className="truncate text-sm font-semibold text-site-text">
 {row.user.name ||
 row.user.handle ||
 t('player-fallback', { defaultValue:'Player'})}
 </p>
 <p className="flex items-center gap-2 text-xs text-site-text-muted">
 <TierBadge tier={row.tier} />
 {row.wins}W {row.losses}L {row.draws}D
 </p>
 </div>
 <span className="text-sm font-semibold text-site-text">{fmt(row.rating)}</span>
 </div>
 ))}
 </div>
 )}
 </section>
 </div>
 </div>
 );
}

function ReportButtons({
 id,
 busy,
 act,
}: {
 id: string;
 busy: string | null;
 act: (id: string, body: RankedChallengeAction, key: string) => void;
}) {
 const { t } = useTranslation('feed');
 return (
 <div className="flex items-center gap-2">
 <span className="inline-flex items-center gap-2 text-xs text-site-text-muted">
 <Flag className="h-3 w-3"aria-hidden /> {t('report-label', { defaultValue:'report:'})}
 </span>
 <Button
 size="xs"
 variant="default"
 disabled={busy !== null}
 onClick={() => act(id, { action:'report', result:'win'}, `r:${id}`)}
 >
 {t('won', { defaultValue:'Won'})}
 </Button>
 <Button
 size="xs"
 variant="default"
 disabled={busy !== null}
 onClick={() => act(id, { action:'report', result:'loss'}, `r:${id}`)}
 >
 {t('lost', { defaultValue:'Lost'})}
 </Button>
 <Button
 size="xs"
 variant="ghost"
 disabled={busy !== null}
 onClick={() => act(id, { action:'report', result:'draw'}, `r:${id}`)}
 className="text-site-text-muted"
 >
 {t('draw', { defaultValue:'Draw'})}
 </Button>
 </div>
 );
}
