import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { begin, redo, step, undo, withItem, withoutItem, withPage, type EditedPage, type Edits, type FieldValue, type History, type Item, type TextItem } from '@/lib/toolbox/pdf/edits';
import { inside, type Point } from '@/lib/toolbox/pdf/geometry';
import { layLine } from '@/lib/toolbox/pdf/layout';
import { isPdf, modelFor } from '@/lib/toolbox/ocr';
import type { TextLine } from '@/lib/toolbox/pdf/lines';
import { downloadBlob, safeFileName } from '@/lib/shared/download';
import { closeReader, OcrError, readPage, type OcrFailure, type OcrStage } from '../ocr/read-picture';
import { useOcrLanguage } from '../ocr/use-ocr-language';
import { decodePicture } from '../convert/canvas-engine';
import { faceNow, loadFace, metricsOf } from './fonts';
import type { ReadBox } from './scan';
import { itemOf, wordsOf } from './scan';
import { cornersOfLine, OpenError, readKey, type OpenFailure, type PageFacts } from './facts';
import type { Session } from './session';

/** The editor's own code, pdf.js and pdf-lib, brought when the first file is opened. */
const loadParts = async () => {
  try {
    const [{ Session }, { blankPage, picturePage, pictureFile }] = await Promise.all([import('./session'), import('./new-pages')]);
    return { Session, blankPage, picturePage, pictureFile };
  } catch {
    throw new OpenError('connection');
  }
};

/** A line of a page that can be changed: its own text, or read from its picture. */
export interface Line {
  key: string;
  text: string;
  corners: readonly Point[];
  own: TextLine | null;
  /** How its picture is found, for one that is a picture of text. */
  box: ReadBox | null;
}

const boxCorners = (b: ReadBox): Point[] => {
  const [cos, sin] = [Math.cos(b.angle), Math.sin(b.angle)];
  return ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([i, j]) => {
    const [dx, dy] = [(i * b.width) / 2, (j * b.height) / 2];
    return { x: b.x + dx * cos - dy * sin, y: b.y + dx * sin + dy * cos };
  });
};
/** The box around a line of hidden text, for its picture to be looked at. */
const boxAround = (l: TextLine): ReadBox => {
  const [a, , c] = cornersOfLine(l) as [Point, Point, Point, Point];
  return { text: l.text, x: (a.x + c.x) / 2, y: (a.y + c.y) / 2, width: l.width * 1.02, height: l.size * 1.3, angle: l.angle };
};

export function linesFor(facts: PageFacts, read: readonly ReadBox[]): Line[] {
  return [
    ...facts.lines.map((own, i): Line => ({ key: `t${i}`, text: own.text, corners: cornersOfLine(own), own, box: own.hidden ? boxAround(own) : null })),
    ...read.map((box, i): Line => ({ key: `r${i}`, text: box.text, corners: boxCorners(box), own: null, box })),
  ];
}

export type Selection = { page: string; item: string } | null;
export type Failure = { reason: OpenFailure; file: File; first: boolean };
export type Reading = { stage: OcrStage } | { failed: OcrFailure };

const EMPTY: History<Edits> = begin({ pages: [], fields: {} });
const newId = () => crypto.randomUUID();

export function usePdf() {
  const [language, setLanguage] = useOcrLanguage();
  const model = modelFor(language);
  const session = useRef<Session | null>(null);
  const [file, setFile] = useState<{ name: string; id: string; signed: boolean } | null>(null);
  const [history, setHistory] = useState(EMPTY);
  const [selection, setSelection] = useState<Selection>(null);
  const [opening, setOpening] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [saving, setSaving] = useState<number | null>(null);
  const [outcome, setOutcome] = useState<'saved' | 'failed' | null>(null);
  const [savedAs, setSavedAs] = useState<Edits | null>(null);
  const [reading, setReading] = useState<ReadonlyMap<string, Reading>>(new Map());
  /** Counts up as fonts and read lines arrive, which are kept outside React. */
  const [arrived, setArrived] = useState(0);
  const [searchable, setSearchable] = useState(true);
  const latest = useRef(history);
  latest.current = history;
  /** Items as they were made from a line. One that is still the same has changed nothing, so the page keeps its own letters. */
  const fresh = useRef(new Map<string, Item>());
  const lastKey = useRef<string | null>(null);
  const readQueue = useRef<AbortController | null>(null);

  const commit = useCallback((next: History<Edits>) => {
    latest.current = next;
    setHistory(next);
  }, []);
  /** Changes the document. Changes in a row with one key are one step to undo. */
  const change = useCallback(
    (to: (now: Edits) => Edits, key: string | null = null) => {
      const h = latest.current;
      const now = to(h.now);
      if (now === h.now) return;
      commit(key !== null && key === lastKey.current ? { ...h, now, next: [] } : step(h, now));
      lastKey.current = key;
      setOutcome(null);
    },
    [commit],
  );
  const select = useCallback((next: Selection) => {
    lastKey.current = null;
    setSelection(next);
  }, []);

  const close = useCallback(() => {
    readQueue.current?.abort();
    session.current?.close();
    session.current = null;
    closeReader();
    fresh.current.clear();
    lastKey.current = null;
    commit(EMPTY);
    setFile(null);
    setSelection(null);
    setFailure(null);
    setOutcome(null);
    setSavedAs(null);
    setReading(new Map());
  }, [commit]);
  useEffect(() => () => {
    readQueue.current?.abort();
    session.current?.close();
    closeReader();
  }, []);

  /** A file's pages, put after page `after` or, for the first, as the document. */
  const open = useCallback(
    async (files: readonly File[], after: number | null = null, password?: string) => {
      setOpening(true);
      setFailure(null);
      let at = after;
      // Files opened together are where the document starts, so none of them is a change to undo.
      const starting = latest.current.now.pages.length === 0;
      for (const one of files) {
        const first = !session.current || latest.current.now.pages.length === 0;
        try {
          const parts = await loadParts();
          session.current ??= await parts.Session.start();
          const id = newId();
          const bytes = isPdf(one) ? new Uint8Array(await one.arrayBuffer()) : await parts.picturePage(await parts.pictureFile(await decodePicture(one)));
          const { count, signed } = await session.current.add(id, bytes, password);
          const pages = Array.from({ length: count }, (_, index): EditedPage => ({ id: newId(), source: id, index, turn: 0, items: [] }));
          if (first) {
            commit(begin({ pages, fields: {} }));
            setFile({ name: one.name, id, signed });
            at = pages.length;
          } else {
            const place = at ?? latest.current.now.pages.length;
            const placed = (now: Edits): Edits => ({ ...now, pages: now.pages.toSpliced(place, 0, ...pages) });
            if (starting) commit(begin(placed(latest.current.now)));
            else change(placed);
            at = place + pages.length;
          }
        } catch (e) {
          setFailure({ reason: e instanceof OpenError ? e.reason : 'unreadable', file: one, first });
          if (first) {
            session.current?.close();
            session.current = null;
          }
          break;
        }
      }
      setOpening(false);
    },
    [change, commit],
  );

  const addBlank = useCallback(
    async (after: number) => {
      const near = latest.current.now.pages[after - 1];
      const own = session.current!;
      const size = near ? own.sizeOf(near) : { width: 612, height: 792, turn: 0 };
      const sideways = near ? (size.turn + near.turn) % 180 !== 0 : false;
      const { blankPage } = await loadParts();
      const id = newId();
      await own.add(id, await blankPage(sideways ? { width: size.height, height: size.width } : size));
      change((now) => ({ ...now, pages: now.pages.toSpliced(after, 0, { id: newId(), source: id, index: 0, turn: 0, items: [] }) }));
    },
    [change],
  );

  /** A picture for a page, and its shape. */
  const addPicture = useCallback(async (from: File | HTMLCanvasElement) => {
    const { pictureFile } = await loadParts();
    const picture = await pictureFile(from instanceof File ? await decodePicture(from) : { source: from, size: { width: from.width, height: from.height } });
    const id = newId();
    await session.current!.addPicture(id, picture);
    return { source: id, width: picture.width, height: picture.height };
  }, []);

  /** The items that change their page. */
  const visible = useCallback((page: EditedPage) => page.items.filter((i) => fresh.current.get(i.id) !== i), []);

  const widthOf = useCallback(
    (item: TextItem): number => {
      const face = faceNow(item);
      const page = latest.current.now.pages.find((p) => p.items.some((i) => i.id === item.id));
      const own = item.own !== null && page ? (session.current?.faces(page.source).get(item.own) ?? null) : null;
      const measure = (text: string) => metricsOf(text, item).width;
      const width = (line: string) => (face ? layLine(line, { font: face, own, measure }, item).width : measure(line));
      return Math.max(0, ...item.text.split('\n').map(width)) * item.size * item.stretch;
    },
    [],
  );

  /** Puts an item on a page, or changes the one there. Text that gets longer moves what follows on its line. */
  const put = useCallback(
    (page: string, item: Item, key: string | null = null) => {
      change(
        (now) =>
          withPage(now, page, (p) => {
            const before = p.items.find((i) => i.id === item.id);
            let next = withItem(p, item);
            if (before?.kind === 'text' && item.kind === 'text' && item.tail?.length && !item.rtl && before.x === item.x && before.y === item.y) {
              const by = widthOf(item) - widthOf(before);
              if (Math.abs(by) > 0.01) {
                const [dx, dy] = [by * Math.cos(item.angle), by * Math.sin(item.angle)];
                for (const id of item.tail) {
                  const other = next.items.find((i) => i.id === id);
                  if (other?.kind === 'text') next = withItem(next, { ...other, x: other.x + dx, y: other.y + dy });
                }
              }
            }
            return next;
          }),
        key,
      );
    },
    [change, widthOf],
  );

  const remove = useCallback(
    (page: string, id: string) => {
      change((now) =>
        withPage(now, page, (p) => {
          const item = p.items.find((i) => i.id === id);
          // A line of the page is taken off it by standing in for it with nothing.
          return item?.kind === 'text' && item.replaces ? withItem(p, { ...item, text: '' }) : withoutItem(p, id);
        }),
      );
      select(null);
    },
    [change, select],
  );

  /** Makes a line of the page something that can be changed, and selects it. */
  const edit = useCallback(
    async (page: EditedPage, line: Line, all: readonly Line[]) => {
      const own = session.current;
      if (!own) return;
      const made: Item[] = [];
      try {
        if (line.box) {
          const { raster, scale } = await own.crop(page.source, page.index, line.box);
          const item = await itemOf(line.box, raster, scale);
          if (item) made.push({ ...item, id: newId(), line: line.key, replaces: { glyphs: line.own?.glyphs ?? [], areas: item.replaces!.areas } });
        } else if (line.own) {
          const lines = all.flatMap((l) => (l.own ? [l.own] : []));
          const chain: TextLine[] = [line.own];
          for (let l = line.own; l.next !== null && lines[l.next] && !line.own.rtl; ) chain.push((l = lines[l.next]!));
          const taken = new Set(latest.current.now.pages.find((p) => p.id === page.id)?.items.flatMap((i) => (i.kind === 'text' && i.line ? [i.line] : [])));
          for (const l of chain) {
            const key = `t${lines.indexOf(l)}`;
            if (taken.has(key)) continue;
            await loadFace(l);
            made.push({
              id: newId(), kind: 'text', line: key, text: l.text, x: l.x, y: l.y, angle: l.angle, size: l.size, family: l.family, bold: l.bold, italic: l.italic, color: l.color,
              own: own.faces(page.source).has(l.name) ? l.name : null, stretch: l.stretch, tracking: l.tracking, wordGap: l.wordGap, rtl: l.rtl, replaces: { glyphs: l.glyphs, areas: [] },
            });
          }
        }
      } catch {
        setFailure({ reason: 'connection', file: new File([], ''), first: false });
        return;
      }
      const [head, ...rest] = made;
      if (!head || session.current !== own) return;
      if (rest.length && head.kind === 'text') made[0] = { ...head, tail: rest.map((i) => i.id) };
      for (const item of made) fresh.current.set(item.id, item);
      const h = latest.current;
      commit({ ...h, now: withPage(h.now, page.id, (p) => ({ ...p, items: [...p.items, ...made] })) });
      setArrived((n) => n + 1);
      select({ page: page.id, item: head.id });
    },
    [commit, select],
  );

  const travel = useCallback(
    (by: typeof undo) => {
      lastKey.current = null;
      const next = by(latest.current) as History<Edits>;
      commit(next);
      setSelection((s) => (s && next.now.pages.some((p) => p.id === s.page && p.items.some((i) => i.id === s.item)) ? s : null));
      setOutcome(null);
    },
    [commit],
  );

  /** Reads the words of a page that is a picture. One page at a time. */
  const readWords = useCallback(
    async (page: EditedPage) => {
      const own = session.current;
      if (!own || readQueue.current) return;
      const key = readKey(page);
      const abort = new AbortController();
      readQueue.current = abort;
      const say = (state: Reading | null) =>
        setReading((now) => {
          const next = new Map(now);
          if (state) next.set(key, state);
          else next.delete(key);
          return next;
        });
      say({ stage: { progress: 0 } });
      try {
        await own.readWords(page, (pixels) => readPage(pixels, model, (stage) => say({ stage }), abort.signal), abort.signal);
        say(null);
        setArrived((n) => n + 1);
      } catch (e) {
        const reason = e instanceof OcrError ? e.reason : 'start';
        say(reason === 'cancelled' || abort.signal.aborted ? null : { failed: reason as OcrFailure });
      } finally {
        readQueue.current = null;
      }
    },
    [model],
  );
  const stopReading = useCallback(() => readQueue.current?.abort(), []);

  const { now } = history;
  const dirty = history.past.length > 0;
  const unsaved = dirty && now !== savedAs;
  useEffect(() => {
    if (!unsaved) return;
    const onBeforeUnload = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', onBeforeUnload);
    return () => window.removeEventListener('beforeunload', onBeforeUnload);
  }, [unsaved]);

  /** `accept` is asked before a file is saved that still holds, under a cover, lines that run through an erased area of these pages. */
  const save = useCallback(async (accept: (pages: readonly number[]) => Promise<boolean>) => {
    const own = session.current;
    if (!own || !file) return;
    const { now: edits } = latest.current;
    setSaving(0);
    setOutcome(null);
    try {
      const words = (page: EditedPage) => {
        if (!searchable) return [];
        const gone = visible(page).flatMap((i) => (i.kind === 'text' && i.replaces ? i.replaces.areas : i.kind === 'erase' ? [boxCorners({ text: '', x: i.x + i.width / 2, y: i.y + i.height / 2, width: i.width, height: i.height, angle: i.angle })] : []));
        // Words are left out when any of the line was taken off, since what is left cannot be told apart.
        return (own.read.get(readKey(page)) ?? []).filter((box) => !gone.some((area) => touches(box, area))).map(wordsOf);
      };
      const covered: number[] = [];
      const bytes = await own.save(edits, file.id, visible, words, setSaving, (page) => covered.push(page));
      if (covered.length && !(await accept(covered))) return setSaving(null);
      downloadBlob(new Blob([bytes as BlobPart], { type: 'application/pdf' }), `${safeFileName(`${file.name.replace(/\.[^.]+$/, '')}-edited`, 'edited')}.pdf`);
      setSavedAs(edits);
      setOutcome('saved');
    } catch {
      setOutcome('failed');
    }
    setSaving(null);
  }, [file, searchable, visible]);

  const setField = useCallback((name: string, value: FieldValue) => change((e) => ({ ...e, fields: { ...e.fields, [name]: value } }), `field:${name}`), [change]);
  const setPages = useCallback((to: (pages: readonly EditedPage[]) => readonly EditedPage[]) => change((e) => ({ ...e, pages: to(e.pages) })), [change]);

  const selected = useMemo(() => {
    const page = selection && now.pages.find((p) => p.id === selection.page);
    const item = page?.items.find((i) => i.id === selection?.item);
    return page && item ? { page, item } : null;
  }, [now, selection]);

  return {
    session: session.current, file, edits: now, fresh: fresh.current, arrived, selected, select, open, opening, failure, dismissFailure: () => setFailure(null), close,
    put, remove, edit, visible, widthOf, undo: () => travel(undo), redo: () => travel(redo), canUndo: dirty, canRedo: history.next.length > 0,
    addBlank, addPicture, setField, setPages, reading, readWords, stopReading, language, setLanguage, searchable, setSearchable, save, saving, outcome, dirty, unsaved,
  };
}
export type Pdf = ReturnType<typeof usePdf>;

/** Whether any part of a read line's middle is in `area`. */
function touches(box: ReadBox, area: readonly Point[]): boolean {
  const [cos, sin] = [Math.cos(box.angle), Math.sin(box.angle)];
  const steps = Math.max(2, Math.ceil(box.width / Math.max(1, box.height)) * 2);
  return Array.from({ length: steps + 1 }, (_, i) => (i / steps - 0.5) * box.width).some((d) => inside({ x: box.x + d * cos, y: box.y + d * sin }, area));
}
