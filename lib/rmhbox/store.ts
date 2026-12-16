/**
 * RMHbox — Client-Side Zustand Store
 *
 * Central state management for the RMHbox client.
 * Handles connection status, lobby state, game state,
 * and user settings with localStorage persistence.
 *
 * The store applies server-sent actions via reducer functions
 * that transform lobby and game state incrementally, with
 * sequence number ordering to prevent out-of-order updates.
 *
 * Reference: docs/rmhbox/design-spec/core.md §19
 * Implementation: docs/rmhbox/implementation/phase-4.md §4
 */

import type { RealtimeStatus, PeerWaitState } from '@/lib/shared/realtime/types';
import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import type {
  ClientLobbyState,
  GameAction,
  GameSettingsSchema,
  GameSettingValues,
  SpectatorTargetInfo,
} from './types';
import { MINIGAME_REGISTRY } from './minigame-registry';
import { getDefaultSettings } from './game-settings';

// ─── Game Settings State ────────────────────────────────────────────

/** Game settings state for the pre-launch modal and GAME_SETTINGS phase. */
export interface GameSettingsState {
  minigameId: string;
  displayName: string;
  schema: GameSettingsSchema;
  currentValues: GameSettingValues;
  /** 'lobby' = pre-launch in WAITING, 'post-vote' = GAME_SETTINGS phase after vote */
  mode: 'lobby' | 'post-vote';
}

// ─── User Settings ───────────────────────────────────────────────

export interface RMHboxUserSettings {
  masterVolume: number;  // 0–1, default 0.7
  sfxVolume: number;     // 0–1, default 0.8
  musicVolume: number;   // 0–1, default 0.5
  showChat: boolean;     // default true
  chatPosition: 'left' | 'right'; // default 'right'
  theme: 'dark' | 'light'; // default 'light' (the sketchbook); dark is the night watercolour
}

const DEFAULT_SETTINGS: RMHboxUserSettings = {
  masterVolume: 0.7,
  sfxVolume: 0.8,
  musicVolume: 0.5,
  showChat: true,
  chatPosition: 'right',
  theme: 'light',
};

// ─── Store Interface ─────────────────────────────────────────────

// ─── Timer & Round Info ──────────────────────────────────────────

/** Timer state managed by the header ring. Set via TIMER_START action or setTimerInfo(). */
export interface TimerInfo {
  /** Total duration in seconds (for full circle calculation) */
  total: number;
  /** Seconds remaining (decremented by TIMER_TICK) */
  remaining: number;
  /** Whether the timer is currently paused by the host */
  paused: boolean;
  /** Whether this is an infinite (no-countdown) timer — full ring + ∞ icon */
  infinite: boolean;
  /** Whether to show the host "Next" / force-skip button (only relevant for infinite timers) */
  showSkip: boolean;
}

/** Minigame sub-round info displayed in the GameShell footer. */
export interface MinigameRoundInfo {
  /** Current sub-round within the minigame (e.g. round 2 of 3 in Rhyme Time) */
  current: number;
  /** Total sub-rounds in this minigame */
  total: number;
}

export interface RMHboxStore {
  connectionStatus: RealtimeStatus;
  /** Peers the room is paused on, or null when nobody is being waited for. */
  peersWaiting: PeerWaitState | null;
  lobby: ClientLobbyState | null;
  gameState: Record<string, unknown>;
  lastSeq: number;
  settings: RMHboxUserSettings;

  /** Centralized timer state read by the header ring */
  timerInfo: TimerInfo | null;
  /** Minigame sub-round info read by the GameShell footer */
  minigameRound: MinigameRoundInfo | null;
  /** Game settings for pre-launch modal and GAME_SETTINGS phase (§12A) */
  gameSettingsState: GameSettingsState | null;
  /** Info about which player a spectator is currently following (competitive-individual games) */
  spectatorTarget: SpectatorTargetInfo | null;
  /** Live minigame score displayed in the GameShell footer during gameplay.
   *  Set by minigames that track scores in real-time (e.g. Fact or Friction).
   *  When non-null, GameShell displays this instead of the lobby cumulative score. */
  liveMinigameScore: number | null;

  // Actions
  setConnectionStatus: (status: RMHboxStore['connectionStatus']) => void;
  setPeersWaiting: (waiting: PeerWaitState | null) => void;
  applyAction: (action: GameAction) => void;
  applyFullSync: (fullState: ClientLobbyState) => void;
  setGameState: (state: Record<string, unknown>) => void;
  setTimerInfo: (info: TimerInfo | null) => void;
  setMinigameRound: (info: MinigameRoundInfo | null) => void;
  setGameSettingsState: (state: GameSettingsState | null) => void;
  updateGameSettingsValues: (values: GameSettingValues) => void;
  setSpectatorTarget: (target: SpectatorTargetInfo | null) => void;
  setLiveMinigameScore: (score: number | null) => void;
  updateSettings: (partial: Partial<RMHboxUserSettings>) => void;
  leaveLobby: () => void;
  reset: () => void;
}

// ─── Store Implementation ────────────────────────────────────────

export const useRMHboxStore = create<RMHboxStore>()(
  persist(
    (set, get) => ({
      connectionStatus: 'idle',
      peersWaiting: null,
      lobby: null,
      gameState: {},
      lastSeq: -1,
      settings: { ...DEFAULT_SETTINGS },
      timerInfo: null,
      minigameRound: null,
      gameSettingsState: null,
      spectatorTarget: null,
      liveMinigameScore: null,

      setConnectionStatus: (status) => set({ connectionStatus: status }),
      setPeersWaiting: (waiting) => set({ peersWaiting: waiting }),

      applyAction: (action) => {
        const state = get();
        // Skip out-of-order or duplicate actions
        if (action.seq <= state.lastSeq) return;

        const updatedLobby = state.lobby
          ? applyLobbyAction(state.lobby, action)
          : state.lobby;
        const updatedGame = applyGameAction(state.gameState, action);

        set({
          lobby: updatedLobby,
          gameState: updatedGame,
          lastSeq: action.seq,
        });
      },

      applyFullSync: (fullState) => {
        set({
          lobby: fullState,
          lastSeq: fullState.seq,
        });
        // The snapshot carries the running timer, so a client that joins,
        // reloads or reconnects mid-phase shows the right ring (and the host
        // "Next" button). Older servers omit the field: leave the timer alone.
        if (fullState.timer !== undefined) {
          set({
            timerInfo: fullState.timer,
          });
        }

        // After a full sync (e.g. returning to WAITING after force-end),
        // reinitialize gameSettingsState if a game is pre-selected and the
        // lobby is in the WAITING state, so the settings button appears.
        if (fullState.selectedGame && fullState.state === 'WAITING') {
          const { minigameId, displayName } = fullState.selectedGame;
          if (minigameId !== '__vote__') {
            try {
              const def = MINIGAME_REGISTRY[minigameId];
              if (def?.settingsSchema && def.settingsSchema.length > 0) {
                set({
                  gameSettingsState: {
                    minigameId,
                    displayName,
                    schema: def.settingsSchema,
                    currentValues: getDefaultSettings(def.settingsSchema),
                    mode: 'lobby' as const,
                  },
                });
              }
            } catch {
              // Registry not available — skip
            }
          }
        }
      },

      setGameState: (gameState) => set({ gameState }),

      setTimerInfo: (info) => set({ timerInfo: info }),

      setMinigameRound: (info) => set({ minigameRound: info }),

      setGameSettingsState: (state) => set({ gameSettingsState: state }),

      updateGameSettingsValues: (values) => {
        set((state) => ({
          gameSettingsState: state.gameSettingsState
            ? { ...state.gameSettingsState, currentValues: values }
            : null,
        }));
      },

      setSpectatorTarget: (target) => set({ spectatorTarget: target }),

      setLiveMinigameScore: (score) => set({ liveMinigameScore: score }),

      updateSettings: (partial) => {
        set((state) => ({
          settings: { ...state.settings, ...partial },
        }));
      },

      leaveLobby: () => set({
        lobby: null,
        gameState: {},
        lastSeq: -1,
        timerInfo: null,
        minigameRound: null,
        gameSettingsState: null,
        spectatorTarget: null,
        liveMinigameScore: null,
      }),

      reset: () => set({
        connectionStatus: 'disconnected',
        peersWaiting: null,
        lobby: null,
        gameState: {},
        lastSeq: -1,
        timerInfo: null,
        minigameRound: null,
        gameSettingsState: null,
        spectatorTarget: null,
        liveMinigameScore: null,
      }),
    }),
    {
      name: 'rmhbox-settings',
      // Only persist the settings field to localStorage
      partialize: (state) => ({ settings: state.settings }),
      // Deep-merge settings so new fields (e.g. theme) get their defaults
      // even when the stored object was saved before those fields existed.
      merge: (persisted, current) => {
        const p = persisted as { settings?: Partial<RMHboxUserSettings> } | undefined;
        return {
          ...(current as RMHboxStore),
          settings: {
            ...DEFAULT_SETTINGS,
            ...(p?.settings ?? {}),
          },
        };
      },
    },
  ),
);

// ─── Lobby Action Reducer ────────────────────────────────────────

/**
 * Applies a lobby-level action to the current ClientLobbyState.
 * Returns a new state object with the action applied.
 */
export function applyLobbyAction(
  lobby: ClientLobbyState,
  action: GameAction,
): ClientLobbyState {
  const { type, payload } = action;
  const data = (payload ?? {}) as Record<string, unknown>;

  switch (type) {
    case 'PLAYER_JOINED':
      return {
        ...lobby,
        players: [
          ...lobby.players,
          {
            userId: data.userId as string,
            userName: data.userName as string,
            avatarUrl: (data.avatarUrl as string | null) ?? null,
            isConnected: true,
            isReady: false,
            isAway: false,
            score: 0,
            roundScore: 0,
            isHost: false,
          },
        ],
      };

    case 'PLAYER_LEFT':
    case 'PLAYER_KICKED':
      return {
        ...lobby,
        players: lobby.players.filter((p) => p.userId !== data.userId),
      };

    case 'SPECTATOR_JOINED':
      return {
        ...lobby,
        spectators: [
          ...lobby.spectators,
          {
            userId: data.userId as string,
            userName: data.userName as string,
            avatarUrl: (data.avatarUrl as string | null) ?? null,
            isConnected: true,
          },
        ],
      };

    case 'SPECTATOR_LEFT':
      return {
        ...lobby,
        spectators: lobby.spectators.filter((s) => s.userId !== data.userId),
      };

    case 'SPECTATOR_PROMOTED': {
      const promoted = lobby.spectators.find((s) => s.userId === data.userId);
      const isMe = data.userId === lobby.myUserId;
      // Build a player entry from the spectator data, or fall back to the action payload
      const newPlayer = promoted
        ? {
            userId: promoted.userId,
            userName: promoted.userName,
            avatarUrl: promoted.avatarUrl,
            isConnected: true,
            isReady: false,
            isAway: false,
            score: 0,
            roundScore: 0,
            isHost: false,
          }
        : {
            userId: data.userId as string,
            userName: (data.userName as string) ?? 'Player',
            avatarUrl: null,
            isConnected: true,
            isReady: false,
            isAway: false,
            score: 0,
            roundScore: 0,
            isHost: false,
          };
      // Only add if not already in the players list
      const alreadyPlayer = lobby.players.some((p) => p.userId === data.userId);
      return {
        ...lobby,
        myRole: isMe ? 'player' : lobby.myRole,
        spectators: lobby.spectators.filter((s) => s.userId !== data.userId),
        players: alreadyPlayer ? lobby.players : [...lobby.players, newPlayer],
      };
    }

    case 'HOST_TRANSFERRED':
      return {
        ...lobby,
        hostUserId: data.newHostUserId as string,
        players: lobby.players.map((p) => ({
          ...p,
          isHost: p.userId === data.newHostUserId,
        })),
      };

    case 'SETTINGS_UPDATED':
      return {
        ...lobby,
        settings: { ...lobby.settings, ...(data as object) },
      };

    case 'PLAYER_READY_CHANGED':
      return {
        ...lobby,
        players: lobby.players.map((p) =>
          p.userId === data.userId ? { ...p, isReady: data.isReady as boolean } : p,
        ),
      };

    case 'STATE_CHANGED': {
      const newState = data.state as ClientLobbyState['state'];
      // When returning to WAITING, clear game state but preserve selectedGame
      // (server auto-reselects the last played game via GAME_PICKED or full sync)
      if (newState === 'WAITING') {
        useRMHboxStore.setState({ timerInfo: null, minigameRound: null, gameSettingsState: null, liveMinigameScore: null });
        return {
          ...lobby,
          state: newState,
          currentGame: null,
        };
      }
      // When entering a game phase (INSTRUCTIONS onwards), clear lobby-mode settings state
      if (newState === 'INSTRUCTIONS' || newState === 'PLAYING') {
        useRMHboxStore.setState({ gameSettingsState: null });
      }
      // A new game is on its way: drop the last one's snapshot, or a cached
      // game component (same game again) hydrates from the previous match's
      // final state — its old question, phase and scores — when it mounts.
      if (newState === 'INSTRUCTIONS' || newState === 'PRELOADING' || newState === 'COUNTDOWN') {
        useRMHboxStore.setState({ gameState: {}, minigameRound: null, liveMinigameScore: null });
      }
      return {
        ...lobby,
        state: newState,
      };
    }

    case 'CHAT_MESSAGE':
      return {
        ...lobby,
        chat: [
          ...lobby.chat,
          {
            id: data.id as string,
            userId: data.userId as string,
            userName: data.userName as string,
            content: data.content as string,
            timestamp: data.timestamp as number,
            type: (data.type as 'user' | 'system') ?? 'user',
          },
        ],
      };

    case 'PLAYER_CONNECTED':
      return {
        ...lobby,
        players: lobby.players.map((p) =>
          p.userId === data.userId ? { ...p, isConnected: true } : p,
        ),
      };

    case 'PLAYER_DISCONNECTED':
      return {
        ...lobby,
        players: lobby.players.map((p) =>
          p.userId === data.userId ? { ...p, isConnected: false } : p,
        ),
      };

    case 'PLAYER_AWAY_CHANGED':
      return {
        ...lobby,
        players: lobby.players.map((p) =>
          p.userId === data.userId ? { ...p, isAway: data.isAway as boolean } : p,
        ),
      };

    case 'VOTE_STARTED':
      return lobby; // Vote data comes via separate event

    case 'VOTE_CAST':
      return lobby; // Vote tallies come via separate event

    case 'VOTE_RESULT':
      return lobby; // Vote result handled by separate event

    case 'GAME_SELECTED':
      return {
        ...lobby,
        currentGame: data.game as ClientLobbyState['currentGame'],
      };

    case 'GAME_PICKED': {
      const minigameId = data.minigameId as string;
      const displayName = data.displayName as string;

      // Initialize game settings state from the minigame registry
      if (minigameId !== '__vote__') {
        try {
          const def = MINIGAME_REGISTRY[minigameId];
          if (def?.settingsSchema && def.settingsSchema.length > 0) {
            useRMHboxStore.setState({
              gameSettingsState: {
                minigameId,
                displayName,
                schema: def.settingsSchema,
                currentValues: getDefaultSettings(def.settingsSchema),
                mode: 'lobby' as const,
              },
            });
          } else {
            useRMHboxStore.setState({ gameSettingsState: null });
          }
        } catch {
          useRMHboxStore.setState({ gameSettingsState: null });
        }
      } else {
        useRMHboxStore.setState({ gameSettingsState: null });
      }

      return {
        ...lobby,
        selectedGame: { minigameId, displayName },
      };
    }

    case 'TIMER_START': {
      // A timed phase is starting — store total + remaining for the header ring.
      // Sentinel value -1 means infinite (no countdown).
      const total = data.totalDuration as number;
      const remaining = data.timeRemaining as number;
      const infinite = total === -1;
      const showSkip = infinite ? (data.showSkip as boolean | undefined) ?? true : false;
      useRMHboxStore.setState({ timerInfo: { total, remaining, paused: false, infinite, showSkip } });
      if (lobby.currentGame && !infinite) {
        return {
          ...lobby,
          currentGame: { ...lobby.currentGame, timeRemaining: remaining },
        };
      }
      return lobby;
    }

    case 'TIMER_TICK': {
      const newTime = data.timeRemaining as number | null | undefined;
      if (typeof newTime === 'number' && newTime >= 0) {
        // Update centralized timer state
        const prev = useRMHboxStore.getState().timerInfo;
        useRMHboxStore.setState({
          timerInfo: prev
            ? { total: prev.total, remaining: newTime, paused: prev.paused, infinite: prev.infinite, showSkip: prev.showSkip }
            : { total: newTime, remaining: newTime, paused: false, infinite: false, showSkip: false },
        });
        // Also update currentGame.timeRemaining for backward compatibility
        if (lobby.currentGame) {
          return {
            ...lobby,
            currentGame: { ...lobby.currentGame, timeRemaining: newTime },
          };
        }
      }
      return lobby;
    }

    case 'TIMER_PAUSED': {
      const prev = useRMHboxStore.getState().timerInfo;
      const remaining = (data.timeRemaining as number) ?? prev?.remaining ?? 0;
      useRMHboxStore.setState({
        timerInfo: prev
          ? { total: prev.total, remaining, paused: true, infinite: prev.infinite, showSkip: prev.showSkip }
          : { total: remaining, remaining, paused: true, infinite: false, showSkip: false },
      });
      return lobby;
    }

    case 'TIMER_RESUMED': {
      const prev = useRMHboxStore.getState().timerInfo;
      const remaining = (data.timeRemaining as number) ?? prev?.remaining ?? 0;
      useRMHboxStore.setState({
        timerInfo: prev
          ? { total: prev.total, remaining, paused: false, infinite: prev.infinite, showSkip: prev.showSkip }
          : { total: remaining, remaining, paused: false, infinite: false, showSkip: false },
      });
      return lobby;
    }

    case 'MINIGAME_ROUND': {
      const current = data.current as number;
      const total = data.total as number;
      useRMHboxStore.setState({ minigameRound: { current, total } });
      return lobby;
    }

    default:
      return lobby;
  }
}

// ─── Game Action Reducer ─────────────────────────────────────────

/**
 * Applies a game-level action to the current game state.
 * Stores raw payloads for minigame components to consume.
 */
export function applyGameAction(
  gameState: Record<string, unknown>,
  action: GameAction,
): Record<string, unknown> {
  // Only process game-specific action types
  if (
    action.type.startsWith('PLAYER_') ||
    action.type.startsWith('SPECTATOR_') ||
    action.type.startsWith('HOST_') ||
    action.type.startsWith('SETTINGS_') ||
    action.type.startsWith('STATE_') ||
    action.type.startsWith('CHAT_') ||
    action.type.startsWith('VOTE_') ||
    action.type.startsWith('GAME_SELECTED') ||
    action.type.startsWith('GAME_PICKED') ||
    action.type.startsWith('TIMER_') ||
    action.type === 'MINIGAME_ROUND'
  ) {
    return gameState;
  }

  // Store game-specific actions as raw payload for minigame components
  return {
    ...gameState,
    lastAction: action,
    [action.type]: action.payload,
  };
}
