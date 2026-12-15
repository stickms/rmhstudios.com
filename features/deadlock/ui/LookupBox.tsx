/**
 * Look up any Deadlock player: paste a Steam profile link, a SteamID64, a SteamID3 or an account id and it opens
 * straight away; type a name and it searches Steam profiles that play Deadlock.
 */
import { useEffect, useId, useRef, useState } from 'react';
import { useNavigate, Link } from '@tanstack/react-router';
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { parseSteamInput } from '@features/deadlock/engine/ids';
import type { LookupHit } from '@features/deadlock/engine/types';
import { Avatar } from './assets';
import { lookupQuery } from './queries';

export function LookupBox() {
  const { t } = useTranslation('deadlock');
  const refusal = useRefusalText();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [q, setQ] = useState('');
  const [hits, setHits] = useState<LookupHit[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const listId = useId();
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (hits === null && !error) return;
    const close = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) {
        setHits(null);
        setError(null);
      }
    };
    document.addEventListener('pointerdown', close);
    return () => document.removeEventListener('pointerdown', close);
  }, [hits, error]);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    const parsed = parseSteamInput(q);
    if (parsed.kind === 'empty') return;
    if (parsed.kind === 'account') {
      setHits(null);
      void navigate({ to: '/deadlock/player/$accountId', params: { accountId: String(parsed.accountId) } });
      setQ('');
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await queryClient.fetchQuery(lookupQuery(q));
      if (parsed.kind === 'vanity' && res.hits.length === 1) {
        setHits(null);
        setQ('');
        void navigate({ to: '/deadlock/player/$accountId', params: { accountId: String(res.hits[0]!.accountId) } });
      } else {
        setHits(res.hits);
      }
    } catch (err) {
      setHits(null);
      setError(refusal(err));
    } finally {
      setBusy(false);
    }
  }

  const open = hits !== null || error !== null;
  return (
    <div className="dl-lookup" ref={box}>
      <form role="search" onSubmit={submit} onKeyDown={(e) => e.key === 'Escape' && (setHits(null), setError(null))}>
        <label className="dl-visually-hidden" htmlFor={`${listId}-q`}>
          {t('lookup-label', { defaultValue: 'Look up a player' })}
        </label>
        <input
          id={`${listId}-q`}
          className="dl-input"
          type="search"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder={t('lookup-placeholder', { defaultValue: 'Steam link, ID or name' })}
          autoComplete="off"
          spellCheck={false}
          aria-controls={open ? listId : undefined}
          aria-busy={busy}
        />
      </form>
      {open && (
        <ul className="dl-lookup__list" id={listId} aria-label={t('lookup-results', { defaultValue: 'Players found' })}>
          {error && <li className="dl-lookup__note">{error}</li>}
          {hits?.length === 0 && (
            <li className="dl-lookup__note">
              {t('lookup-none', { defaultValue: 'No player by that name. Try their Steam profile link.' })}
            </li>
          )}
          {hits?.map((h) => (
            <li key={h.accountId}>
              <Link
                className="dl-lookup__hit"
                to="/deadlock/player/$accountId"
                params={{ accountId: String(h.accountId) }}
                onClick={() => {
                  setHits(null);
                  setQ('');
                }}
              >
                <Avatar src={h.avatar} name={h.name} size="sm" />
                <span>
                  <span>{h.name}</span>{' '}
                  {h.isStack && (
                    <span className="dl-tag dl-tag--brass">{t('tag-stack', { defaultValue: 'RMH Stack' })}</span>
                  )}
                  <br />
                  <span className="dl-muted dl-num">
                    {h.matchesLast30d != null
                      ? t('lookup-games', { defaultValue: '{{n}} games in 30 days', n: h.matchesLast30d })
                      : t('lookup-id', { defaultValue: 'Account {{id}}', id: h.accountId })}
                  </span>
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
