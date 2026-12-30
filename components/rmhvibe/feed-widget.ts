/**
 * A vibe running in a post on a page Rust draws (web-rs/crates/ui/src/browser/post_extras.rs): `VibeEmbedRunner` and
 * `VibeFrame` with one document and no swaps. The page draws the card and fetches the vibe, then leaves a
 * `[data-vibe-mount]` element with it in `data-run`; the frame, the bridge to the vibe's store and its saved knobs are
 * here. Built as a widget of the island build (vite.islands.config.ts) and asked for at the first Run.
 */
import { createVibeHostHandlers } from "@/components/rmhvibe/vibe-host-handlers";
import { BRIDGE_TAG } from "@/lib/rmhvibe/bridge";
import {
  attachVibeBridge,
  reply,
  type VibeBridgeHost,
} from "@/lib/rmhvibe/bridge-host";
import { ensureBridgeRuntime } from "@/lib/rmhvibe/bridge-runtime";
import { attachFrameDocument } from "@/lib/rmhvibe/frame-host";
import { FRAME_URL } from "@/lib/rmhvibe/frame-protocol";
import { resolveTweakValues, type TweakSpec } from "@/lib/rmhvibe/tweaks";

interface Run {
  slug: string;
  html: string;
  title: string;
  tweakSpec: TweakSpec[];
  tweakValues: Record<string, unknown>;
}

const running = new Map<HTMLElement, () => void>();

function mount(box: HTMLElement): void {
  const data = box.dataset.run;
  if (!data || running.has(box)) return;
  const run = JSON.parse(data) as Run;
  const frame = document.createElement("iframe");
  frame.title = run.title || box.dataset.title || "";
  // Scripts only: no forms, modals or pointer lock, and never same-origin.
  frame.setAttribute("sandbox", "allow-scripts");
  frame.style.cssText =
    "position:absolute;inset:0;width:100%;height:100%;border:0";
  frame.src = FRAME_URL;
  box.append(frame);

  const host: VibeBridgeHost = {
    kind: "feed",
    ...createVibeHostHandlers(run.slug),
  };
  const unbridge = attachVibeBridge(frame, () => host);
  const unframe = attachFrameDocument(
    frame,
    () => ensureBridgeRuntime(run.html),
    () => {
      try {
        frame.contentWindow?.focus();
      } catch {
        /* focus is best-effort */
      }
      // The saved knob values, as the viewer sends them.
      if (run.tweakSpec.length) {
        reply(frame, {
          [BRIDGE_TAG]: 1,
          event: "tweaks",
          data: resolveTweakValues(run.tweakSpec, run.tweakValues),
        });
      }
    },
  );
  running.set(box, () => {
    unbridge();
    unframe();
  });
}

function stop(box: HTMLElement): void {
  running.get(box)?.();
  running.delete(box);
}

const all = () =>
  document.querySelectorAll<HTMLElement>("[data-vibe-mount]").forEach(mount);

document.addEventListener("rmh:vibe-run", all);
document.addEventListener("rmh:vibe-stop", (event) =>
  stop(event.target as HTMLElement),
);
// Another page dropped this one for good (web-rs/crates/client/pages.js).
document.addEventListener("rmh:gone", (event) => {
  const gone = (event as CustomEvent<Node[]>).detail;
  for (const box of running.keys())
    if (gone.some((node) => node.contains(box))) stop(box);
});
// What asked for this file is already waiting.
all();
