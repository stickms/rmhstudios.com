import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useLobbyInviteJoin } from '@/hooks/useLobbyLink';
import { Circle } from 'lucide-react';
import { connectToBlackjack, disconnectFromBlackjack, getBlackjackSocket, onBalanceUpdate } from '@features/casino/engine/blackjack/socket';
import { useBlackjackStore } from '@features/casino/engine/blackjack/store';
import { C2S } from '@features/casino/engine/blackjack/events';
import { BlackjackLobby } from './BlackjackLobby';
import { TableInvite } from '@/components/rmhcoins/TableInvite';
import { BlackjackTable } from './BlackjackTable';
import { BlackjackControls } from './BlackjackControls';
import { BlackjackSessionStats } from './BlackjackSessionStats';
import { Spinner } from '@/components/ui/spinner';

interface Props {
  coins: number;
  setCoins: (coins: number) => void;
}

export function BlackjackGame({ coins, setCoins }: Props) {
  const { t } = useTranslation("c-rmhcoins");
  const connectionStatus = useBlackjackStore((s) => s.connectionStatus);
  const viewMode = useBlackjackStore((s) => s.viewMode);
  const roomInfo = useBlackjackStore((s) => s.roomInfo);
  const players = useBlackjackStore((s) => s.players);
  const connectedRef = useRef(false);

  useEffect(() => {
    let mounted = true;

    connectToBlackjack()
      .then((sock) => {
        if (mounted && !connectedRef.current) {
          connectedRef.current = true;
          // Request room list on connect
          sock.emit(C2S.LIST_ROOMS);
        }
      })
      .catch((err) => {
        console.error('Failed to connect to blackjack:', err);
      });

    return () => {
      mounted = false;
      connectedRef.current = false;
      const sock = getBlackjackSocket();
      if (sock) sock.emit(C2S.LEAVE_ROOM);
      disconnectFromBlackjack();
    };
  }, []);

  // Arrived on a table invite link — sit down at the named table instead of
  // showing the room list. The server rejects a code that no longer exists, and
  // the lobby's own error path says so.
  useLobbyInviteJoin(connectionStatus === 'connected' && !roomInfo, (code) => {
    getBlackjackSocket()?.emit(C2S.JOIN_ROOM, { joinCode: code.toUpperCase() });
  });

  useEffect(() => {
    return onBalanceUpdate((newBalance) => {
      setCoins(newBalance);
    });
  }, [setCoins]);

  if (connectionStatus === 'connecting') {
    // One announcement: the spinner's status carries the words; the visible line is not read a second time.
    return (
      <div className="flex items-center justify-center py-12">
        <Spinner size={24} label={t("connecting", { defaultValue: "Connecting..." })} />
        <span aria-hidden className="ms-2 text-sm text-site-text-muted">{t("connecting", { defaultValue: "Connecting..." })}</span>
      </div>
    );
  }

  if (connectionStatus === 'error') {
    return (
      <div className="text-center py-12">
        <p className="text-sm text-site-danger">{t("failed-to-connect", { defaultValue: "Failed to connect. Please try again." })}</p>
      </div>
    );
  }

  // Status indicator color
  const statusColor =
    connectionStatus === 'connected' ? 'text-site-success' : 'text-casino-card-red';

  // Lobby view
  if (viewMode === 'lobby' || !roomInfo) {
    return (
      <div className="flex flex-col gap-4 py-4 sm:py-6">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-bold text-site-text">{t("blackjack-rooms", { defaultValue: "Blackjack Rooms" })}</h3>
          <Circle className={`h-3 w-3 fill-current ${statusColor}`} />
        </div>
        <div className="max-w-125 mx-auto w-full">
          <BlackjackLobby />
        </div>
      </div>
    );
  }

  // Room view
  const handleLeave = () => {
    const sock = getBlackjackSocket();
    if (sock) sock.emit(C2S.LEAVE_ROOM);
  };

  // The table and its controls sit side by side only where the page column is wide enough for both (a container
  // query: the site column is 640px on desktop, so at that width they stack, table first).
  return (
    <div className="@container flex flex-col gap-4 py-4 sm:py-6">
      {/* Room header */}
      <div className="flex items-center justify-between gap-2 min-w-0">
        <div className="flex items-center gap-2 min-w-0">
          <button
            onClick={handleLeave}
            className="shrink-0 min-h-8 px-2 text-xs text-site-text-muted hover:text-site-text transition-colors"
          >
            &larr; {t("leave", { defaultValue: "Leave" })}
          </button>
          <h3 className="text-sm font-bold text-site-text truncate">
            {roomInfo.name}
          </h3>
        </div>
        <div className="flex items-center gap-1.5 sm:gap-2 shrink-0">
          {roomInfo.joinCode && <TableInvite game="blackjack" joinCode={roomInfo.joinCode} />}
          <span className="text-micro sm:text-xs text-site-text-muted">
            {players.length}/{roomInfo.maxPlayers}
          </span>
          <Circle className={`h-3 w-3 fill-current shrink-0 ${statusColor}`} />
        </div>
      </div>

      <div className="w-full flex flex-col @3xl:flex-row @3xl:items-start gap-4">
        <div className="flex-1 min-w-0 p-3 sm:p-5">
          <BlackjackTable />
        </div>
        <div className="w-full @3xl:w-80 shrink-0 flex flex-col gap-3">
          <div className="p-3 sm:p-4">
            <BlackjackControls coins={coins} />
          </div>
          <BlackjackSessionStats />
        </div>
      </div>
    </div>
  );
}
