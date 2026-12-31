/**
 * The room's reducer in TypeScript (`applyRoomAction`, `withoutChatMessage`), for `engine/room.rs` to repeat: one
 * room a trace, and one action after another on it.
 */
import { pick, type Rng } from '@features/cursed-logic/engine/rng';
import { applyRoomAction, withoutChatMessage, type RmhTubeStore } from '@/lib/rmhtube/store';
import type { ClientRoomState, RoomAction } from '@/lib/rmhtube/types';

const IDS = ['u1', 'u2', 'u3', 'u4'];
const ITEMS = ['i1', 'i2', 'i3'];
const MESSAGES = ['m1', 'm2', 'm3', 'm4'];
const NAMES = ['Ada', 'Bo', 'Cy'];
const flip = (dice: Rng, p = 0.5) => dice.next() < p;
const int = (dice: Rng, n: number) => Math.floor(dice.next() * n);
const some = <T,>(dice: Rng, all: T[]) => all.filter(() => flip(dice, 0.4));

const item = (dice: Rng) => ({
  id: pick(dice, ITEMS),
  url: 'https://a.example/v.mp4',
  mediaType: 'direct' as const,
  title: pick(dice, NAMES),
  duration: flip(dice) ? int(dice, 500) : null,
  thumbnailUrl: null,
  addedBy: pick(dice, IDS),
  addedByName: pick(dice, NAMES),
  addedAt: int(dice, 100),
  position: int(dice, 5),
  votes: int(dice, 4),
  live: flip(dice, 0.2),
  subtitles: flip(dice, 0.2) ? [{ id: 's1', label: 'English', lang: 'en', cueCount: 2 }] : (null as unknown as undefined),
});
const broadcast = (dice: Rng) => ({ ...item(dice), voters: some(dice, IDS) });
const queued = (dice: Rng) => ({ ...item(dice), votedByMe: flip(dice) });
const video = (dice: Rng) => ({
  mode: 'vod' as const,
  playing: flip(dice),
  currentTime: int(dice, 100),
  playbackRate: 1,
  updatedAt: 1000 + int(dice, 100),
  stalled: false,
  rev: int(dice, 9),
});
const message = (dice: Rng) => ({
  id: pick(dice, MESSAGES),
  userId: pick(dice, IDS),
  userName: pick(dice, NAMES),
  content: pick(dice, ['hi', 'look', '@Ada yes']),
  createdAt: int(dice, 100),
  replyToId: flip(dice, 0.4) ? pick(dice, MESSAGES) : null,
  replyToContent: flip(dice, 0.4) ? 'then' : null,
  replyToUserName: flip(dice, 0.4) ? pick(dice, NAMES) : null,
  mentions: some(dice, IDS),
  reactions: (flip(dice, 0.3) ? { '👍': some(dice, IDS) } : {}) as Record<string, string[]>,
  timestamp: flip(dice, 0.3) ? int(dice, 50) : null,
});
const member = (dice: Rng, userId: string) => ({
  userId,
  userName: pick(dice, NAMES),
  avatarUrl: flip(dice) ? '/a.png' : null,
  isConnected: flip(dice, 0.8),
  isHost: userId === 'u1',
  isLeader: userId === 'u2',
  role: userId === 'u1' ? ('host' as const) : ('member' as const),
  status: 'watching' as const,
});

export function room(dice: Rng): ClientRoomState {
  return {
    roomId: 'ABCDEF',
    name: flip(dice) ? 'Room' : null,
    hostUserId: 'u1',
    leaderUserId: 'u2',
    settings: {
      isPublic: true,
      maxMembers: 20,
      allowMemberQueue: true,
      allowMemberSkip: true,
      autoPlay: true,
      password: null,
      queueVoting: false,
      autoSortByVotes: false,
      loopQueue: false,
      customReactions: null,
      waitForSlowPeers: true,
    },
    members: some(dice, IDS).map((id) => member(dice, id)),
    queue: [queued(dice)],
    currentItem: flip(dice) ? queued(dice) : null,
    currentIndex: -1,
    videoState: video(dice),
    chat: [message(dice)],
    skipVotes: [],
    myUserId: pick(dice, IDS),
    seq: 0,
    typingUsers: some(dice, IDS),
    pinnedMessage: null,
    playedItems: [],
    bannedUsers: [],
    controlRequests: [],
  };
}

function payload(dice: Rng, type: string): unknown {
  const userId = pick(dice, IDS);
  const userName = pick(dice, NAMES);
  switch (type) {
    case 'MEMBER_JOINED':
      return { userId, userName, avatarUrl: flip(dice) ? '/b.png' : null };
    case 'HOST_TRANSFERRED':
      return { newHostUserId: userId, newHostUserName: userName, ...(flip(dice) ? { newLeaderUserId: pick(dice, IDS) } : {}) };
    case 'SETTINGS_UPDATED':
      return flip(dice)
        ? { loopQueue: flip(dice), maxMembers: 2 + int(dice, 40) }
        : { password: flip(dice) ? 'pw' : null, customReactions: flip(dice) ? ['a', 'b', 'c', 'd'] : null, queueVoting: true };
    case 'CHAT_MESSAGE':
      return message(dice);
    case 'QUEUE_PLAYLIST_ADDED':
      return { userName, playlistName: 'Mine', count: 2, items: [broadcast(dice)] };
    case 'QUEUE_ITEM_ADDED':
      return { item: broadcast(dice) };
    case 'QUEUE_ITEM_REMOVED':
      return { itemId: pick(dice, ITEMS), ...(flip(dice) ? { currentIndex: int(dice, 3) } : {}) };
    case 'QUEUE_REORDERED':
      return { queue: [broadcast(dice), broadcast(dice)], ...(flip(dice) ? { currentIndex: int(dice, 3) } : {}) };
    case 'QUEUE_ITEM_SUBTITLES':
      return { itemId: pick(dice, ITEMS), subtitles: flip(dice) ? [{ id: 's2', label: 'Fr', lang: null, cueCount: 1 }] : [] };
    case 'QUEUE_ITEM_META':
      return {
        itemId: pick(dice, ITEMS),
        ...(flip(dice) ? { duration: flip(dice) ? int(dice, 90) : null } : {}),
        ...(flip(dice) ? { live: flip(dice) } : {}),
        ...(flip(dice) ? { title: userName } : {}),
      };
    case 'NOW_PLAYING':
      return { item: flip(dice, 0.9) ? broadcast(dice) : null, index: int(dice, 3), videoState: video(dice) };
    case 'PLAYBACK_ENDED':
      return { videoState: video(dice) };
    case 'VOTE_SKIP_UPDATED':
      return { voters: some(dice, IDS) };
    case 'CHAT_REACTION':
      return { messageId: pick(dice, MESSAGES), reactions: { '❤️': some(dice, IDS) } };
    case 'MESSAGE_PINNED':
      return { message: message(dice) };
    case 'QUEUE_VOTE_UPDATED':
      return { itemId: pick(dice, ITEMS), votes: int(dice, 5), voters: some(dice, IDS) };
    case 'QUEUE_HISTORY_UPDATED':
      return { playedItems: [broadcast(dice)] };
    case 'LEADER_CHANGED':
      return { newLeaderUserId: userId, newLeaderUserName: userName, reason: pick(dice, ['failover', 'restored', 'chosen']) };
    case 'MEMBER_BANNED':
      return { userId, userName, bannedAt: int(dice, 100), bannedBy: 'u1', reason: flip(dice) ? 'spam' : null };
    case 'MEMBER_STATUS_CHANGED':
      return { userId, status: pick(dice, ['watching', 'afk', 'brb']) };
    case 'REMOVE':
      return { messageId: pick(dice, MESSAGES) };
    default:
      return { userId, userName };
  }
}

const TYPES = [
  'MEMBER_JOINED', 'MEMBER_LEFT', 'MEMBER_KICKED', 'MEMBER_ERASED', 'HOST_TRANSFERRED', 'SETTINGS_UPDATED',
  'MEMBER_CONNECTED', 'MEMBER_DISCONNECTED', 'CHAT_MESSAGE', 'CHAT_MESSAGE', 'QUEUE_PLAYLIST_ADDED',
  'QUEUE_ITEM_ADDED', 'QUEUE_ITEM_REMOVED', 'QUEUE_REORDERED', 'QUEUE_ITEM_SUBTITLES', 'QUEUE_ITEM_META',
  'NOW_PLAYING', 'PLAYBACK_ENDED', 'VOTE_SKIP_UPDATED', 'VOTE_SKIP_PASSED', 'CHAT_REACTION', 'MESSAGE_PINNED',
  'MESSAGE_UNPINNED', 'QUEUE_VOTE_UPDATED', 'QUEUE_HISTORY_UPDATED', 'CONTROL_REQUESTED', 'LEADER_CHANGED',
  'MEMBER_BANNED', 'MEMBER_UNBANNED', 'MEMBER_STATUS_CHANGED', 'REMOVE', 'NOTHING',
];

/** One action on `before` (which the Rust side has from the step before): the act to repeat, the room after it, and the line the chat would say. */
export function roomAct(dice: Rng, before: ClientRoomState): [Record<string, unknown>, ClientRoomState, unknown] {
  const type = pick(dice, TYPES);
  const data = payload(dice, type);
  let said: unknown = null;
  const store = {
    addSystemMessage: (event: string, content: string, extra?: { playlistQueued?: unknown }) => {
      said = { event, content, queued: extra?.playlistQueued ?? null };
    },
  } as unknown as RmhTubeStore;
  const after =
    type === 'REMOVE'
      ? withoutChatMessage(before, (data as { messageId: string }).messageId)
      : applyRoomAction(before, { type, payload: data, seq: 1 } as unknown as RoomAction, store);
  return [{ kind: 'room', action: type, payload: data, now: 1 }, after, said];
}
