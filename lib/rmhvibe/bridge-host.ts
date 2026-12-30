/**
 * The host side of the vibe bridge with no React: `useVibeBridge` (components/rmhvibe) and the running vibe on a page
 * Rust draws (components/rmhvibe/feed-widget.ts) both attach with this.
 *
 * Trust: a message is accepted only when `e.source === frame.contentWindow`.
 * The frame's origin is opaque, so replies go out with target origin '*'.
 */
import {
  BRIDGE_TAG,
  isBridgeRequest,
  parseBridgeMessage,
  toErrorCode,
  validRequestId,
  type BridgeFrameEvent,
  type BridgeHostEvent,
  type BridgeOp,
  type BridgeResponse,
  type HostKind,
} from "@/lib/rmhvibe/bridge";

export interface VibeBridgeHost {
  kind: HostKind;
  handle(op: BridgeOp, args: unknown): Promise<unknown>;
  /** `frame` is the iframe that sent the event: key anything you keep to it. */
  onEvent?(event: BridgeFrameEvent, frame: HTMLIFrameElement): void;
}

const MAX_REQUESTS_PER_SECOND = 50;
/** `store.*` is a network round trip to the KV endpoint, so a frame gets far fewer of them. */
const MAX_STORE_REQUESTS_PER_SECOND = 10;
/** Requests a frame may have waiting on the host at once. */
const MAX_IN_FLIGHT = 64;

export function reply(
  frame: HTMLIFrameElement,
  msg: BridgeResponse | BridgeHostEvent,
): boolean {
  try {
    frame.contentWindow?.postMessage(msg, "*");
    return true;
  } catch {
    /* the frame went away, or the message cannot be structured-cloned */
    return false;
  }
}

/** Answers `frame`'s requests with the host of the moment. Returns the detach function. */
export function attachVibeBridge(
  frame: HTMLIFrameElement,
  getHost: () => VibeBridgeHost,
): () => void {
  let windowStart = 0;
  let count = 0;
  const overLimit = () => {
    const now = Date.now();
    if (now - windowStart >= 1000) {
      windowStart = now;
      count = 0;
    }
    return ++count > MAX_REQUESTS_PER_SECOND;
  };
  let inFlight = 0;
  let storeWindowStart = 0;
  let storeCount = 0;
  const storeOverLimit = () => {
    const now = Date.now();
    if (now - storeWindowStart >= 1000) {
      storeWindowStart = now;
      storeCount = 0;
    }
    return ++storeCount > MAX_STORE_REQUESTS_PER_SECOND;
  };
  const hello = () =>
    reply(frame, {
      [BRIDGE_TAG]: 1,
      event: "hello",
      data: {
        host: getHost().kind,
      },
    });

  const onMessage = (e: MessageEvent) => {
    if (!frame.contentWindow || e.source !== frame.contentWindow) return;
    const raw = e.data as {
      id?: unknown;
      [BRIDGE_TAG]?: unknown;
    } | null;
    const rawId =
      raw &&
      typeof raw === "object" &&
      raw[BRIDGE_TAG] === 1 &&
      validRequestId(raw.id)
        ? raw.id
        : null;
    const fail = (id: number, error: string) =>
      reply(frame, {
        [BRIDGE_TAG]: 1,
        id,
        ok: false,
        error,
      });

    if (overLimit()) {
      if (rawId !== null) fail(rawId, "rate");
      return;
    }
    const msg = parseBridgeMessage(e.data);
    if (!msg) {
      if (rawId !== null) fail(rawId, "invalid");
      return;
    }
    if (!isBridgeRequest(msg)) {
      try {
        getHost().onEvent?.(msg, frame);
      } catch {
        /* a host callback must not break the bridge */
      }
      return;
    }
    if (msg.op.startsWith("store.") && storeOverLimit()) {
      fail(msg.id, "rate");
      return;
    }
    if (inFlight >= MAX_IN_FLIGHT) {
      fail(msg.id, "rate");
      return;
    }
    inFlight++;
    Promise.resolve()
      .then(() => getHost().handle(msg.op, msg.args))
      .then(
        (result) => {
          // A result that cannot be cloned must answer now, not after the page's 10 s timeout.
          if (
            !reply(frame, {
              [BRIDGE_TAG]: 1,
              id: msg.id,
              ok: true,
              result,
            })
          )
            fail(msg.id, "failed");
        },
        (err: unknown) => fail(msg.id, toErrorCode(err)),
      )
      .finally(() => {
        inFlight--;
      });
  };

  window.addEventListener("message", onMessage);
  frame.addEventListener("load", hello);
  // The frame has usually loaded already when it is attached.
  hello();
  return () => {
    window.removeEventListener("message", onMessage);
    frame.removeEventListener("load", hello);
  };
}
