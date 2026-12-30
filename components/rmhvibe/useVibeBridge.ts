/**
 * Host side of the vibe bridge. Attach it to the visible frame (VibeFrame's
 * `onFrame`); it answers store/room requests through the page-supplied
 * `VibeBridgeHost` and forwards frame events.
 *
 * Trust: a message is accepted only when `e.source === frame.contentWindow`.
 * The frame's origin is opaque, so replies go out with target origin '*'.
 */

import { useCallback, useEffect, useRef } from "react";
import { BRIDGE_TAG, type HostEventName } from "@/lib/rmhvibe/bridge";
import {
  attachVibeBridge,
  reply,
  type VibeBridgeHost,
} from "@/lib/rmhvibe/bridge-host";

export type { VibeBridgeHost };

export function useVibeBridge(
  frame: HTMLIFrameElement | null,
  host: VibeBridgeHost,
): {
  post(event: HostEventName, data: unknown): void;
} {
  const hostRef = useRef(host);
  hostRef.current = host;
  const frameRef = useRef(frame);
  frameRef.current = frame;

  useEffect(() => {
    if (!frame) return;
    return attachVibeBridge(frame, () => hostRef.current);
  }, [frame]);

  const post = useCallback((event: HostEventName, data: unknown) => {
    const f = frameRef.current;
    if (f)
      reply(f, {
        [BRIDGE_TAG]: 1,
        event,
        data,
      });
  }, []);

  return {
    post,
  };
}
