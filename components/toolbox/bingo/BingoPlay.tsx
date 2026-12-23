import { useMemo, useState, type CSSProperties } from 'react';
import { Check, Megaphone, RotateCcw, Undo2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { ToolSwitch } from '@/components/toolbox/ToolFrame';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { EmptyState } from '@/components/ui/empty-state';
import { FilterChips } from '@/components/ui/filter-chips';
import { callLetter, cardProgress, drawCall, goalsFor, type BingoGoal } from '@/lib/toolbox/bingo';
import { BingoCardView } from './BingoCardView';
import { BingoPager } from './BingoPager';
import { BingoField, BingoSection } from './BingoSection';
import type { Bingo } from './use-bingo';

/** Winning cards named one by one; past this the rest are counted. */
const NAMED_WINNERS = 30;

function Caller({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  const confirm = useConfirm();
  const { setup, change, pool, play, setPlay, called, goal, standing } = bingo;
  const last = play.called.at(-1);
  const letter = last === undefined ? '' : callLetter(setup.kind, last);
  const before = play.called.slice(-6, -1).reverse();
  const left = pool.length - called.size;
  const winners = standing.flatMap((missing, i) => (missing === 0 ? [i] : []));
  const close = standing.filter((missing) => missing === 1).length;

  const goalLabel = (g: BingoGoal): string => {
    switch (g) {
      case 'line':
        return t('bingo-goal-line', { defaultValue: 'One line' });
      case 'two-lines':
        return t('bingo-goal-two', { defaultValue: 'Two lines' });
      case 'corners':
        return t('bingo-goal-corners', { defaultValue: 'Four corners' });
      case 'full':
        return t('bingo-goal-full', { defaultValue: 'Full card' });
    }
  };
  const name = (value: string) => `${callLetter(setup.kind, value)} ${value}`.trim();

  const call = () => {
    const next = drawCall(pool, play.called);
    if (next !== null) setPlay({ ...play, called: [...play.called, next] });
  };
  const toggle = (value: string) =>
    setPlay({ ...play, called: called.has(value) ? play.called.filter((v) => v !== value) : [...play.called, value] });
  const restart = async () => {
    const sure = await confirm({
      title: t('bingo-restart-title', { defaultValue: 'Start a new game?' }),
      description: t('bingo-restart-body', {
        defaultValue: 'Every call and every mark is cleared. The cards stay the same.',
      }),
      confirmLabel: t('bingo-restart', { defaultValue: 'New game' }),
    });
    if (sure) setPlay({ key: play.key, called: [], marks: {} });
  };

  return (
    <BingoSection
      title={t('bingo-caller', { defaultValue: 'Caller' })}
      count={t('bingo-called-of', { defaultValue: '{{n}} of {{total}} called', n: called.size, total: pool.length })}
    >
      <div className="bingo-stage" style={{ '--bingo-accent': setup.accent } as CSSProperties}>
        <div role="status" className="min-w-0">
          {setup.kind !== 'words' ? (
            <div key={last} className="bingo-ball bingo-call" data-empty={last === undefined || undefined}>
              {last === undefined ? (
                <span className="sr-only">{t('bingo-no-calls', { defaultValue: 'Nothing called yet' })}</span>
              ) : (
                <>
                  {letter && <span className="t-heading">{letter}</span>}
                  <span className="text-5xl font-semibold tracking-tight tabular-nums">{last}</span>
                </>
              )}
            </div>
          ) : (
            <p key={last} className="t-title bingo-call break-words" dir="auto">
              {last ?? t('bingo-no-calls', { defaultValue: 'Nothing called yet' })}
            </p>
          )}
        </div>
        {before.length > 0 && (
          <div className="flex min-w-0 flex-col gap-1">
            <h3 className="t-label">{t('bingo-before', { defaultValue: 'Before that' })}</h3>
            <p className="t-body text-site-text-muted break-words tabular-nums" dir="auto">
              {before.map(name).join(', ')}
            </p>
          </div>
        )}
      </div>
      <div className="flex flex-wrap gap-2">
        <Button variant="primary" onClick={call} disabled={left <= 0}>
          <Megaphone aria-hidden />
          {left > 0
            ? t('bingo-call', { defaultValue: 'Call next' })
            : t('bingo-all-called', { defaultValue: 'All called' })}
        </Button>
        <Button
          variant="default"
          disabled={!play.called.length}
          onClick={() => setPlay({ ...play, called: play.called.slice(0, -1) })}
        >
          <Undo2 aria-hidden />
          {t('bingo-undo', { defaultValue: 'Undo' })}
        </Button>
        <Button
          variant="default"
          disabled={!play.called.length && !Object.keys(play.marks).length}
          onClick={() => void restart()}
        >
          <RotateCcw aria-hidden />
          {t('bingo-restart', { defaultValue: 'New game' })}
        </Button>
      </div>
      <BingoField label={t('bingo-goal', { defaultValue: 'Playing for' })}>
        <FilterChips
          aria-label={t('bingo-goal', { defaultValue: 'Playing for' })}
          value={goal}
          onChange={(g) => change({ goal: g as BingoGoal })}
          chips={goalsFor(setup.kind).map((g) => ({ id: g, label: goalLabel(g) }))}
        />
      </BingoField>

      <div className="flex flex-col gap-2" aria-live="polite">
        <p className="t-body">
          {winners.length > 0
            ? t('bingo-winners', {
                defaultValue_one: '{{count}} card has bingo.',
                defaultValue: '{{count}} cards have bingo.',
                count: winners.length,
              })
            : t('bingo-no-winner', { defaultValue: 'No card has bingo yet.' })}{' '}
          {close > 0 &&
            t('bingo-close', {
              defaultValue_one: '{{count}} card needs one more.',
              defaultValue: '{{count}} cards need one more.',
              count: close,
            })}
        </p>
        {winners.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {winners.slice(0, NAMED_WINNERS).map((i) => (
              <Button
                key={i}
                variant="default"
                size="sm"
                aria-current={i === bingo.index || undefined}
                onClick={() => bingo.setIndex(i)}
              >
                {t('bingo-card-n', { defaultValue: 'Card {{n}}', n: i + 1 })}
              </Button>
            ))}
            {winners.length > NAMED_WINNERS && (
              <span className="t-meta self-center">
                {t('bingo-more-winners', { defaultValue: 'and {{n}} more', n: winners.length - NAMED_WINNERS })}
              </span>
            )}
          </div>
        )}
      </div>

      <div className="flex flex-col gap-3 border-t border-site-border pt-5">
        <h3 className="text-sm font-semibold">{t('bingo-board', { defaultValue: 'Board' })}</h3>
        <p className="t-meta">
          {t('bingo-board-hint', { defaultValue: 'Using your own balls or slips? Press what was drawn.' })}
        </p>
        <div dir="ltr" className="bingo-board" data-numbers={setup.kind !== 'words' || undefined}>
          {pool.map((value) => {
            const on = called.has(value);
            return (
              <Button
                key={value}
                variant="default"
                size="sm"
                aria-pressed={on}
                aria-label={name(value)}
                onClick={() => toggle(value)}
                className="h-auto max-w-full whitespace-normal"
              >
                {on && setup.kind === 'words' && <Check aria-hidden />}
                <span dir="auto">{value}</span>
              </Button>
            );
          })}
        </div>
      </div>
    </BingoSection>
  );
}

function Player({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  const { setup, cards, index, play, setPlay, called, goal } = bingo;
  const [follow, setFollow] = useState(true);
  const card = cards[index];
  const own = play.marks[index];

  const { marked, locked } = useMemo(() => {
    const auto = new Set<number>();
    if (follow) card?.cells.forEach((cell, i) => cell.type === 'item' && called.has(cell.value) && auto.add(i));
    return { marked: new Set([...auto, ...(own ?? [])]), locked: auto };
  }, [card, called, follow, own]);

  if (!card) return null;
  const { missing, cells } = cardProgress(card, goal, (i) => marked.has(i));

  const setMarks = (next: number[]) => setPlay({ ...play, marks: { ...play.marks, [index]: next } });

  return (
    <BingoSection
      bare
      title={t('bingo-your-card', { defaultValue: 'Card in play' })}
      action={
        <Button variant="ghost" size="sm" disabled={!own?.length} onClick={() => setMarks([])}>
          {t('bingo-clear-marks', { defaultValue: 'Clear marks' })}
        </Button>
      }
    >
      <div className="bingo-play" data-wide={card.cols === 9 || undefined}>
        <BingoCardView
          card={card}
          index={index}
          setup={setup}
          marked={marked}
          locked={locked}
          won={cells}
          onToggle={(i) => setMarks(own?.includes(i) ? own.filter((c) => c !== i) : [...(own ?? []), i])}
        />
      </div>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <BingoPager index={index} count={cards.length} onChange={bingo.setIndex} />
        <p className={missing === 0 ? 't-heading' : 't-body text-site-text-muted'} role="status">
          {missing === 0
            ? t('bingo-won', { defaultValue: 'Bingo on card {{n}}', n: index + 1 })
            : t('bingo-to-go', {
                defaultValue_one: '{{count}} square to go',
                defaultValue: '{{count}} squares to go',
                count: missing,
              })}
        </p>
      </div>
      <ToolSwitch
        label={t('bingo-follow', { defaultValue: 'Mark called squares for me' })}
        hint={t('bingo-follow-hint', { defaultValue: 'Follows the caller on this device' })}
        checked={follow}
        onCheckedChange={setFollow}
      />
    </BingoSection>
  );
}

export function BingoPlay({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  if (bingo.cards.length === 0) {
    return (
      <EmptyState
        title={t('bingo-play-empty', { defaultValue: 'No cards to play yet' })}
        description={t('bingo-play-empty-body', { defaultValue: 'Fill the list of squares first.' })}
        action={
          <Button variant="primary" onClick={() => bingo.setView('make')}>
            {t('bingo-play-empty-go', { defaultValue: 'Make cards' })}
          </Button>
        }
      />
    );
  }
  // Someone who opened a link to their own card is here to mark it; everyone else is here to call.
  return bingo.player ? (
    <>
      <Player bingo={bingo} />
      <Caller bingo={bingo} />
    </>
  ) : (
    <>
      <Caller bingo={bingo} />
      <Player bingo={bingo} />
    </>
  );
}
