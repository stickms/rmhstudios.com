import { useId, useLayoutEffect, useRef, useState } from 'react';
import { Shuffle } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { ToolSwitch } from '@/components/toolbox/ToolFrame';
import { LabeledInput } from '@/components/toolbox/fields';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { FilterChips } from '@/components/ui/filter-chips';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { BINGO_LIMITS, hasFreeSquare, itemsNeeded, keepCaret, newSeed, type BingoSize } from '@/lib/toolbox/bingo';
import { BingoAiHelper } from './BingoAiHelper';
import { BingoCardView } from './BingoCardView';
import { BingoPager } from './BingoPager';
import { BingoField, BingoSection } from './BingoSection';
import type { Bingo } from './use-bingo';

/** A text field that takes the direction of what is typed in it. */
function CardText({
  label,
  value,
  onChange,
  maxLength,
  hint,
  placeholder,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  maxLength: number;
  hint?: string;
  placeholder?: string;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        dir="auto"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        maxLength={maxLength}
        autoComplete="off"
        placeholder={placeholder}
        aria-describedby={hint ? `${id}-hint` : undefined}
      />
      {hint && (
        <p id={`${id}-hint`} className="t-meta">
          {hint}
        </p>
      )}
    </div>
  );
}

/** How many cards. What is typed stays as typed until it is a number in range; leaving the field shows the number used. */
function CardCount({ value, onChange }: { value: number; onChange: (value: number) => void }) {
  const { t } = useTranslation('toolbox');
  const id = useId();
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={id}>{t('bingo-count', { defaultValue: 'Number of cards' })}</Label>
      <Input
        id={id}
        type="number"
        inputMode="numeric"
        dir="ltr"
        min={1}
        max={BINGO_LIMITS.cards}
        step={1}
        value={draft ?? String(value)}
        onChange={(e) => {
          setDraft(e.target.value);
          const n = Math.floor(Number(e.target.value));
          if (n >= 1) onChange(Math.min(BINGO_LIMITS.cards, n));
        }}
        onBlur={() => setDraft(null)}
        aria-describedby={`${id}-hint`}
      />
      <p id={`${id}-hint`} className="t-meta">
        {t('bingo-count-hint', { defaultValue: 'Up to {{max}}', max: BINGO_LIMITS.cards })}
      </p>
    </div>
  );
}

/** The list of squares. When someone else's change lands in it, the caret stays on the line it was on. */
function SquaresField({
  id,
  value,
  onChange,
  describedBy,
}: {
  id: string;
  value: string;
  onChange: (value: string) => void;
  describedBy: string;
}) {
  const field = useRef<HTMLTextAreaElement>(null);
  /** The text and the selection as this person last left them. */
  const mine = useRef({ value, start: 0, end: 0 });
  const note = (el: HTMLTextAreaElement) => {
    mine.current = { value: el.value, start: el.selectionStart, end: el.selectionEnd };
  };
  useLayoutEffect(() => {
    const el = field.current;
    const was = mine.current;
    if (!el || value === was.value) return;
    const start = keepCaret(was.value, value, was.start);
    const end = keepCaret(was.value, value, was.end);
    if (document.activeElement === el) el.setSelectionRange(start, Math.max(start, end));
    mine.current = { value, start, end };
  }, [value]);
  return (
    <Textarea
      ref={field}
      id={id}
      dir="auto"
      rows={12}
      value={value}
      onChange={(e) => {
        note(e.target);
        onChange(e.target.value);
      }}
      onSelect={(e) => note(e.currentTarget)}
      maxLength={BINGO_LIMITS.text}
      aria-describedby={describedBy}
    />
  );
}

/** The set's words and looks, beside the cards they make. */
export function BingoEdit({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  const confirm = useConfirm();
  const listId = useId();
  const { setup, change, cards, pool, index } = bingo;
  const words = setup.kind === 'words';
  const needed = itemsNeeded(setup);
  const short = words ? needed - pool.length : 0;
  const card = cards[index];

  /** Dealing again ends a game that has calls in it, so it asks first. */
  const reshuffle = async () => {
    if (
      bingo.play.called.length > 0 &&
      !(await confirm({
        title: t('bingo-reshuffle-title', { defaultValue: 'Shuffle every card?' }),
        description: t('bingo-reshuffle-body', {
          defaultValue: 'The game in progress ends, and cards you already handed out will not match this set.',
        }),
        confirmLabel: t('bingo-shuffle', { defaultValue: 'Shuffle cards' }),
      }))
    )
      return;
    change({ seed: newSeed() });
  };

  return (
    <div className="bingo-desk">
      <div className="flex flex-col gap-9">
        <CardText
          label={t('bingo-title', { defaultValue: 'Title' })}
          value={setup.title}
          onChange={(title) => change({ title })}
          maxLength={BINGO_LIMITS.title}
          placeholder={t('bingo-untitled', { defaultValue: 'Untitled set' })}
          hint={t('bingo-title-hint', { defaultValue: 'Names the set, and heads every card' })}
        />
        {words && (
          <BingoSection
            title={t('bingo-squares', { defaultValue: 'Squares' })}
            count={t('bingo-squares-count', {
              defaultValue_one: '{{count}} square',
              defaultValue: '{{count}} squares',
              count: pool.length,
            })}
          >
            <div className="flex flex-col gap-2">
              <Label htmlFor={listId}>{t('bingo-list', { defaultValue: 'Squares, one per line' })}</Label>
              <SquaresField
                id={listId}
                value={setup.text}
                onChange={(text) => change({ text })}
                describedBy={`${listId}-count`}
              />
              <p id={`${listId}-count`} className="t-meta empty:hidden" aria-live="polite">
                {pool.length >= BINGO_LIMITS.items
                  ? t('bingo-list-max', { defaultValue: 'That is the most a set can hold.' })
                  : short > 0
                    ? t('bingo-list-short', {
                        defaultValue_one: 'A card needs {{count}} more.',
                        defaultValue: 'A card needs {{count}} more.',
                        count: short,
                      })
                    : pool.length < needed + 6
                      ? t('bingo-list-few', {
                          defaultValue: 'Every card holds nearly the same squares. Add a few to tell them apart.',
                        })
                      : ''}
              </p>
            </div>
            <BingoAiHelper
              items={pool}
              needed={needed}
              onAnswer={(answer, mode) =>
                change({
                  text: (mode === 'add' ? [...pool, ...answer.items] : answer.items).join('\n'),
                  ...(answer.title && (mode === 'replace' || !setup.title.trim()) ? { title: answer.title } : {}),
                })
              }
            />
          </BingoSection>
        )}
        <BingoSection title={t('bingo-design', { defaultValue: 'Card' })}>
          {words && (
            <BingoField label={t('bingo-size', { defaultValue: 'Size' })}>
              <FilterChips
                aria-label={t('bingo-size', { defaultValue: 'Size' })}
                value={String(setup.size)}
                onChange={(size) => change({ size: Number(size) as BingoSize })}
                chips={[
                  { id: '3', label: '3 × 3' },
                  { id: '4', label: '4 × 4' },
                  { id: '5', label: '5 × 5' },
                ]}
              />
            </BingoField>
          )}
          <div className="bingo-fields">
            <CardText
              label={t('bingo-header', { defaultValue: 'Header' })}
              value={setup.header}
              onChange={(header) => change({ header })}
              maxLength={BINGO_LIMITS.header}
              hint={t('bingo-header-hint', { defaultValue: 'One letter per column when the count matches' })}
            />
            <CardCount value={setup.cards} onChange={(count) => change({ cards: count })} />
            <LabeledInput
              type="color"
              label={t('bingo-colour', { defaultValue: 'Colour' })}
              value={setup.accent}
              onChange={(accent) => change({ accent })}
            />
            {hasFreeSquare(setup) && (
              <CardText
                label={t('bingo-free-text', { defaultValue: 'Free square says' })}
                value={setup.freeText}
                onChange={(freeText) => change({ freeText })}
                maxLength={BINGO_LIMITS.freeText}
                placeholder={t('bingo-free-default', { defaultValue: 'Free' })}
              />
            )}
          </div>
          {setup.kind !== 'balls90' && !(words && setup.size === 4) && (
            <ToolSwitch
              label={t('bingo-free', { defaultValue: 'Free square in the middle' })}
              checked={setup.free}
              onCheckedChange={(free) => change({ free })}
            />
          )}
        </BingoSection>
      </div>
      {card && (
        <BingoSection
          bare
          title={t('bingo-preview', { defaultValue: 'Preview' })}
          action={
            <Button variant="default" size="sm" onClick={() => void reshuffle()}>
              <Shuffle aria-hidden />
              {t('bingo-shuffle', { defaultValue: 'Shuffle cards' })}
            </Button>
          }
        >
          <BingoCardView card={card} index={index} setup={setup} />
          <BingoPager index={index} count={cards.length} onChange={bingo.setIndex} />
        </BingoSection>
      )}
    </div>
  );
}
