/**
 * `/deadlock`: the RMH Stack. A team sheet, not a dashboard: the page opens on what happened (the window's leader and
 * the stack's record in one sentence), then the roster, the ranked bars, the honours ledger, the duos and the fixtures.
 */
import { useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { StackMemberCard, StackOverview, Summary, WindowKey } from '@features/deadlock/engine/types';
import { MATCH_MODE } from '@features/deadlock/engine/stats';
import {
  leadFigure,
  modeImpactBoard,
  type ImpactInput,
  type ImpactKey,
  type ModeImpactLine,
  type ModeWeights,
} from '@features/deadlock/engine/impact';
import { stackQuery } from './queries';
import { useDlFormat } from './format';
import { Avatar, HeroIcon, RankBadge, useAssets, useHeroName } from './assets';
import { ErrorPanel, FormStrip, Loading, WindowTabs, useIsAdmin, useModeNames, useWindowLabels } from './parts';
import { BriefingPanel } from './Briefing';
import { useSouls } from './useSouls';

export { useIsAdmin } from './parts';

/** The fewest games that make a rate count for the window: one game today is not a win rate for the month. */
function minGames(win: WindowKey): number {
  return win === 'today' ? 1 : win === 'week' ? 3 : 5;
}

export function StackPage() {
  const { t } = useTranslation('deadlock');
  const q = useQuery(stackQuery());
  const [win, setWin] = useState<WindowKey>('week');
  const isAdmin = useIsAdmin();

  return (
    <>
      <p className="dl-kicker">{t('stack-kicker-2', { defaultValue: 'The RMH Stack in Deadlock' })}</p>

      {q.isPending && <Loading rows={2} />}
      {q.isError && <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />}

      {q.data && (
        <>
          <TodayLead overview={q.data} />
          <WeekLead overview={q.data} />

          <div className="dl-section">
            <BriefingPanel overview={q.data} isAdmin={isAdmin} />
          </div>

          {q.data.members.length === 0 ? (
            <section className="dl-section dl-empty">
              <h2>{t('members-empty-title', { defaultValue: 'No one on the stack yet' })}</h2>
              <p>
                {isAdmin ? (
                  <Link to="/deadlock/stack">
                    {t('members-empty-admin-2', { defaultValue: 'Add the first member on the stack page.' })}
                  </Link>
                ) : (
                  t('members-empty', { defaultValue: 'An admin adds the stack’s Steam accounts here.' })
                )}
              </p>
            </section>
          ) : (
            <>
              <div className="dl-section dl-window-bar">
                <p className="dl-label">
                  {t('window-for', { defaultValue: 'The roster, the rankings and the honours below are for' })}
                </p>
                <WindowTabs value={win} onChange={setWin} />
              </div>
              <Roster members={q.data.members} win={win} weights={q.data.impactWeights} isAdmin={isAdmin} />
              <Bars members={q.data.members} win={win} weights={q.data.impactWeights} />
              <Honours members={q.data.members} win={win} />
              <div className="dl-section dl-split">
                <Fixtures overview={q.data} />
                <Duos overview={q.data} />
              </div>
            </>
          )}
        </>
      )}
    </>
  );
}

/* ------------------------------------------------------------------ lead */

/** The stack ranked by impact over a window, at that window's game minimum, each kind of game weighed as set. */
function useImpact(members: StackMemberCard[], win: WindowKey, weights: ModeWeights) {
  return useMemo(() => modeImpactBoard(members, (m) => m.impact[win], weights, minGames(win)), [members, win, weights]);
}

/** A board line's strongest figure, with the kind of game it came from in its words. */
function useLeadFigure() {
  const { t } = useTranslation('deadlock');
  const figure = useImpactFigure();
  const modes = useModeNames();
  return (line: ModeImpactLine<StackMemberCard>, win: WindowKey) => {
    const lf = leadFigure(line, line.item.impact[win]);
    const base = figure(lf.key, lf.input ?? line.item.windows[win]);
    return lf.mode
      ? {
          ...base,
          unit: t('imp-in-mode', { defaultValue: '{{unit}} in {{mode}}', unit: base.unit, mode: modes[lf.mode] }),
        }
      : base;
  };
}

/** A player's strongest figure, as the number and the words after it. */
function useImpactFigure() {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  return (key: ImpactKey | null, s: ImpactInput): { value: string; unit: string } => {
    switch (key) {
      case 'avgAssists':
        return { value: f.dec(s.avgAssists), unit: t('imp-assists', { defaultValue: 'assists a game' }) };
      case 'avgDeaths':
        return {
          value: f.dec(s.avgDeaths),
          unit: t('imp-deaths', { defaultValue: 'deaths a game, the stack’s fewest' }),
        };
      case 'soulsPerMin':
        return { value: f.int(s.soulsPerMin), unit: t('imp-souls', { defaultValue: 'souls a minute' }) };
      case 'damagePerMin':
        return { value: f.int(s.damagePerMin), unit: t('imp-damage', { defaultValue: 'hero damage a minute' }) };
      case 'healingPerMin':
        return { value: f.int(s.healingPerMin), unit: t('imp-healing', { defaultValue: 'healing a minute' }) };
      case 'objDamagePerMin':
        return {
          value: f.int(s.objDamagePerMin),
          unit: t('imp-objectives', { defaultValue: 'objective damage a minute' }),
        };
      case 'winRate':
        return { value: f.pct(s.winRate), unit: t('imp-winrate', { defaultValue: 'of their games won' }) };
      default:
        return { value: f.dec(s.avgKills), unit: t('imp-kills', { defaultValue: 'kills a game' }) };
    }
  };
}

/** A hand-drawn ember stroke under the number that matters. Drawn once on arrival; still under the Still setting. */
function Scrawl() {
  return (
    <svg className="dl-scrawl" viewBox="0 0 220 24" preserveAspectRatio="none" aria-hidden="true">
      <path d="M3 15c30-6 64-9 101-8 37 1 70 3 110-3M18 20c42-5 97-6 150-2" />
    </svg>
  );
}

function HeroPortrait({ heroId, size }: { heroId: number | null; size: 'md' | 'lg' }) {
  const assets = useAssets();
  const card = heroId ? assets.heroes[heroId]?.card : null;
  if (!card) return null;
  return (
    <span className={size === 'lg' ? 'dl-portrait dl-portrait--lg' : 'dl-portrait'}>
      <img src={card} alt="" width={210} height={285} decoding="async" />
    </span>
  );
}

/** Today's leader, on top: the stack plays most evenings, so the page turns over every day. */
function TodayLead({ overview }: { overview: StackOverview }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const assets = useAssets();
  const heroName = useHeroName();
  const leadFigure = useLeadFigure();
  const board = useImpact(overview.members, 'today', overview.impactWeights);
  const s = overview.totals.today;
  const top = board[0];
  const leader = top?.item;
  const heroId = leader?.topHeroes[0]?.heroId ?? null;
  const hero = heroId ? assets.heroes[heroId] : undefined;
  const fig = top ? leadFigure(top, 'today') : null;
  const leadRef = useRef<HTMLElement>(null);
  const soulsRef = useRef<HTMLDivElement>(null);
  useSouls(leadRef, soulsRef);

  return (
    <section ref={leadRef} className="dl-lead dl-rise" aria-labelledby="dl-lead-title">
      {hero?.bg && <img className="dl-lead__bg" src={hero.bg} alt="" width={1280} height={723} decoding="async" />}
      <div className="dl-lead__souls" ref={soulsRef} aria-hidden="true" />
      <div className="dl-lead__text">
        <h1 className="dl-title" id="dl-lead-title">
          {leader
            ? board.length > 1
              ? t('lead-today', { defaultValue: '{{name}} led the stack today', name: leader.identity.name })
              : t('lead-today-alone', {
                  defaultValue: '{{name}} carried the flag alone today',
                  name: leader.identity.name,
                })
            : t('lead-today-none', { defaultValue: 'No games today yet' })}
        </h1>
        {fig && top && (
          <p className="dl-lead__stat">
            <span className="dl-lead__figure">
              {fig.value}
              <Scrawl />
            </span>{' '}
            <span className="dl-lead__unit">{fig.unit}</span>
            {board.length > 1 && (
              <span className="dl-lead__impact">
                {t('lead-impact', { defaultValue: 'Impact {{n}}', n: top.rating })}
              </span>
            )}
          </p>
        )}
        <p className="dl-lead__line">
          {s.matches > 0
            ? t('lead-line-today-2', {
                defaultValue: 'The stack is {{w}}-{{l}} today, with {{k}} kills, {{d}} deaths and {{a}} assists.',
                w: f.int(s.wins),
                l: f.int(s.losses),
                k: f.int(s.kills),
                d: f.int(s.deaths),
                a: f.int(s.assists),
              })
            : t('lead-line-quiet', {
                defaultValue: 'The week so far is below. Today’s leader appears after the first game.',
              })}
        </p>
        {s.matches > 0 && (
          <dl className="dl-tally">
            <div>
              <dt>{t('fig-winrate', { defaultValue: 'Win rate' })}</dt>
              <dd className="dl-tally__lead">{f.pct(s.winRate, 1)}</dd>
            </div>
            <div>
              <dt>{t('fig-kda', { defaultValue: 'KDA' })}</dt>
              <dd>{f.dec(s.kda, 2)}</dd>
            </div>
            <div>
              <dt>{t('fig-souls', { defaultValue: 'Souls a minute' })}</dt>
              <dd className="dl-tally__souls">{f.int(s.soulsPerMin)}</dd>
            </div>
            <div>
              <dt>{t('fig-hours-played', { defaultValue: 'Hours played' })}</dt>
              <dd>{f.hours(s.timePlayedS)}</dd>
            </div>
          </dl>
        )}
      </div>
      {leader && heroId && hero?.card && (
        <figure className="dl-lead__art">
          <HeroPortrait heroId={heroId} size="lg" />
          <figcaption>
            {hero.nameArt && <img className="dl-lead__name" src={hero.nameArt} alt="" height={30} decoding="async" />}
            {t('lead-art', {
              defaultValue: '{{name}} on {{hero}}, their most played',
              name: leader.identity.name,
              hero: heroName(heroId),
            })}
          </figcaption>
        </figure>
      )}
    </section>
  );
}

/** The week's leader and the next two, under today's. */
function WeekLead({ overview }: { overview: StackOverview }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const leadFigure = useLeadFigure();
  const board = useImpact(overview.members, 'week', overview.impactWeights);
  const s = overview.totals.week;
  const top = board[0];
  if (!top) return null;
  const leader = top.item;
  const ls = top.record;
  const fig = leadFigure(top, 'week');
  const next = board.slice(1, 3);
  return (
    <section className="dl-week-lead dl-rise" style={{ ['--i' as string]: 1 }} aria-labelledby="dl-week-lead">
      <HeroPortrait heroId={leader.topHeroes[0]?.heroId ?? null} size="md" />
      <div className="dl-week-lead__text">
        <p className="dl-kicker">{t('week-kicker', { defaultValue: 'Leading the week' })}</p>
        <h2 className="dl-week-lead__name" id="dl-week-lead">
          <Link to="/deadlock/player/$accountId" params={{ accountId: String(leader.identity.accountId) }}>
            {leader.identity.name}
          </Link>
        </h2>
        <p className="dl-week-lead__line">
          {t('week-line', {
            defaultValue: '{{value}} {{unit}}, {{w}} and {{l}} over {{n}} games, impact {{r}}.',
            value: fig.value,
            unit: fig.unit,
            w: f.int(ls.wins),
            l: f.int(ls.losses),
            n: f.int(ls.matches),
            r: top.rating,
          })}
          {next.length > 0 &&
            ' ' +
              t('week-next', {
                defaultValue: 'Then {{names}}.',
                names: next.map((l) => `${l.item.identity.name} (${l.rating})`).join(', '),
              })}
        </p>
      </div>
      <dl className="dl-week-lead__tally">
        <div>
          <dt>{t('week-record', { defaultValue: 'The stack this week' })}</dt>
          <dd>
            {f.int(s.wins)}-{f.int(s.losses)} <small>{s.matches ? f.pct(s.winRate) : ''}</small>
          </dd>
        </div>
        <div>
          <dt>{t('fig-party-30', { defaultValue: 'Queued together, 30 days' })}</dt>
          <dd>
            {f.int(overview.partyMatches)}
            {overview.partyMatches > 0 && (
              <small>
                {t('fig-party-won', {
                  defaultValue: '{{pct}} won',
                  pct: f.pct(overview.partyWins / overview.partyMatches),
                })}
              </small>
            )}
          </dd>
        </div>
      </dl>
    </section>
  );
}

/* ------------------------------------------------------------------ roster */

function Roster({
  members,
  win,
  weights,
  isAdmin,
}: {
  members: StackMemberCard[];
  win: WindowKey;
  weights: ModeWeights;
  isAdmin: boolean;
}) {
  const { t } = useTranslation('deadlock');
  const labels = useWindowLabels();
  const board = useImpact(members, win, weights);
  const ratings = useMemo(() => new Map(board.map((l) => [l.item.identity.accountId, l.rating])), [board]);
  const sorted = useMemo(
    () =>
      [...members].sort(
        (a, b) => b.windows[win].matches - a.windows[win].matches || (b.lastMatchAt ?? 0) - (a.lastMatchAt ?? 0),
      ),
    [members, win],
  );
  return (
    <section className="dl-section" aria-labelledby="dl-roster">
      <h2 className="dl-h2" id="dl-roster">
        {t('roster-title', { defaultValue: 'The roster' })}
        <small>
          {t('roster-sub', {
            defaultValue: '{{n}} warriors, {{window}}, most games first',
            n: members.length,
            window: labels[win],
          })}
        </small>
        <Link className="dl-h2__link" to="/deadlock/stack">
          {isAdmin
            ? t('roster-edit', { defaultValue: 'Edit the stack' })
            : t('roster-profiles', { defaultValue: 'Profiles' })}
        </Link>
      </h2>
      <ol className="dl-roster">
        {sorted.map((m) => (
          <RosterRow
            key={m.identity.accountId}
            member={m}
            win={win}
            rating={ratings.get(m.identity.accountId) ?? null}
          />
        ))}
      </ol>
    </section>
  );
}

function RosterRow({ member, win, rating }: { member: StackMemberCard; win: WindowKey; rating: number | null }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const assets = useAssets();
  const heroName = useHeroName();
  const id = member.identity;
  const s = member.windows[win];
  const top = member.topHeroes[0]?.heroId;
  const art = top ? assets.heroes[top]?.card : null;
  const moved = member.rankWeekAgo && id.rankBadge ? id.rankBadge - member.rankWeekAgo : 0;
  return (
    <li className="dl-roster__row">
      <div className="dl-roster__art" aria-hidden="true">
        <span className="dl-portrait">
          {art ? (
            <img src={art} alt="" width={72} height={98} loading="lazy" decoding="async" />
          ) : (
            <Avatar src={id.avatar} name={id.name} size="lg" />
          )}
        </span>
      </div>
      <div className="dl-roster__who">
        <Link className="dl-roster__name" to="/deadlock/player/$accountId" params={{ accountId: String(id.accountId) }}>
          {art && <Avatar src={id.avatar} name={id.name} size="sm" />}
          {id.name}
        </Link>
        {id.nickname && <p className="dl-roster__callsign">{id.nickname}</p>}
        <div className="dl-roster__meta">
          <RankBadge badge={id.rankBadge} />
          {moved !== 0 && (
            <span className={moved > 0 ? 'dl-move dl-move--up' : 'dl-move dl-move--down'}>
              {moved > 0
                ? t('rank-up-2', { defaultValue: 'Up this week' })
                : t('rank-down-2', { defaultValue: 'Down this week' })}
            </span>
          )}
          {top && <span>{t('roster-main', { defaultValue: 'Mostly {{hero}}', hero: heroName(top) })}</span>}
        </div>
        <FormStrip form={member.form} />
      </div>
      <dl className="dl-roster__stats dl-swap" key={win}>
        <div>
          <dt>{t('col-impact', { defaultValue: 'Impact' })}</dt>
          <dd className="dl-roster__impact">{rating ?? '-'}</dd>
        </div>
        <div className="dl-roster__record">
          <dt>{t('col-record', { defaultValue: 'Record' })}</dt>
          <dd>
            {s.matches ? `${f.int(s.wins)}-${f.int(s.losses)}` : '-'}
            {s.matches > 0 && <small>{f.pct(s.winRate)}</small>}
          </dd>
        </div>
        <div>
          <dt>{t('fig-kda', { defaultValue: 'KDA' })}</dt>
          <dd>{s.matches ? f.dec(s.kda, 2) : '-'}</dd>
        </div>
        <div>
          <dt>{t('col-kda-avg-2', { defaultValue: 'K / D / A a game' })}</dt>
          <dd>{s.matches ? `${f.dec(s.avgKills)} / ${f.dec(s.avgDeaths)} / ${f.dec(s.avgAssists)}` : '-'}</dd>
        </div>
        <div>
          <dt>{t('fig-souls', { defaultValue: 'Souls a minute' })}</dt>
          <dd>{s.matches ? f.int(s.soulsPerMin) : '-'}</dd>
        </div>
      </dl>
      <p className="dl-roster__last">
        {member.lastMatchAt
          ? t('card-last', { defaultValue: 'Last game {{when}}', when: f.relative(member.lastMatchAt) })
          : t('card-never', { defaultValue: 'No games stored yet' })}
      </p>
    </li>
  );
}

/* ------------------------------------------------------------------ ranked bars */

type BarKey = 'impact' | 'winRate' | 'kda' | 'avgKills' | 'avgAssists' | 'soulsPerMin' | 'damagePerMin' | 'matches';

function Bars({ members, win, weights }: { members: StackMemberCard[]; win: WindowKey; weights: ModeWeights }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const labels = useWindowLabels();
  const [key, setKey] = useState<BarKey>('impact');
  const board = useImpact(members, win, weights);
  const ratings = useMemo(() => new Map(board.map((l) => [l.item.identity.accountId, l.rating])), [board]);
  const modeNames = useModeNames();
  const [table, setTable] = useState(false);
  const min = key === 'matches' ? 1 : minGames(win);
  const metrics: { key: BarKey; label: string; fmt: (n: number) => string; enough: (s: Summary) => boolean }[] = [
    {
      key: 'impact',
      label: t('bar-impact', { defaultValue: 'Impact' }),
      fmt: (n) => f.int(n),
      enough: (s) => s.matches >= min,
    },
    {
      key: 'winRate',
      label: t('bar-winrate', { defaultValue: 'Win rate' }),
      fmt: (n) => f.pct(n, 1),
      enough: (s) => s.matches >= min,
    },
    {
      key: 'kda',
      label: t('bar-kda', { defaultValue: 'KDA' }),
      fmt: (n) => f.dec(n, 2),
      enough: (s) => s.matches >= min,
    },
    {
      key: 'avgKills',
      label: t('bar-kills', { defaultValue: 'Kills a game' }),
      fmt: (n) => f.dec(n),
      enough: (s) => s.matches >= min,
    },
    {
      key: 'avgAssists',
      label: t('bar-assists', { defaultValue: 'Assists a game' }),
      fmt: (n) => f.dec(n),
      enough: (s) => s.matches >= min,
    },
    {
      key: 'soulsPerMin',
      label: t('bar-souls', { defaultValue: 'Souls a minute' }),
      fmt: (n) => f.int(n),
      enough: (s) => s.matches >= min,
    },
    {
      key: 'damagePerMin',
      label: t('bar-damage', { defaultValue: 'Damage a minute' }),
      fmt: (n) => f.int(n),
      enough: (s) => s.detailMatches >= Math.min(min, 2),
    },
    {
      key: 'matches',
      label: t('bar-games', { defaultValue: 'Games' }),
      fmt: (n) => f.int(n),
      enough: (s) => s.matches > 0,
    },
  ];
  const metric = metrics.find((m) => m.key === key)!;
  const valueOf = (m: StackMemberCard) =>
    key === 'impact' ? (ratings.get(m.identity.accountId) ?? 0) : (m.windows[win][key] as number);
  // Impact counts every kind of game it weighs, so who has enough is the board's own say.
  const enough = (m: StackMemberCard) =>
    key === 'impact' ? ratings.has(m.identity.accountId) : metric.enough(m.windows[win]);
  const ranked = members.filter(enough).sort((a, b) => valueOf(b) - valueOf(a));
  const benched = members.filter((m) => !enough(m));
  const values = ranked.map(valueOf);
  // Impact is a rating out of 100, so its bars are drawn on that scale; every other figure on the leader's.
  const max = key === 'impact' ? 100 : Math.max(...values, 0) || 1;
  const sortedVals = [...values].sort((a, b) => a - b);
  const median = sortedVals.length
    ? sortedVals.length % 2
      ? sortedVals[(sortedVals.length - 1) / 2]!
      : (sortedVals[sortedVals.length / 2 - 1]! + sortedVals[sortedVals.length / 2]!) / 2
    : 0;

  return (
    <section className="dl-section" aria-labelledby="dl-bars">
      <h2 className="dl-h2" id="dl-bars">
        {t('bars-title', { defaultValue: 'Who is ahead' })}
        <small>{labels[win]}</small>
      </h2>
      <div className="dl-chips" role="group" aria-label={t('bars-metric', { defaultValue: 'Rank by' })}>
        {metrics.map((m) => (
          <button
            key={m.key}
            type="button"
            className="dl-chip"
            aria-pressed={m.key === key}
            onClick={() => setKey(m.key)}
          >
            {m.label}
          </button>
        ))}
      </div>
      {key === 'impact' && (
        <p className="dl-muted dl-impact-note">
          {t('impact-weights-note', {
            defaultValue:
              'Impact weighs {{ranked}} games ×{{rw}}, {{unranked}} ×{{uw}} and {{brawl}} ×{{bw}}, each compared only with games of its kind.',
            ranked: modeNames.ranked,
            unranked: modeNames.unranked,
            brawl: modeNames.brawl,
            rw: f.dec(weights.ranked, 2),
            uw: f.dec(weights.unranked, 2),
            bw: f.dec(weights.brawl, 2),
          })}
        </p>
      )}
      {ranked.length === 0 ? (
        <p className="dl-muted">
          {t('bars-empty', { defaultValue: 'Nobody has played enough games in this window yet.' })}
        </p>
      ) : (
        <figure className="dl-bars" key={`${key}-${win}`}>
          <figcaption className="dl-visually-hidden">
            {t('bars-caption', {
              defaultValue: 'The stack ranked by {{metric}}, {{window}}. {{name}} leads with {{value}}.',
              metric: metric.label,
              window: labels[win],
              name: ranked[0]!.identity.name,
              value: metric.fmt(values[0]!),
            })}
          </figcaption>
          <ol>
            {ranked.map((m, i) => {
              const v = valueOf(m);
              return (
                <li key={m.identity.accountId} className={i === 0 ? 'dl-bars__row dl-bars__row--lead' : 'dl-bars__row'}>
                  <Link
                    className="dl-bars__name"
                    to="/deadlock/player/$accountId"
                    params={{ accountId: String(m.identity.accountId) }}
                  >
                    {m.identity.name}
                  </Link>
                  <span className="dl-bars__track" aria-hidden="true">
                    <i style={{ inlineSize: `${(v / max) * 100}%` }} />
                    {ranked.length > 2 && (
                      <b className="dl-bars__median" style={{ insetInlineStart: `${(median / max) * 100}%` }} />
                    )}
                  </span>
                  <span className="dl-bars__value">{metric.fmt(v)}</span>
                </li>
              );
            })}
          </ol>
          {ranked.length > 2 && (
            <p className="dl-bars__note">
              {t('bars-median', {
                defaultValue: 'The dashed line is the stack median, {{value}}.',
                value: metric.fmt(median),
              })}
              {benched.length > 0 &&
                ' ' +
                  t('bars-benched', {
                    defaultValue: 'Not ranked, too few games: {{names}}.',
                    names: benched.map((m) => m.identity.name).join(', '),
                  })}
            </p>
          )}
        </figure>
      )}
      <button
        type="button"
        className="dl-btn dl-btn--quiet dl-btn--sm"
        aria-expanded={table}
        onClick={() => setTable((v) => !v)}
      >
        {table
          ? t('bars-hide-table', { defaultValue: 'Hide every column' })
          : t('bars-show-table', { defaultValue: 'Every column, as a table' })}
      </button>
      {table && <FullTable members={members} win={win} />}
    </section>
  );
}

type SortKey =
  | 'matches'
  | 'winRate'
  | 'kda'
  | 'avgKills'
  | 'avgDeaths'
  | 'avgAssists'
  | 'soulsPerMin'
  | 'lastHitsPerMin'
  | 'damagePerMin'
  | 'healingPerMin'
  | 'accuracy'
  | 'mvps'
  | 'longestWinStreak';

function FullTable({ members, win }: { members: StackMemberCard[]; win: WindowKey }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const [sort, setSort] = useState<SortKey>('winRate');
  const cols: { key: SortKey; label: string; fmt: (s: Summary) => string; title?: string }[] = [
    { key: 'matches', label: t('col-games', { defaultValue: 'Games' }), fmt: (s) => f.int(s.matches) },
    {
      key: 'winRate',
      label: t('col-winrate', { defaultValue: 'Win %' }),
      fmt: (s) => (s.matches ? f.pct(s.winRate, 1) : '-'),
    },
    { key: 'kda', label: t('col-kda', { defaultValue: 'KDA' }), fmt: (s) => (s.matches ? f.dec(s.kda, 2) : '-') },
    {
      key: 'avgKills',
      label: t('col-k', { defaultValue: 'K' }),
      fmt: (s) => f.dec(s.avgKills),
      title: t('col-k-title', { defaultValue: 'Kills a game' }),
    },
    {
      key: 'avgDeaths',
      label: t('col-d', { defaultValue: 'D' }),
      fmt: (s) => f.dec(s.avgDeaths),
      title: t('col-d-title', { defaultValue: 'Deaths a game' }),
    },
    {
      key: 'avgAssists',
      label: t('col-a', { defaultValue: 'A' }),
      fmt: (s) => f.dec(s.avgAssists),
      title: t('col-a-title', { defaultValue: 'Assists a game' }),
    },
    { key: 'soulsPerMin', label: t('col-souls', { defaultValue: 'Souls/m' }), fmt: (s) => f.int(s.soulsPerMin) },
    {
      key: 'lastHitsPerMin',
      label: t('col-lh', { defaultValue: 'LH/m' }),
      fmt: (s) => f.dec(s.lastHitsPerMin, 2),
      title: t('col-lh-title', { defaultValue: 'Last hits a minute' }),
    },
    {
      key: 'damagePerMin',
      label: t('col-dmg', { defaultValue: 'Dmg/m' }),
      fmt: (s) => (s.detailMatches ? f.int(s.damagePerMin) : '-'),
      title: t('col-dmg-title', { defaultValue: 'Hero damage a minute, over games with full detail' }),
    },
    {
      key: 'healingPerMin',
      label: t('col-heal', { defaultValue: 'Heal/m' }),
      fmt: (s) => (s.detailMatches ? f.int(s.healingPerMin) : '-'),
    },
    {
      key: 'accuracy',
      label: t('col-acc', { defaultValue: 'Acc' }),
      fmt: (s) => (s.detailMatches ? f.pct(s.accuracy) : '-'),
      title: t('col-acc-title', { defaultValue: 'Shots that hit' }),
    },
    { key: 'mvps', label: t('col-mvp', { defaultValue: 'MVP' }), fmt: (s) => f.int(s.mvps) },
    {
      key: 'longestWinStreak',
      label: t('col-streak', { defaultValue: 'Best run' }),
      fmt: (s) => f.int(s.longestWinStreak),
      title: t('col-streak-title', { defaultValue: 'Longest win streak' }),
    },
  ];
  const rows = useMemo(() => {
    const list = [...members];
    const lowerIsBetter = sort === 'avgDeaths';
    list.sort((a, b) => {
      const sa = a.windows[win];
      const sb = b.windows[win];
      if (!sa.matches !== !sb.matches) return sa.matches ? -1 : 1;
      const d = (sb[sort] as number) - (sa[sort] as number);
      return lowerIsBetter ? -d : d;
    });
    return list;
  }, [members, win, sort]);
  return (
    <div className="dl-table-wrap" style={{ marginTop: 14 }}>
      <table className="dl-table">
        <caption className="dl-visually-hidden">
          {t('board-caption', {
            defaultValue: 'The stack ranked by the chosen column. Choose a column heading to sort by it.',
          })}
        </caption>
        <thead>
          <tr>
            <th scope="col">{t('col-player', { defaultValue: 'Player' })}</th>
            {cols.map((c) => (
              <th
                key={c.key}
                scope="col"
                title={c.title}
                aria-sort={sort === c.key ? (c.key === 'avgDeaths' ? 'ascending' : 'descending') : undefined}
              >
                <button type="button" className="dl-sort" aria-pressed={sort === c.key} onClick={() => setSort(c.key)}>
                  {c.label}
                </button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((m) => (
            <tr key={m.identity.accountId}>
              <td>
                <Link
                  className="dl-who"
                  to="/deadlock/player/$accountId"
                  params={{ accountId: String(m.identity.accountId) }}
                >
                  <Avatar src={m.identity.avatar} name={m.identity.name} size="sm" />
                  {m.identity.name}
                </Link>
              </td>
              {cols.map((c) => (
                <td key={c.key} className="dl-num">
                  {c.fmt(m.windows[win])}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/* ------------------------------------------------------------------ honours */

function Honours({ members, win }: { members: StackMemberCard[]; win: WindowKey }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const labels = useWindowLabels();
  const min = minGames(win);
  const pick = (score: (s: Summary) => number, enough: (s: Summary) => boolean = (s) => s.matches >= min) => {
    let best: StackMemberCard | null = null;
    for (const m of members) {
      const s = m.windows[win];
      if (!enough(s) || score(s) <= 0) continue;
      if (!best || score(s) > score(best.windows[win])) best = m;
    }
    return best;
  };
  const awards: { key: string; title: string; who: StackMemberCard | null; value: (s: Summary) => string }[] = [
    {
      key: 'kills',
      title: t('award-kills', { defaultValue: 'Top gun' }),
      who: pick(
        (s) => s.kills,
        (s) => s.matches > 0,
      ),
      value: (s) => t('award-kills-v', { defaultValue: '{{n}} kills', n: f.int(s.kills) }),
    },
    {
      key: 'kda',
      title: t('award-kda', { defaultValue: 'Maximum lethality' }),
      who: pick((s) => s.kda),
      value: (s) => t('award-kda-v', { defaultValue: '{{n}} KDA', n: f.dec(s.kda, 2) }),
    },
    {
      key: 'assists',
      title: t('award-assists', { defaultValue: 'Wingman' }),
      who: pick(
        (s) => s.assists,
        (s) => s.matches > 0,
      ),
      value: (s) => t('award-assists-v', { defaultValue: '{{n}} assists', n: f.int(s.assists) }),
    },
    {
      key: 'souls',
      title: t('award-souls', { defaultValue: 'Soul reaper' }),
      who: pick((s) => s.soulsPerMin),
      value: (s) => t('award-souls-v', { defaultValue: '{{n}} souls a minute', n: f.int(s.soulsPerMin) }),
    },
    {
      key: 'damage',
      title: t('award-damage', { defaultValue: 'Heavy artillery' }),
      who: pick(
        (s) => s.damagePerMin,
        (s) => s.detailMatches >= Math.min(min, 2),
      ),
      value: (s) => t('award-damage-v', { defaultValue: '{{n}} damage a minute', n: f.int(s.damagePerMin) }),
    },
    {
      key: 'grind',
      title: t('award-grind', { defaultValue: 'Never off duty' }),
      who: pick(
        (s) => s.matches,
        (s) => s.matches > 0,
      ),
      value: (s) => t('award-grind-v', { defaultValue: '{{n}} games', n: f.int(s.matches) }),
    },
    {
      key: 'best',
      title: t('award-best', { defaultValue: 'Single-game legend' }),
      who: pick(
        (s) => s.bestKills?.value ?? 0,
        (s) => s.matches > 0,
      ),
      value: (s) =>
        t('award-best-v', {
          defaultValue: '{{n}} kills on {{hero}}',
          n: f.int(s.bestKills?.value ?? 0),
          hero: heroName(s.bestKills?.heroId ?? 0),
        }),
    },
    {
      key: 'deaths',
      title: t('award-deaths', { defaultValue: 'Most sacrificed' }),
      who: pick((s) => s.avgDeaths),
      value: (s) => t('award-deaths-v', { defaultValue: '{{n}} deaths a game', n: f.dec(s.avgDeaths) }),
    },
  ];
  const given = awards.filter((a) => a.who);
  if (!given.length) return null;
  return (
    <section className="dl-section" aria-labelledby="dl-honours">
      <h2 className="dl-h2" id="dl-honours">
        {t('honours-title', { defaultValue: 'Honours' })}
        <small>{labels[win]}</small>
      </h2>
      <dl className="dl-ledger">
        {given.map((a) => (
          <div key={a.key} className="dl-ledger__row">
            <dt>{a.title}</dt>
            <dd>
              <Link to="/deadlock/player/$accountId" params={{ accountId: String(a.who!.identity.accountId) }}>
                {a.who!.identity.name}
              </Link>
              <span>{a.value(a.who!.windows[win])}</span>
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

/* ------------------------------------------------------------------ duos and fixtures */

function useNames(overview: StackOverview) {
  return useMemo(() => new Map(overview.members.map((m) => [m.identity.accountId, m.identity])), [overview]);
}

function Duos({ overview }: { overview: StackOverview }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const names = useNames(overview);
  return (
    <section aria-labelledby="dl-duos">
      <h2 className="dl-h2" id="dl-duos">
        {t('duos-title', { defaultValue: 'Duos' })}
        <small>{t('duos-sub', { defaultValue: 'Same team, 30 days' })}</small>
      </h2>
      {overview.duos.length === 0 ? (
        <p className="dl-muted">{t('duos-empty', { defaultValue: 'No games together in the last 30 days.' })}</p>
      ) : (
        <ol className="dl-duos">
          {overview.duos.slice(0, 10).map((d) => (
            <li key={`${d.a}-${d.b}`}>
              <span className="dl-duos__pair">
                {names.get(d.a)?.name ?? d.a} <span className="dl-muted">{t('duos-and', { defaultValue: 'and' })}</span>{' '}
                {names.get(d.b)?.name ?? d.b}
              </span>
              <span className="dl-duos__rec">
                {t('duos-record', { defaultValue: '{{w}}-{{l}}', w: f.int(d.wins), l: f.int(d.matches - d.wins) })}
              </span>
              <span className={d.wins / d.matches >= 0.5 ? 'dl-duos__pct dl-win' : 'dl-duos__pct dl-loss'}>
                {f.pct(d.wins / d.matches)}
              </span>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

export function useModeLabel() {
  const { t } = useTranslation('deadlock');
  return (mode: number) => {
    switch (mode) {
      case MATCH_MODE.ranked:
        return t('mode-ranked', { defaultValue: 'Ranked' });
      case MATCH_MODE.unranked:
        return t('mode-unranked', { defaultValue: 'Unranked' });
      case MATCH_MODE.privateLobby:
        return t('mode-private', { defaultValue: 'Private lobby' });
      case MATCH_MODE.coopBot:
        return t('mode-bots', { defaultValue: 'Bots' });
      case MATCH_MODE.placement:
        return t('mode-placement', { defaultValue: 'Placement' });
      case MATCH_MODE.heroLabs:
        return t('mode-labs', { defaultValue: 'Hero Labs' });
      default:
        return t('mode-other', { defaultValue: 'Other' });
    }
  };
}

function Fixtures({ overview }: { overview: StackOverview }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const names = useNames(overview);
  const modeLabel = useModeLabel();
  return (
    <section aria-labelledby="dl-fixtures">
      <h2 className="dl-h2" id="dl-fixtures">
        {t('fixtures-title', { defaultValue: 'Latest games' })}
      </h2>
      {overview.feed.length === 0 ? (
        <p className="dl-muted">{t('feed-empty', { defaultValue: 'No games stored yet.' })}</p>
      ) : (
        <ol className="dl-fixtures">
          {overview.feed.slice(0, 12).map((m) => {
            const wins = m.players.filter((p) => p.won).length;
            const tone = wins === m.players.length ? 'w' : wins === 0 ? 'l' : 'mixed';
            return (
              <li key={m.matchId} className={`dl-fixture dl-fixture--${tone}`}>
                <Link
                  className="dl-fixture__link"
                  to="/deadlock/match/$matchId"
                  params={{ matchId: String(m.matchId) }}
                >
                  <span className="dl-fixture__result">
                    {tone === 'w'
                      ? t('result-win', { defaultValue: 'Victory' })
                      : tone === 'l'
                        ? t('result-loss', { defaultValue: 'Defeat' })
                        : t('result-split', { defaultValue: 'Split' })}
                  </span>
                  <span className="dl-fixture__who">
                    {m.players.map((p) => (
                      <span key={p.accountId} className="dl-fixture__player">
                        <HeroIcon heroId={p.heroId} size="sm" />
                        {names.get(p.accountId)?.name ?? p.accountId}
                        <span className="dl-muted dl-num">
                          {p.kills}/{p.deaths}/{p.assists}
                        </span>
                      </span>
                    ))}
                  </span>
                  <span className="dl-fixture__meta">
                    {modeLabel(m.matchMode)}, {f.clock(m.durationS)}
                    <br />
                    {f.relative(m.startedAt)}
                  </span>
                </Link>
              </li>
            );
          })}
        </ol>
      )}
    </section>
  );
}
