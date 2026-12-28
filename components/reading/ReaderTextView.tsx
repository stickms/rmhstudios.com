/**
 * The library reader's text view (L1, L6, L8, Y2 in the reader).
 *
 * The page-curl reader paints each page into a WebGL texture, so there is no
 * text to select there. This view shows the same book as selectable text, one
 * unit at a time (a PDF page, or an EPUB chapter), and runs the same highlight
 * kit the articles use. A scanned PDF page has no text layer; this view says so
 * instead of offering highlights it cannot anchor.
 */

import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrowLeft, ChevronLeft, ChevronRight } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Select } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { SkeletonText } from '@/components/ui/skeleton';
import { buildGlossaryMatcher, findGlossaryMatches } from '@/lib/reading/glossary';
import { useDocBundle } from '@/lib/reading/client';
import { useReadingRuler } from '@/lib/reading/ruler';
import { textVersion } from '@/lib/reading/passages';
import { buildTextIndex, clearHighlight, offsetsToRange, paintHighlight } from '@/lib/reading/dom-text';
import { toParagraphOffset, type FindTarget } from '@/lib/library/find';
import type { GlossaryTermView } from '@/lib/reading/schema';
import { GlossaryContext, GlossaryTermLink } from './ArticleNotes';
import { HighlightsSection } from './HighlightsSection';
import ReadingRuler from './ReadingRuler';
import { ListenButton } from './ListenButton';
import type { ReaderTextSource } from './ReaderReadingTools';
import { NO_HIGHLIGHTS, NO_NOTES, NO_POPULAR, useHighlightKit } from './useHighlightKit';
import { useArrival } from '@/components/ui/arrive';
import { decodePassage } from '@/lib/library/passage-link';
import { PassageMissingNote } from './PassageMenu';
import { usePassageArrival } from './usePassageArrival';
import { cn } from '@/lib/utils';

/** Fewer characters than this on a page means no usable text layer. */
const MIN_TEXT = 12;
const EMPTY: GlossaryTermView[] = [];

export default function ReaderTextView({
  book,
  source,
  jump,
  passage,
  style,
  onClose,
}: {
  book: { slug: string; title: string };
  source: ReaderTextSource;
  /** A match chosen in the Find panel: shown on its page and marked. */
  jump?: FindTarget | null;
  /** A `?p=` passage code: opens its page or chapter and marks the passage. */
  passage?: string;
  /** The reader's colours and type, as custom properties. */
  style?: CSSProperties | undefined;
  onClose: () => void;
}) {
  const { t } = useTranslation('f-reading');
  const linked = useMemo(() => (passage ? decodePassage(passage) : null), [passage]);
  // A passage link names the unit it was made in ("p12", "c3"): open that page or chapter first.
  const linkedUnit = useMemo(() => {
    if (!linked) return 0;
    for (let n = 1; n <= source.count; n++) if (source.unitKey(n) === linked.unit) return n;
    return 0;
  }, [linked, source]);
  const [unit, setUnit] = useState(() => linkedUnit || Math.max(1, Math.min(source.count, source.current)));
  const [text, setText] = useState<string | null>(null);
  // The unit `text` belongs to: it lags `unit` for a render while the next page loads.
  const [textUnit, setTextUnit] = useState(0);
  const [failed, setFailed] = useState(false);
  // Each part's text replaces "Loading text…"; moving to another part waits again.
  const arrival = useArrival(text !== null || failed);
  const [ruler, setRuler] = useReadingRuler();
  const bodyRef = useRef<HTMLDivElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const loadRef = useRef(source.load);
  loadRef.current = source.load;
  const { data } = useDocBundle('library', book.slug, true);

  useEffect(() => {
    let alive = true;
    setText(null);
    setFailed(false);
    loadRef
      .current(unit)
      .then((value) => {
        if (!alive) return;
        setText(value);
        setTextUnit(unit);
      })
      .catch(() => alive && setFailed(true));
    return () => {
      alive = false;
    };
  }, [unit]);

  // Find in book: move to the match's page, then mark it once that page's text is on screen.
  useEffect(() => {
    if (jump) setUnit(Math.max(1, Math.min(source.count, jump.unit)));
  }, [jump, source.count]);
  useEffect(() => {
    const body = bodyRef.current;
    if (!jump || jump.unit !== unit || textUnit !== unit || text === null || !body) {
      clearHighlight('rf-find');
      return;
    }
    const range = offsetsToRange(
      buildTextIndex(body),
      toParagraphOffset(text, jump.range.start),
      toParagraphOffset(text, jump.range.end),
    );
    if (!range) return;
    paintHighlight('rf-find', [range]);
    range.startContainer.parentElement?.scrollIntoView({ block: 'center' });
  }, [jump, unit, text, textUnit]);
  useEffect(() => () => clearHighlight('rf-find'), []);

  // The page-turn shortcut (←/→ on window) must not fire behind this view.
  useEffect(() => {
    const el = rootRef.current;
    if (!el) return;
    const stop = (e: KeyboardEvent) => {
      if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') e.stopPropagation();
    };
    el.addEventListener('keydown', stop);
    return () => el.removeEventListener('keydown', stop);
  }, []);

  const unitKey = source.unitKey(unit);
  const glossary = data?.glossary ?? EMPTY;
  const glossaryMap = useMemo(() => new Map(glossary.map((g) => [g.id, g])), [glossary]);

  // Paragraphs, with each glossary term linked at its first occurrence in the unit.
  const paragraphs = useMemo(() => {
    if (!text) return [];
    const matcher = glossary.length ? buildGlossaryMatcher(glossary) : null;
    const seen = new Set<string>();
    return text.split(/\n{2,}/).map((para) => {
      const parts: Array<string | { id: string; label: string }> = [];
      let at = 0;
      for (const m of matcher ? findGlossaryMatches(para, matcher, seen) : []) {
        if (m.start > at) parts.push(para.slice(at, m.start));
        parts.push({ id: m.term.id, label: para.slice(m.start, m.end) });
        at = m.end;
      }
      parts.push(para.slice(at));
      return parts;
    });
  }, [text, glossary]);

  const kit = useHighlightKit({
    kind: 'library',
    docKey: book.slug,
    unit: unitKey,
    rootRef: bodyRef,
    mine: data?.mine ?? NO_HIGHLIGHTS,
    popular: data?.popular ?? NO_POPULAR,
    signedIn: data?.signedIn ?? false,
    textKey: `${unitKey}:${text ? textVersion(text) : ''}`,
    title: book.title,
  });

  const arrived = usePassageArrival({
    code: passage,
    unit: textUnit === unit ? unitKey : '\u0000',
    ready: text !== null && textUnit === unit,
    textKey: `${unitKey}:${text ? textVersion(text) : ''}`,
    rootRef: bodyRef,
    label: t('linked-passage', { ns: 'passage-links', defaultValue: 'Linked passage' }),
  });

  const go = useCallback(
    (delta: number) => setUnit((u) => Math.max(1, Math.min(source.count, u + delta))),
    [source.count],
  );

  const unitName =
    source.unitLabel === 'page'
      ? t('unit-page', { defaultValue: 'Page' })
      : t('unit-chapter', { defaultValue: 'Chapter' });
  const noText = text !== null && text.replace(/\s/g, '').length < MIN_TEXT;

  return (
    <div
      ref={rootRef}
      className="rf-textview"
      style={style}
      role="region"
      aria-label={t('text-view-region', {
        title: book.title,
        defaultValue: 'Text view of {{title}}',
      })}
    >
      <div className="surface-chrome flex flex-wrap items-center gap-2 px-3 py-2">
        <Button type="button" variant="ghost" size="sm" onClick={onClose}>
          <ArrowLeft aria-hidden />
          {t('back-to-book', { defaultValue: 'Back to the book' })}
        </Button>
        <div className="ms-auto flex items-center gap-1">
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            disabled={unit <= 1}
            onClick={() => go(-1)}
            aria-label={t('prev-unit', { unit: unitName, defaultValue: 'Previous {{unit}}' })}
          >
            <ChevronLeft aria-hidden />
          </Button>
          <Select
            controlSize="sm"
            className="w-32"
            aria-label={t('go-to-unit', { unit: unitName, defaultValue: 'Go to {{unit}}' })}
            value={unit}
            onChange={(e) => setUnit(Number(e.target.value))}
          >
            {Array.from({ length: source.count }, (_, i) => (
              <option key={i} value={i + 1}>
                {unitName} {i + 1}
              </option>
            ))}
          </Select>
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            disabled={unit >= source.count}
            onClick={() => go(1)}
            aria-label={t('next-unit', { unit: unitName, defaultValue: 'Next {{unit}}' })}
          >
            <ChevronRight aria-hidden />
          </Button>
        </div>
        <ListenButton rootRef={bodyRef} resetKey={`${book.slug}:${unitKey}`} />
        <label className="flex items-center gap-2 text-sm text-site-text-muted">
          <Switch
            checked={ruler}
            onCheckedChange={setRuler}
            aria-label={t('ruler-label', { defaultValue: 'Reading ruler' })}
          />
          {t('ruler-label', { defaultValue: 'Reading ruler' })}
        </label>
      </div>

      <div className="relative min-h-0 flex-1">
        <div
          className="h-full overflow-y-auto"
          tabIndex={0}
          aria-label={t('text-view-scroll', { defaultValue: 'Book text' })}
        >
          <GlossaryContext value={glossaryMap}>
            <div className="mx-auto max-w-2xl px-4 py-6">
              {text === null && !failed ? (
                // The part's text before it lands: paragraphs of lines at the body's measure, not a spinner line.
                <div aria-busy="true">
                  <p role="status" className="sr-only">
                    {t('loading-text', { defaultValue: 'Loading text…' })}
                  </p>
                  <div aria-hidden className="space-y-4">
                    <SkeletonText variant="t-prose" lines={4} widths={['100%', '100%', '96%', '58%']} />
                    <SkeletonText variant="t-prose" lines={5} widths={['100%', '98%', '100%', '94%', '36%']} />
                    <SkeletonText variant="t-prose" lines={3} widths={['100%', '97%', '72%']} />
                  </div>
                </div>
              ) : null}
              {failed ? (
                <p role="alert" className={cn('text-site-text-muted', arrival)}>
                  {t('text-failed', {
                    defaultValue: 'Could not read the text of this part of the book.',
                  })}
                </p>
              ) : null}
              {arrived === 'missing' || (passage && !linkedUnit) ? <PassageMissingNote /> : null}
              {noText ? (
                <div
                  className={cn('border-y border-site-border py-5 text-site-text-muted', arrival)}
                  role="note"
                >
                  <p className="font-semibold text-site-text">
                    {t('no-text-layer', { defaultValue: 'No selectable text here' })}
                  </p>
                  <p className="mt-1">
                    {t('no-text-layer-hint', {
                      defaultValue:
                        'This page is a scanned image with no text layer, so it cannot be highlighted or annotated. Pages that do have text can be.',
                    })}
                  </p>
                </div>
              ) : null}
              <div ref={bodyRef} className={cn('rf-textview__body', arrival)}>
                {noText
                  ? null
                  : paragraphs.map((parts, i) => (
                      <p key={i}>
                        {parts.map((part, j) =>
                          typeof part === 'string' ? (
                            part
                          ) : (
                            <GlossaryTermLink key={j} id={part.id}>
                              {part.label}
                            </GlossaryTermLink>
                          ),
                        )}
                      </p>
                    ))}
              </div>
              {text !== null && !noText ? (
                <HighlightsSection
                  kind="library"
                  docKey={book.slug}
                  unit={unitKey}
                  kit={kit}
                  publicNotes={data?.publicNotes ?? NO_NOTES}
                  signedIn={data?.signedIn ?? false}
                  className={arrival}
                />
              ) : null}
            </div>
          </GlossaryContext>
        </div>
        {ruler ? <ReadingRuler scope="contained" containerRef={bodyRef} /> : null}
      </div>
      {kit.view}
    </div>
  );
}
