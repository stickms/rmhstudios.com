import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { Download, FileArchive, Link2, Printer, Shuffle } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { FieldError, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { LabeledInput } from '@/components/toolbox/fields';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { CopyButton } from '@/components/ui/copy-button';
import { FilterChips } from '@/components/ui/filter-chips';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { downloadBlob, safeFileName } from '@/lib/studio/export/download';
import {
  BINGO_LIMITS,
  bingoHash,
  hasFreeSquare,
  itemsNeeded,
  newSeed,
  type BingoCard,
  type BingoKind,
  type BingoSize,
} from '@/lib/toolbox/bingo';
import { BingoAiHelper } from './BingoAiHelper';
import { BingoCardView } from './BingoCardView';
import { BingoPager } from './BingoPager';
import { BingoPrint, pageLayouts } from './BingoPrint';
import { BingoField, BingoSection } from './BingoSection';
import { usePackedSetup, type Bingo } from './use-bingo';

/** A text field that takes the direction of what is typed in it. */
function TextField({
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

export function BingoMake({ bingo, notice }: { bingo: Bingo; notice?: ReactNode }) {
  const { t } = useTranslation('toolbox');
  const confirm = useConfirm();
  const listId = useId();
  const { setup, change, cards, pool, index } = bingo;
  const words = setup.kind === 'words';
  const needed = itemsNeeded(setup);
  const short = words ? needed - pool.length : 0;
  const card = cards[index];
  const packed = usePackedSetup(setup, bingo.ready && cards.length > 0);

  const layouts = pageLayouts(setup.kind);
  const [layoutIndex, setLayoutIndex] = useState(0);
  const layout = layouts[layoutIndex] ?? layouts[0]!;
  const [callList, setCallList] = useState(true);
  /** The cards on the printed sheets. They stay mounted after the dialog closes: iOS reads them late. */
  const [printing, setPrinting] = useState<{ cards: readonly BingoCard[]; run: number } | null>(null);
  const lastRun = useRef(0);
  const [saving, setSaving] = useState<'png' | 'zip' | null>(null);
  const [saveFailed, setSaveFailed] = useState(false);

  useEffect(() => {
    if (!printing || printing.run === lastRun.current) return;
    lastRun.current = printing.run;
    window.print();
  }, [printing]);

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

  const examples = [
    {
      id: 'trip',
      label: t('bingo-example-trip', { defaultValue: 'Road trip' }),
      text: t('bingo-example-trip-list', {
        defaultValue:
          'Red car\nRoad works\nCow\nCaravan\nPolice car\nTunnel\nSomeone asks for food\nMotorbike\nBridge\nHorse\nTractor\nWrong turn\nAre we there yet?\nPetrol station\nAeroplane\nRiver\nDog in a car\nRainbow\nTraffic jam\nSinging along\nWindmill\nLorry with a face\nToilet stop\nSheep\nHot air balloon\nRoundabout\nYellow car\nCastle\nTrain\nSomeone falls asleep',
      }),
    },
    {
      id: 'meeting',
      label: t('bingo-example-meeting', { defaultValue: 'Video meeting' }),
      text: t('bingo-example-meeting-list', {
        defaultValue:
          'You are on mute\nCan everyone see my screen?\nDog barks\nSorry, go ahead\nLet us circle back\nSomeone joins late\nChild walks in\nFrozen face\nCan you hear me?\nQuick win\nTake it offline\nWrong window shared\nTyping noises\nAwkward silence\nNext slide, please\nDoorbell rings\nHard stop at the hour\nWho just joined?\nEcho\nCamera off\nLow hanging fruit\nCoffee refill\nLet me share my screen\nI will follow up by email\nTwo people talk at once\nCat on the keyboard\nThis could be an email\nMy internet is slow\nAny other business?\nRunning five minutes over',
      }),
    },
    {
      id: 'film',
      label: t('bingo-example-film', { defaultValue: 'Film night' }),
      text: t('bingo-example-film-list', {
        defaultValue:
          'Car chase\nSlow motion\nSomeone says the title\nHero walks from an explosion\nPhone has no signal\nVillain explains the plan\nTraining montage\nFake name\nDramatic rain\nOne last job\nSplit up to search\nA mirror scare\nThe dog survives\nMaking a toast\nFlashback\nBreaking the fourth wall\nCountdown timer\nSomeone falls in water\nDisguise\nA map on the wall\nRooftop scene\nBroken glass\nA kiss\nSpit take\nSecret door\nSunset\nLast second rescue\nCameo\nSomeone faints\nSequel hint',
      }),
    },
  ];

  const loadExample = async (id: string) => {
    const example = examples.find((e) => e.id === id);
    if (!example) return;
    if (
      pool.length > 0 &&
      !examples.some((e) => e.text === setup.text) &&
      !(await confirm({
        title: t('bingo-replace-title', { defaultValue: 'Replace your list?' }),
        description: t('bingo-replace-body', { defaultValue: 'The squares you typed will be lost.' }),
        confirmLabel: t('bingo-replace-confirm', { defaultValue: 'Replace list' }),
        danger: true,
      }))
    )
      return;
    change({ text: example.text, title: example.label });
  };

  const fileStem = safeFileName(setup.title.trim() || t('bingo-file', { defaultValue: 'Bingo' }), 'bingo');
  const picture = async (i: number) => {
    const { cardImage } = await import('./card-image');
    const target = cards[i];
    if (!target) throw new Error('No card');
    return cardImage(target, setup, {
      free: setup.freeText.trim() || t('bingo-free-default', { defaultValue: 'Free' }),
      card: t('bingo-card-n', { defaultValue: 'Card {{n}}', n: i + 1 }),
      set: t('bingo-set-code', { defaultValue: 'Set {{code}}', code: setup.seed }),
    });
  };
  const save = async (what: 'png' | 'zip') => {
    setSaving(what);
    setSaveFailed(false);
    try {
      if (what === 'png') downloadBlob(await picture(index), `${fileStem} ${index + 1}.png`);
      else {
        const { buildArchive } = await import('@/lib/toolbox/convert/archive');
        const files = [];
        for (let i = 0; i < cards.length; i++) {
          files.push({ name: `${fileStem} ${i + 1}.png`, data: new Uint8Array(await (await picture(i)).arrayBuffer()) });
        }
        // Level 0: a PNG is compressed already.
        const [zip] = buildArchive(files, 'zip', 0);
        if (zip) downloadBlob(new Blob([zip.data as BlobPart], { type: 'application/zip' }), `${fileStem}.zip`);
      }
    } catch {
      setSaveFailed(true);
    } finally {
      setSaving(null);
    }
  };

  const linkTo = (hash: string) => `${window.location.origin}/tools/bingo${hash}`;

  return (
    <>
      {notice}
      <FilterChips
        className="-mt-2"
        aria-label={t('bingo-kind', { defaultValue: 'Kind of card' })}
        value={setup.kind}
        onChange={(kind) => change({ kind: kind as BingoKind })}
        chips={[
          { id: 'words', label: t('bingo-kind-words', { defaultValue: 'Words' }) },
          { id: 'balls75', label: t('bingo-kind-75', { defaultValue: '75-ball' }) },
          { id: 'balls90', label: t('bingo-kind-90', { defaultValue: '90-ball' }) },
        ]}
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
            <Textarea
              id={listId}
              dir="auto"
              rows={9}
              value={setup.text}
              onChange={(e) => change({ text: e.target.value })}
              maxLength={BINGO_LIMITS.text}
              aria-describedby={`${listId}-count`}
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
            <div className="flex flex-wrap items-center gap-2">
              <span className="t-meta">{t('bingo-examples', { defaultValue: 'Examples' })}</span>
              {examples.map((example) => (
                <Button
                  key={example.id}
                  variant="default"
                  size="sm"
                  aria-pressed={example.text === setup.text}
                  onClick={() => void loadExample(example.id)}
                >
                  {example.label}
                </Button>
              ))}
            </div>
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
        <div className="grid gap-4 sm:grid-cols-2">
          <TextField
            label={t('bingo-title', { defaultValue: 'Title' })}
            value={setup.title}
            onChange={(title) => change({ title })}
            maxLength={BINGO_LIMITS.title}
          />
          <TextField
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
            <TextField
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

      {card && (
        <>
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
            <div className="bingo-play" data-wide={card.cols === 9 || undefined}>
              <BingoCardView card={card} index={index} setup={setup} />
            </div>
            <BingoPager index={index} count={cards.length} onChange={bingo.setIndex} />
          </BingoSection>

          <BingoSection title={t('bingo-share-section-2', { defaultValue: 'Print and share' })}>
            <BingoField label={t('bingo-per-page', { defaultValue: 'Cards on a page' })}>
              <FilterChips
                aria-label={t('bingo-per-page', { defaultValue: 'Cards on a page' })}
                value={String(layout.perPage)}
                onChange={(value) => setLayoutIndex(layouts.findIndex((l) => String(l.perPage) === value))}
                chips={layouts.map((l) => ({ id: String(l.perPage), label: String(l.perPage) }))}
              />
            </BingoField>
            <ToolSwitch
              label={t('bingo-call-list', { defaultValue: 'Add a call list' })}
              hint={t('bingo-call-list-hint', { defaultValue: 'A last page for the caller to tick off' })}
              checked={callList}
              onCheckedChange={setCallList}
            />
            <div>
              <Button variant="primary" onClick={() => setPrinting({ cards, run: lastRun.current + 1 })}>
                <Printer aria-hidden />
                {t('bingo-print', { defaultValue: 'Print or save PDF' })}
              </Button>
            </div>
            <div className="flex flex-col gap-3 border-t border-site-border pt-5">
              <div className="flex flex-wrap gap-2">
                <Button
                  variant="default"
                  loading={saving === 'png'}
                  disabled={saving !== null}
                  onClick={() => void save('png')}
                >
                  <Download aria-hidden />
                  {t('bingo-png', { defaultValue: 'This card (PNG)' })}
                </Button>
                <Button
                  variant="default"
                  loading={saving === 'zip'}
                  disabled={saving !== null}
                  onClick={() => void save('zip')}
                >
                  <FileArchive aria-hidden />
                  {t('bingo-zip', { defaultValue: 'All cards (ZIP)' })}
                </Button>
                <CopyButton
                  variant="default"
                  size="default"
                  icon={Link2}
                  value={packed ? linkTo(bingoHash(packed, index)) : ''}
                  disabled={!packed}
                >
                  {t('bingo-link-card', { defaultValue: 'Link to card {{n}}', n: index + 1 })}
                </CopyButton>
                <CopyButton
                  variant="default"
                  size="default"
                  icon={Link2}
                  value={packed ? linkTo(bingoHash(packed)) : ''}
                  disabled={!packed}
                >
                  {t('bingo-link-set', { defaultValue: 'Link to the set' })}
                </CopyButton>
              </div>
              {saveFailed && (
                <FieldError>
                  {t('bingo-save-error', {
                    defaultValue: 'The picture could not be made. Try again, or print the card to a PDF.',
                  })}
                </FieldError>
              )}
              <p className="t-meta">
                {t('bingo-share-note', {
                  defaultValue:
                    'Send each player a card link to play on their phone. A link holds the whole set, so anyone with it can see every card. We do not store it.',
                })}
              </p>
            </div>
          </BingoSection>
        </>
      )}

      {printing && printing.cards === cards && (
        <BingoPrint cards={cards} setup={setup} layout={layout} callList={callList ? pool : null} />
      )}
    </>
  );
}
