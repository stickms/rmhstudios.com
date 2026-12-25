/**
 * The media downloader's line to a YouTube tab in the visitor's own browser.
 *
 * YouTube turns data centres away, so this server cannot fetch from it, and it lets only its own pages read its files,
 * so this page cannot either. A bookmark the visitor presses on a video can: it runs in that tab, opens the downloader,
 * and fetches what the downloader asks for. YouTube's opener policy cuts the tie to a tab that another site opened, but
 * keeps the tie to one that it opens, which is why it starts there and not here.
 *
 * The bookmark is a relay and nothing more. It answers one window (the one it opened) at one origin (this site), makes
 * two requests (the player lookup and a piece of a media file) and sends no cookies with them. What to ask for is
 * decided here, so a change at YouTube is a change to this site and the bookmark stays as it is.
 */
import { DownloadError } from '../convert/download';
import type { JoinPart } from './streams';
import { YouTubeError } from './youtube';

const HOSTS = ['www.youtube.com', 'm.youtube.com', 'music.youtube.com'];
const HASH = '#youtube=';

/** The bookmark's address. `blocked` is what it says when the browser stops the downloader's tab from opening. */
export function bookmarklet(site: string, blocked: string): string {
  const source = `(()=>{
const site=${JSON.stringify(site)},page=site+'/tools/downloader',host=location.hostname;
if(location.origin===site)return;
if(!${JSON.stringify(HOSTS)}.includes(host)){open(page);return}
const id=new URLSearchParams(location.search).get('v')||(/^\\/(?:shorts|live)\\/([\\w-]+)/.exec(location.pathname)||[])[1]||'';
const tab=open(page+'${HASH}'+host+'/'+id,'rmh-downloader');
if(!tab){alert(${JSON.stringify(blocked)});return}
const answer=async e=>{
const ask=e.data;
if(e.source!==tab||e.origin!==site||!ask||typeof ask.rmh!=='number')return;
const say=(reply,move)=>tab.postMessage({rmh:ask.rmh,...reply},site,move);
if(!ask.url)return say({page:performance.timeOrigin,visitor:(window.ytcfg&&ytcfg.get&&ytcfg.get('VISITOR_DATA'))||''});
try{
const url=new URL(ask.url,location.origin);
const player=url.origin===location.origin&&url.pathname==='/youtubei/v1/player';
const media=url.protocol==='https:'&&url.hostname.endsWith('.googlevideo.com')&&url.pathname==='/videoplayback';
if(!player&&!media)throw new Error('not allowed');
const res=await fetch(url.href,{credentials:'omit',...(player?{method:'POST',headers:{'content-type':'application/json'},body:ask.body}:{})});
const data=await res.arrayBuffer();
say({status:res.status,type:res.headers.get('content-type')||'',data},[data]);
}catch{say({status:0})}
};
if(window.__rmhDownloader)removeEventListener('message',window.__rmhDownloader);
addEventListener('message',window.__rmhDownloader=answer);
})()`;
  return `javascript:${encodeURIComponent(source)}`;
}

/** The tab and video in the address the bookmark opens, or null for any other address. */
export function readTabHash(hash: string): { origin: string; id: string } | null {
  if (!hash.startsWith(HASH)) return null;
  const [host = '', id = ''] = hash.slice(HASH.length).split('/');
  return HOSTS.includes(host) ? { origin: `https://${host}`, id } : null;
}

export interface TabReply {
  /** 0 when the request could not be made. */
  status: number;
  type: string;
  data: ArrayBuffer;
}

/** The YouTube tab, once it has answered. */
export interface YouTubeTab {
  origin: string;
  /** Which load of the page answered. A reloaded page has forgotten what it was asked. */
  page: number;
  /** YouTube's name for a signed-out visitor to this browser, which its lookup expects. */
  visitor: string;
  /** Throws a {@link YouTubeError} of `tab` when the tab is gone. */
  fetch: (url: string, body?: string) => Promise<TabReply>;
  close: () => void;
}

/** A tab that leaves a call unanswered this long has gone. It answers calls while it fetches, so this is not a slow file. */
const SILENT_MS = 15_000;
const CALL_EVERY_MS = 5_000;
const HELLO_MS = 6_000;

interface Hello {
  page: number;
  visitor?: string;
}

/** Shared by every connection, so one never takes another's reply. */
let nextId = 0;

/** Reach the tab that opened this one, or null when it does not answer. `onGone` is called once if it later stops. */
export async function connectTab(opener: Window, origin: string, onGone: () => void): Promise<YouTubeTab | null> {
  let gone = false;
  const waiting = new Map<number, { resolve: (reply: never) => void; reject: (err: Error) => void }>();
  const ask = <T>(message: { url?: string; body?: string | undefined }): { id: number; reply: Promise<T> } => {
    const id = nextId++;
    const reply = new Promise<T>((resolve, reject) => {
      if (gone) return reject(new YouTubeError('tab'));
      waiting.set(id, { resolve: resolve as (reply: never) => void, reject });
      opener.postMessage({ rmh: id, ...message }, origin);
    });
    return { id, reply };
  };
  const onMessage = (event: MessageEvent) => {
    if (event.source !== opener || event.origin !== origin) return;
    const reply = event.data as { rmh?: unknown } | null;
    if (typeof reply?.rmh !== 'number') return;
    waiting.get(reply.rmh)?.resolve(reply as never);
    waiting.delete(reply.rmh);
  };
  let calling: ReturnType<typeof setInterval> | undefined = undefined;
  const close = () => {
    gone = true;
    clearInterval(calling);
    window.removeEventListener('message', onMessage);
    for (const { reject } of waiting.values()) reject(new YouTubeError('tab'));
    waiting.clear();
  };
  window.addEventListener('message', onMessage);

  const hello = await Promise.race([
    ask<Hello>({}).reply.catch(() => null),
    new Promise<null>((resolve) => setTimeout(() => resolve(null), HELLO_MS)),
  ]);
  if (!hello) {
    close();
    return null;
  }
  // Only the age of an unanswered call counts, so a browser that slows this tab's timers does not lose the other one.
  let call: { at: number } | null = null;
  const lose = () => {
    close();
    onGone();
  };
  calling = setInterval(() => {
    if (opener.closed || (call && Date.now() - call.at > SILENT_MS)) lose();
    else if (!call) {
      call = { at: Date.now() };
      ask<Hello>({}).reply.then(
        ({ page }) => (page === hello.page ? (call = null) : lose()),
        () => undefined,
      );
    }
  }, CALL_EVERY_MS);
  return { origin, page: hello.page, visitor: hello.visitor ?? '', fetch: (url, body) => ask<TabReply>({ url, body }).reply, close };
}

/** Small enough to retry and to show progress by. YouTube slows a request for more than 10 MB. */
const PIECE_BYTES = 4 * 1024 * 1024;
const AT_ONCE = 3;
const TRIES = 5;
/** YouTube passes a request on to a nearer server at most a few times. */
const MAX_HOPS = 6;

const withoutRange = (url: string) => url.replace(/&range=[^&]*/, '');

/**
 * One track, piece by piece through the tab. YouTube is asked to name the server to go to next in words (`alr=yes`)
 * rather than redirect, because a browser drops the page's origin on a redirect between sites and the next server then
 * answers no page at all.
 */
export async function fetchTrack(tab: Pick<YouTubeTab, 'fetch'>, part: JoinPart, opts: { signal?: AbortSignal; onBytes?: (n: number) => void } = {}): Promise<Blob> {
  const count = Math.ceil(part.bytes / PIECE_BYTES);
  const pieces: ArrayBuffer[] = [];
  const start = `${part.url}&alr=yes`;
  let url = start;
  let failed = false;

  const fetchPiece = async (index: number): Promise<ArrayBuffer> => {
    const from = index * PIECE_BYTES;
    const size = Math.min(PIECE_BYTES, part.bytes - from);
    let hops = 0;
    for (let tries = 0; ; ) {
      if (opts.signal?.aborted) throw new DownloadError('cancelled');
      const asked = url;
      const reply = await tab.fetch(`${asked}&range=${from}-${from + size - 1}`);
      if (reply.status === 200 && reply.type.startsWith('text/plain') && hops < MAX_HOPS) {
        const next = new TextDecoder().decode(reply.data);
        if (!next.startsWith('https://')) throw new DownloadError('connection', 'no next server');
        url = withoutRange(next);
        hops++;
        continue;
      }
      if (reply.status === 200 && reply.data.byteLength === size) return reply.data;
      // The addresses carry the second they stop working.
      if (Number(/[?&]expire=(\d+)/.exec(part.url)?.[1]) * 1000 < Date.now()) throw new DownloadError('missing', 'expired');
      if (++tries >= TRIES || failed) throw new DownloadError('connection', `HTTP ${reply.status}`);
      // The next server is named for the address this browser had when it asked, and a phone or a home with both kinds of
      // address can change between the two. Asking the first server again gets a name that fits.
      if (url === asked) url = start;
      hops = 0;
      await new Promise((resolve) => setTimeout(resolve, 500 * tries));
    }
  };

  const take = async (index: number) => {
    pieces[index] = await fetchPiece(index);
    opts.onBytes?.(pieces[index].byteLength);
  };
  // The first piece finds the server; the rest go straight to it.
  await take(0);
  let next = 1;
  const worker = async () => {
    while (next < count && !failed) await take(next++);
  };
  try {
    await Promise.all(Array.from({ length: AT_ONCE }, worker));
  } catch (err) {
    failed = true;
    throw err;
  }
  return new Blob(pieces);
}
