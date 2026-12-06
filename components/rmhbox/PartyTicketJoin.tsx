/**
 * Joins the lobby a party leader queued (sprint 17 13).
 *
 * The party hub hands every member a seat ticket and sends them to `/rmhbox`. The ticket arrives in router state
 * (never the URL: it is a bearer secret, `lib/party/events.ts`); this presents it with the lobby code once the RMHBox
 * socket is up, and the lobby's own join path verifies it. On success RMHBox sends the lobby snapshot and the landing
 * page moves on to the lobby, exactly as for a code typed by hand. Renders nothing.
 */

import { useEffect, useRef } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { connectToRMHbox, emit } from '@/lib/rmhbox/socket';
import { C2S } from '@/lib/rmhbox/events';
import { toast } from '@/lib/shared/app-toast';
import type { PartyTicketMsg } from '@/lib/party/types';

export default function PartyTicketJoin() {
  const { t } = useTranslation('party-rmhbox');
  const partyTicket = useRouterState({
    select: (state) => (state.location.state as { partyTicket?: PartyTicketMsg } | undefined)?.partyTicket,
  });
  // One presentation per ticket: a re-render, or a second mount, must not replay it.
  const presented = useRef<string | null>(null);

  useEffect(() => {
    if (!partyTicket?.token || partyTicket.game !== 'rmhbox') return;
    if (presented.current === partyTicket.token) return;
    presented.current = partyTicket.token;
    const { roomId, token } = partyTicket;
    void (async () => {
      try {
        await connectToRMHbox();
        emit(C2S.LOBBY_JOIN, { lobbyId: roomId, partyTicket: token });
      } catch {
        toast.error(t('join-failed', { defaultValue: 'Could not join your party lobby' }));
      }
    })();
  }, [partyTicket, t]);

  return null;
}
