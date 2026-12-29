import { useEffect, useRef, useState, type CSSProperties, type FormEvent } from 'react';
import type { TFunction } from 'i18next';
import { Eraser, ImagePlus, MousePointer2, PenLine, Redo2, Save, Signature as SignatureIcon, Type, Undo2, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Notice } from '@/components/ui/rules';
import { Select } from '@/components/ui/select';
import { Tabs } from '@/components/ui/tabs';
import { FileDrop } from '@/components/toolbox/convert/ui/FileDrop';
import { FieldError, ToolFrame, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { orFallback } from '@/lib/errors/settle';
import type { EditedPage, Item, TextItem } from '@/lib/toolbox/pdf/edits';
import { boundsOf, type Point } from '@/lib/toolbox/pdf/geometry';
import { fromShown, levelOn, type Turn } from '@/lib/toolbox/pdf/place';
import type { OpenFailure } from './facts';
import { loadFace } from './fonts';
import { DrawOptions, EditHint, EraseOptions, ItemOptions } from './Options';
import { PagesView } from './PagesView';
import { PageView } from './PageView';
import { SignDialog, type Signature } from './SignDialog';
import { PENS, type Tool } from './tools';
import { usePdf, type Failure, type Pdf } from './use-pdf';
import '@/app/palettes/pdf.css';
import './pdf.css';

const ACCEPT = 'application/pdf,.pdf,image/*,.heic,.heif';
const ZOOMS = [100, 150, 200, 300] as const;

function openFailure(t: TFunction, reason: OpenFailure): string {
  switch (reason) {
    case 'connection':
      return t('pdf-err-connection', { ns: 'toolbox', defaultValue: 'Part of the editor could not be downloaded. Check the connection and try again.' });
    case 'password':
      return t('pdf-err-password', { ns: 'toolbox', defaultValue: 'This PDF opens with a password. The copy you save will have the same one.' });
    case 'owner':
      return t('pdf-err-owner', { ns: 'toolbox', defaultValue: 'The owner of this PDF does not allow changes. Their password unlocks it.' });
    case 'wrong':
      return t('pdf-err-wrong', { ns: 'toolbox', defaultValue: 'That password does not unlock this PDF. Try it again.' });
    default:
      return t('pdf-err-unreadable', { ns: 'toolbox', defaultValue: 'This file could not be opened. Try another PDF, or a PNG or JPEG.' });
  }
}

function OpenProblem({ failure, pdf }: { failure: Failure; pdf: Pdf }) {
  const { t } = useTranslation('toolbox');
  const [password, setPassword] = useState('');
  const locked = failure.reason === 'password' || failure.reason === 'owner' || failure.reason === 'wrong';
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (password) void pdf.open([failure.file], failure.first ? null : pdf.edits.pages.length, password);
  };
  return (
    <Notice tone="danger">
      <div className="flex flex-col gap-3">
        <p className="t-body">{openFailure(t, failure.reason)}</p>
        {locked && (
          <form onSubmit={submit} className="flex flex-wrap items-end gap-3">
            <div className="flex min-w-48 flex-1 flex-col gap-2">
              <Label htmlFor="pdf-password">{t('pdf-password', { defaultValue: 'Password' })}</Label>
              <Input id="pdf-password" type="password" autoComplete="off" value={password} onChange={(e) => setPassword(e.target.value)} />
            </div>
            <Button type="submit" variant="primary" disabled={!password} loading={pdf.opening}>
              {t('pdf-unlock', { defaultValue: 'Open' })}
            </Button>
          </form>
        )}
      </div>
    </Notice>
  );
}

/** The page nearest the middle of the window, and the place on it that is there, so what is added can be seen. */
function inView(pages: readonly EditedPage[]): { page: EditedPage; shown: Point } | null {
  const middle = { x: innerWidth / 2, y: innerHeight / 2 };
  let best: { page: EditedPage; shown: Point; far: number } | null = null;
  for (const el of document.querySelectorAll<HTMLElement>('[data-pdf-page]')) {
    const page = pages.find((p) => p.id === el.dataset.pdfPage);
    const box = el.getBoundingClientRect();
    if (!page) continue;
    const y = Math.max(box.top, Math.min(box.bottom, middle.y));
    const far = Math.abs(y - middle.y);
    if (!best || far < best.far) best = { page, far, shown: { x: 0.5, y: Math.max(0.12, Math.min(0.88, (y - box.top) / box.height)) } };
  }
  return best;
}

/**
 * A PDF's own text, changed where it is; a scan's too, once its words are read. Pages are drawn by pdf.js, changed and
 * saved by pdf-lib, and what is replaced or erased is taken out of the file. All of it happens in the browser.
 */
export function PdfTool() {
  const { t } = useTranslation('toolbox');
  const pdf = usePdf();
  const { file } = pdf;
  return (
    <ToolFrame slug="pdf">
      {!file && (
        <FileDrop
          accept={ACCEPT}
          label={t('pdf-drop', { defaultValue: 'Choose a PDF to edit' })}
          hint={t('pdf-drop-hint', { defaultValue: 'Scans and photos of pages work too. Several files become one document.' })}
          buttonLabel={t('pdf-choose', { defaultValue: 'Choose files' })}
          onFiles={(files) => void pdf.open(files)}
        />
      )}
      {!file && pdf.opening && (
        <p className="t-meta" role="status">
          {t('pdf-opening', { defaultValue: 'Opening the file' })}
        </p>
      )}
      {pdf.failure && <OpenProblem key={pdf.failure.file.name} failure={pdf.failure} pdf={pdf} />}
      {file && <Editor pdf={pdf} name={file.name} signed={file.signed} />}
      {!file && <p className="t-meta">{t('pdf-privacy', { defaultValue: 'Files are opened, changed and saved in this browser, and nothing is uploaded. Up to a few hundred pages works well.' })}</p>}
    </ToolFrame>
  );
}

function Editor({ pdf, name, signed }: { pdf: Pdf; name: string; signed: boolean }) {
  const { t, i18n } = useTranslation('toolbox');
  const confirm = useConfirm();
  const [view, setView] = useState<'edit' | 'pages'>('edit');
  const [tool, setTool] = useState<Tool>('edit');
  const [drawing, setDrawing] = useState(PENS.pen);
  const [blackOut, setBlackOut] = useState(false);
  const [zoom, setZoom] = useState(100);
  const [signing, setSigning] = useState(false);
  const [pictureFailed, setPictureFailed] = useState(false);
  const picture = useRef<HTMLInputElement>(null);
  const options = useRef<HTMLDivElement>(null);
  const column = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const { pages } = pdf.edits;
  const session = pdf.session!;

  useEffect(() => {
    const seen = new ResizeObserver(([entry]) => setWidth(Math.floor(entry!.contentRect.width)));
    seen.observe(column.current!);
    return () => seen.disconnect();
  }, []);

  const choose = (next: Tool) => {
    setTool(next);
    if (next !== 'edit') pdf.select(null);
  };
  // After the options are drawn for what was just selected.
  const [asked, setAsked] = useState(0);
  const toOptions = () => setAsked((n) => n + 1);
  useEffect(() => {
    if (asked) options.current?.querySelector<HTMLElement>('textarea, input, button')?.focus();
  }, [asked]);

  const add = (page: EditedPage, item: Item) => {
    pdf.put(page.id, item);
    // Drawing and erasing go on until another tool is taken. Anything else is moved into place next.
    if (item.kind === 'text' || item.kind === 'picture' || tool === 'edit') {
      setTool('edit');
      pdf.select({ page: page.id, item: item.id });
    }
  };

  const addText = async (page: EditedPage, at: Point, turn: Turn) => {
    // New text looks like what was edited last.
    const last = pages.flatMap((p) => p.items).findLast((i) => i.kind === 'text');
    const face = { family: last?.family ?? 'sans', bold: false, italic: false } as const;
    await orFallback(loadFace(face), undefined, { source: 'pdf-editor' });
    const item: TextItem = {
      id: crypto.randomUUID(), kind: 'text', text: '', ...at, angle: levelOn(turn), size: last && last.size >= 6 ? Math.round(last.size) : 12, ...face,
      color: last?.color ?? '#000000', own: null, stretch: 1, tracking: 0, wordGap: null, rtl: false,
    };
    add(page, item);
    toOptions();
  };

  /** Puts something in the middle of what is on the screen, `wide` points across at most. */
  const place = (shape: { width: number; height: number }, wide: number, make: (box: { x: number; y: number; width: number; height: number; angle: number }) => Item) => {
    const seen = inView(pages);
    if (!seen) return;
    const size = session.sizeOf(seen.page);
    const turn = ((size.turn + seen.page.turn) % 360) as Turn;
    const [w, h] = turn % 180 ? [size.height, size.width] : [size.width, size.height];
    const k = Math.min(Math.min(wide, w * 0.6) / shape.width, (h * 0.5) / shape.height);
    const [width, height] = [shape.width * k, shape.height * k];
    const c = fromShown({ x: seen.shown.x * w, y: seen.shown.y * h }, turn, size);
    add(seen.page, make({ x: c.x - width / 2, y: c.y - height / 2, width, height, angle: levelOn(turn) }));
  };

  const addPicture = async (from: File | HTMLCanvasElement, wide: number) => {
    setPictureFailed(false);
    try {
      const made = await pdf.addPicture(from);
      place(made, wide, (box) => ({ id: crypto.randomUUID(), kind: 'picture', source: made.source, ...box }));
    } catch {
      setPictureFailed(true);
    }
  };
  const sign = (signature: Signature) => {
    setSigning(false);
    if (signature instanceof HTMLCanvasElement) return void addPicture(signature, 160);
    const { strokes, color, width: stroke } = signature;
    const bounds = boundsOf(strokes.flat());
    place({ width: Math.max(1, bounds.width), height: Math.max(1, bounds.height) }, 160, (box) => {
      const k = box.width / Math.max(1, bounds.width);
      const [cos, sin] = [Math.cos(box.angle), Math.sin(box.angle)];
      const turned = (p: Point): Point => {
        const [dx, dy] = [(p.x - bounds.x - bounds.width / 2) * k, (p.y - bounds.y - bounds.height / 2) * k];
        return { x: box.x + box.width / 2 + dx * cos - dy * sin, y: box.y + box.height / 2 + dx * sin + dy * cos };
      };
      return { id: crypto.randomUUID(), kind: 'ink', shape: 'pen', color, width: Math.max(0.6, stroke * k), strokes: strokes.map((s) => s.map(turned)) };
    });
  };

  const close = async () => {
    if (pdf.unsaved && !(await confirm({ title: t('pdf-close-title', { defaultValue: 'Close without saving?' }), description: t('pdf-close-body', { defaultValue: 'The changes since the last save will be lost.' }), confirmLabel: t('pdf-close', { defaultValue: 'Close' }), danger: true }))) return;
    pdf.close();
  };

  const acceptCovered = (on: readonly number[]) =>
    confirm({
      title: t('pdf-covered-title', { defaultValue: 'Some lines are only covered' }),
      description: t('pdf-covered-body', {
        count: on.length,
        pages: new Intl.ListFormat(i18n.language).format(on.map(String)),
        defaultValue_one: 'On page {{pages}}, a line or drawing runs through an erased area. It is hidden there, but it is still in the file and someone could get it back.',
        defaultValue_other: 'On pages {{pages}}, lines or drawings run through erased areas. They are hidden there, but they are still in the file and someone could get them back.',
      }),
      confirmLabel: t('pdf-covered-save', { defaultValue: 'Save anyway' }),
      danger: true,
    });

  const status =
    pdf.saving !== null
      ? t('pdf-saving', { defaultValue: 'Saving page {{done}} of {{total}}', done: Math.min(pages.length, pdf.saving + 1), total: pages.length })
      : pdf.outcome === 'saved'
        ? t('pdf-saved', { defaultValue: 'Saved' })
        : t('pdf-count', { count: pages.length, defaultValue_one: '{{count}} page', defaultValue_other: '{{count}} pages' });

  const tools = [
    { id: 'edit', icon: MousePointer2, label: t('pdf-tool-select', { defaultValue: 'Select' }) },
    { id: 'text', icon: Type, label: t('pdf-tool-text', { defaultValue: 'Text' }) },
    { id: 'draw', icon: PenLine, label: t('pdf-tool-draw', { defaultValue: 'Draw' }) },
    { id: 'erase', icon: Eraser, label: t('pdf-tool-erase', { defaultValue: 'Erase' }) },
  ] as const;

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-3">
        <h2 className="t-heading min-w-0 flex-1 truncate" dir="auto" title={name}>
          {name}
        </h2>
        <IconButton icon={X} label={t('pdf-close-file', { defaultValue: 'Close file' })} onClick={() => void close()} />
      </div>
      {signed && (
        <Notice tone="danger">
          <p className="t-body">{t('pdf-signed', { defaultValue: 'This PDF has a certificate signature. A changed copy will no longer count as signed.' })}</p>
        </Notice>
      )}
      <Tabs
        idBase="pdf"
        aria-label={t('pdf-views', { defaultValue: 'Editor views' })}
        value={view}
        onChange={(id) => {
          pdf.select(null);
          setView(id as typeof view);
        }}
        tabs={[
          { id: 'edit', label: t('pdf-view-edit', { defaultValue: 'Edit' }) },
          { id: 'pages', label: t('pdf-view-pages', { defaultValue: 'Pages' }) },
        ]}
      />
      <div className="pdf-bar site-sticky-pinned sticky z-10 flex flex-col gap-2 border-b border-site-border bg-site-bg pb-3">
        <div role="toolbar" aria-label={t('pdf-bar', { defaultValue: 'Undo and save' })} className="flex min-h-11 items-center gap-1">
          <IconButton icon={Undo2} label={t('pdf-undo', { defaultValue: 'Undo' })} disabled={!pdf.canUndo} onClick={pdf.undo} />
          <IconButton icon={Redo2} label={t('pdf-redo', { defaultValue: 'Redo' })} disabled={!pdf.canRedo} onClick={pdf.redo} />
          <span className="t-meta min-w-0 flex-1 truncate ps-1" role="status">
            {status}
          </span>
          {view === 'edit' && (
            <Select aria-label={t('pdf-zoom', { defaultValue: 'Zoom' })} value={String(zoom)} onChange={(e) => setZoom(Number(e.target.value))} className="w-24">
              {ZOOMS.map((z) => (
                <option key={z} value={z}>
                  {z}%
                </option>
              ))}
            </Select>
          )}
          <Button variant="primary" loading={pdf.saving !== null} onClick={() => void pdf.save(acceptCovered)} className="ms-1">
            <Save aria-hidden />
            {t('pdf-save', { defaultValue: 'Save' })}
          </Button>
        </div>
        {view === 'edit' && (
          <>
            <div role="toolbar" aria-label={t('pdf-tools', { defaultValue: 'Tools' })} className="pdf-tools">
              <div className="pdf-tray" style={{ '--pdf-tool': tools.findIndex((x) => x.id === tool) } as CSSProperties}>
                <span className="pdf-thumb" aria-hidden />
                {tools.map(({ id, icon: Icon, label }) => (
                  <Button key={id} variant="ghost" size="icon" aria-pressed={tool === id} onClick={() => choose(id)}>
                    <Icon aria-hidden />
                    {label}
                  </Button>
                ))}
              </div>
              <div className="pdf-tray">
              <Button variant="ghost" size="icon" onClick={() => picture.current?.click()}>
                <ImagePlus aria-hidden />
                {t('pdf-tool-picture', { defaultValue: 'Picture' })}
              </Button>
              <Button variant="ghost" size="icon" onClick={() => setSigning(true)}>
                <SignatureIcon aria-hidden />
                {t('pdf-tool-sign', { defaultValue: 'Sign' })}
              </Button>
              </div>
            </div>
            <div ref={options}>
              {tool === 'edit' && (pdf.selected ? <ItemOptions pdf={pdf} /> : <EditHint />)}
              {tool === 'text' && <p className="t-meta flex min-h-11 items-center">{t('pdf-text-hint', { defaultValue: 'Select a place on a page for the text.' })}</p>}
              {tool === 'draw' && <DrawOptions drawing={drawing} onChange={setDrawing} />}
              {tool === 'erase' && <EraseOptions black={blackOut} onChange={setBlackOut} />}
            </div>
          </>
        )}
      </div>
      {pdf.outcome === 'failed' && <FieldError>{t('pdf-save-failed', { defaultValue: 'The PDF could not be saved. Undo the last change and try again.' })}</FieldError>}
      {pictureFailed && <FieldError>{t('pdf-picture-failed', { defaultValue: 'That picture could not be opened. Try a PNG or a JPEG.' })}</FieldError>}
      <Input
        ref={picture}
        type="file"
        accept="image/*,.heic,.heif"
        tabIndex={-1}
        aria-hidden
        className="sr-only"
        onChange={(e) => {
          const chosen = e.target.files?.[0];
          e.target.value = '';
          if (chosen) void addPicture(chosen, 240);
        }}
      />
      <SignDialog open={signing} onClose={() => setSigning(false)} onSign={sign} />
      <div ref={column} role="tabpanel" id={`pdf-panel-${view}`} aria-labelledby={`pdf-tab-${view}`}>
        {view === 'pages' ? (
          <PagesView pdf={pdf} />
        ) : (
          <div className="flex flex-col gap-6 overflow-x-auto p-px">
            {width > 0 &&
              pages.map((page, i) => {
                const size = session.sizeOf(page);
                const across = (size.turn + page.turn) % 180 ? size.height : size.width;
                return <PageView key={page.id} pdf={pdf} page={page} number={i + 1} size={size} scale={((width - 2) / across) * (zoom / 100)} tool={tool} drawing={drawing} blackOut={blackOut} onText={(p, at, turn) => void addText(p, at, turn)} onAdd={add} onOptions={toOptions} />;
              })}
          </div>
        )}
      </div>
      {(session.read.size ?? 0) > 0 && (
        <ToolSwitch
          label={t('pdf-searchable', { defaultValue: 'Searchable scans' })}
          hint={t('pdf-searchable-hint', { defaultValue: 'The words that were read can be searched and copied in the saved file.' })}
          checked={pdf.searchable}
          onCheckedChange={pdf.setSearchable}
        />
      )}
    </div>
  );
}
