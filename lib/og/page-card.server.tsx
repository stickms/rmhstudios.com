/**
 * The generic page card — one renderer for every page whose preview is
 * "what is this, what does it say, and what are its numbers".
 *
 * Game hubs, devlog posts, Ladder jobs, replays, shared moments, builds and the
 * static section cards all reduce to the same four things: a kicker naming the
 * kind of page, a title, a supporting line, and a row of figures pulled off the
 * page itself. Before this, each of those was either a bespoke renderer or —
 * more often — no card at all, so the link unfurled as the site's one generic
 * image and told you nothing about where it went.
 *
 * The chrome comes from `chrome.server`; this file is layout and text fitting.
 * Two variants, matching the existing landscape/story split:
 *   - `landscape` → 1200×630 (the OG unfurl)
 *   - `story`     → 1080×1920 (share-to-stories / download)
 *
 * ## `art`
 *
 * A card may carry the page's own picture beside its text — a game's key art,
 * an app's screenshot. That is not decoration for these two: the catalog cards,
 * the arcade and the home page all identify a game by its art before its name,
 * and a hub that unfurled as a title and a rating was the one surface where it
 * didn't. It is landscape-only. The story variant stacks pane → chips → globe
 * down a 9:16 column with no room for a second block, and a hero band there
 * would push the mark off the bottom.
 */

import React from 'react';
import { renderCard } from '@/lib/og/card.server';
import { dedupeOgRender } from './render.server';
import {
  INK,
  MUTED,
  SCALE,
  fetchAvatarDataUri,
  loadFonts,
  cardFonts,
  cardText,
  truncate,
} from '@/lib/og/shared.server';
import {
  LANDSCAPE,
  STORY,
  avatarDisc,
  cardFrame,
  displayTracking,
  fitText,
  linesOf,
  frameMetrics,
  framedImage,
  brandMark,
  kicker,
  meta,
  pane,
  paneBox,
  statChips,
  type Stat,
} from '@/lib/og/chrome.server';
import { encodeOgImage, loadOgImage, readImageSources } from '@/lib/og/media.server';
import { MAX_COLLAGE_TILES } from '@/lib/og/collage';
import { collage, encodeTiles } from '@/lib/og/collage-render.server';

const pngCache = new Map<
  string,
  {
    png: Buffer;
    ts: number;
  }
>();
const PNG_MAX = 160;

const PANE_PAD = 28 * SCALE;
const PANE_PAD_STORY = 44 * SCALE;
/** Share of the panel the page's own picture takes, when it has one. */
const ART_SHARE = 0.46;
const TITLE_LINE = 1.06;
const SUBTITLE_LINE = 1.4;
const SUBTITLE_GAP = 12 * SCALE;
const BYLINE_AVATAR = 20 * SCALE;
const BYLINE_GAP = 16 * SCALE;
/** The footer's chips, at the size the post card draws them. */
const FOOTER_CHIP_SCALE = 0.86;

export type PageCardVariant = 'landscape' | 'story';

export interface PageCardByline {
  name: string;
  handle?: string | null;
  image?: string | null;
}

export interface PageCardData {
  /**
   * Identity of this card's *content*. Two calls with the same key return the
   * same bytes, so include every field that is drawn — the callers that read
   * from the database usually build it from an id plus an `updatedAt`.
   */
  cacheKey: string;
  /** What kind of page this is: "Game", "Devlog", "Job", "Replay", … */
  eyebrow: string;
  /** The hero line. Sized to fit; long titles step down rather than overflow. */
  title: string;
  /** The supporting line under the title. */
  subtitle?: string | null;
  /** A short label above the title — the company, the game, the series. */
  lead?: string | null;
  /** Figures off the page. The first `lead` chip is the one that survives being shrunk. */
  stats?: Stat[];
  /** Whose page this is, when that's part of the answer. */
  byline?: PageCardByline | null;
  /**
   * The page's own picture, beside the text. A `public/`-relative path, a
   * stored-object URL or a remote one — `lib/og/media.server` resolves all
   * three. Ignored on the story variant, and silently dropped when it can't be
   * read: a card without the art is the same card, a card with a hole is not.
   */
  art?: string | null;
  /**
   * A picture the caller drew itself (a trade card's chart, as SVG), handed over as bytes so it never goes through
   * the source resolver. Takes the place of `art`; landscape only. It is not in the render key: the caller's
   * `cacheKey` must name it.
   */
  artBytes?: Buffer;
  /**
   * Several pictures beside the text instead of one: up to four, laid out as the post card lays out a post's photos
   * (`lib/og/collage`). Takes the place of `art` when both are given; same sources, same rules (landscape only,
   * unreadable ones dropped).
   */
  gallery?: readonly string[];
  /** Footer path, without the origin. Defaults to no path. */
  path?: string | null;
  /**
   * The footer's host, for a card about a page on a sibling site (the wiki:
   * `wiki.rmhstudios.com`). Defaults to `rmhstudios.com`.
   */
  host?: string;
  variant?: PageCardVariant;
  /** How long a rendered PNG stays cached. Defaults to 30 minutes. */
  ttlMs?: number;
}

function clean(s: string | null | undefined, n: number): string {
  return truncate(cardText(s ?? ''), n);
}

async function renderPageCardUncached(data: PageCardData): Promise<Buffer> {
  const variant: PageCardVariant = data.variant === 'story' ? 'story' : 'landscape';
  const size = variant === 'story' ? STORY : LANDSCAPE;
  const ttl = data.ttlMs ?? 30 * 60 * 1000;

  // The art is part of the key rather than trusted to the caller's: it is drawn,
  // and the rule for this cache is that everything drawn is in the key.
  const gallerySources = (data.gallery ?? []).slice(0, MAX_COLLAGE_TILES);
  const cacheKey = `${variant}:${data.cacheKey}:${data.art ?? ''}:${gallerySources.join('|')}`;
  const cached = pngCache.get(cacheKey);
  if (cached && Date.now() - cached.ts < ttl) return cached.png;

  await loadFonts();

  const centred = variant === 'story';
  const pad = centred ? PANE_PAD_STORY : PANE_PAD;
  const title = clean(data.title, 110) || 'RMH Studios';
  const subtitle = clean(data.subtitle, 200);
  const lead = clean(data.lead, 60);
  const stats = data.stats ?? [];

  const frame = frameMetrics(size.width, size.height, centred);

  // The pictures first: what is left of the panel is what the text gets.
  const beside = paneBox(frame, pad, ART_SHARE);
  const tiles =
    centred || gallerySources.length === 0
      ? []
      : await encodeTiles(await readImageSources(gallerySources), beside.media);
  const artBox = { ...beside.media, fit: 'cover' as const };
  const art =
    centred || tiles.length > 0
      ? null
      : data.artBytes
        ? await encodeOgImage(data.artBytes, artBox)
        : await loadOgImage(data.art, artBox);
  const hasArt = tiles.length > 0 || art !== null;
  const { width: inner, height: paneHeight } = hasArt ? beside : paneBox(frame, pad, 0, !centred);

  // Height the pane's own rows claim before the title gets any: the lead line,
  // the subtitle, and the byline each reserve their band only when present.
  //
  // The lead is measured rather than assumed to be one line, generously (0.6em a character), because a card with art
  // has barely half the width: reserving one band for a lead that wraps to two sizes the title for room it does not
  // have.
  const kickerSize = 11 * SCALE * (centred ? 1.3 : 1);
  const leadLines = lead ? Math.min(2, Math.max(1, Math.ceil((lead.length * kickerSize * 0.6) / inner))) : 0;
  const leadBand = leadLines * 26 * SCALE;
  // The supporting line takes at most a good third of the panel, and ends in an ellipsis past that.
  const subtitleRoom = paneHeight * (centred ? 0.5 : 0.36);
  const bylineBand = data.byline ? BYLINE_AVATAR + BYLINE_GAP : 0;
  const measured = (subtitleSize: number) => {
    const subtitleLines = Math.max(1, Math.floor(subtitleRoom / (subtitleSize * SUBTITLE_LINE)));
    const taken = Math.min(subtitleLines, linesOf(subtitle, inner, subtitleSize));
    const band = subtitle ? subtitleSize * SUBTITLE_LINE * taken + SUBTITLE_GAP : 0;
    const titleBox = paneHeight - leadBand - band - bylineBand;
    const titleSize = fitText(title, {
      width: inner,
      height: titleBox,
      steps: centred ? [120, 100, 84, 68, 56, 46] : [104, 92, 80, 70, 60, 52, 45, 39, 34],
      lineHeight: TITLE_LINE,
    });
    return {
      subtitleSize,
      subtitleLines,
      titleSize,
      titleLines: Math.max(1, Math.floor(titleBox / (titleSize * TITLE_LINE))),
    };
  };
  // The largest supporting line that fits and still leaves the title clearly the larger of the two.
  const subtitleSteps = centred ? [64, 56, 48] : [38, 34, 30, 27, 24];
  const fitting = subtitleSteps.filter((s) => linesOf(subtitle, inner, s) * s * SUBTITLE_LINE <= subtitleRoom);
  const { subtitleSize, subtitleLines, titleSize, titleLines } =
    fitting.map(measured).find((m) => m.titleSize >= m.subtitleSize * 1.6) ?? measured(subtitleSteps.at(-1)!);

  const avatar = data.byline ? await fetchAvatarDataUri(data.byline.image) : null;
  const bylineName = data.byline ? clean(data.byline.name, 30) : '';
  const align = centred ? 'center' : 'flex-start';

  const textChildren = [
    lead ? (
      <div
        key="lead"
        style={{
          display: 'flex',
          marginBottom: 10 * SCALE,
          alignSelf: align,
        }}
      >
        {kicker(lead, INK, centred ? 1.3 : 1)}
      </div>
    ) : null,

    <div
      key="title"
      style={{
        display: 'flex',
        justifyContent: centred ? 'center' : 'flex-start',
        textAlign: centred ? 'center' : 'left',
      }}
    >
      <span
        style={{
          // Takumi clamps only a block box. The fitter estimates; this is the hard stop.
          display: 'block',
          lineClamp: titleLines,
          textWrap: 'balance',
          fontSize: titleSize,
          fontWeight: 600,
          lineHeight: TITLE_LINE,
          letterSpacing: displayTracking(titleSize),
          color: INK,
        }}
      >
        {title}
      </span>
    </div>,

    subtitle ? (
      <div
        key="subtitle"
        style={{
          display: 'flex',
          marginTop: SUBTITLE_GAP,
          justifyContent: centred ? 'center' : 'flex-start',
          textAlign: centred ? 'center' : 'left',
        }}
      >
        <span
          style={{
            display: 'block',
            lineClamp: subtitleLines,
            textWrap: 'pretty',
            fontSize: subtitleSize,
            lineHeight: SUBTITLE_LINE,
            color: MUTED,
          }}
        >
          {subtitle}
        </span>
      </div>
    ) : null,

    data.byline ? (
      <div
        key="byline"
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: 10 * SCALE,
          marginTop: BYLINE_GAP,
          alignSelf: align,
        }}
      >
        {avatarDisc(avatar, (bylineName || 'R')[0]?.toUpperCase() ?? 'R', BYLINE_AVATAR)}
        <span
          style={{
            fontSize: 15 * SCALE,
            fontWeight: 600,
            color: INK,
          }}
        >
          {bylineName}
        </span>
        {data.byline.handle ? (
          <span
            style={{
              fontSize: 15 * SCALE,
              color: MUTED,
            }}
          >
            @{data.byline.handle}
          </span>
        ) : null}
      </div>
    ) : null,
  ];

  const body = pane({
    pad,
    hug: centred,
    globe: !centred && !hasArt,
    media: tiles.length > 0 ? collage(tiles, beside.media) : art ? framedImage(art) : undefined,
    style: {
      justifyContent: 'center',
      alignItems: centred ? 'center' : 'stretch',
    },
    children: centred ? (
      textChildren
    ) : (
      <div style={{ display: 'flex', flexDirection: 'column', width: inner }}>{textChildren}</div>
    ),
  });

  // The footer URL shares its row with the chips, and Takumi will happily run it
  // off the edge of the card. Measure the chips first (same rough advance the
  // text fitter uses) and drop the path when the two together won't fit — the
  // origin alone always does.
  //
  // The footer is reference, not content, so it is drawn at the post card's size.
  const chipsWidth = stats.reduce(
    (sum, s) => sum + (22 * SCALE + s.value.length * 17 + s.label.length * 11 + 16 * SCALE) * FOOTER_CHIP_SCALE,
    0,
  );
  const host = data.host ?? 'rmhstudios.com';
  const withPath = `${host}${data.path ?? ''}`;
  const shown = chipsWidth + withPath.length * 13.5 <= frame.width ? withPath : host;
  const url = (
    <div
      style={{
        display: 'flex',
        flexShrink: 0,
      }}
    >
      {meta(centred ? host : shown, (centred ? 18 : 11) * SCALE)}
    </div>
  );

  const element = cardFrame({
    ...size,
    eyebrow: data.eyebrow,
    centred,
    children: centred
      ? // The story card has room for the globe under the pane — the mark at the
        // size the navigator actually reads at.
        [
          React.cloneElement(body, {
            key: 'pane',
          }),
          stats.length ? (
            <div
              key="stats"
              style={{
                display: 'flex',
                justifyContent: 'center',
                marginTop: 40 * SCALE,
              }}
            >
              {statChips(stats, 1.6)}
            </div>
          ) : null,
          <div
            key="mark"
            style={{
              display: 'flex',
              justifyContent: 'center',
              marginTop: 56 * SCALE,
            }}
          >
            {brandMark(110 * SCALE)}
          </div>,
        ]
      : body,
    // On the story card the chips already have their own row under the pane, so
    // the footer is just the URL.
    footerLeft: !centred && stats.length ? statChips(stats, FOOTER_CHIP_SCALE) : url,
    footerRight: !centred && stats.length ? url : null,
  });

  const png = await renderCard(element, {
    ...size,
    fonts: cardFonts(),
  });

  // A gallery is kept like any other card: its caller picks one combination per time bucket (`pickGallery` in
  // og.section.$file), so the key repeats instead of changing on every request.
  if (pngCache.size >= PNG_MAX) {
    const oldest = pngCache.keys().next().value;
    if (oldest !== undefined) pngCache.delete(oldest);
  }
  pngCache.set(cacheKey, {
    png,
    ts: Date.now(),
  });
  return png;
}

// perf: in-flight dedupe - concurrent requests for one card share a single render.
export function renderPageCard(data: PageCardData): Promise<Buffer> {
  return dedupeOgRender(
    `page:${data.variant === 'story' ? 'story' : 'landscape'}:${data.cacheKey}:${data.art ?? ''}:${(data.gallery ?? []).join('|')}`,
    () => renderPageCardUncached(data),
  );
}
