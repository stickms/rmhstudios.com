/**
 * The reading tools' work on a text that Rust draws, a news article or a part of a book in the reader
 * (web-rs/crates/ui/src/{pages/news_story.rs,browser/reader/}): anchoring and painting highlights, glossary terms,
 * passage links, Listen and the reading clock, from the same framework-free modules React uses, so that a highlight made
 * on either page lands on the same words. It draws no controls: `browser/story/` there draws them and calls these. Built as a widget of the island build (vite.islands.config.ts), named to the page by
 * scripts/web-rs/bridge.ts. Values cross as JSON.
 */
import { createReader, type Reader } from '@/lib/audio/read-aloud';
import { deviceTimeZone } from '@/lib/core/zoned-time';
import { buildGlossaryMatcher, findGlossaryMatches } from '@/lib/reading/glossary';
import type { GlossaryTermView } from '@/lib/reading/schema';
import {
  buildPassageShare,
  buildPassageUrl,
  decodePassage,
  encodePassage,
  passageMarkEnd,
  selectionAnchor,
} from '@/lib/library/passage-link';
import { createAnchor, resolveAnchor, type TextAnchor } from '@/lib/library/text-anchor';
import {
  buildTextIndex,
  clearHighlight,
  offsetsToRange,
  paintHighlight,
  rangeToOffsets,
  supportsCustomHighlights,
  type TextIndex,
} from '@/lib/reading/dom-text';
import { LISTEN_RATES, readListenPrefs, writeListenPrefs, type ListenPrefs } from '@/lib/reading/listen-prefs';
import { MIN_READERS_TO_SHOW, passagesFor, textVersion } from '@/lib/reading/passages';
import { buildSegments, collectSpeechBlocks } from '@/lib/reading/speech-text';
import {
  announceListening,
  drain,
  initialClock,
  LISTEN_EVENT,
  onActivity,
  onHidden,
  onListenEnd,
  onListenStart,
  shouldFlush,
} from '@/lib/reading/time';
import {
  buildCloze,
  isPassageOf,
  lengthCheck,
  splitWords,
  type CardShape,
  type WordRange,
} from '@/lib/study/highlight-cards';

let root: HTMLElement | null = null;
let index: TextIndex | null = null;
let flash: number | undefined;
/** What the text on screen is of its document: '' for an article, "p12" or "c3" for a part of a book. */
let unit = '';

const current = (): TextIndex | null => (index ??= root ? buildTextIndex(root) : null);

/** The text the calls below work on, indexed afresh. */
function open(element: HTMLElement, at = ''): void {
  root = element;
  unit = at;
  index = buildTextIndex(element);
}

/**
 * A part of a book as paragraphs, each glossary term a button at its first occurrence (`ReaderTextView`): the same text
 * nodes in the same order as React's, so offsets agree. `label` is the translated `Glossary: {{term}}`.
 */
function fill(body: HTMLElement, text: string, glossaryJson: string, label: string): void {
  const glossary = JSON.parse(glossaryJson) as GlossaryTermView[];
  const matcher = glossary.length ? buildGlossaryMatcher(glossary) : null;
  const seen = new Set<string>();
  body.replaceChildren(
    ...text.split(/\n{2,}/).map((words) => {
      const paragraph = document.createElement('p');
      let at = 0;
      for (const m of matcher ? findGlossaryMatches(words, matcher, seen) : []) {
        if (m.start > at) paragraph.append(words.slice(at, m.start));
        const term = document.createElement('button');
        term.type = 'button';
        term.className = 'rf-term';
        term.setAttribute('aria-expanded', 'false');
        term.setAttribute('aria-haspopup', 'dialog');
        term.dataset.name = m.term.term;
        term.dataset.definition = m.term.definition;
        term.dataset.link = m.term.linkUrl ?? '';
        term.dataset.label = label.replace('{{term}}', () => m.term.term);
        term.textContent = words.slice(m.start, m.end);
        paragraph.append(term);
        at = m.end;
      }
      paragraph.append(words.slice(at));
      return paragraph;
    }),
  );
}

interface Mine {
  id: string;
  unit: string;
  exact: string;
  prefix: string;
  suffix: string;
  start: number;
  end: number;
  note: string | null;
}

/** Re-anchors and paints the member's highlights and the popular passages (`useHighlightKit`'s repaint). */
function paint(mineJson: string, popularJson: string): string {
  const at = current();
  const found: { id: string; start: number; end: number }[] = [];
  const lost: string[] = [];
  const plain: Range[] = [];
  const noted: Range[] = [];
  const popular: Range[] = [];
  if (at && at.text) {
    for (const h of JSON.parse(mineJson) as Mine[]) {
      if (h.unit !== unit) continue;
      const hit = resolveAnchor(at.text, h);
      if (!hit) {
        lost.push(h.id);
        continue;
      }
      found.push({ id: h.id, start: hit.start, end: hit.end });
      const range = offsetsToRange(at, hit.start, hit.end);
      if (range) (h.note ? noted : plain).push(range);
    }
    for (const p of JSON.parse(popularJson) as { unit: string; readers: number; sample: string; start: number }[]) {
      if (p.unit !== unit || p.readers < MIN_READERS_TO_SHOW) continue;
      const anchor = { exact: p.sample, prefix: '', suffix: '', start: p.start, end: p.start + p.sample.length };
      const hit = resolveAnchor(at.text, anchor);
      const range = hit ? offsetsToRange(at, hit.start, hit.end) : null;
      if (range) popular.push(range);
    }
  }
  paintHighlight('rf-mine', plain);
  paintHighlight('rf-note', noted);
  paintHighlight('rf-popular', popular);
  return JSON.stringify({ found, lost, popular: popular.length, paints: supportsCustomHighlights() });
}

/** Where each of these anchors stands in the text now, or null. */
function resolve(anchorsJson: string): string {
  const at = current();
  const anchors = JSON.parse(anchorsJson) as TextAnchor[];
  return JSON.stringify(anchors.map((a) => (at?.text ? resolveAnchor(at.text, a) : null)));
}

/** The reader's selection inside the article, with where it is on screen. Empty when there is none. */
function selection(): string {
  const chosen = document.getSelection();
  const at = current();
  if (!root || !at || !chosen || chosen.rangeCount === 0 || chosen.isCollapsed) return '';
  if (!root.contains(chosen.anchorNode) || !root.contains(chosen.focusNode)) return '';
  const range = chosen.getRangeAt(0);
  const offsets = rangeToOffsets(at, range);
  if (!offsets) return '';
  const { top, left, bottom } = range.getBoundingClientRect();
  return JSON.stringify({ ...offsets, top, left, bottom });
}

/** A new highlight of these offsets: the fields `POST /api/reading/highlights` takes. */
function anchor(start: number, end: number): string {
  const at = current();
  const made = at ? createAnchor(at.text, start, end) : null;
  if (!at || !made) return '';
  return JSON.stringify({ unit, ...made, version: textVersion(at.text) });
}

/** The sentences a highlight touches, for the "N readers" counts. */
function passages(start: number, end: number): string {
  return JSON.stringify(passagesFor(current()?.text ?? '', start, end));
}

/** The offset of the character at this point, or -1. */
function offsetAt(x: number, y: number): number {
  const page = document as Document & {
    caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null;
    caretRangeFromPoint?: (x: number, y: number) => Range | null;
  };
  const position = page.caretPositionFromPoint?.(x, y);
  const range = position ? null : page.caretRangeFromPoint?.(x, y);
  const node = position?.offsetNode ?? range?.startContainer;
  const offset = position?.offset ?? range?.startOffset;
  const entry = node ? current()?.byNode.get(node) : undefined;
  return entry && offset !== undefined ? entry.start + offset : -1;
}

function scrollTo(start: number, end: number): void {
  const at = current();
  const range = at ? offsetsToRange(at, start, end) : null;
  if (!range) return;
  range.startContainer.parentElement?.scrollIntoView({ block: 'center', behavior: 'auto' });
  paintHighlight('rf-flash', [range]);
  window.clearTimeout(flash);
  flash = window.setTimeout(() => clearHighlight('rf-flash'), 1400);
}

/** Every mark off the page: the registry is the document's, and the next page shares it. */
function clear(): void {
  for (const name of ['rf-mine', 'rf-note', 'rf-popular', 'rf-flash', 'rf-passage']) clearHighlight(name);
}

/** A link to these words, or empty. */
function passageUrl(start: number, end: number): string {
  const at = current();
  const found = at ? selectionAnchor(at.text, start, end) : null;
  const code = found ? encodePassage(found, unit) : null;
  return code ? buildPassageUrl(window.location.origin, window.location.pathname, code) : '';
}

/** What `/share` gets for "Post this passage". `template` is the translated `“{{quote}}” — {{title}}`. */
function share(start: number, end: number, title: string, template: string): string {
  const at = current();
  const found = at ? selectionAnchor(at.text, start, end) : null;
  if (!found) return '';
  const made = buildPassageShare({
    anchor: found,
    unit,
    title,
    origin: window.location.origin,
    pathname: window.location.pathname,
    format: (quote, name) => template.replace('{{quote}}', () => quote).replace('{{title}}', () => name),
  });
  return made ? JSON.stringify(made) : '';
}

const LANDMARK = 'p,li,blockquote,h1,h2,h3,h4,h5,h6,td,th,dt,dd,pre,figcaption';

/** The page or chapter a `?p=` link was made in: "p12", "c3", or empty. */
function linkedUnit(code: string): string {
  return decodePassage(code)?.unit ?? '';
}

/**
 * Arrives at a `?p=` link: marks the passage, and unless `stay`, scrolls to it and focuses it. False when the text no
 * longer has it.
 */
function arrive(code: string, label: string, stay = false): boolean {
  const decoded = decodePassage(code);
  const at = current();
  if (!decoded || decoded.unit !== unit || !at?.text) return false;
  const hit = resolveAnchor(at.text, decoded.anchor);
  const range = hit ? offsetsToRange(at, hit.start, passageMarkEnd(decoded.anchor, hit.start, at.text.length)) : null;
  if (!range) return false;
  paintHighlight('rf-passage', [range]);
  const parent = range.startContainer.parentElement;
  const block = parent?.closest<HTMLElement>(LANDMARK) ?? parent;
  if (block) {
    block.setAttribute('role', 'region');
    block.setAttribute('aria-label', label);
    block.setAttribute('data-passage-landmark', '');
    if (!block.hasAttribute('tabindex')) block.setAttribute('tabindex', '-1');
    if (!stay) {
      block.scrollIntoView({ block: 'center', behavior: 'auto' });
      block.focus({ preventScroll: true });
    }
  }
  return true;
}

/* ── Listen (`ListenControls.tsx`) ── */

let reader: Reader | null = null;
let listening: (() => void) | null = null;

interface Words {
  codeSkipped: string;
  /** With `{{alt}}`. */
  image: string;
  siteName: string;
}

/**
 * Reads the article aloud. `heard` gets the state ('playing', 'paused', 'idle', 'ended') or the paragraph ('at'), with
 * the paragraph and how many there are. False when there is nothing to read or no voice.
 */
function listen(element: HTMLElement, words: Words, heard: (state: string, at: number, of: number) => void): boolean {
  stopListening();
  const segments = buildSegments(collectSpeechBlocks(element), {
    codeSkipped: words.codeSkipped,
    image: (alt) => words.image.replace('{{alt}}', () => alt),
  });
  const prefs = readListenPrefs();
  const spoken = () => element.querySelector('[data-speaking]')?.removeAttribute('data-speaking');
  const made = segments.length
    ? createReader(
        segments.map((s) => s.text),
        {
          rate: prefs.rate,
          voiceURI: prefs.voiceURI,
          onStateChange: (state) => {
            announceListening(state === 'playing');
            heard(state, made?.index ?? 0, segments.length);
            if (state === 'idle' || state === 'ended') stopListening();
          },
          onParagraph: (at) => {
            const el = segments[at]?.element;
            spoken();
            if (!el) return;
            el.setAttribute('data-speaking', '');
            const box = el.getBoundingClientRect();
            if (box.top < 0 || box.bottom > window.innerHeight) el.scrollIntoView({ block: 'center' });
            heard('at', at, segments.length);
          },
        },
      )
    : null;
  if (!made) return false;
  reader = made;
  const jump = (e: MouseEvent) => {
    const target = e.target;
    if (!(target instanceof Element) || !window.getSelection()?.isCollapsed) return;
    if (target.closest('a,button,input,textarea,select,summary,[data-rf-skip]')) return;
    const at = segments.findLastIndex((s) => s.element.contains(target));
    if (at >= 0) made.play(at);
  };
  element.addEventListener('click', jump);
  const stop = () => made.stop();
  window.addEventListener('pagehide', stop);
  document.addEventListener('rmh:leave', stop);
  // Lock screen and headset controls.
  const session = 'mediaSession' in navigator ? navigator.mediaSession : null;
  const actions: [MediaSessionAction, () => void][] = [
    ['play', () => made.state === 'paused' && made.play()],
    ['pause', () => made.pause()],
    ['stop', () => made.stop()],
    ['previoustrack', () => made.play(Math.max(0, made.index - 1))],
    ['nexttrack', () => made.play(made.index + 1)],
  ];
  const handle = (on: boolean) => {
    for (const [action, run] of actions)
      try {
        session?.setActionHandler(action, on ? run : null);
      } catch {
        // This browser does not offer that action.
      }
  };
  if (session) {
    const title = document.querySelector('h1')?.textContent?.trim() || document.title;
    session.metadata = new MediaMetadata({ title, artist: words.siteName });
    handle(true);
  }
  listening = () => {
    element.removeEventListener('click', jump);
    window.removeEventListener('pagehide', stop);
    document.removeEventListener('rmh:leave', stop);
    made.destroy();
    spoken();
    handle(false);
    if (session) session.metadata = null;
    announceListening(false);
  };
  made.play(0);
  return true;
}

function stopListening(): void {
  const end = listening;
  listening = null;
  reader = null;
  end?.();
}

/** `pause`, `play`, `previous`, `next` or `stop`. */
function control(action: string): void {
  if (!reader) return;
  if (action === 'pause') reader.pause();
  else if (action === 'play') reader.play();
  else if (action === 'previous') reader.play(Math.max(0, reader.index - 1));
  else if (action === 'next') reader.play(reader.index + 1);
  else reader.stop();
}

/** The speeds, the chosen one, and the voices of the page's language. */
function voices(): string {
  const language = (document.documentElement.lang || 'en').toLowerCase().split('-')[0];
  const all = 'speechSynthesis' in window ? window.speechSynthesis.getVoices() : [];
  const mine = all.filter((v) => v.lang.toLowerCase().split(/[-_]/)[0] === language);
  return JSON.stringify({
    rates: LISTEN_RATES,
    ...readListenPrefs(),
    voices: mine.map((v) => ({ uri: v.voiceURI, name: v.name, lang: v.lang })),
  });
}

function setPrefs(prefsJson: string): void {
  const prefs = JSON.parse(prefsJson) as ListenPrefs;
  writeListenPrefs(prefs);
  reader?.setRate(prefs.rate);
  reader?.setVoice(prefs.voiceURI);
}

/* ── The reading clock (`useReadingClock.ts`) ── */

/**
 * Counts reading of an article or a book from the reader's own activity; a page turn says `rmh:turn` on the document.
 * Returns what stops it and sends the rest.
 */
function clock(key: string, recorded: () => void, kind: 'news' | 'library' = 'news'): () => void {
  const tz = deviceTimeZone();
  let state = initialClock;
  const flush = () => {
    for (let i = 0; i < 4; i++) {
      const out = drain(state, Date.now());
      state = out.state;
      if (out.seconds < 1) return;
      void fetch('/api/reading/time', {
        method: 'POST',
        credentials: 'include',
        keepalive: true,
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ kind, key, seconds: out.seconds, ...(tz ? { tz } : {}) }),
      })
        .then((res) => (res.ok ? recorded() : undefined))
        .catch(() => {});
    }
  };
  const activity = () => {
    if (document.visibilityState === 'hidden') return;
    state = onActivity(state, Date.now());
    if (shouldFlush(state, Date.now())) flush();
  };
  const hide = () => {
    state = onHidden(state, Date.now());
    flush();
  };
  const visibility = () => {
    if (document.visibilityState === 'hidden') hide();
    else state = onActivity(state, Date.now());
  };
  const listened = (e: Event) => {
    const speaking = (e as CustomEvent<{ speaking?: boolean }>).detail?.speaking === true;
    state = speaking ? onListenStart(state, Date.now()) : onListenEnd(state, Date.now());
    if (!speaking) flush();
  };
  const events = ['scroll', 'keydown', 'pointerdown', 'wheel', 'touchmove', 'rmh:turn'] as const;
  for (const name of events) document.addEventListener(name, activity, { passive: true, capture: true });
  document.addEventListener('visibilitychange', visibility);
  window.addEventListener('pagehide', hide);
  window.addEventListener(LISTEN_EVENT, listened);
  if (document.visibilityState === 'visible') state = onActivity(state, Date.now());
  let stopped = false;
  const stop = () => {
    if (stopped) return;
    stopped = true;
    for (const name of events) document.removeEventListener(name, activity, { capture: true });
    document.removeEventListener('visibilitychange', visibility);
    document.removeEventListener('rmh:leave', stop);
    window.removeEventListener('pagehide', hide);
    window.removeEventListener(LISTEN_EVENT, listened);
    state = onHidden(onListenEnd(state, Date.now()), Date.now());
    flush();
  };
  document.addEventListener('rmh:leave', stop);
  return stop;
}

/* ── Cards from a highlight (`MakeCardDialog.tsx`) ── */

/** What the card form shows of a passage: whether it is still part of the highlight, its words, and its length. */
function card(shape: CardShape, passage: string, exact: string, picksJson: string): string {
  const text = passage.trim();
  const picks = (JSON.parse(picksJson) as number[]).map((i): WordRange => ({ from: i, to: i }));
  const built = shape === 'cloze' ? buildCloze(text, picks) : null;
  return JSON.stringify({
    inHighlight: isPassageOf(passage, exact),
    words: splitWords(text),
    built: built?.ok === true,
    ...lengthCheck(shape, text, built?.ok ? built.text : undefined),
  });
}

const api = {
  open,
  fill,
  linkedUnit,
  paint,
  resolve,
  selection,
  anchor,
  passages,
  offsetAt,
  scrollTo,
  clear,
  passageUrl,
  share,
  arrive,
  listen,
  stopListening,
  control,
  voices,
  setPrefs,
  clock,
  card,
};

(window as Window & { __rmhReading?: typeof api }).__rmhReading = api;
