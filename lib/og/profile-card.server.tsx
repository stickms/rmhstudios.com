/**
 * The downloadable profile card (P10) — a 1200×630 "business card" PNG: who you
 * are on the left, a QR code that opens your profile on the right.
 *
 * Built on the shared card chrome (`chrome.server`) exactly like the profile's
 * Open Graph card, so it looks like the same product; the only new part is the
 * QR plate. The QR is drawn as a single SVG `<img>` (`lib/profile/qr.ts`), on a
 * white plate with a four-module quiet zone, in pure black — scanners need
 * contrast and a quiet zone, not theming, so this is the one place on the site
 * that ignores the palette on purpose.
 */

import React from 'react';
import { renderCard } from '@/lib/og/card.server';
import { dedupeOgRender } from './render.server';
import {
  CANVAS,
  INK,
  MUTED,
  RADIUS,
  SCALE,
  fetchAvatarDataUri,
  loadFonts,
  cardFonts,
  cardText,
  truncate as sharedTruncate,
} from '@/lib/og/shared.server';
import {
  LANDSCAPE,
  MEDIA_RADIUS,
  avatarDisc,
  cardFrame,
  displayTracking,
  fitText,
  frameMetrics,
  meta,
  pane,
  paneBox,
} from '@/lib/og/chrome.server';
import { qrSvgDataUri } from '@/lib/profile/qr';

const truncate = (s: string, n: number) => sharedTruncate(cardText(s), n);

const cache = new Map<
  string,
  {
    png: Buffer;
    ts: number;
  }
>();
const TTL = 10 * 60 * 1000;
const MAX = 60;

// Takumi does not clip, so a column taller than its panel paints straight out of it: the code's plate and the identity
// column are each sized from `paneBox`.
const PANE_PAD = 24 * SCALE;
const AVATAR = 44 * SCALE;
const QR_MODULES_PX = 136 * SCALE;
const QR_CAPTION = 12 * SCALE;
const AVATAR_GAP = 12 * SCALE;
const HANDLE_SIZE = 18 * SCALE;
const HANDLE_GAP = 4 * SCALE;
const BIO_GAP = 12 * SCALE;

export interface ProfileCardData {
  id: string;
  name: string;
  handle: string | null;
  image: string | null;
  bio: string | null;
  /** What the QR encodes — the absolute profile URL. */
  url: string;
}

async function renderProfileCardUncached(data: ProfileCardData): Promise<Buffer> {
  const key = `${data.id}|${data.url}|${data.name}|${data.bio ?? ''}|${data.image ?? ''}`;
  const hit = cache.get(key);
  if (hit && Date.now() - hit.ts < TTL) return hit.png;

  await loadFonts();
  const avatar = await fetchAvatarDataUri(data.image);
  const name = truncate(data.name || data.handle || 'RMH Studios', 28);
  const initial = (name || 'R')[0]?.toUpperCase() ?? 'R';
  const bio = truncate(data.bio || '', 120);

  const frame = frameMetrics(LANDSCAPE.width, LANDSCAPE.height);
  // The code stands where a picture would, on its own plate.
  const { width: textWidth, height: innerH, media } = paneBox(frame, PANE_PAD, frame.height / frame.width);
  // One line of the largest step that still fits; fitText walks down from there.
  const nameSize = fitText(name, {
    width: textWidth,
    height: 58,
    steps: [52, 44, 38, 32],
    lineHeight: 1.1,
  });
  // The bio gets what the avatar, name and handle leave of the column.
  const handleBlock = data.handle ? HANDLE_SIZE * 1.2 + HANDLE_GAP : 0;
  const bioBox = Math.max(0, innerH - AVATAR - AVATAR_GAP - nameSize * 1.1 - handleBlock - BIO_GAP);
  const bioSize = fitText(bio, {
    width: textWidth,
    height: bioBox,
    steps: [28, 24, 21, 18],
    lineHeight: 1.3,
  });

  const element = cardFrame({
    ...LANDSCAPE,
    eyebrow: 'Profile card',
    children: pane({
      pad: PANE_PAD,
      style: { justifyContent: 'center' },
      media: (
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            justifyContent: 'center',
            gap: 10 * SCALE,
            width: media.width,
            height: media.height,
            backgroundColor: CANVAS,
            borderRadius: MEDIA_RADIUS,
          }}
        >
          {/* Handed to Takumi, not the DOM: `alt` is inert here. */}
          <img
            src={qrSvgDataUri(data.url, 4)}
            alt=""
            width={QR_MODULES_PX}
            height={QR_MODULES_PX}
            style={{ borderRadius: RADIUS }}
          />
          {meta('Scan to open', QR_CAPTION)}
        </div>
      ),
      children: (
        <div style={{ display: 'flex', flexDirection: 'column', width: textWidth, maxHeight: innerH }}>
          <div
            style={{
              display: 'flex',
              marginBottom: AVATAR_GAP,
            }}
          >
            {avatarDisc(avatar, initial, AVATAR)}
          </div>
          <span
            style={{
              fontSize: nameSize,
              lineHeight: 1.1,
              fontWeight: 600,
              letterSpacing: displayTracking(nameSize),
              color: INK,
            }}
          >
            {name}
          </span>
          {data.handle ? (
            <span
              style={{
                fontSize: HANDLE_SIZE,
                lineHeight: 1.2,
                color: MUTED,
                marginTop: HANDLE_GAP,
              }}
            >
              @{truncate(data.handle, 30)}
            </span>
          ) : null}
          {bio ? (
            <span
              style={{
                fontSize: bioSize,
                lineHeight: 1.3,
                color: INK,
                fontWeight: 500,
                marginTop: BIO_GAP,
              }}
            >
              {bio}
            </span>
          ) : null}
        </div>
      ),
    }),
    footerLeft: meta(truncate(data.url.replace(/^https?:\/\//, ''), 60)),
  });

  const png = await renderCard(element, {
    ...LANDSCAPE,
    fonts: cardFonts(),
  });

  if (cache.size >= MAX) {
    const oldest = cache.keys().next().value;
    if (oldest !== undefined) cache.delete(oldest);
  }
  cache.set(key, {
    png,
    ts: Date.now(),
  });
  return png;
}

// perf: in-flight dedupe - concurrent requests for one card share a single render.
export function renderProfileCard(data: ProfileCardData): Promise<Buffer> {
  return dedupeOgRender(`${data.id}|${data.url}|${data.name}|${data.bio ?? ''}|${data.image ?? ''}`, () =>
    renderProfileCardUncached(data),
  );
}
