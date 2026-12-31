/**
 * The host of the Rust vibe page (`page.json`'s `shim`): everything that touches the sandboxed frames or the network.
 * The frames, the bridge, the store, the build stream and the tweak rules are the TypeScript React's `/v` pages run;
 * the Rust screens only say what to do (`command`) and are told what happened (`hear`). `src/lib.rs` has both lists.
 */
import { createVibeHostHandlers } from '@/components/rmhvibe/vibe-host-handlers';
import { api } from '@/lib/contract/client';
import { formatDateTime } from '@/lib/core/format';
import { createRMHarkApi } from '@/lib/feed/compose-assist.contract';
import { HttpError } from '@/lib/http';
import { BRIDGE_TAG, type BridgeFrameEvent, type HostEventName, type VibeSelection } from '@/lib/rmhvibe/bridge';
import { attachVibeBridge, reply } from '@/lib/rmhvibe/bridge-host';
import { ensureBridgeRuntime } from '@/lib/rmhvibe/bridge-runtime';
import { attachFrameDocument } from '@/lib/rmhvibe/frame-host';
import { FRAME_URL } from '@/lib/rmhvibe/frame-protocol';
import { resolveTweakValues, type TweakSpec, type TweakValue } from '@/lib/rmhvibe/tweaks';
import { isVibeHandoffFor } from '@/lib/rmhvibe/vibe-handoff';
import { saveVibeTweaks } from '@/lib/rmhvibe/vibe-page-client';
import { vibeVersionApi, vibeVersionsApi, vibeViewApi } from '@/lib/rmhvibe/vibe-page.contract';
import { parsePartialProject } from '@/lib/rmhvibe/vibe-project';
import { formatFixPrompt } from '@/lib/rmhvibe/vibe-selection';
import { streamVibe, VibeStreamError } from '@/lib/rmhvibe/vibe-stream';
import { asVibeModel, type VibeModel } from '@/lib/rmhvibe/vibe-types';

/** `VIEWER_SANDBOX` of components/rmhvibe/VibeFrame.tsx, and no wider (tests/page.rs holds the two equal). */
const SANDBOX = 'allow-scripts allow-forms allow-modals allow-pointer-lock';
const FADE_MS = 160;
const MAX_COLLECTED_ERRORS = 3;

type Say = (name: string, data?: unknown) => void;
let say: Say = () => {};

// ── What is shown ──────────────────────────────────────────────────────────
let slug = '';
let html = '';
let latestHtml = '';
let title = '';
let shownTitle = '';
let spec: TweakSpec[] = [];
let latestSpec: TweakSpec[] = [];
let saved: Record<string, TweakValue> = {};
let values: Record<string, TweakValue> = {};
let busy = false;
let picking = false;
let selection: VibeSelection | null = null;
let errors: string[] = [];

/** How many decimals a step has, as TweakPanel.tsx shows a slider's value. */
function formatRange(value: number, step?: number): string {
  if (!Number.isFinite(value)) return '';
  const text = String(step && step > 0 ? step : 0);
  const exp = /e-(\d+)$/.exec(text);
  const decimals = exp ? Number(exp[1]) : (text.split('.')[1]?.length ?? 0);
  return step && step > 0 ? value.toFixed(Math.min(decimals, 6)) : String(Number(value.toFixed(3)));
}

function knobs() {
  say(
    'knobs',
    spec.map((s) => {
      const value = values[s.key] ?? s.default;
      return {
        key: s.key,
        label: s.label,
        kind: s.type,
        value: String(value),
        shown: s.type === 'range' ? formatRange(Number(value), s.step) : '',
        min: s.min === undefined ? '' : String(s.min),
        max: s.max === undefined ? '' : String(s.max),
        step: String(s.step ?? 'any'),
        options: s.options ?? [],
      };
    }),
  );
}

function sendTweaks() {
  if (spec.length) post('tweaks', values);
  knobs();
}

function setSpec(next: TweakSpec[], stored: Record<string, TweakValue>) {
  spec = next;
  values = resolveTweakValues(next, stored);
  sendTweaks();
}

// ── Frames (VibeFrame.tsx without React: one document per iframe, a swap is a new layer) ──
type Layer = { el: HTMLIFrameElement; html: string; visible: boolean; detach: () => void };
let layers: Layer[] = [];
let bridged: HTMLIFrameElement | null = null;
let unbridge: (() => void) | undefined;
let cleanup = 0;
let waiting = 0;

function post(event: HostEventName, data: unknown) {
  if (bridged) reply(bridged, { [BRIDGE_TAG]: 1, event, data });
}

function drop(layer: Layer) {
  layer.detach();
  layer.el.remove();
}

function setErrors(next: string[]) {
  errors = next;
  say('errors', errors.length > 0);
}

function bridge(frame: HTMLIFrameElement) {
  unbridge?.();
  bridged = frame;
  const handlers = createVibeHostHandlers(slug, undefined, () => busy);
  const host = {
    kind: 'viewer' as const,
    ...handlers,
    onEvent(e: BridgeFrameEvent) {
      if (e.event === 'picked') {
        if (!picking) return;
        picking = false;
        selection = e.data as VibeSelection;
        say('picked', { tag: selection.tag, text: selection.text.slice(0, 30) });
      } else if (e.event === 'pick:cancel') {
        if (!picking) return;
        picking = false;
        say('pickoff');
      } else if (e.event === 'error') {
        const { message } = e.data as { message: string };
        if (!errors.includes(message)) setErrors([...errors, message].slice(-MAX_COLLECTED_ERRORS));
      }
    },
  };
  unbridge = attachVibeBridge(frame, () => host);
  // A swapped frame starts with picking off and a fresh error slate.
  picking = false;
  setErrors([]);
  say('pickoff');
  if (spec.length) post('tweaks', values);
}

function focus(frame: HTMLIFrameElement) {
  try {
    frame.contentWindow?.focus();
  } catch {
    /* focus is best-effort */
  }
}

function loaded(layer: Layer) {
  const at = layers.indexOf(layer);
  if (at < 0) return;
  const first = !bridged || !bridged.isConnected;
  if (!layer.visible) {
    const before = layers[at - 1]?.el;
    const hadFocus = !!before && document.activeElement === before;
    for (const old of layers.slice(0, at))
      reply(old.el, { [BRIDGE_TAG]: 1, event: 'visibility', data: { hidden: true, suspend: true } });
    layer.visible = true;
    layer.el.classList.add('is-visible');
    layer.el.removeAttribute('aria-hidden');
    layer.el.removeAttribute('tabindex');
    window.clearTimeout(cleanup);
    cleanup = window.setTimeout(() => {
      const now = layers.indexOf(layer);
      if (now > 0) layers.splice(0, now).forEach(drop);
    }, FADE_MS + 40);
    if (hadFocus) focus(layer.el);
  }
  if (first) focus(layer.el);
  bridge(layer.el);
}

/** Puts `html` into the box the view keeps for the frames. The view is drawn after the command, so it waits a turn. */
function mount(tries = 0) {
  window.clearTimeout(waiting);
  waiting = window.setTimeout(() => {
    const box = document.getElementById('vibe-frames');
    if (!box) {
      if (html && tries < 20) mount(tries + 1);
      return;
    }
    if (layers.length && layers[0]!.el.parentElement !== box) {
      layers.forEach(drop);
      layers = [];
      bridged = null;
    }
    const newest = layers[layers.length - 1];
    if (newest?.html === html) return;
    // A candidate that has not loaded yet is superseded (latest wins).
    if (newest && !newest.visible) drop(layers.pop()!);
    if (layers[layers.length - 1]?.html === html) return;
    const el = document.createElement('iframe');
    el.title = box.dataset.title ?? '';
    el.setAttribute('sandbox', SANDBOX);
    el.className = `vibe-frame__layer${layers.length ? '' : ' is-visible'}`;
    if (layers.length) {
      el.setAttribute('aria-hidden', 'true');
      el.tabIndex = -1;
    }
    el.src = FRAME_URL;
    const layer: Layer = { el, html, visible: !layers.length, detach: () => {} };
    box.append(el);
    const doc = ensureBridgeRuntime(html);
    layer.detach = attachFrameDocument(
      el,
      () => doc,
      () => loaded(layer),
    );
    layers.push(layer);
  }, tries && 50);
}

function show(next: string) {
  html = next;
  mount();
}

// ── The build stream, told at most ten times a second ──────────────────────
let thinking = '';
let content = '';
let picked: string | null = null;
let due = 0;

function build() {
  due = 0;
  const project = parsePartialProject(content);
  const names = [...new Set([...project.done, ...(project.writing ? [project.writing] : [])])];
  if (picked && !(picked in project.files)) picked = null;
  const selected = picked ?? project.writing ?? names[names.length - 1] ?? '';
  say('build', {
    thinking,
    started: content !== '',
    title: project.title ?? '',
    deps: Object.entries(project.deps).map(([name, v]) => (v === 'latest' ? name : `${name}@${v}`)),
    writing: project.writing ?? '',
    files: names.map((name) => {
      const bytes = project.files[name]!.length;
      return {
        name,
        size: bytes >= 1024 ? `${(bytes / 1024).toFixed(1)} KB` : bytes ? `${bytes} B` : '',
        done: name !== project.writing,
      };
    }),
    selected,
    source: project.files[selected] ?? '',
  });
}
const soon = () => {
  due ||= window.setTimeout(build, 100);
};
function startBuild() {
  thinking = content = '';
  picked = null;
  window.clearTimeout(due);
  due = 0;
  build();
}

// ── Commands ───────────────────────────────────────────────────────────────
const view = (of: string) => api(vibeViewApi, { params: { slug: of } });

async function load({ slug: of }: { slug: string }) {
  try {
    const page = await view(of);
    const first = slug !== of || latestHtml !== page.html;
    slug = of;
    title = page.title;
    if (page.status === 'ready') {
      if (first) {
        html = latestHtml = page.html;
        latestSpec = page.tweakSpec;
        saved = page.tweakValues;
        setSpec(page.tweakSpec, saved);
      }
      mount();
      if (shownTitle !== page.title) document.title = `${(shownTitle = page.title)} | RMH Studios`;
    }
    say('view', {
      id: page.id,
      title: page.title,
      status: page.status,
      widget: page.kind === 'widget',
      canEdit: page.canEdit,
      isAdmin: page.isAdmin,
      owner: page.owner?.name ?? '',
      parentSlug: page.parent?.slug ?? '',
      parentTitle: page.parent?.title ?? '',
    });
  } catch (err) {
    say('view-failed', err instanceof HttpError && err.status === 404);
  }
}

/** The page's latest knobs, after a customize: the new version may declare different ones. */
async function reloadKnobs() {
  try {
    const next = await view(slug);
    latestSpec = next.tweakSpec;
    saved = next.tweakValues;
    setSpec(latestSpec, saved);
  } catch {
    /* the knobs stay as they were */
  }
}

async function versions({ locale }: { locale: string }) {
  try {
    const { versions: list } = await api(vibeVersionsApi, { params: { slug } });
    say(
      'versions',
      list.map((v, i) => ({
        id: v.id,
        number: i + 1,
        line: v.title || v.prompt,
        at: Number.isNaN(Date.parse(v.createdAt))
          ? ''
          : formatDateTime(new Date(v.createdAt), locale, {
              month: 'short',
              day: 'numeric',
              year: 'numeric',
              hour: 'numeric',
              minute: '2-digit',
            }),
      })),
    );
  } catch {
    say('versions', []);
  }
}

let previewSeq = 0;
async function version({ id }: { id: string }) {
  const seq = ++previewSeq;
  try {
    const found = await api(vibeVersionApi, { params: { slug, versionId: id } });
    if (seq !== previewSeq) return;
    show(found.html);
    setSpec(found.tweakSpec, saved);
    if (found.title) document.title = `${found.title} | RMH Studios`;
    say('version', id);
  } catch (err) {
    if (seq !== previewSeq) return;
    say('version-failed', err instanceof HttpError && err.status === 404);
  }
}

function latest() {
  previewSeq += 1;
  show(latestHtml);
  setSpec(latestSpec, saved);
}

function tweak({ key, value }: { key: string; value: string }) {
  const knob = spec.find((s) => s.key === key);
  if (!knob) return;
  values = {
    ...values,
    [key]: knob.type === 'range' ? Number(value) : knob.type === 'toggle' ? value === 'true' : value,
  };
  sendTweaks();
}

async function save() {
  try {
    const sent = await saveVibeTweaks(slug, spec, values);
    saved = { ...saved, ...sent };
    say('saved', 200);
  } catch (err) {
    say('saved', err instanceof HttpError ? err.status : 0);
  }
}

function pick(on: boolean) {
  picking = on;
  post(on ? 'pick:start' : 'pick:stop', null);
}

async function customize(how: {
  prompt: string;
  fix: boolean;
  model: VibeModel;
  remix: boolean;
  fromVersionId: string;
}) {
  const message = errors[errors.length - 1];
  const prompt = how.fix ? message && formatFixPrompt(message) : how.prompt.trim();
  const target = how.fix ? null : selection;
  if (!prompt || busy) return say('customize-failed', '');
  previewSeq += 1;
  const baseline = latestHtml;
  const before = html;
  busy = true;
  startBuild();
  let remixSlug = '';
  let buildFailed = false;
  let finalHtml = '';
  let finalTitle = '';
  let failure: string | null = null;
  try {
    await streamVibe(
      {
        slug,
        prompt,
        fromVersionId: how.fromVersionId || undefined,
        model: how.model,
        ...(target ? { selection: target } : {}),
      },
      (event) => {
        if (event.type === 'created') {
          if (how.remix) remixSlug = event.slug;
        } else if (event.type === 'thinking') {
          thinking += event.text;
          soon();
        } else if (event.type === 'content') {
          content += event.text;
          soon();
        } else if (event.type === 'preview') {
          show(event.html);
        } else if (event.type === 'done') {
          finalHtml = event.html;
          finalTitle = event.title;
        } else if (event.type === 'error') {
          buildFailed = true;
          failure = event.message;
        }
      },
    );
  } catch (err) {
    failure = err instanceof VibeStreamError ? err.message : 'generic';
  }

  if (how.remix) {
    busy = false;
    // Finished, or cut after the page was reserved: either way the new page is the place to be.
    if (remixSlug && (finalHtml || !buildFailed)) return location.assign(`/v/${encodeURIComponent(remixSlug)}`);
    show(before);
    return say('customize-failed', failure ?? 'lost');
  }
  // Cut with neither a result nor an error: the build goes on server-side, so ask whether it landed.
  if (!finalHtml && failure === null) {
    try {
      const now = await view(slug);
      if (now.html && now.html !== baseline) {
        finalHtml = now.html;
        finalTitle = now.title;
      } else failure = 'lost';
    } catch {
      failure = 'lost';
    }
  }
  busy = false;
  if (!finalHtml || failure !== null) {
    show(before);
    return say('customize-failed', failure ?? 'lost');
  }
  latestHtml = finalHtml;
  show(finalHtml);
  if (finalTitle) document.title = `${finalTitle} | RMH Studios`;
  if (!how.fix) selection = null;
  setErrors([]);
  say('customized', { fix: how.fix });
  void reloadKnobs();
}

async function share_(data: { content: string; versionId: string }) {
  try {
    let versionId = data.versionId;
    if (!versionId) {
      const { versions: list } = await api(vibeVersionsApi, { params: { slug } });
      versionId = list[list.length - 1]?.id ?? '';
    }
    if (!versionId) throw new Error('no version');
    await api(createRMHarkApi, {
      body: { ...(data.content.trim() ? { content: data.content } : { content: '' }), vibe: { slug, versionId } },
    });
    say('posted', '');
  } catch (err) {
    say('posted', err instanceof HttpError ? err.message : 'failed');
  }
}

/** What TanStack Router reads of an address: a value that is JSON is that value. */
function search(name: string): string {
  const raw = new URLSearchParams(location.search).get(name);
  if (raw === null) return '';
  try {
    const parsed: unknown = JSON.parse(raw);
    return typeof parsed === 'string' ? parsed : '';
  } catch {
    return raw;
  }
}

/** /v/new (app/routes/v.new.tsx): a paid, publishing build starts only on the /create dock's hand-off. */
async function generate() {
  const asked = {
    prompt: search('prompt'),
    model: asVibeModel(search('model')),
    kind: search('kind') === 'widget' ? ('widget' as const) : ('page' as const),
  };
  if (!isVibeHandoffFor((history.state as { vibeHandoff?: unknown } | null)?.vibeHandoff, asked))
    return location.replace('/create');
  let reserved = '';
  let done = false;
  const go = (of: string) => {
    done = true;
    location.replace(`/v/${encodeURIComponent(of)}`);
  };
  const fail = (message: string) => {
    if (!done) say('failed', message);
    done = true;
  };
  startBuild();
  try {
    await streamVibe({ ...asked, prompt: asked.prompt.trim() }, (event) => {
      if (event.type === 'created') reserved = event.slug;
      else if (event.type === 'thinking') {
        thinking += event.text;
        soon();
      } else if (event.type === 'content') {
        content += event.text;
        soon();
      } else if (event.type === 'preview') {
        show(event.html);
        say('preview', { done: event.done.length, total: event.done.length + event.pending.length });
      } else if (event.type === 'done') go(event.slug);
      else if (event.type === 'error') fail(event.message);
    });
    if (done) return;
    if (reserved) go(reserved);
    else fail('');
  } catch (err) {
    if (done) return;
    if (reserved) go(reserved);
    else fail(err instanceof VibeStreamError ? err.message : '');
  }
}

const commands: Record<string, (data: never) => unknown> = {
  load,
  versions,
  version,
  latest,
  tweak,
  save,
  pick,
  customize,
  generate,
  post: share_,
  pickFile: (name: string) => {
    picked = name || null;
    build();
  },
  unselect: () => {
    selection = null;
  },
  remount: () => mount(),
  focus: () => bridged && focus(bridged),
};

(window as { rmhVibe?: unknown }).rmhVibe = {
  connect(hear: (name: string, data: string) => void) {
    say = (name, data) => hear(name, JSON.stringify(data ?? null));
    return (name: string, data: string) => void commands[name]?.(JSON.parse(data) as never);
  },
};
