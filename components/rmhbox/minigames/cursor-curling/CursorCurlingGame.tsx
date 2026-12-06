/**
 * CursorCurlingGame — phase router for the Cursor Curling minigame.
 *
 *   END_START   → the end's number and the throwing order
 *   AIM         → the thrower drags back and releases (or uses the keys); everyone else waits
 *   SLIDE       → the stone moves; everyone but the thrower sweeps in front of it
 *   SETTLE      → a moment on the final positions
 *   END_SUMMARY → each stone's ring and points, and who was closest
 *
 * Server actions handled: CU_END_START, CU_THROWER_ACTIVE, CU_STONE_LAUNCHED, CU_STONE_POSITION,
 * CU_STONE_COLLISION, CU_SWEEP_ACTIVE, CU_STONE_STOPPED, CU_END_RESULTS, CU_SCORE_UPDATE, TIMER_START, TIMER_PAUSED,
 * TIMER_RESUMED. Every GAME_STATE_SNAPSHOT (mount, reconnect) re-hydrates the whole rink.
 *
 * The hub decides where every stone is: this component sends only an angle and a power (once) and sweep strokes
 * (pointer positions), and draws what the hub reports. Aiming redraws on pointer or key input only; the one frame loop
 * (`useStoneMotion`) runs while a stone moves; the countdown re-renders once a second while a throw is being aimed.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useRMHboxStore } from '@/lib/rmhbox/store';
import { emitGameInput, useGameSocket } from '@/lib/rmhbox/minigame-client';
import { playSound } from '@/lib/rmhbox/audio';
import { clamp } from '@/lib/core/math';
import {
  CU_HEIGHT,
  CU_LAUNCH_X,
  CU_LAUNCH_Y,
  CU_MAX_ANGLE,
  CU_WIDTH,
  previewPath,
  round1,
  type Point,
} from '@/lib/rmhbox/cursor-curling/physics';
import { CC_ACTION_SWEEP, CC_ACTION_THROW } from '@/lib/rmhbox/cursor-curling/settings';
import { CU_DEFAULT_FRAME_MS, aimFromPull, frameDuration, movingAfter } from '@/lib/rmhbox/cursor-curling/motion';
import type { Zone } from '@/lib/rmhbox/cursor-curling/rules';
import Rink, { type RinkStone } from './Rink';
import { emptyMotion, useStoneMotion, type MotionTarget } from './useStoneMotion';
import { zoneName } from './zone-names';

type Phase = 'WAITING' | 'END_START' | 'AIM' | 'SLIDE' | 'SETTLE' | 'END_SUMMARY' | 'GAME_OVER';

const SNAPSHOT_PHASES: readonly string[] = ['END_START', 'AIM', 'SLIDE', 'SETTLE', 'END_SUMMARY'];
/** The pointer drag that gives full power, in rink units. */
const MAX_PULL = 160;
/** A drag shorter than this is a tap, not a throw. */
const MIN_POWER = 0.05;
/** At most one sweep stroke this often (about 18 a second, under the hub's 20 a second). */
const SWEEP_EVERY_MS = 55;
/** A sweep stroke needs the pointer to have moved this far (rink units). */
const SWEEP_MIN_MOVE = 3;
const KEY_ANGLE_STEP = Math.PI / 180;
const KEY_POWER_STEP = 0.05;
const KEY_SPACE_STEP = 0.02;

interface PlayerRef {
  userId: string;
  userName: string;
}

interface EndStoneResult {
  userId: string;
  userName: string;
  zone: Zone;
  points: number;
  ringPoints: number;
  closest: boolean;
  inPlay: boolean;
}

interface EndResultPayload {
  endNumber: number;
  stones: EndStoneResult[];
  closestUserIds: string[];
  totals: Record<string, number>;
}

interface CursorCurlingGameProps {
  playerId: string;
  playerName: string;
}

function initialOf(name: string): string {
  return Array.from(name.trim())[0]?.toUpperCase() ?? '?';
}

function roundTo(value: number, places: number): number {
  const f = 10 ** places;
  return Math.round(value * f) / f;
}

/** Whether a sound may play yet: not before the player has touched the page (the audio context rule). */
function cue(name: Parameters<typeof playSound>[0]): void {
  if (typeof navigator !== 'undefined' && navigator.userActivation?.hasBeenActive === false) return;
  playSound(name);
}

/**
 * The seconds left to aim, drawn from a local deadline and redrawn by one setTimeout a second while it is live.
 */
function AimClock({ deadline, paused, frozen }: { deadline: number; paused: boolean; frozen: number }) {
  const { t } = useTranslation('cursor-curling');
  const [now, setNow] = useState(() => Date.now());
  const live = !paused && deadline > 0;

  useEffect(() => {
    if (!live) return undefined;
    const handle = setTimeout(() => setNow(Date.now()), 1000);
    return () => clearTimeout(handle);
  }, [live, now]);

  const seconds = paused ? frozen : Math.max(0, Math.ceil((deadline - now) / 1000));
  return (
    <span
      className="font-mono text-sm tabular-nums text-app-text-muted"
      role="timer"
      aria-label={t('time-left', { defaultValue: 'Seconds left to throw' })}
    >
      {t('seconds-short', { defaultValue: '{{count}}s', count: seconds })}
    </span>
  );
}

export default function CursorCurlingGame({ playerId, playerName: _playerName }: CursorCurlingGameProps) {
  void _playerName; // Part of MinigameProps; not used here
  const { t } = useTranslation('cursor-curling');

  const [phase, setPhase] = useState<Phase>('WAITING');
  const [endNumber, setEndNumber] = useState(0);
  const [totalEnds, setTotalEnds] = useState(0);
  const [seats, setSeats] = useState<string[]>([]);
  const [order, setOrder] = useState<PlayerRef[]>([]);
  const [throwerId, setThrowerId] = useState<string | null>(null);
  const [stones, setStones] = useState<RinkStone[]>([]);
  const [sweepers, setSweepers] = useState<string[]>([]);
  const [scores, setScores] = useState<Record<string, number>>({});
  const [result, setResult] = useState<EndResultPayload | null>(null);
  const [paused, setPaused] = useState(false);
  const [frozen, setFrozen] = useState(0);
  const [deadline, setDeadline] = useState(0);
  const [announcement, setAnnouncement] = useState('');
  const [moving, setMoving] = useState(false);
  const [epoch, setEpoch] = useState(0);
  const [aim, setAim] = useState({ angle: 0, power: 0 });
  const [pull, setPull] = useState<{ from: Point; to: Point } | null>(null);
  const [thrown, setThrown] = useState(false);
  /** The way the moving stone is heading (radians, screen coordinates), for the sweep zone. */
  const [heading, setHeading] = useState(-Math.PI / 2);

  const areaRef = useRef<HTMLDivElement | null>(null);
  const motion = useRef<MotionTarget>(emptyMotion());
  const dragFrom = useRef<Point | null>(null);
  const lastSweep = useRef<{ at: number; point: Point } | null>(null);

  const myRole = useRMHboxStore((s) => s.lobby?.myRole);
  const lobbyPlayers = useRMHboxStore((s) => s.lobby?.players);
  const isSpectator = myRole === 'spectator';
  /** Everyone who is in the lobby as a player when the game starts takes part; a late joiner only watches. */
  const playing = !isSpectator;

  const nameOf = useCallback(
    (userId: string) =>
      order.find((p) => p.userId === userId)?.userName ??
      lobbyPlayers?.find((p) => p.userId === userId)?.userName ??
      userId,
    [lobbyPlayers, order],
  );
  const seatOf = useCallback((userId: string) => Math.max(0, seats.indexOf(userId)), [seats]);
  const initialFor = useCallback((userId: string) => initialOf(nameOf(userId)), [nameOf]);

  const setLiveScore = useCallback((score: number) => {
    useRMHboxStore.setState({ liveMinigameScore: score });
  }, []);

  /** Take the hub's positions as the new target of the slide (and as where the stones rest). */
  const takePositions = useCallback((p: readonly Point[]) => {
    const now = performance.now();
    const m = motion.current;
    const at = m.to.length === p.length ? m.to : p;
    m.from = [...at].map((pt) => [pt[0], pt[1]] as Point);
    m.to = p.map((pt) => [pt[0], pt[1]] as Point);
    m.duration = frameDuration(m.lastMessageAt, now);
    m.startedAt = now;
    m.lastMessageAt = now;
    setStones((prev) =>
      p.map((pt, i) => ({
        userId: prev[i]?.userId ?? '',
        x: pt[0],
        y: pt[1],
        inPlay: prev[i]?.inPlay ?? true,
      })),
    );
  }, []);

  const quiet = useCallback(() => setMoving(false), []);

  const handleGameAction = useCallback(
    (data: Record<string, unknown>) => {
      const type = data.type as string;
      setMoving((m) => movingAfter(m, type, data.pass === true));
      switch (type) {
        case 'CU_END_START': {
          setPhase('END_START');
          setEndNumber((data.endNumber as number) ?? 0);
          setTotalEnds((data.totalEnds as number) ?? 0);
          if (Array.isArray(data.seats)) setSeats(data.seats as string[]);
          setOrder(Array.isArray(data.throwOrder) ? (data.throwOrder as PlayerRef[]) : []);
          setThrowerId(null);
          setStones([]);
          motion.current = emptyMotion();
          setSweepers([]);
          setResult(null);
          setThrown(false);
          setAim({ angle: 0, power: 0 });
          setAnnouncement(
            t('announce-end-start', {
              defaultValue: 'End {{current}} of {{total}}.',
              current: data.endNumber,
              total: data.totalEnds,
            }),
          );
          cue('swoosh');
          break;
        }
        case 'CU_THROWER_ACTIVE': {
          const id = data.userId as string;
          setPhase('AIM');
          setThrowerId(id);
          setThrown(false);
          setAim({ angle: 0, power: 0 });
          setPull(null);
          dragFrom.current = null;
          if (typeof data.aimDurationSeconds === 'number') setDeadline(Date.now() + data.aimDurationSeconds * 1000);
          if (id === playerId) {
            setAnnouncement(t('announce-your-turn', { defaultValue: 'Your turn to throw.' }));
            cue('chime');
            // Take focus for the keys, but never from a field the player is typing in (the lobby chat)
            const area = areaRef.current;
            const active = area?.ownerDocument.activeElement;
            if (!active?.matches('input, textarea, select, [contenteditable="true"]')) area?.focus();
          } else {
            setAnnouncement(t('announce-turn', { defaultValue: '{{name}} is up.', name: data.userName }));
          }
          break;
        }
        case 'CU_STONE_LAUNCHED': {
          const id = data.userId as string;
          setPhase('SLIDE');
          setThrowerId(id);
          setThrown(true);
          setPull(null);
          setEpoch((e) => e + 1);
          setHeading(-Math.PI / 2 + roundTo(typeof data.angle === 'number' ? data.angle : 0, 4));
          setStones((prev) => {
            const next = prev.slice(0, data.stoneIndex as number);
            next.push({ userId: id, x: CU_LAUNCH_X, y: CU_LAUNCH_Y, inPlay: true });
            return next;
          });
          motion.current = {
            from: [...motion.current.to, [CU_LAUNCH_X, CU_LAUNCH_Y] as Point],
            to: [...motion.current.to, [CU_LAUNCH_X, CU_LAUNCH_Y] as Point],
            startedAt: performance.now(),
            duration: CU_DEFAULT_FRAME_MS,
            lastMessageAt: performance.now(),
          };
          if (data.pass === true) {
            setAnnouncement(t('announce-pass', { defaultValue: '{{name}} passed.', name: data.userName }));
          } else {
            cue('swoosh');
          }
          break;
        }
        case 'CU_STONE_POSITION': {
          if (!Array.isArray(data.p)) break;
          const p = data.p as Point[];
          const last = motion.current.to[p.length - 1];
          const now = p[p.length - 1];
          if (last && now && (now[0] !== last[0] || now[1] !== last[1])) {
            setHeading(Math.atan2(now[1] - last[1], now[0] - last[0]));
          }
          takePositions(p);
          break;
        }
        case 'CU_STONE_COLLISION': {
          cue('click');
          break;
        }
        case 'CU_SWEEP_ACTIVE': {
          setSweepers(Array.isArray(data.userIds) ? (data.userIds as string[]) : []);
          break;
        }
        case 'CU_STONE_STOPPED': {
          if (!Array.isArray(data.p)) break;
          const p = data.p as Point[];
          const out = new Set(Array.isArray(data.out) ? (data.out as number[]) : []);
          motion.current = {
            from: p.map((pt) => [pt[0], pt[1]] as Point),
            to: p.map((pt) => [pt[0], pt[1]] as Point),
            startedAt: performance.now(),
            duration: CU_DEFAULT_FRAME_MS,
            lastMessageAt: performance.now(),
          };
          setPhase('SETTLE');
          setSweepers([]);
          setStones((prev) =>
            p.map((pt, i) => ({
              userId: prev[i]?.userId ?? (data.userId as string),
              x: pt[0],
              y: pt[1],
              inPlay: !out.has(i),
            })),
          );
          if (data.pass !== true) {
            setAnnouncement(
              t('announce-stopped', {
                defaultValue: "{{name}}'s stone stopped: {{zone}}.",
                name: data.userName,
                zone: zoneName(t, (data.zone as Zone) ?? 'out'),
              }),
            );
            cue('click');
          }
          break;
        }
        case 'CU_END_RESULTS': {
          const r = data as unknown as EndResultPayload;
          setPhase('END_SUMMARY');
          setResult(r);
          const closest = r.closestUserIds?.[0];
          setAnnouncement(
            closest
              ? t('announce-end-closest', {
                  defaultValue: 'End {{number}} scored. Closest to the button: {{name}}.',
                  number: r.endNumber,
                  name: r.stones.find((s) => s.userId === closest)?.userName ?? closest,
                })
              : t('announce-end-empty', {
                  defaultValue: 'End {{number}} scored. No stone in the house.',
                  number: r.endNumber,
                }),
          );
          cue('scoreDing');
          break;
        }
        case 'CU_SCORE_UPDATE': {
          const next = data.scores as Record<string, number> | undefined;
          if (next) {
            setScores(next);
            if (next[playerId] != null) setLiveScore(next[playerId]);
          }
          break;
        }
        case 'TIMER_START': {
          const pl = data.payload as Record<string, unknown> | undefined;
          if (pl && typeof pl.timeRemaining === 'number') {
            setDeadline(Date.now() + pl.timeRemaining * 1000);
            setPaused(false);
          }
          break;
        }
        case 'TIMER_PAUSED': {
          const pl = data.payload as Record<string, unknown> | undefined;
          setPaused(true);
          if (pl && typeof pl.timeRemaining === 'number') setFrozen(Math.max(0, pl.timeRemaining));
          break;
        }
        case 'TIMER_RESUMED': {
          const pl = data.payload as Record<string, unknown> | undefined;
          setPaused(false);
          if (pl && typeof pl.timeRemaining === 'number') setDeadline(Date.now() + pl.timeRemaining * 1000);
          break;
        }
      }
    },
    [playerId, setLiveScore, t, takePositions],
  );

  const handleRoundResults = useCallback(() => {
    setPhase('GAME_OVER');
    setMoving(false);
    useRMHboxStore.setState({ liveMinigameScore: null });
  }, []);

  // A full server snapshot (getStateForPlayer) is authoritative
  const handleStateSnapshot = useCallback(
    (snapshot: Record<string, unknown>) => {
      const p = snapshot.phase as string | undefined;
      if (!p || !SNAPSHOT_PHASES.includes(p)) return;
      setPhase(p as Phase);
      setEndNumber((snapshot.endNumber as number) ?? 0);
      setTotalEnds((snapshot.totalEnds as number) ?? 0);
      setSeats(Array.isArray(snapshot.seats) ? (snapshot.seats as string[]) : []);
      setOrder(Array.isArray(snapshot.throwOrder) ? (snapshot.throwOrder as PlayerRef[]) : []);
      setThrowerId((snapshot.throwerId as string | null | undefined) ?? null);
      const list = Array.isArray(snapshot.stones) ? (snapshot.stones as RinkStone[]) : [];
      setStones(list);
      const points = list.map((s) => [s.x, s.y] as Point);
      const now = performance.now();
      motion.current = { from: points, to: points, startedAt: now, duration: CU_DEFAULT_FRAME_MS, lastMessageAt: now };
      setMoving(p === 'SLIDE');
      setEpoch((e) => e + 1);
      setSweepers(Array.isArray(snapshot.sweepers) ? (snapshot.sweepers as string[]) : []);
      setScores((snapshot.scores as Record<string, number> | undefined) ?? {});
      setThrown(false);
      setPaused(snapshot.paused === true);
      if (typeof snapshot.timeRemaining === 'number') {
        setFrozen(snapshot.timeRemaining);
        setDeadline(Date.now() + snapshot.timeRemaining * 1000);
      }
      const rv = snapshot.result as EndResultPayload | null | undefined;
      setResult(rv && Array.isArray(rv.stones) ? rv : null);
      const mine = (snapshot.scores as Record<string, number> | undefined)?.[playerId];
      if (mine != null) setLiveScore(mine);
    },
    [playerId, setLiveScore],
  );

  useGameSocket({
    onGameAction: handleGameAction,
    onStateSnapshot: handleStateSnapshot,
    onRoundResults: handleRoundResults,
  });

  // Clear the footer score when the minigame unmounts
  useEffect(() => {
    return () => {
      useRMHboxStore.setState({ liveMinigameScore: null });
    };
  }, []);

  const shown = useStoneMotion(moving, epoch, motion, quiet);

  const canThrow = phase === 'AIM' && throwerId === playerId && playing && !paused && !thrown;
  const canSweep = phase === 'SLIDE' && throwerId !== playerId && playing && !paused;

  const display: RinkStone[] = useMemo(
    () => (shown ? stones.map((s, i) => (shown[i] ? { ...s, x: shown[i]![0], y: shown[i]![1] } : s)) : stones),
    [shown, stones],
  );

  const preview = useMemo(
    () => (canThrow && aim.power > 0 ? previewPath(aim.angle, aim.power).points : null),
    [canThrow, aim],
  );

  const sweepZone = useMemo(() => {
    if (phase !== 'SLIDE' || !moving) return null;
    const stone = display[display.length - 1];
    return stone && stone.inPlay ? { x: stone.x, y: stone.y, heading } : null;
  }, [phase, moving, display, heading]);

  // ── Input ──

  const toRink = (event: PointerEvent<HTMLDivElement>): Point | null => {
    const el = areaRef.current;
    if (!el) return null;
    const rect = el.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) return null;
    return [
      clamp(((event.clientX - rect.left) * CU_WIDTH) / rect.width, 0, CU_WIDTH),
      clamp(((event.clientY - rect.top) * CU_HEIGHT) / rect.height, 0, CU_HEIGHT),
    ];
  };

  const throwStone = useCallback(
    (angle: number, power: number) => {
      if (!canThrow || power < MIN_POWER) return;
      setThrown(true);
      setPull(null);
      dragFrom.current = null;
      emitGameInput(CC_ACTION_THROW, { angle: roundTo(angle, 4), power: roundTo(power, 3) });
    },
    [canThrow],
  );

  const handlePointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (!canThrow) return;
    const point = toRink(event);
    if (!point) return;
    event.currentTarget.setPointerCapture?.(event.pointerId);
    dragFrom.current = point;
    setPull({ from: point, to: point });
    areaRef.current?.focus();
  };

  const handlePointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const point = toRink(event);
    if (!point) return;
    const from = dragFrom.current;
    if (from && canThrow) {
      setAim(aimFromPull(point[0] - from[0], point[1] - from[1], MAX_PULL));
      setPull({ from, to: point });
      return;
    }
    if (canSweep) {
      const now = performance.now();
      const last = lastSweep.current;
      if (last && now - last.at < SWEEP_EVERY_MS) return;
      if (last && Math.hypot(point[0] - last.point[0], point[1] - last.point[1]) < SWEEP_MIN_MOVE) return;
      lastSweep.current = { at: now, point };
      emitGameInput(CC_ACTION_SWEEP, { x: round1(point[0]), y: round1(point[1]) });
    }
  };

  const handlePointerUp = () => {
    if (!dragFrom.current) return;
    dragFrom.current = null;
    setPull(null);
    throwStone(aim.angle, aim.power);
    if (aim.power < MIN_POWER) setAim({ angle: 0, power: 0 });
  };

  const handlePointerCancel = () => {
    dragFrom.current = null;
    setPull(null);
    setAim({ angle: 0, power: 0 });
  };

  // Keys act only while the rink has focus (never globally: no clash with the site shortcuts)
  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.ctrlKey || event.metaKey || event.altKey || !canThrow) return;
    const step = event.shiftKey ? KEY_ANGLE_STEP * 5 : KEY_ANGLE_STEP;
    switch (event.key) {
      case 'ArrowLeft':
        setAim((a) => ({ ...a, angle: clamp(a.angle - step, -CU_MAX_ANGLE, CU_MAX_ANGLE) }));
        break;
      case 'ArrowRight':
        setAim((a) => ({ ...a, angle: clamp(a.angle + step, -CU_MAX_ANGLE, CU_MAX_ANGLE) }));
        break;
      case 'ArrowUp':
        setAim((a) => ({ ...a, power: clamp(a.power + KEY_POWER_STEP, 0, 1) }));
        break;
      case 'ArrowDown':
        setAim((a) => ({ ...a, power: clamp(a.power - KEY_POWER_STEP, 0, 1) }));
        break;
      case ' ':
        // Holding Space keeps adding power (key repeat); at full it starts again from nothing
        setAim((a) => ({ ...a, power: a.power >= 1 ? 0 : clamp(a.power + KEY_SPACE_STEP, 0, 1) }));
        break;
      case 'Enter':
        if (aim.power < MIN_POWER) setAnnouncement(t('announce-no-power', { defaultValue: 'Add some power first.' }));
        else throwStone(aim.angle, aim.power);
        break;
      case 'Escape':
        setAim({ angle: 0, power: 0 });
        break;
      default:
        return;
    }
    event.preventDefault();
  };

  // ── Views ──

  if (phase === 'GAME_OVER') {
    return (
      <div className="flex items-center justify-center p-8">
        <p className="text-sm text-app-text-muted">
          {t('game-over', { defaultValue: 'Game over. Calculating results…' })}
        </p>
      </div>
    );
  }

  if (phase === 'WAITING') {
    return (
      <div className="flex items-center justify-center p-8">
        <p className="text-sm text-app-text-muted">
          {t('waiting-end', { defaultValue: 'Waiting for the first end…' })}
        </p>
      </div>
    );
  }

  const throwerName = throwerId ? nameOf(throwerId) : '';
  let status: string;
  switch (phase) {
    case 'END_START':
      status = t('status-end-start', { defaultValue: 'Get ready.' });
      break;
    case 'AIM':
      status = canThrow
        ? t('status-aim-me', { defaultValue: 'Your throw. Drag back and release.' })
        : t('status-aim-other', { defaultValue: '{{name}} is aiming.', name: throwerName });
      break;
    case 'SLIDE':
      status = canSweep
        ? t('status-slide-sweep', { defaultValue: 'Sweep in front of the stone to carry it further.' })
        : throwerId === playerId
          ? t('status-slide-me', { defaultValue: 'Your stone is sliding.' })
          : t('status-slide-watch', { defaultValue: "{{name}}'s stone is sliding.", name: throwerName });
      break;
    case 'SETTLE':
      status = t('status-settle', { defaultValue: 'The stones have stopped.' });
      break;
    default:
      status = t('status-summary', { defaultValue: 'End scored.' });
  }

  const angleDegrees = Math.round((aim.angle * 180) / Math.PI);
  const powerPercent = Math.round(aim.power * 100);
  const rows = Object.keys(scores).length > 0 ? Object.keys(scores) : seats;
  const sortedRows = [...rows].sort((a, b) => (scores[b] ?? 0) - (scores[a] ?? 0));

  return (
    <div className="flex w-full flex-col items-center gap-4" data-testid="cc-game">
      <div className="flex w-full max-w-sm items-start justify-between gap-4">
        <div>
          <p className="text-xs text-app-text-muted">
            {t('end-of', { defaultValue: 'End {{current}} of {{total}}', current: endNumber, total: totalEnds })}
          </p>
          <h2 className="text-lg font-semibold text-app-text" dir="auto">
            {status}
          </h2>
        </div>
        {phase === 'AIM' && <AimClock key={deadline} deadline={deadline} paused={paused} frozen={frozen} />}
      </div>

      <div
        ref={areaRef}
        tabIndex={0}
        role="group"
        aria-label={t('rink-label', {
          defaultValue:
            'Cursor Curling rink. Drag back and release to throw. Arrow keys aim, Space adds power, Enter throws.',
        })}
        onKeyDown={handleKeyDown}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerCancel}
        className={`w-full max-w-sm touch-none ${canThrow || canSweep ? 'cursor-crosshair' : 'cursor-default'}`}
        data-testid="cc-area"
      >
        <Rink
          stones={display}
          seatOf={seatOf}
          initialOf={initialFor}
          label={t('rink-picture', { defaultValue: 'The rink: the house at the top and the stones on the ice.' })}
          preview={preview}
          pull={pull}
          sweepZone={sweepZone}
          closestUserIds={phase === 'END_SUMMARY' && result ? result.closestUserIds : []}
        />
      </div>

      {canThrow && (
        <p className="font-mono text-sm tabular-nums text-app-text" data-testid="cc-aim-readout">
          {t('aim-readout', {
            defaultValue: 'Angle {{angle}}° · Power {{power}}%',
            angle: angleDegrees,
            power: powerPercent,
          })}
        </p>
      )}
      {phase === 'SLIDE' && sweepers.length > 0 && (
        <p className="text-sm text-app-text-muted" data-testid="cc-sweepers">
          {t('sweeping-now', {
            defaultValue_one: '{{count}} player is sweeping',
            defaultValue: '{{count}} players are sweeping',
            count: sweepers.length,
          })}
        </p>
      )}

      {phase === 'END_SUMMARY' && result ? (
        <EndSummary result={result} myPlayerId={playerId} />
      ) : (
        <ul
          className="w-full max-w-sm border-t border-app-border"
          aria-label={t('scores-label', { defaultValue: 'Scores' })}
          data-testid="cc-scores"
        >
          {sortedRows.map((id) => (
            <li
              key={id}
              className={`flex items-center justify-between gap-3 border-b border-app-border py-1.5 text-sm ${
                id === playerId ? 'font-semibold text-app-text' : 'text-app-text-muted'
              }`}
            >
              <span className="min-w-0 flex-1 truncate" dir="auto">
                <bdi>{nameOf(id)}</bdi>
                {id === throwerId && phase !== 'END_START'
                  ? ` · ${t('thrower-mark', { defaultValue: 'Throwing' })}`
                  : ''}
              </span>
              <span className="font-mono text-xs tabular-nums">{scores[id] ?? 0}</span>
            </li>
          ))}
        </ul>
      )}

      <p className="min-h-5 text-sm text-app-text-muted" role="status" aria-live="polite" data-testid="cc-announcer">
        {announcement}
      </p>
    </div>
  );
}

/** A scored end: each stone's ring and points, with the closest to the button marked in words. */
function EndSummary({ result, myPlayerId }: { result: EndResultPayload; myPlayerId: string }) {
  const { t } = useTranslation('cursor-curling');
  const rows = [...result.stones].sort((a, b) => b.points - a.points);
  return (
    <ul
      className="w-full max-w-sm border-t border-app-border"
      aria-label={t('summary-label', { defaultValue: 'End results' })}
      data-testid="cc-summary"
    >
      {rows.map((r) => (
        <li
          key={r.userId}
          className={`flex items-center justify-between gap-3 border-b border-app-border py-2 text-sm ${
            r.userId === myPlayerId ? 'font-semibold text-app-text' : 'text-app-text'
          }`}
        >
          <span className="min-w-0 flex-1 truncate" dir="auto">
            <bdi>{r.userName}</bdi>
          </span>
          <span className="text-xs text-app-text-muted">
            {zoneName(t, r.zone)}
            {r.closest ? ` · ${t('closest-mark', { defaultValue: 'Closest' })}` : ''}
          </span>
          <span className="w-12 text-end font-mono tabular-nums">+{r.points}</span>
        </li>
      ))}
    </ul>
  );
}
