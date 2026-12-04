/**
 * The shared article body for /blog/$slug and /news/$slug.
 *
 * Renders the Markdown exactly as the routes did, plus:
 *  - L2: `[^1]` footnotes → margin sidenotes where there is room, popovers where
 *    there is not, and a notes list underneath as the always-there fallback;
 *  - L6: known lore terms link (first occurrence per page) to a glossary popover;
 *  - L1/L8/Y2: a lazily loaded enhancer (highlights, popular passages, notes,
 *    reading ruler) that mounts after hydration on idle.
 *
 * First paint is unchanged: footnotes render in the server HTML, and everything
 * else waits for idle. The route modules that import this file are part of the
 * entry chunk, so it imports only small modules; the enhancer is `lazy()`.
 */

import { lazy, Suspense, useEffect, useMemo, useRef, type ComponentProps } from 'react';
import ReactMarkdown from 'react-markdown';
import { markdownComponents, MarkdownA } from '@/components/blog/markdown-components';
import { useIdleReady } from '@/hooks/useIdleReady';
import { useFlyoverEnd } from '@/components/flyover/useFlyoverEnd';
import { extractFootnotes, FOOTNOTE_HREF } from '@/lib/reading/footnotes';
import { buildGlossaryMatcher, rehypeGlossary } from '@/lib/reading/glossary';
import { useDocBundle } from '@/lib/reading/client';
import { useReadingRuler } from '@/lib/reading/ruler';
import type { GlossaryTermView, ReadingDocKind } from '@/lib/reading/schema';
import { extractOutline } from '@/lib/reading/outline';
import { useTranslation } from 'react-i18next';
import { parsePassageSearch } from '@/lib/library/passage-link';
import { ArticleOutline } from './ArticleOutline';
import { PassageMissingNote } from './PassageMenu';
import { usePassageArrival } from './usePassageArrival';
import { ReadingToolbar } from './ReadingToolbar';
import { FootnoteList, FootnoteRef, GlossaryContext, GlossaryTermLink } from './ArticleNotes';
import './reading.css';
import '@/components/ui/spine.css';

const ArticleReading = lazy(() => import('./ArticleReading'));
const ReadingRuler = lazy(() => import('./ReadingRuler'));

const EMPTY: GlossaryTermView[] = [];

export function ArticleBody({
  kind,
  slug,
  content,
  title,
  passage,
}: {
  kind: Exclude<ReadingDocKind, 'library'>;
  slug: string;
  content: string;
  /** The article's title, for "Post this passage". */
  title?: string;
  /** The `?p=` passage code from the route's search, if any. */
  passage?: string;
}) {
  const { t } = useTranslation('passage-links');
  const idle = useIdleReady();
  // Flyover (26): the article is the page's whole list, so it has ended once the page has hydrated.
  const flyEnd = useFlyoverEnd(true);
  const ref = useRef<HTMLDivElement>(null);
  const [ruler] = useReadingRuler();
  const { body, notes } = useMemo(() => extractFootnotes(content), [content]);
  const outline = useMemo(() => extractOutline(body), [body]);
  const bundle = useDocBundle(kind, slug, idle);

  const glossary = bundle.data?.glossary ?? EMPTY;
  const arrival = usePassageArrival({
    code: parsePassageSearch(passage),
    unit: '',
    ready: true,
    // The glossary links split text nodes once the bundle lands; the mark is re-laid then, never re-scrolled.
    textKey: `${glossary.length}`,
    rootRef: ref,
    label: t('linked-passage', { defaultValue: 'Linked passage' }),
  });
  const glossaryMap = useMemo(() => new Map(glossary.map((g) => [g.id, g])), [glossary]);
  const rehypePlugins = useMemo(
    () => (glossary.length ? [rehypeGlossary(buildGlossaryMatcher(glossary))] : []),
    [glossary],
  );

  const components = useMemo(
    () => ({
      ...markdownComponents,
      a: (props: ComponentProps<'a'>) => {
        const m = props.href ? FOOTNOTE_HREF.exec(props.href) : null;
        const note = m ? notes[Number(m[1]) - 1] : undefined;
        if (note) return <FootnoteRef note={note} occurrence={Number(m![2])} />;
        return <MarkdownA {...props} />;
      },
      span: (
        props: ComponentProps<'span'> & {
          'data-glossary'?: string;
        },
      ) => {
        const id = props['data-glossary'];
        if (id) return <GlossaryTermLink id={id}>{props.children}</GlossaryTermLink>;
        return <span {...props} />;
      },
    }),
    [notes],
  );

  // The rendered article, kept as one element so React skips it when `ArticleBody` re-renders for any other reason.
  // `ReactMarkdown` parses and converts its whole source on every render of its own, and this component re-renders
  // several times in the first seconds (the idle flag, the doc bundle landing, the reading ruler, a linked passage's
  // arrival), none of which change the article. Re-parsing was about a tenth of the main thread on a phone. It still
  // re-runs when the text, the footnote components or the glossary (which rewrites text nodes) really change.
  const article = useMemo(
    () => (
      <ReactMarkdown components={components} rehypePlugins={rehypePlugins}>
        {body}
      </ReactMarkdown>
    ),
    [components, rehypePlugins, body],
  );

  // Sidenotes need free space between the column and the edge of its container.
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (notes.length === 0) {
      el.dataset.sidenotes = 'off';
      return;
    }
    const check = () => {
      const edge = el.closest('main')?.getBoundingClientRect().right ?? document.documentElement.clientWidth;
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
      const rtl = getComputedStyle(el).direction === 'rtl';
      const room = rtl
        ? el.getBoundingClientRect().left - (el.closest('main')?.getBoundingClientRect().left ?? 0)
        : edge - el.getBoundingClientRect().right;
      el.dataset.sidenotes = room >= 16 * rem ? 'on' : 'off';
    };
    check();
    window.addEventListener('resize', check);
    return () => window.removeEventListener('resize', check);
  }, [notes.length]);

  return (
    <GlossaryContext value={glossaryMap}>
      <div className="max-w-2xl">
        <ReadingToolbar rootRef={ref} resetKey={`${kind}:${slug}`} />
      </div>
      <ArticleOutline items={outline} containerRef={ref} />
      {arrival === 'missing' ? <PassageMissingNote className="max-w-2xl" /> : null}
      <div
        ref={ref}
        className="rf-article spine max-w-2xl break-words"
        data-rf-doc={`${kind}:${slug}`}
        data-sidenotes="off"
        data-flyover-surface="reading"
        data-fly-end={flyEnd}
      >
        {article}
        <FootnoteList notes={notes} />
      </div>
      {idle ? (
        <Suspense fallback={null}>
          <ArticleReading kind={kind} docKey={slug} containerRef={ref} title={title} />
        </Suspense>
      ) : null}
      {ruler ? (
        <Suspense fallback={null}>
          <ReadingRuler scope="page" containerRef={ref} />
        </Suspense>
      ) : null}
    </GlossaryContext>
  );
}
