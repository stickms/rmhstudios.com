/**
 * RMHVibe — headless thumbnail rendering.
 *
 * Generated vibe pages are arbitrary interactive HTML (esbuild-bundled React,
 * canvas, three.js from esm.sh) that the client renders in a locked-down iframe.
 * To show them in the gallery we render the saved HTML once, server-side, in a
 * headless Chromium, screenshot it, downscale with sharp, and save a PNG to disk.
 *
 * This module is imported ONLY by the jobs thumbnail worker (and the backfill script) — never
 * by the web app — so Playwright/Chromium stay out of the web bundle and image's
 * hot path. It renders and returns the public URL; persisting it to the DB (and
 * clearing the `thumbnailStale` flag) is the caller's job.
 */

import type { Browser } from 'playwright';
import sharp from 'sharp';
import { ensureBridgeRuntime } from '@/lib/rmhvibe/bridge-runtime';
import type { TweakValue } from '@/lib/rmhvibe/tweaks';
import { putObject } from '@/lib/storage/s3.server';
import { vibeThumbKey, vibeThumbUrl } from '@/lib/storage/keys';

// Card capture viewport — 16:10 reads well in the grid. The saved PNG is
// downscaled from this so the served thumbnail stays small.
const VIEWPORT = { width: 1200, height: 750 };
const THUMB_WIDTH = 640;

// Our own origin, where pages now load their pre-bundled "hosted" packages
// (React + large libs) from — see vibe-bundle.server.ts. Must be reachable while
// rendering or those pages screenshot blank. Kept in sync with VIBE_AI_BASE_URL.
const VIBE_BASE_ORIGIN = (() => {
  try {
    return new URL(process.env.VIBE_AI_BASE_URL || 'https://rmhstudios.com').origin;
  } catch {
    return 'https://rmhstudios.com';
  }
})();

// Only these origins are reachable while rendering a page (defense-in-depth on
// top of the page's CSP). Everything else is aborted, which also
// speeds up captures by dropping stray requests. esm.sh/jsdelivr cover the
// long-tail fallback packages (and legacy pages); VIBE_BASE_ORIGIN covers the
// self-hosted ones.
const ALLOWED_HOSTS = new Set(['esm.sh', 'cdn.jsdelivr.net']);

// The page is served from this address by the route handler below, never fetched
// (`.invalid` cannot resolve), so it can carry a policy in its response header.
const THUMB_PAGE_URL = 'https://vibe-thumbnail.invalid/';

/**
 * The renderer's own Content-Security-Policy, sent as the page's response header.
 * A header holds wherever the stored markup puts, or hides, its own meta policy
 * (a legacy page could bury that in a comment), and it lists the same origins as
 * ALLOWED_HOSTS + VIBE_BASE_ORIGIN, so a WebSocket, which `context.route` never
 * sees, cannot reach anything else either. `sandbox` gives the page the opaque
 * origin it has in the viewer's frame (lib/csp/policy.server.ts FRAME_SANDBOX).
 */
export function thumbnailPagePolicy(baseOrigin: string = VIBE_BASE_ORIGIN): string {
  const code = `https://esm.sh https://cdn.jsdelivr.net ${baseOrigin}`;
  return [
    'sandbox allow-scripts',
    "default-src 'none'",
    "base-uri 'none'",
    `script-src 'unsafe-inline' blob: ${code}`,
    'worker-src blob:',
    `style-src 'unsafe-inline' ${code}`,
    `img-src data: blob: ${baseOrigin}`,
    `font-src data: ${code}`,
    `media-src data: blob: ${baseOrigin}`,
    `connect-src ${code}`,
    "form-action 'none'",
  ].join('; ');
}

/**
 * Runs before any page script in every frame: takes away WebRTC, which no CSP
 * directive and no request route covers (ICE/STUN/TURN go straight to the network).
 * Best effort: the launch flags below also keep it off non-proxied UDP.
 */
function disableWebRtc(): void {
  for (const name of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel', 'RTCIceTransport']) {
    try {
      Object.defineProperty(window, name, { value: undefined, configurable: false, writable: false });
    } catch {
      /* not defined in this engine */
    }
  }
}

// A single shared browser, launched lazily and reused across captures.
let browserPromise: Promise<Browser> | null = null;

async function getBrowser(): Promise<Browser> {
  if (!browserPromise) {
    browserPromise = (async () => {
      // Imported dynamically + externalized from the build: Playwright has
      // dynamic requires that can't be bundled, and this keeps a launch failure
      // (e.g. Chromium missing) from crashing the module at load.
      const { chromium } = await import('playwright');
      return chromium.launch({
        headless: true,
        // Container-safe flags; sandbox can't run as the unprivileged app user.
        args: [
          '--no-sandbox',
          '--disable-setuid-sandbox',
          '--disable-dev-shm-usage',
          // No WebRTC traffic outside a proxy (there is none here); see disableWebRtc.
          '--force-webrtc-ip-handling-policy=disable_non_proxied_udp',
          '--webrtc-ip-handling-policy=disable_non_proxied_udp',
        ],
        // In prod we use the OS Chromium (Alpine musl) via this env var; locally
        // it's unset and Playwright uses its own downloaded browser.
        executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH || undefined,
      });
    })().catch((err) => {
      // Reset so a later capture can retry the launch.
      browserPromise = null;
      throw err;
    });
  }
  const browser = await browserPromise;
  if (!browser.isConnected()) {
    browserPromise = null;
    return getBrowser();
  }
  return browser;
}

/** Close the shared browser so a worker/script process can exit cleanly. */
export async function closeVibeBrowser(): Promise<void> {
  if (!browserPromise) return;
  const p = browserPromise;
  browserPromise = null;
  try {
    const browser = await p;
    await browser.close();
  } catch {
    /* already gone */
  }
}

/**
 * Render `html` headlessly and save a downscaled PNG thumbnail for `slug`.
 * Returns the public, cache-busted URL on success, or `null` on any failure
 * (caller leaves the thumbnail unset → gallery shows a placeholder).
 */
export async function captureVibeThumbnail(
  slug: string,
  html: string,
  tweakValues?: Record<string, TweakValue>,
): Promise<string | null> {
  let context;
  try {
    const browser = await getBrowser();
    context = await browser.newContext({
      viewport: VIEWPORT,
      deviceScaleFactor: 1,
      javaScriptEnabled: true,
      bypassCSP: false,
    });

    const body = tweakValues ? ensureBridgeRuntime(html) : html;

    // Block any origin we don't explicitly allow.
    await context.route('**/*', (route) => {
      const url = route.request().url();
      // The page itself: answered here with the renderer's policy as a header, never fetched.
      if (url === THUMB_PAGE_URL) {
        return route.fulfill({
          status: 200,
          contentType: 'text/html; charset=utf-8',
          headers: { 'Content-Security-Policy': thumbnailPagePolicy() },
          body,
        });
      }
      if (url.startsWith('data:') || url.startsWith('blob:')) return route.continue();
      try {
        const parsed = new URL(url);
        // Our own origin (self-hosted packages) — exact origin match, any scheme
        // (http in local dev, https in prod).
        if (parsed.origin === VIBE_BASE_ORIGIN) return route.continue();
        if (parsed.protocol === 'https:' && ALLOWED_HOSTS.has(parsed.hostname)) return route.continue();
      } catch {
        /* malformed URL — fall through to abort */
      }
      return route.abort();
    });
    // `route` never sees a WebSocket; the policy's connect-src refuses one first, and this closes any that gets by.
    await context.routeWebSocket(/.*/, (ws) => ws.close());
    await context.addInitScript(disableWebRtc);

    const page = await context.newPage();
    page.setDefaultTimeout(10_000);

    try {
      // With saved knob values the page gets the bridge runtime, as in the viewer; the top-level
      // window is its own parent, so the same `tweaks` message the viewer posts reaches it.
      // Loaded by URL (not setContent) so the page carries the policy header above.
      await page.goto(THUMB_PAGE_URL, {
        waitUntil: 'networkidle',
        timeout: 10_000,
      });
    } catch {
      // networkidle can time out on animation-heavy pages; screenshot anyway.
    }
    if (tweakValues) {
      await page
        .evaluate((data) => window.postMessage({ __rmhvibe: 1, event: 'tweaks', data }, '*'), tweakValues)
        .catch(() => {});
    }

    // Let esm.sh modules load + first React paint + intro animations settle.
    await page.waitForTimeout(1500);

    const raw = await page.screenshot({ type: 'png', clip: { x: 0, y: 0, ...VIEWPORT } });
    const thumb = await sharp(raw)
      .resize({ width: THUMB_WIDTH, withoutEnlargement: true })
      .webp({ quality: 82 })
      .toBuffer();

    await putObject(vibeThumbKey(slug), thumb, 'image/webp');

    return vibeThumbUrl(slug, Date.now());
  } catch {
    return null;
  } finally {
    await context?.close().catch(() => {});
  }
}
