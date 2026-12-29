import { useRef } from 'react';
import { FilePlus2, Plus, RotateCcw, RotateCw, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { SortableList } from '@/components/ui/sortable-list';
import { turned, type EditedPage } from '@/lib/toolbox/pdf/edits';
import { ItemView } from './ItemView';
import { useDrawnPage, useNear } from './use-page';
import type { Pdf } from './use-pdf';

const THUMB = 76;

function Thumb({ pdf, page }: { pdf: Pdf; page: EditedPage }) {
  const root = useRef<HTMLDivElement>(null);
  const near = useNear(root);
  const size = pdf.session!.sizeOf(page);
  const turn = (size.turn + page.turn) % 360;
  const [width, height] = [size.width, size.height];
  const scale = THUMB / Math.max(width, height);
  const { host, items } = useDrawnPage(pdf, page, scale, near);
  return (
    <div ref={root} className="grid shrink-0 place-items-center" style={{ width: THUMB, height: THUMB }}>
      <div dir="ltr" className="relative pdf-sheet outline-1 outline-site-border" style={{ width: width * scale, height: height * scale, transform: `rotate(${turn}deg)` }}>
        <div ref={host} className="absolute inset-0" />
        <svg aria-hidden viewBox={`0 0 ${width} ${height}`} className="absolute inset-0 size-full">
          {near && items.map((i) => <ItemView key={i.id} item={i} source={page.source} session={pdf.session!} />)}
        </svg>
      </div>
    </div>
  );
}

/** The document's pages in a list: their order, their turn, and pages from other files. */
export function PagesView({ pdf }: { pdf: Pdf }) {
  const { t } = useTranslation('toolbox');
  const { pages } = pdf.edits;
  const input = useRef<HTMLInputElement>(null);
  const move = (id: string, to: number) =>
    pdf.setPages((all) => {
      const from = all.findIndex((p) => p.id === id);
      const place = Math.max(0, Math.min(all.length - 1, to));
      return from === place ? all : all.toSpliced(from, 1).toSpliced(place, 0, all[from]!);
    });
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap gap-3">
        <Button onClick={() => input.current?.click()} loading={pdf.opening}>
          <Plus aria-hidden />
          {t('pdf-add-files', { defaultValue: 'Add files' })}
        </Button>
        <Button onClick={() => void pdf.addBlank(pages.length)}>
          <FilePlus2 aria-hidden />
          {t('pdf-add-blank', { defaultValue: 'Add blank page' })}
        </Button>
        <Input
          ref={input}
          type="file"
          multiple
          accept="application/pdf,.pdf,image/*,.heic,.heif"
          tabIndex={-1}
          aria-hidden
          className="sr-only"
          onChange={(e) => {
            const files = Array.from(e.target.files ?? []);
            e.target.value = '';
            if (files.length) void pdf.open(files, pages.length);
          }}
        />
      </div>
      <SortableList
        items={pages as EditedPage[]}
        onReorder={(next) => pdf.setPages(() => next)}
        itemLabel={(p) => t('pdf-page', { defaultValue: 'Page {{number}}', number: pages.indexOf(p) + 1 })}
        rowClassName="px-0"
        handleClassName="max-sm:hidden"
        controlsClassName="max-sm:flex-col"
        renderItem={(page, index) => (
          <div className="flex min-w-0 items-center gap-3">
            <Thumb pdf={pdf} page={page} />
            <Input
              key={`${page.id}:${index}`}
              type="number"
              inputMode="numeric"
              min={1}
              max={pages.length}
              dir="ltr"
              defaultValue={index + 1}
              aria-label={t('pdf-place', { defaultValue: 'Place of page {{number}}', number: index + 1 })}
              className="w-16 shrink-0 pointer-coarse:h-11"
              onBlur={(e) => e.target.value && move(page.id, Number(e.target.value) - 1)}
              onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
            />
            <div className="ms-auto flex shrink-0">
              <IconButton icon={RotateCcw} className="max-sm:hidden" label={t('pdf-turn-left', { defaultValue: 'Turn page {{number}} left', number: index + 1 })} onClick={() => pdf.setPages((all) => all.map((p) => (p.id === page.id ? { ...p, turn: turned(p.turn, -90) } : p)))} />
              <IconButton icon={RotateCw} label={t('pdf-turn-right', { defaultValue: 'Turn page {{number}} right', number: index + 1 })} onClick={() => pdf.setPages((all) => all.map((p) => (p.id === page.id ? { ...p, turn: turned(p.turn, 90) } : p)))} />
              <IconButton icon={Trash2} label={t('pdf-delete-page', { defaultValue: 'Delete page {{number}}', number: index + 1 })} disabled={pages.length === 1} onClick={() => pdf.setPages((all) => all.filter((p) => p.id !== page.id))} />
            </div>
          </div>
        )}
      />
    </div>
  );
}
