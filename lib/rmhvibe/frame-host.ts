/**
 * The message half of the frame loader's host side (lib/rmhvibe/frame-loader.ts, which says what it may trust), with no
 * React: the running vibe on a page Rust draws uses it too (components/rmhvibe/feed-widget.ts).
 */
import { FRAME_TAG, type HostToFrame } from "@/lib/rmhvibe/frame-protocol";

type Entry = {
  getHtml: () => string;
  onLoaded?: () => void;
  sent: boolean;
};

const entries = new Map<Window, Entry>();

function onMessage(e: MessageEvent) {
  const source = e.source as Window | null;
  const entry = source && entries.get(source);
  if (!entry) return;
  const kind = (
    e.data as {
      [FRAME_TAG]?: unknown;
    } | null
  )?.[FRAME_TAG];
  if (kind === "ready" && !entry.sent) {
    entry.sent = true;
    const msg: HostToFrame = {
      [FRAME_TAG]: "html",
      html: entry.getHtml(),
    };
    try {
      source.postMessage(msg, "*");
    } catch {
      /* the frame went away */
    }
  } else if (kind === "loaded" && entry.sent) {
    entry.onLoaded?.();
  }
}

/**
 * Register `frame` to receive `getHtml()` when its loader is ready. Call it in the
 * commit that inserts the iframe (a ref callback), before the loader can answer.
 * Returns the unregister function.
 */
export function attachFrameDocument(
  frame: HTMLIFrameElement,
  getHtml: () => string,
  onLoaded?: () => void,
): () => void {
  const win = frame.contentWindow;
  if (!win) return () => {};
  if (entries.size === 0) window.addEventListener("message", onMessage);
  entries.set(win, {
    getHtml,
    onLoaded,
    sent: false,
  });
  return () => {
    entries.delete(win);
    if (entries.size === 0) window.removeEventListener("message", onMessage);
  };
}
