/**
 * The watch room's own side of the page (web-rs/games/rmhtube, `ui/bridge.rs`): the players of others, which are the
 * same custom elements React's `react-player` uses, and what only the browser can say. Built by
 * `scripts/web-rs/play.ts`. The room calls `window.rmhTube.<name>(…texts)`; what happens here by itself is written
 * into `#tube-port`.
 */
import {
  normalizeLabel,
  normalizeLang,
  parseSubtitles,
  serialisedCueBytes,
  SUBTITLE_LIMITS,
} from '../../../../lib/rmhtube/subtitles';
import { findShortcodeTrigger, replaceCompletedShortcode, searchShortcodes } from '../../../../lib/emoji/shortcode-matcher';
import {
  buildCatalog,
  groupByCategory,
  readFrequent,
  recordFrequent,
  searchCatalog,
  writeFrequent,
  CATEGORY_META,
  EMOJI_CATEGORIES,
} from '../../../../lib/emoji/catalog';
import shortcodes from '../../../../lib/emoji/shortcodes.json';
import { bindMediaElement, clearMediaSession, setMediaHandlers, setMediaMeta } from '../../../../lib/media/media-session';

type Media = HTMLVideoElement & { config?: unknown };

function port(message: string): void {
  const field = document.getElementById('tube-port') as HTMLInputElement | null;
  if (!field) return;
  field.value = message;
  field.dispatchEvent(new Event('input', { bubbles: true }));
}

/* ── The player ─────────────────────────────────────────────────────────── */

// The elements are dependencies of `react-player`, where `scripts/web-rs/play.ts` finds them, and not the site's own.
const ELEMENTS: Record<string, [tag: string, load: () => Promise<unknown>]> = {
  // @ts-expect-error -- found by the bundler alone
  youtube: ['youtube-video', () => import('youtube-video-element')],
  // @ts-expect-error -- found by the bundler alone
  vimeo: ['vimeo-video', () => import('vimeo-video-element')],
  // @ts-expect-error -- found by the bundler alone
  twitch: ['twitch-video', () => import('twitch-video-element')],
  // @ts-expect-error -- found by the bundler alone
  hls: ['hls-video', () => import('hls-video-element')],
  // @ts-expect-error -- found by the bundler alone
  dash: ['dash-video', () => import('dash-video-element')],
};

let element: Media | null = null;
let stage: HTMLElement | null = null;
let flags = { loaded: false, finished: false, refused: false };
let unbind = () => {};

async function mount(host: HTMLElement): Promise<void> {
  const { src = '', kind = 'video' } = host.dataset;
  const known = ELEMENTS[kind];
  if (known) await known[1]();
  if (stage !== host || !host.isConnected) return;
  const made = document.createElement(known ? known[0] : 'video') as Media;
  if (kind === 'youtube') made.config = { rel: 0, cc_load_policy: host.hasAttribute('data-captions') ? 1 : 0 };
  made.setAttribute('controls', '');
  made.setAttribute('playsinline', '');
  made.style.display = 'block';
  made.style.width = '100%';
  made.style.height = '100%';
  made.addEventListener('loadstart', () => {
    flags.loaded = true;
    unbind();
    unbind = bindMediaElement(made);
  });
  made.addEventListener('ended', () => (flags.finished = true));
  made.setAttribute('src', src);
  host.replaceChildren(made);
  element = made;
}

function watchStage(): void {
  const found = document.getElementById('tube-stage');
  if (found === stage) return;
  stage = found;
  element = null;
  unbind();
  unbind = () => {};
  flags = { loaded: false, finished: false, refused: false };
  if (found) void mount(found);
}

function edge(ranges: TimeRanges | undefined, which: 'start' | 'end'): number | null {
  try {
    if (!ranges || ranges.length === 0) return null;
    const value = which === 'start' ? ranges.start(0) : ranges.end(ranges.length - 1);
    return Number.isFinite(value) ? value : null;
  } catch {
    return null;
  }
}

const finite = (n: number | undefined) => (typeof n === 'number' && Number.isFinite(n) ? n : null);

/** What a tick reads off the element; the things that happened since are told once. */
function read(): string {
  watchStage();
  const el = element;
  if (!el) return '{}';
  const tracks = el.textTracks ? Array.from(el.textTracks) : [];
  const said = {
    mounted: true,
    position: finite(el.currentTime) ?? 0,
    paused: !!el.paused,
    ended: el.ended ?? false,
    readyState: el.readyState ?? 0,
    rate: el.playbackRate || 1,
    seekableStart: edge(el.seekable, 'start'),
    seekableEnd: edge(el.seekable, 'end'),
    duration: finite(el.duration),
    infinite: el.duration === Infinity,
    bufferedEnd: edge(el.buffered, 'end'),
    volume: finite(el.volume) ?? 1,
    muted: !!el.muted,
    captions: tracks.length ? tracks.some((track) => track.mode === 'showing') : null,
    hidden: document.visibilityState === 'hidden',
    ...flags,
  };
  flags.finished = false;
  flags.refused = false;
  return JSON.stringify(said);
}

function act(name: string, value: string): void {
  const el = element;
  const n = Number(value);
  if (name === 'fullscreen') {
    const frame = document.getElementById('tube-player');
    if (!frame) return;
    if (document.fullscreenElement === frame) void document.exitFullscreen().catch(() => {});
    else void frame.requestFullscreen?.().catch(() => {});
    return;
  }
  if (!el) return;
  try {
    if (name === 'seek') el.currentTime = n;
    else if (name === 'rate') el.playbackRate = n;
    else if (name === 'volume') el.volume = n;
    else if (name === 'muted') el.muted = value === '1';
    else if (name === 'pause') el.pause();
    else if (name === 'play') void Promise.resolve(el.play()).catch(() => (flags.refused = true));
    else if (name === 'captions') {
      for (const track of Array.from(el.textTracks ?? [])) track.mode = value === '1' ? 'showing' : 'disabled';
    } else if (name === 'pip' && typeof el.requestPictureInPicture === 'function') {
      if (document.pictureInPictureElement === el) void document.exitPictureInPicture().catch(() => {});
      else void el.requestPictureInPicture().catch(() => {});
    }
  } catch {
    // Not ready for it yet; the next tick tries again.
  }
}

/* ── Lock screen and media keys ─────────────────────────────────────────── */

let said = '';

function media(title: string, room: string, art: string, leader: string): void {
  const next = [title, room, art, leader].join('\n');
  if (next === said) return;
  said = next;
  if (!title) return clearMediaSession();
  setMediaMeta({ title, artist: room, album: 'RMH Tube', artwork: art || null });
  setMediaHandlers(
    leader === '1'
      ? {
          play: () => port('media|play'),
          pause: () => port('media|pause'),
          seekTo: (time) => port(`media|seekto|${time}`),
          seekBy: (delta) => port(`media|seekby|${delta}`),
          next: () => port('media|next'),
        }
      : {},
  );
}

/* ── The chat's scroll, carets and small things ─────────────────────────── */

let pinned = true;
let scroller: HTMLElement | null = null;

function atBottom(el: HTMLElement): boolean {
  return el.scrollHeight - el.scrollTop - el.clientHeight < 40;
}

function toBottom(smooth?: string): void {
  pinned = true;
  requestAnimationFrame(() =>
    scroller?.scrollTo({ top: scroller.scrollHeight, behavior: smooth === 'smooth' ? 'smooth' : 'auto' }),
  );
}

function follow(): void {
  const found = document.querySelector<HTMLElement>('[data-stick]');
  if (found !== scroller) {
    scroller = found;
    pinned = true;
    found?.addEventListener(
      'scroll',
      () => {
        const now = atBottom(found);
        if (now !== pinned) port(`pinned|${now ? 1 : 0}`);
        pinned = now;
      },
      { passive: true },
    );
  }
  if (pinned && scroller && !atBottom(scroller)) scroller.scrollTop = scroller.scrollHeight;
}

/** A picture's box takes the picture's shape, inside 200 by 192 and never larger than it is. */
function shape(img: HTMLImageElement): void {
  const box = img.closest<HTMLElement>('[data-picture]');
  if (!box || !img.naturalWidth || !img.naturalHeight) return;
  const scale = Math.min(200 / img.naturalWidth, 192 / img.naturalHeight, 1);
  box.style.width = `${Math.max(1, Math.round(img.naturalWidth * scale))}px`;
  box.style.height = `${Math.max(1, Math.round(img.naturalHeight * scale))}px`;
  follow();
}

async function subtitles(input: HTMLInputElement): Promise<void> {
  const say = (value: unknown) => port(`cues|${JSON.stringify(value)}`);
  const file = input.files?.[0];
  if (!file) return say(null);
  if (file.size > SUBTITLE_LIMITS.MAX_FILE_BYTES) return say({ problem: 'too-big' });
  let text: string;
  try {
    text = await file.text();
  } catch {
    return say({ problem: 'unreadable' });
  }
  const result = parseSubtitles(text);
  if (!result.ok) {
    const problems = { empty: 'empty', too_many_cues: 'too-many', too_large: 'too-big', no_cues: 'no-cues' };
    return say({ problem: problems[result.reason] });
  }
  if (serialisedCueBytes(result.cues) > SUBTITLE_LIMITS.MAX_JSON_BYTES) return say({ problem: 'cues-too-big' });
  say({ cues: result.cues, dropped: result.dropped });
}

/* ── Emoji ──────────────────────────────────────────────────────────────── */

const map = shortcodes as Record<string, string>;
const catalog = buildCatalog(map);
type Pack = { items?: { name: string; url: string; kind?: string }[] };
let custom: [string, string, string][] = [];
let asked = false;

/** What the viewer's installed packs add; asked for when the picker is first opened. */
async function packs(): Promise<void> {
  if (asked) return;
  asked = true;
  const answer = await fetch('/api/emoji-packs/installed').catch(() => null);
  if (!answer?.ok) return;
  const body = (await answer.json()) as { packs?: Pack[] };
  const seen = new Set<string>();
  for (const pack of body.packs ?? [])
    for (const item of pack.items ?? []) {
      if (seen.has(item.name)) continue;
      seen.add(item.name);
      custom.push([`:${item.name}:`, item.url, item.name]);
    }
}

function emoji(query: string): string {
  void packs();
  const row = (e: (typeof catalog)[number]): [string, string, string] => [e.char, e.char, e.name];
  const wanted = query.trim().toLowerCase();
  if (wanted) {
    const items = [...custom.filter((c) => c[2].includes(wanted)), ...searchCatalog(catalog, wanted).map(row)];
    return JSON.stringify(items.length ? [{ id: 'search', label: '', items }] : []);
  }
  const byKey = new Map<string, [string, string, string]>(catalog.map((e) => [e.char, row(e)]));
  for (const item of custom) byKey.set(item[0], item);
  const frequent = readFrequent().flatMap((f) => byKey.get(f.key) ?? []);
  const grouped = groupByCategory(catalog);
  const out = EMOJI_CATEGORIES.map((id) => ({
    id,
    label: CATEGORY_META[id].label,
    items: id === 'frequent' ? frequent : id === 'custom' ? custom : grouped[id].map(row),
  }));
  return JSON.stringify(out.filter((category) => category.items.length));
}

function composed(value: string, caret: string): string {
  let at = Number(caret);
  const converted = replaceCompletedShortcode(value, at, map);
  if (converted) return JSON.stringify({ next: converted.next, caret: converted.caret });
  const trigger = findShortcodeTrigger(value, at);
  at = Number.isFinite(at) ? at : value.length;
  const suggestions = trigger ? searchShortcodes(trigger.query, map).map((s) => [s.name, s.emoji]) : [];
  return JSON.stringify({ next: null, caret: at, suggestions });
}

/* ── Start ──────────────────────────────────────────────────────────────── */

const field = (selector: string) => document.querySelector<HTMLInputElement>(selector);
const wide = window.matchMedia('(min-width: 1024px)');
let started = false;

function start(): string {
  if (!started) {
    started = true;
    let last = 0;
    for (const kind of ['mousemove', 'keydown', 'click', 'scroll', 'touchstart']) {
      window.addEventListener(
        kind,
        (event) => {
          // Not the port's own events, and not more than once in five seconds.
          if (!event.isTrusted || Date.now() - last < 5_000) return;
          last = Date.now();
          port('activity');
        },
        { passive: true, capture: true },
      );
    }
    wide.addEventListener('change', () => port(`wide|${wide.matches ? 1 : 0}`));
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') port('visible');
    });
    // A press outside an open menu closes it.
    document.addEventListener('mousedown', (event) => {
      const target = event.target as Element;
      const inside = target.closest('[data-menu]')?.getAttribute('data-menu');
      const open: [string, string][] = [
        ['speed', '[data-menu="speed"] [data-motion]'],
        ['sync', '[data-menu="sync"] [role="group"]'],
        ['status', '[data-menu="status"] [data-motion]'],
        ['context', '[data-menu="context"]'],
        ['react', '[data-menu="react"]'],
        ['emoji', 'div[data-menu="emoji"] .surface-overlay'],
      ];
      for (const [name, selector] of open) if (inside !== name && document.querySelector(selector)) port(`outside|${name}`);
    });
    document.addEventListener('contextmenu', (event) => {
      const row = (event.target as Element).closest('[data-context]');
      if (!row) return;
      event.preventDefault();
      port(`context|${row.getAttribute('data-context')}|${event.clientX}|${event.clientY}`);
    });
    // Several links pasted at once are queued together.
    document.addEventListener('paste', (event) => {
      if (!(event.target as Element).matches('[data-paste]')) return;
      const text = event.clipboardData?.getData('text') ?? '';
      if ((text.match(/https?:\/\//gi)?.length ?? 0) < 2) return;
      event.preventDefault();
      port(`links|${text}`);
    });
    document.addEventListener('change', (event) => {
      const target = event.target as Element;
      if (target.matches('[data-subtitles]')) void subtitles(target as HTMLInputElement);
    });
    document.addEventListener(
      'load',
      (event) => {
        if (event.target instanceof HTMLImageElement) shape(event.target);
      },
      true,
    );
    document.addEventListener(
      'error',
      (event) => {
        const img = event.target;
        if (!(img instanceof HTMLImageElement)) return;
        const fallback = img.dataset.fallback;
        if (fallback && !img.src.endsWith(fallback)) img.src = fallback;
        const box = img.closest('[data-picture]');
        if (box) port(`broken|${box.getAttribute('data-picture')}`);
      },
      true,
    );
    // The page is drawn anew after each message: the stage, the chat's end and the next page of GIFs are seen here.
    let seen: Element | null = null;
    const look = new IntersectionObserver((entries) => {
      for (const entry of entries) if (entry.isIntersecting) (entry.target as HTMLElement).click();
    });
    new MutationObserver(() => {
      watchStage();
      follow();
      const sentinel = document.querySelector('[data-sentinel]');
      if (sentinel !== seen) {
        look.disconnect();
        seen = sentinel;
        if (sentinel) look.observe(sentinel);
      }
    }).observe(document.getElementById('play')!, { childList: true, subtree: true, characterData: true });
    window.addEventListener('pagehide', () => clearMediaSession());
  }
  return JSON.stringify({ wide: wide.matches, pip: !!document.pictureInPictureEnabled, origin: location.origin });
}

const shim = {
  start,
  read,
  act,
  media,
  shortcodes: composed,
  emoji,
  emoji_used: (key: string) => writeFrequent(recordFrequent(key, readFrequent())),
  to_bottom: toBottom,
  fullscreen: () => (document.fullscreenElement ? '1' : '0'),
  caret: (selector: string) => String(field(selector)?.selectionStart ?? ''),
  set_caret: (selector: string, caret: string) =>
    requestAnimationFrame(() => {
      field(selector)?.focus();
      field(selector)?.setSelectionRange(Number(caret), Number(caret));
    }),
  corner: (selector: string) => {
    const rect = document.querySelector(selector)?.getBoundingClientRect();
    return rect ? `${rect.bottom + 4}|${window.innerWidth - rect.right}` : '';
  },
  label: (raw: string) => normalizeLabel(raw) ?? '',
  lang: (raw: string) => normalizeLang(raw) ?? '',
  time: (at: string) => new Date(Number(at)).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }),
  list: (names: string) => {
    const all = JSON.parse(names) as string[];
    try {
      return new Intl.ListFormat(document.documentElement.lang, { style: 'long', type: 'conjunction' }).format(all);
    } catch {
      return all.join(', ');
    }
  },
};

(window as unknown as { rmhTube: typeof shim }).rmhTube = shim;
