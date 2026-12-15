/**
 * One match's scoreboard: both teams, every player's line and final build, stack members marked.
 */
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { MatchBoard } from '@features/deadlock/engine/types';
import { HeroIcon, RankBadge, useAssets, useHeroName } from './assets';
import { useDlFormat } from './format';
import { ErrorPanel, Loading } from './parts';
import { matchQuery } from './queries';
import { useModeLabel } from './StackPage';

export function MatchPage({ matchId }: { matchId: string }) {
  const { t } = useTranslation('deadlock');
  const q = useQuery(matchQuery(matchId));
  if (q.isPending)
    return <Loading rows={2} label={t('match-loading', { defaultValue: 'Reading the after-action report' })} />;
  if (q.isError) return <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />;
  return <Board board={q.data} />;
}

function Board({ board }: { board: MatchBoard }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const modeLabel = useModeLabel();
  const stack = board.players.filter((p) => p.isStack);
  const stackWon = stack.length > 0 && stack.every((p) => p.team === board.winningTeam);
  const stackLost = stack.length > 0 && stack.every((p) => p.team !== board.winningTeam);
  return (
    <>
      <section className="dl-hero dl-rise" aria-labelledby="dl-match-title">
        <p className="dl-kicker">{t('match-kicker', { defaultValue: 'After-action report' })}</p>
        <h1 className="dl-title" id="dl-match-title">
          {t('match-title', { defaultValue: 'Match {{id}}', id: board.matchId })}
        </h1>
        <p className="dl-lede">
          {t('match-lede', {
            defaultValue: '{{mode}}, {{length}} long, played {{when}}.',
            mode: modeLabel(board.matchMode),
            length: f.clock(board.durationS),
            when: f.dateTime(board.startedAt),
          })}{' '}
          {stackWon && (
            <span className="dl-win">{t('match-stack-won', { defaultValue: 'The stack took this one.' })}</span>
          )}
          {stackLost && (
            <span className="dl-loss">{t('match-stack-lost', { defaultValue: 'The stack fell in this one.' })}</span>
          )}
        </p>
      </section>
      <div className="dl-section" style={{ display: 'grid', gap: 18 }}>
        {[0, 1].map((team) => (
          <TeamTable key={team} board={board} team={team} />
        ))}
      </div>
      <p className="dl-muted" style={{ fontSize: 13, marginTop: 14 }}>
        {t('match-items-note', { defaultValue: 'Items are the final build, without anything sold along the way.' })}
      </p>
    </>
  );
}

function TeamTable({ board, team }: { board: MatchBoard; team: number }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const assets = useAssets();
  const players = board.players.filter((p) => p.team === team).sort((a, b) => b.netWorth - a.netWorth);
  const won = board.winningTeam === team;
  const souls = players.reduce((n, p) => n + p.netWorth, 0);
  const kills = players.reduce((n, p) => n + p.kills, 0);
  const name =
    team === 0
      ? t('team-amber', { defaultValue: 'The Hidden King' })
      : t('team-sapphire', { defaultValue: 'The Archmother' });
  const headId = `dl-team-${team}`;
  return (
    <section
      className={team === 0 ? 'dl-panel dl-team' : 'dl-panel dl-team dl-team--sapphire'}
      aria-labelledby={headId}
    >
      <div className="dl-team__head">
        <h2 className="dl-team__name" id={headId} style={{ margin: 0 }}>
          {name}{' '}
          <span className={won ? 'dl-result dl-result--w' : 'dl-result dl-result--l'}>
            {won ? t('result-win', { defaultValue: 'Victory' }) : t('result-loss', { defaultValue: 'Defeat' })}
          </span>
        </h2>
        <span className="dl-muted" style={{ display: 'inline-flex', gap: 10, alignItems: 'center' }}>
          {board.teamBadges[team] != null && <RankBadge badge={board.teamBadges[team]} />}
          {t('team-totals', { defaultValue: '{{k}} kills, {{s}} souls', k: f.int(kills), s: f.compact(souls) })}
        </span>
      </div>
      <div className="dl-table-wrap">
        <table className="dl-table">
          <caption className="dl-visually-hidden">
            {t('team-caption', { defaultValue: '{{team}} scoreboard, by souls.', team: name })}
          </caption>
          <thead>
            <tr>
              <th scope="col">{t('col-player', { defaultValue: 'Player' })}</th>
              <th scope="col">{t('col-level', { defaultValue: 'Lvl' })}</th>
              <th scope="col">{t('col-kda-raw', { defaultValue: 'K / D / A' })}</th>
              <th scope="col">{t('col-souls-total', { defaultValue: 'Souls' })}</th>
              <th scope="col">{t('col-lh-dn', { defaultValue: 'LH / DN' })}</th>
              <th scope="col">{t('col-dmg-total', { defaultValue: 'Damage' })}</th>
              <th scope="col">{t('col-obj', { defaultValue: 'Objectives' })}</th>
              <th scope="col">{t('col-heal-total', { defaultValue: 'Healing' })}</th>
              <th scope="col">{t('col-taken', { defaultValue: 'Taken' })}</th>
              <th scope="col">{t('col-acc', { defaultValue: 'Acc' })}</th>
              <th scope="col">{t('col-items', { defaultValue: 'Build' })}</th>
            </tr>
          </thead>
          <tbody>
            {players.map((p) => {
              const label = p.name ?? t('player-unknown', { defaultValue: 'Account {{id}}', id: p.accountId });
              return (
                <tr key={p.accountId} className={p.isStack ? 'dl-row--stack' : undefined}>
                  <td>
                    <Link
                      className="dl-who"
                      to="/deadlock/player/$accountId"
                      params={{ accountId: String(p.accountId) }}
                    >
                      <HeroIcon heroId={p.heroId} size="sm" />
                      <span>
                        {label}
                        <span className="dl-muted" style={{ display: 'block', fontSize: 12 }}>
                          {heroName(p.heroId)}
                        </span>
                      </span>
                    </Link>
                    {p.isStack && (
                      <span className="dl-tag dl-tag--brass">{t('tag-stack-short', { defaultValue: 'Stack' })}</span>
                    )}
                    {p.mvpRank === 1 && (
                      <span className="dl-tag dl-tag--brass">{t('tag-mvp', { defaultValue: 'MVP' })}</span>
                    )}
                    {p.abandoned && (
                      <span className="dl-tag dl-tag--ember">{t('tag-abandon', { defaultValue: 'Left' })}</span>
                    )}
                  </td>
                  <td className="dl-num">{p.level}</td>
                  <td className="dl-num">
                    {p.kills} / {p.deaths} / {p.assists}
                  </td>
                  <td className="dl-num">{f.compact(p.netWorth)}</td>
                  <td className="dl-num">
                    {f.int(p.lastHits)} / {f.int(p.denies)}
                  </td>
                  <td className="dl-num">{f.compact(p.playerDamage)}</td>
                  <td className="dl-num">{f.compact(p.objDamage)}</td>
                  <td className="dl-num">{f.compact(p.healing)}</td>
                  <td className="dl-num">{f.compact(p.damageTaken)}</td>
                  <td className="dl-num">{f.pct(p.accuracy)}</td>
                  <td>
                    <span className="dl-items">
                      {p.items.map((id) => {
                        const item = assets.items[id];
                        return item?.image ? (
                          <img
                            key={id}
                            src={item.image}
                            alt={item.name}
                            title={item.name}
                            width={22}
                            height={22}
                            loading="lazy"
                            decoding="async"
                          />
                        ) : null;
                      })}
                    </span>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}
