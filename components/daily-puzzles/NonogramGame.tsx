import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent, MouseEvent } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Check, X } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { useArrival } from '@/components/ui/arrive';
import { DailyPuzzleLeaderboard } from '@/components/daily-puzzles/DailyPuzzleLeaderboard';
import { PastPuzzlesSection } from '@/components/daily-puzzles/PastPuzzlesSection';
import { PuzzleLoading } from '@/components/daily-puzzles/PuzzleLoading';
import {
  PuzzleHeader,
  PuzzlePage,
  PuzzleResultCard,
  PuzzleResultStack,
  PuzzleShareRow,
} from '@/components/daily-puzzles/PuzzleShell';
import { apiQuery } from '@/lib/contract/client';
import { readJson, removeKey, writeJson } from '@/lib/core/persist';
import { getDailyPuzzleResultApi } from '@/lib/daily-puzzles/daily-puzzles.contract';
import {
  cellState,
  decodeGrid,
  emptyPlayGrid,
  encodeGrid,
  generateNonogramWithSolution,
  gridSolves,
  inkOf,
  lineSatisfied,
  nextPlayCell,
  wrongCells,
  type CellState,
  type GeneratedNonogram,
  type PlayCell,
} from '@/lib/daily-puzzles/nonogram';
import { getResult, saveResult, saveResultWithSync, type PuzzleResult } from '@/lib/daily-puzzles/persistence';
import { hasNonogramResult, readNonogramResult } from '@/lib/daily-puzzles/result-shapes';
import { formatDateKey, getPuzzleNumber, getTodayEST } from '@/lib/daily-puzzles/seed';
import { generateNonogramShare } from '@/lib/daily-puzzles/share';
import { cn } from '@/lib/utils';

/** The browser key for a day in progress (covered by the `rmh-daily-puzzle` line of the device registry). */
const progressKey = (dateKey: string) => `rmh-daily-puzzle-nonogram:${dateKey}`;

interface Progress {
  /** One string of `0`, `1`, `2` per row (the player's cells). */
  play: string[];
  /** Seconds on the clock when it was written. */
  elapsed: number;
  checked: boolean;
}

function encodePlay(play: readonly (readonly PlayCell[])[]): string[] {
  return play.map((row) => row.join(''));
}

function decodePlay(rows: unknown, size: number): PlayCell[][] | null {
  if (!Array.isArray(rows) || rows.length !== size) return null;
  const out: PlayCell[][] = [];
  for (const row of rows) {
    if (typeof row !== 'string' || row.length !== size || !/^[012]+$/.test(row)) return null;
    out.push(Array.from(row, (ch) => Number(ch) as PlayCell));
  }
  return out;
}

function readProgress(dateKey: string, size: number): { play: PlayCell[][]; elapsed: number; checked: boolean } | null {
  const saved = readJson<Progress | null>(progressKey(dateKey), null, {
    validate: (v) => {
      const p = v as Partial<Progress> | null;
      return p && typeof p.elapsed === 'number' && Number.isFinite(p.elapsed) && p.elapsed >= 0
        ? (p as Progress)
        : undefined;
    },
  });
  if (!saved) return null;
  const play = decodePlay(saved.play, size);
  return play ? { play, elapsed: saved.elapsed, checked: saved.checked === true } : null;
}

export function formatClock(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `${m}:${String(s).padStart(2, '0')}`;
}

/* ── The page ──────────────────────────────────────────────────────────────── */

export function NonogramGame() {
  const todayKey = formatDateKey(getTodayEST());
  const [selectedDateKey, setSelectedDateKey] = useState(todayKey);

  return (
    <PuzzlePage>
      <NonogramLoader key={selectedDateKey} dateKey={selectedDateKey} isToday={selectedDateKey === todayKey} />
      <PastPuzzlesSection
        gameMode="nonogram"
        selectedDateKey={selectedDateKey}
        onSelectDate={setSelectedDateKey}
        renderScore={(r) => <NonogramPastScore result={r} />}
      />
    </PuzzlePage>
  );
}

function NonogramPastScore({ result }: { result: PuzzleResult }) {
  return <>{result.timeSeconds != null ? formatClock(result.timeSeconds) : ''}</>;
}

/**
 * Looks for a finished run before dealing the grid: on this device first, then, signed in, on the server, so a
 * puzzle solved on the phone shows as solved on the laptop. A failed read just lets the player carry on.
 */
function NonogramLoader({ dateKey, isToday }: { dateKey: string; isToday: boolean }) {
  const { t } = useTranslation('nonogram');
  const session = useSession();
  const signedIn = !!session.data;
  const [saved, setSaved] = useState<PuzzleResult | null>(null);
  const [localChecked, setLocalChecked] = useState(false);

  useEffect(() => {
    setSaved(getResult('nonogram', dateKey));
    setLocalChecked(true);
  }, [dateKey]);

  const remote = useQuery({
    ...apiQuery(getDailyPuzzleResultApi, { query: { gameMode: 'nonogram', date: dateKey } }),
    enabled: signedIn && localChecked && saved === null,
    retry: false,
  });
  useEffect(() => {
    const result = remote.data?.result;
    if (result && saved === null) {
      saveResult('nonogram', dateKey, result);
      setSaved(result);
    }
  }, [remote.data, saved, dateKey]);

  // The board shows as soon as this device has answered; a run finished on another device arrives a moment later
  // and swaps the board for its result, so a slow or failed server read never holds the puzzle back.
  const ready = localChecked;
  const arrival = useArrival(ready);

  if (!ready) {
    return <PuzzleLoading title={t('title', { defaultValue: 'Nonogram' })} emoji="🔳" />;
  }
  const content = <NonogramBoard dateKey={dateKey} isToday={isToday} saved={saved} onSaved={setSaved} />;
  return arrival ? <div className="arrive-group">{content}</div> : content;
}

/* ── The board ─────────────────────────────────────────────────────────────── */

function NonogramBoard({
  dateKey,
  isToday,
  saved,
  onSaved,
}: {
  dateKey: string;
  isToday: boolean;
  saved: PuzzleResult | null;
  onSaved: (r: PuzzleResult | null) => void;
}) {
  const { t } = useTranslation('nonogram');
  const session = useSession();
  const puzzle = useMemo(() => generateNonogramWithSolution(dateKey), [dateKey]);
  const { size } = puzzle;
  const puzzleNumber = useMemo(() => {
    const [y, m, d] = dateKey.split('-').map(Number);
    return getPuzzleNumber(new Date(y!, m! - 1, d!));
  }, [dateKey]);

  const finished = saved !== null;
  const shown = useMemo(() => {
    if (!saved) return null;
    const result = readNonogramResult(saved.resultJson);
    return {
      grid: hasNonogramResult(saved.resultJson) ? decodeGrid(result.rows, size) : null,
      checked: result.checked,
      timeSeconds: saved.timeSeconds ?? 0,
    };
  }, [saved, size]);

  const subtitle = t('subtitle', {
    defaultValue: '{{dateKey}} · Puzzle #{{puzzleNumber}} · {{size}} × {{size}}',
    dateKey,
    puzzleNumber,
    size,
  });

  return (
    <>
      <PuzzleHeader icon="🔳" title={t('title', { defaultValue: 'Nonogram' })} subtitle={subtitle} />
      {finished && shown ? (
        <NonogramResult
          puzzle={puzzle}
          dateKey={dateKey}
          isToday={isToday}
          puzzleNumber={puzzleNumber}
          grid={shown.grid}
          checked={shown.checked}
          timeSeconds={shown.timeSeconds}
        />
      ) : (
        <NonogramPlay
          puzzle={puzzle}
          dateKey={dateKey}
          signedIn={!!session.data}
          onSolved={(result) => onSaved(result)}
        />
      )}
    </>
  );
}

/* ── Playing ───────────────────────────────────────────────────────────────── */

function NonogramPlay({
  puzzle,
  dateKey,
  signedIn,
  onSolved,
}: {
  puzzle: GeneratedNonogram;
  dateKey: string;
  signedIn: boolean;
  onSolved: (r: PuzzleResult) => void;
}) {
  const { t } = useTranslation('nonogram');
  const { size, rowClues, colClues, solution } = puzzle;

  const [play, setPlay] = useState<PlayCell[][]>(() => emptyPlayGrid(size));
  const [checked, setChecked] = useState(false);
  const [wrong, setWrong] = useState<ReadonlySet<string>>(new Set());
  const [checkNote, setCheckNote] = useState<'clean' | number | null>(null);
  const [focus, setFocus] = useState({ r: 0, c: 0 });
  // Seconds before this visit (a resumed day) and when this visit's clock started; null until the first mark.
  const baseRef = useRef(0);
  const startedRef = useRef<number | null>(null);
  const [now, setNow] = useState(0);
  const [restored, setRestored] = useState(false);
  const gridRef = useRef<HTMLDivElement>(null);
  const doneRef = useRef(false);

  const elapsedSeconds = useCallback(
    () => baseRef.current + (startedRef.current === null ? 0 : Math.floor((Date.now() - startedRef.current) / 1000)),
    [],
  );

  // Resume a half-played day. The clock does not run while the player is away.
  useEffect(() => {
    const progress = readProgress(dateKey, size);
    if (progress) {
      setPlay(progress.play);
      setChecked(progress.checked);
      baseRef.current = progress.elapsed;
      setNow(progress.elapsed);
    }
    setRestored(true);
  }, [dateKey, size]);

  // The visible clock ticks once a second while a run is going.
  const running = restored && startedRef.current !== null && !doneRef.current;
  useEffect(() => {
    if (!running) return;
    const id = window.setInterval(() => setNow(elapsedSeconds()), 1000);
    return () => window.clearInterval(id);
  }, [running, elapsedSeconds]);

  const apply = useCallback((cells: readonly [number, number, PlayCell][]) => {
    if (doneRef.current || cells.length === 0) return;
    setPlay((prev) => {
      let changed = false;
      const next = prev.map((row) => row.slice());
      for (const [r, c, v] of cells) {
        if (next[r]![c] !== v) {
          next[r]![c] = v;
          changed = true;
        }
      }
      if (!changed) return prev;
      if (startedRef.current === null) startedRef.current = Date.now();
      return next;
    });
    setWrong((w) => (w.size === 0 ? w : new Set()));
    setCheckNote(null);
  }, []);

  // After each change: save progress, and finish when the ink satisfies every clue.
  // The latest sign-in state, read by the effect below without re-running it when the session settles.
  const signedInRef = useRef(signedIn);
  signedInRef.current = signedIn;
  useEffect(() => {
    if (!restored || doneRef.current) return;
    const ink = inkOf(play);
    const anyMark = play.some((row) => row.some((cell) => cell !== 0));
    if (gridSolves(puzzle, ink)) {
      doneRef.current = true;
      const timeSeconds = Math.max(1, elapsedSeconds());
      setNow(timeSeconds);
      removeKey(progressKey(dateKey));
      const result: PuzzleResult = {
        puzzleDate: dateKey,
        score: checked ? 50 : 100,
        timeSeconds,
        resultJson: { rows: encodeGrid(ink), checked },
        completedAt: new Date().toISOString(),
      };
      saveResultWithSync('nonogram', dateKey, result, signedInRef.current);
      onSolved(result);
      return;
    }
    if (anyMark) {
      writeJson(progressKey(dateKey), {
        play: encodePlay(play),
        elapsed: elapsedSeconds(),
        checked,
      } satisfies Progress);
    }
  }, [play, checked, restored, puzzle, dateKey, elapsedSeconds, onSolved, signedInRef]);

  const rowDone = useMemo(() => rowClues.map((clue, r) => lineSatisfied(clue, play[r]!)), [rowClues, play]);
  const colDone = useMemo(
    () =>
      colClues.map((clue, c) =>
        lineSatisfied(
          clue,
          play.map((row) => row[c]!),
        ),
      ),
    [colClues, play],
  );

  const cellAt = (el: Element | null): { r: number; c: number } | null => {
    const cell = el?.closest<HTMLElement>('[data-cell]');
    if (!cell) return null;
    return { r: Number(cell.dataset.r), c: Number(cell.dataset.c) };
  };

  /* Pointer: a tap cycles the cell; a drag along a row or column paints the value the first cell took. */
  // `last` is the cell the drag painted most recently, along the axis.
  const paint = useRef<{ r: number; c: number; value: PlayCell; axis: 'row' | 'col' | null; last: number } | null>(
    null,
  );

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (doneRef.current || e.button !== 0) return;
    const hit = cellAt(e.target as Element);
    if (!hit) return;
    e.preventDefault();
    const value = nextPlayCell(play[hit.r]![hit.c]!);
    paint.current = { ...hit, value, axis: null, last: -1 };
    setFocus(hit);
    (e.target as HTMLElement).closest<HTMLElement>('[data-cell]')?.focus();
    gridRef.current?.setPointerCapture(e.pointerId);
    apply([[hit.r, hit.c, value]]);
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const p = paint.current;
    if (!p) return;
    const hit = cellAt(document.elementFromPoint(e.clientX, e.clientY));
    if (!hit || (hit.r === p.r && hit.c === p.c && p.axis === null)) return;
    if (p.axis === null) {
      if (hit.r === p.r) p.axis = 'row';
      else if (hit.c === p.c) p.axis = 'col';
      else return;
    }
    if (p.axis === 'row' ? hit.r !== p.r : hit.c !== p.c) return;
    // A fast swipe skips cells between two move events, so paint every cell from the last one painted to this one.
    const to = p.axis === 'row' ? hit.c : hit.r;
    const from = p.last === -1 ? (p.axis === 'row' ? p.c : p.r) : p.last;
    const step = to >= from ? 1 : -1;
    const cells: [number, number, PlayCell][] = [];
    for (let i = from; i !== to + step; i += step) cells.push(p.axis === 'row' ? [p.r, i, p.value] : [i, p.c, p.value]);
    p.last = to;
    apply(cells);
  };

  const endPaint = () => {
    paint.current = null;
  };

  // A right click crosses a cell out, the way a second tap does on a phone.
  const onContextMenu = (e: MouseEvent<HTMLDivElement>) => {
    const hit = cellAt(e.target as Element);
    if (!hit) return;
    e.preventDefault();
    apply([[hit.r, hit.c, play[hit.r]![hit.c] === 2 ? 0 : 2]]);
  };

  /* Keyboard, bound only while a cell has focus: arrows move, Space fills, X crosses, Backspace clears. */
  const moveTo = (r: number, c: number) => {
    const next = { r: Math.min(size - 1, Math.max(0, r)), c: Math.min(size - 1, Math.max(0, c)) };
    setFocus(next);
    gridRef.current?.querySelector<HTMLElement>(`[data-r="${next.r}"][data-c="${next.c}"]`)?.focus();
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const hit = cellAt(e.target as Element);
    if (!hit || e.metaKey || e.ctrlKey || e.altKey) return;
    const { r, c } = hit;
    switch (e.key) {
      case 'ArrowUp':
        e.preventDefault();
        return moveTo(r - 1, c);
      case 'ArrowDown':
        e.preventDefault();
        return moveTo(r + 1, c);
      case 'ArrowLeft':
        e.preventDefault();
        return moveTo(r, c - 1);
      case 'ArrowRight':
        e.preventDefault();
        return moveTo(r, c + 1);
      case 'Home':
        e.preventDefault();
        return moveTo(r, 0);
      case 'End':
        e.preventDefault();
        return moveTo(r, size - 1);
      case ' ':
      case 'Enter':
        e.preventDefault();
        return apply([[r, c, play[r]![c] === 1 ? 0 : 1]]);
      case 'x':
      case 'X':
        e.preventDefault();
        return apply([[r, c, play[r]![c] === 2 ? 0 : 2]]);
      case 'Backspace':
      case 'Delete':
        e.preventDefault();
        return apply([[r, c, 0]]);
      default:
    }
  };

  const check = () => {
    if (doneRef.current) return;
    const bad = wrongCells(solution, play);
    setChecked(true);
    setWrong(new Set(bad.map(([r, c]) => `${r}:${c}`)));
    setCheckNote(bad.length === 0 ? 'clean' : bad.length);
    if (startedRef.current === null) startedRef.current = Date.now();
  };

  const cellLabel = (r: number, c: number, state: CellState, isWrong: boolean): string => {
    const row = r + 1;
    const col = c + 1;
    if (isWrong && state === 'filled') {
      return t('cell-wrong-filled', { defaultValue: 'Row {{row}}, column {{col}}, filled, wrong', row, col });
    }
    if (isWrong && state === 'crossed') {
      return t('cell-wrong-crossed', { defaultValue: 'Row {{row}}, column {{col}}, crossed out, wrong', row, col });
    }
    switch (state) {
      case 'filled':
        return t('cell-filled', { defaultValue: 'Row {{row}}, column {{col}}, filled', row, col });
      case 'crossed':
        return t('cell-crossed', { defaultValue: 'Row {{row}}, column {{col}}, crossed out', row, col });
      default:
        return t('cell-empty', { defaultValue: 'Row {{row}}, column {{col}}, empty', row, col });
    }
  };

  // One finger paints (so the page never scrolls under a drag); two fingers pinch-zoom the page, which is how a
  // 15 x 15 weekend grid gets cells a thumb can hit on a phone.
  // Room for the longest clue at 12px mono (0.45rem a digit, 0.25rem between numbers) so a 15 x 15 grid keeps its cells.
  const clueWidth = (clue: readonly number[]) =>
    clue.reduce((w, n) => w + String(n).length * 0.45, 0) + (clue.length - 1) * 0.25;
  const rowHeaderWidth = `${Math.max(...rowClues.map(clueWidth)) + 0.5}rem`;
  const colHeaderHeight = `${Math.max(...colClues.map((c) => c.length)) * 1.1 + 0.4}rem`;
  const boundary = 'var(--site-text-muted)';

  return (
    <div className="flex flex-col gap-4">
      <p className="text-center text-sm text-site-text-muted">
        {t('how-to', {
          defaultValue:
            'The numbers give the runs of filled cells in each row and column. Tap to fill, tap again to cross out. Drag along a line to fill it.',
        })}
      </p>

      <div className="flex items-center justify-between gap-3">
        <p role="timer" className="font-mono text-sm text-site-text">
          <span className="text-site-text-muted">{t('timer-label', { defaultValue: 'Time' })}</span> {formatClock(now)}
        </p>
        <Button type="button" variant="default" size="sm" onClick={check}>
          <Check aria-hidden />
          {t('check', { defaultValue: 'Check' })}
        </Button>
      </div>

      <div
        ref={gridRef}
        role="grid"
        // A picture, not text: the grid keeps its left-to-right layout in Arabic too, so the arrow keys move the way
        // they point and row clues stay at the start of their row.
        dir="ltr"
        aria-label={t('grid-label', { defaultValue: 'Nonogram grid, {{size}} by {{size}}', size })}
        aria-rowcount={size + 1}
        aria-colcount={size + 1}
        className="mx-auto flex w-full max-w-lg touch-pinch-zoom select-none flex-col"
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endPaint}
        onPointerCancel={endPaint}
        onContextMenu={onContextMenu}
        onKeyDown={onKeyDown}
      >
        <div role="row" className="flex">
          <div aria-hidden className="shrink-0" style={{ width: rowHeaderWidth }} />
          {colClues.map((clue, c) => (
            <div
              key={c}
              role="columnheader"
              aria-label={
                colDone[c]
                  ? t('col-clue-done', {
                      defaultValue: 'Column {{col}}, clue {{clue}}, done',
                      col: c + 1,
                      clue: clue.join(' '),
                    })
                  : t('col-clue', { defaultValue: 'Column {{col}}, clue {{clue}}', col: c + 1, clue: clue.join(' ') })
              }
              className={cn(
                'flex flex-1 flex-col items-center justify-end gap-0.5 pb-1 font-mono text-xs tabular-nums',
                colDone[c] ? 'text-site-text-muted line-through' : 'text-site-text',
              )}
              style={{ height: colHeaderHeight }}
            >
              {clue.map((n, i) => (
                <span key={i} aria-hidden>
                  {n}
                </span>
              ))}
            </div>
          ))}
        </div>
        {play.map((row, r) => (
          <div key={r} role="row" className="flex">
            <div
              role="rowheader"
              aria-label={
                rowDone[r]
                  ? t('row-clue-done', {
                      defaultValue: 'Row {{row}}, clue {{clue}}, done',
                      row: r + 1,
                      clue: rowClues[r]!.join(' '),
                    })
                  : t('row-clue', {
                      defaultValue: 'Row {{row}}, clue {{clue}}',
                      row: r + 1,
                      clue: rowClues[r]!.join(' '),
                    })
              }
              className={cn(
                'flex shrink-0 items-center justify-end gap-1 pe-1.5 font-mono text-xs tabular-nums',
                rowDone[r] ? 'text-site-text-muted line-through' : 'text-site-text',
              )}
              style={{ width: rowHeaderWidth }}
            >
              {rowClues[r]!.map((n, i) => (
                <span key={i} aria-hidden>
                  {n}
                </span>
              ))}
            </div>
            {row.map((cell, c) => {
              const isWrong = wrong.has(`${r}:${c}`);
              const state = cellState(cell);
              return (
                <div
                  key={c}
                  role="gridcell"
                  data-cell=""
                  data-r={r}
                  data-c={c}
                  tabIndex={focus.r === r && focus.c === c ? 0 : -1}
                  aria-label={cellLabel(r, c, state, isWrong)}
                  className={cn(
                    // Raised while focused, so the next cells do not paint over the focus ring (K10).
                    'relative flex aspect-square flex-1 items-center justify-center border border-site-border focus-visible:z-10',
                    cell === 1 ? (isWrong ? 'bg-site-danger' : 'bg-site-text') : 'bg-site-bg',
                    cell === 2 && (isWrong ? 'text-site-danger' : 'text-site-text-muted'),
                  )}
                  style={{
                    ...(c > 0 && c % 5 === 0 ? { borderInlineStartColor: boundary } : null),
                    ...(r > 0 && r % 5 === 0 ? { borderTopColor: boundary } : null),
                  }}
                >
                  {cell === 2 ? <X className="size-3" aria-hidden strokeWidth={isWrong ? 3 : 2} /> : null}
                  {cell === 1 && isWrong ? <span aria-hidden className="size-1.5 rounded-full bg-site-bg" /> : null}
                </div>
              );
            })}
          </div>
        ))}
      </div>

      <p role="status" className="min-h-5 text-center text-sm text-site-text-muted">
        {checkNote === 'clean'
          ? t('check-clean', { defaultValue: 'Nothing you have marked is wrong.' })
          : typeof checkNote === 'number'
            ? t('check-wrong', {
                count: checkNote,
                defaultValue_one: '{{count}} cell is wrong.',
                defaultValue: '{{count}} cells are wrong.',
              })
            : ''}
      </p>
      <p className="text-center text-xs text-site-text-muted">
        {t('pinch-hint', { defaultValue: 'On a phone, pinch to zoom the grid.' })}{' '}
        {t('keys', { defaultValue: 'Keyboard: arrow keys move, Space fills, X crosses, Backspace clears.' })}{' '}
        {t('check-note', {
          defaultValue: 'Check marks wrong cells. A checked solve keeps your streak and ranks after clean solves.',
        })}
      </p>
    </div>
  );
}

/* ── The result ────────────────────────────────────────────────────────────── */

function NonogramResult({
  puzzle,
  dateKey,
  isToday,
  puzzleNumber,
  grid,
  checked,
  timeSeconds,
}: {
  puzzle: GeneratedNonogram;
  dateKey: string;
  isToday: boolean;
  puzzleNumber: number;
  grid: boolean[][] | null;
  checked: boolean;
  timeSeconds: number;
}) {
  const { t } = useTranslation('nonogram');
  const { size } = puzzle;
  const shareText = generateNonogramShare(puzzleNumber, size, timeSeconds, checked);

  return (
    <>
      <PuzzleResultStack>
        <PuzzleResultCard
          tone={checked ? 'neutral' : 'success'}
          title={
            checked
              ? t('solved-checked', { defaultValue: 'Solved with Check' })
              : t('solved', { defaultValue: 'Solved' })
          }
          description={
            checked
              ? t('solved-checked-detail', {
                  defaultValue: 'Your streak is kept. The board ranks checked solves after clean ones.',
                })
              : t('solved-detail', { defaultValue: 'Every clue holds, and nothing was guessed.' })
          }
          stats={[
            { key: 'time', value: formatClock(timeSeconds), label: t('stat-time', { defaultValue: 'Time' }) },
            {
              key: 'size',
              value: `${size}×${size}`,
              label: t('stat-grid', { defaultValue: 'Grid' }),
            },
          ]}
        >
          {grid ? <SolvedPicture grid={grid} /> : null}
        </PuzzleResultCard>
        <PuzzleShareRow
          gameMode="nonogram"
          dateKey={dateKey}
          shareText={shareText}
          shareLabel={t('share', { defaultValue: 'Share result' })}
        />
      </PuzzleResultStack>

      {isToday && (
        <DailyPuzzleLeaderboard
          gameMode="nonogram"
          dateKey={dateKey}
          score={checked ? 50 : 100}
          timeSeconds={timeSeconds}
          dnf={checked}
          completed
          resultJson={grid ? { rows: encodeGrid(grid), checked } : undefined}
        />
      )}
    </>
  );
}

/** The finished picture, read-only. It is the same grid every member solved, so it is no spoiler to show it. */
function SolvedPicture({ grid }: { grid: boolean[][] }) {
  const { t } = useTranslation('nonogram');
  return (
    <div
      role="img"
      aria-label={t('picture-label', { defaultValue: 'The solved picture' })}
      className="mx-auto flex w-full max-w-48 flex-col border border-site-border"
    >
      {grid.map((row, r) => (
        <div key={r} className="flex">
          {row.map((on, c) => (
            <div key={c} className={cn('aspect-square flex-1', on ? 'bg-site-text' : 'bg-site-bg')} />
          ))}
        </div>
      ))}
    </div>
  );
}
