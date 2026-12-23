import { useEffect, useRef, useState } from 'react';
import { Download, FileArchive, Printer } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { FieldError, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { Button } from '@/components/ui/button';
import { FilterChips } from '@/components/ui/filter-chips';
import { downloadBlob, safeFileName } from '@/lib/shared/download';
import type { BingoCard } from '@/lib/toolbox/bingo';
import { BingoCardView } from './BingoCardView';
import { BingoPager } from './BingoPager';
import { BingoPrint, pageLayouts } from './BingoPrint';
import { BingoField, BingoSection } from './BingoSection';
import type { Bingo } from './use-bingo';

/** The cards on paper, or as pictures. */
export function BingoPaper({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  const { setup, cards, pool, index } = bingo;
  const card = cards[index];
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
          files.push({
            name: `${fileStem} ${i + 1}.png`,
            data: new Uint8Array(await (await picture(i)).arrayBuffer()),
          });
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

  if (!card) return null;
  return (
    <div className="bingo-desk">
      <BingoSection title={t('bingo-print-section', { defaultValue: 'Print and download' })}>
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
          </div>
          {saveFailed && (
            <FieldError>
              {t('bingo-save-error', {
                defaultValue: 'The picture could not be made. Try again, or print the card to a PDF.',
              })}
            </FieldError>
          )}
        </div>
      </BingoSection>
      <BingoSection bare title={t('bingo-preview', { defaultValue: 'Preview' })}>
        <BingoCardView card={card} index={index} setup={setup} />
        <BingoPager index={index} count={cards.length} onChange={bingo.setIndex} />
      </BingoSection>
      {printing && printing.cards === cards && (
        <BingoPrint cards={cards} setup={setup} layout={layout} callList={callList ? pool : null} />
      )}
    </div>
  );
}
