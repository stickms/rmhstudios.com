/**
 * `/deadlock/stack`: the RMH Stack's members, one card each, in the order an admin set. Everyone sees who is on the
 * stack (name, callsign, bio, rank, most played hero); an admin edits it here, apart from the stats page so the forms
 * have room: each card becomes a profile form, with the add form and the impact weights above.
 */
import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { deadlockStackOrderApi } from '@features/deadlock/engine/deadlock.contract';
import type { StackMemberCard, StackOverview } from '@features/deadlock/engine/types';
import { stackQuery } from './queries';
import { useDlFormat } from './format';
import { Avatar, RankBadge, useAssets, useHeroName } from './assets';
import { ErrorPanel, Loading, useIsAdmin, useModeNames } from './parts';
import { AddMemberPanel, MemberEditor, WeightsPanel } from './StackAdmin';

export function StackRosterPage() {
  const { t } = useTranslation('deadlock');
  const q = useQuery(stackQuery());
  const isAdmin = useIsAdmin();

  return (
    <>
      <p className="dl-kicker">{t('stack-kicker-2', { defaultValue: 'The RMH Stack in Deadlock' })}</p>
      <h1 className="dl-title dl-roster-page__title">
        {isAdmin
          ? t('members-title-admin', { defaultValue: 'Edit the stack' })
          : t('members-title', { defaultValue: 'The stack’s warriors' })}
      </h1>
      <p className="dl-lede">
        {isAdmin
          ? t('members-lede-admin', {
              defaultValue:
                'Change a member’s name, callsign or bio, put the stack in order, and set how much each kind of game counts toward impact.',
            })
          : t('members-lede', { defaultValue: 'Everyone on the RMH Stack, with their callsigns and records.' })}{' '}
        <Link to="/deadlock">{t('members-back', { defaultValue: 'Back to the stats' })}</Link>
      </p>

      {q.isPending && <Loading rows={3} />}
      {q.isError && <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && <Roster overview={q.data} isAdmin={isAdmin} />}
    </>
  );
}

function Roster({ overview, isAdmin }: { overview: StackOverview; isAdmin: boolean }) {
  const { t } = useTranslation('deadlock');
  const modes = useModeNames();
  const f = useDlFormat();
  const refusal = useRefusalText();
  const qc = useQueryClient();
  const [moving, setMoving] = useState(false);
  const members = overview.members;
  const w = overview.impactWeights;

  async function move(accountId: number, by: -1 | 1) {
    const ids = members.map((m) => m.identity.accountId);
    const from = ids.indexOf(accountId);
    const to = from + by;
    if (from < 0 || to < 0 || to >= ids.length) return;
    [ids[from], ids[to]] = [ids[to]!, ids[from]!];
    setMoving(true);
    try {
      await api(deadlockStackOrderApi, { body: { accountIds: ids } });
      await qc.invalidateQueries({ queryKey: ['deadlock'] });
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setMoving(false);
    }
  }

  return (
    <>
      {isAdmin && <AddMemberPanel />}
      {isAdmin && <WeightsPanel key={`${w.ranked}-${w.unranked}-${w.brawl}`} weights={w} />}
      {!isAdmin && (
        <p className="dl-muted dl-impact-note">
          {t('impact-weights-note', {
            defaultValue:
              'Impact weighs {{ranked}} games ×{{rw}}, {{unranked}} ×{{uw}} and {{brawl}} ×{{bw}}, each compared only with games of its kind.',
            ranked: modes.ranked,
            unranked: modes.unranked,
            brawl: modes.brawl,
            rw: f.dec(w.ranked, 2),
            uw: f.dec(w.unranked, 2),
            bw: f.dec(w.brawl, 2),
          })}
        </p>
      )}
      <section className="dl-section" aria-labelledby="dl-members">
        <h2 className="dl-h2" id="dl-members">
          {t('members-list', { defaultValue: 'Members' })}
          <small>{t('members-count', { defaultValue: '{{n}} on the stack', n: members.length })}</small>
        </h2>
        {members.length === 0 ? (
          <p className="dl-muted">
            {isAdmin
              ? t('members-empty-admin-3', { defaultValue: 'Add the first member with the form above.' })
              : t('members-empty', { defaultValue: 'An admin adds the stack’s Steam accounts here.' })}
          </p>
        ) : (
          <ol className="dl-members">
            {members.map((m, i) => (
              <MemberCard
                key={m.identity.accountId}
                member={m}
                isAdmin={isAdmin}
                position={i}
                count={members.length}
                onMove={move}
                moving={moving}
              />
            ))}
          </ol>
        )}
      </section>
    </>
  );
}

function MemberCard({
  member,
  isAdmin,
  position,
  count,
  onMove,
  moving,
}: {
  member: StackMemberCard;
  isAdmin: boolean;
  position: number;
  count: number;
  onMove: (accountId: number, by: -1 | 1) => void;
  moving: boolean;
}) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const assets = useAssets();
  const heroName = useHeroName();
  const id = member.identity;
  const all = member.windows.all;
  const top = member.topHeroes[0]?.heroId;
  const art = top ? assets.heroes[top]?.card : null;
  return (
    <li className="dl-member" id={`member-${id.accountId}`}>
      <div className="dl-member__head">
        <span className="dl-portrait dl-member__art" aria-hidden="true">
          {art ? (
            <img src={art} alt="" width={72} height={98} loading="lazy" decoding="async" />
          ) : (
            <Avatar src={id.avatar} name={id.name} size="lg" />
          )}
        </span>
        <div className="dl-member__who">
          <Link
            className="dl-roster__name"
            to="/deadlock/player/$accountId"
            params={{ accountId: String(id.accountId) }}
          >
            <Avatar src={id.avatar} name={id.name} size="sm" />
            {id.name}
          </Link>
          {id.nickname && <p className="dl-roster__callsign">{id.nickname}</p>}
          <div className="dl-roster__meta">
            <RankBadge badge={id.rankBadge} />
            {id.personaName && id.personaName !== id.name && (
              <span>{t('player-steam-name', { defaultValue: 'Steam name {{name}}', name: id.personaName })}</span>
            )}
            {top && <span>{t('roster-main', { defaultValue: 'Mostly {{hero}}', hero: heroName(top) })}</span>}
            <span>
              {all.matches
                ? t('members-record', {
                    defaultValue: '{{w}}-{{l}} all time, {{pct}}',
                    w: f.int(all.wins),
                    l: f.int(all.losses),
                    pct: f.pct(all.winRate),
                  })
                : t('card-never', { defaultValue: 'No games stored yet' })}
            </span>
          </div>
          {id.bio && !isAdmin && <p className="dl-profile__bio">{id.bio}</p>}
        </div>
      </div>
      {isAdmin && (
        <MemberEditor
          key={`${id.displayName ?? ''}|${id.nickname ?? ''}|${id.bio ?? ''}`}
          member={member}
          position={position}
          count={count}
          onMove={onMove}
          moving={moving}
        />
      )}
    </li>
  );
}
