/**
 * The RMH Deadlock link-preview cards: the stack (`/api/og/section/deadlock`), a player
 * (`/api/og/deadlock-player/$accountId`) and a match (`/api/og/deadlock-match/$matchId`).
 *
 * They keep the tracker's own look, as the full-screen apps do on the site (L8; the med and deeplink cards are the
 * precedent): the patina-green night, parchment ink, brass rules, the RMHLOCK wordmark in VALVE Oracle, every figure
 * in VALVE Pulp, a hero's torn-paper collage behind the words and the hero's painted card cut to the
 * game's card frame (`public/sprites/deadlock/frame/`), in brass. Dark only, as the tracker is.
 *
 * What a card says is what its page says, never more: the stack card names the leader the stack page leads with (today
 * first, then the week), from the same impact board; the player card shows the player page's all-time matchmade
 * figures, rank, form and most played hero; the match card shows the scoreboard's two sides. Names, figures and fixed
 * words only, never text from a request: the ids in the URL only choose which record is read.
 *
 * The palette restates `--dl-*` in `features/deadlock/ui/deadlock.css` by hand, because a card does not load CSS custom
 * properties; `lib/og/__tests__/deadlock-card.test.ts` holds them equal.
 */

import React from 'react';
import sharp from 'sharp';
import { renderCard } from '@/lib/og/card.server';
import { lruL1 } from '@/lib/cached.server';
import { orFallback } from '@/lib/errors/settle';
import { dedupeOgRender } from './render.server';
import { deadlockFontFaces, OG_FONT_VALVE_ORACLE, OG_FONT_VALVE_PULP } from './fonts.server';
import { loadOgImage, readImageSource } from './media.server';
import { truncate } from './shared.server';
import { ART_BASE, HERO_ART, RANK_ART_TIERS } from '@features/deadlock/engine/art';
import {
  leadFigure,
  modeImpactBoard,
  MODE_NAMES_EN,
  type ImpactInput,
  type ImpactKey,
} from '@features/deadlock/engine/impact';
import { MATCH_MODE } from '@features/deadlock/engine/stats';
import type {
  MatchBoard,
  PlayerReport,
  StackMemberCard,
  StackOverview,
  Summary,
  WindowKey,
} from '@features/deadlock/engine/types';

export const W = 1200;
export const H = 630;

/** `deadlock.css` `.dl-app`. */
export const DEADLOCK_PALETTE = {
  bg: '#0b100f',
  panel: '#131c19',
  rule: '#2a3732',
  'rule-2': '#3a4a43',
  text: '#ffefd7',
  muted: '#b6ad95',
  brass: '#c6a269',
  'brass-deep': '#92703c',
  gold: '#ffed79',
  ember: '#ff410d',
  win: '#5fe69e',
  souls: '#70f8c1',
  loss: '#ee5945',
  amber: '#d4860b',
  'amber-text': '#fbdca0',
  'sapphire-edge': '#4d75c3',
  sapphire: '#bdcbff',
} as const;
const P = DEADLOCK_PALETTE;

const PAD_X = 64;
const PAD_Y = 48;
const SITE = 'rmhstudios.com/deadlock';

/* -------------------------------------------------------------------------- */
/* Numbers, in English as an unfurl is one image                              */
/* -------------------------------------------------------------------------- */

const en = (n: number, digits = 0) =>
  n.toLocaleString('en-US', { minimumFractionDigits: digits, maximumFractionDigits: digits });
const pct = (ratio: number, digits = 0) =>
  ratio.toLocaleString('en-US', { style: 'percent', minimumFractionDigits: digits, maximumFractionDigits: digits });
const compact = (n: number) => n.toLocaleString('en-US', { notation: 'compact', maximumFractionDigits: 1 });
/** Minutes and seconds, e.g. 31:05. */
export function clock(seconds: number): string {
  return `${Math.floor(seconds / 60)}:${String(Math.round(seconds % 60)).padStart(2, '0')}`;
}

/** The stack page's window minimums (`ui/StackPage.tsx`): one game today, three in a week, five over longer. */
function minGames(win: WindowKey): number {
  return win === 'today' ? 1 : win === 'week' ? 3 : 5;
}

/** A player's strongest impact figure, as the stack page words it (`useImpactFigure`). */
export function impactFigure(key: ImpactKey | null, s: ImpactInput): { value: string; unit: string } {
  switch (key) {
    case 'avgAssists':
      return { value: en(s.avgAssists, 1), unit: 'assists a game' };
    case 'avgDeaths':
      return { value: en(s.avgDeaths, 1), unit: 'deaths a game, the stack’s fewest' };
    case 'soulsPerMin':
      return { value: en(s.soulsPerMin), unit: 'souls a minute' };
    case 'damagePerMin':
      return { value: en(s.damagePerMin), unit: 'hero damage a minute' };
    case 'healingPerMin':
      return { value: en(s.healingPerMin), unit: 'healing a minute' };
    case 'objDamagePerMin':
      return { value: en(s.objDamagePerMin), unit: 'objective damage a minute' };
    case 'winRate':
      return { value: pct(s.winRate), unit: 'of their games won' };
    default:
      return { value: en(s.avgKills, 1), unit: 'kills a game' };
  }
}

function modeLabel(mode: number): string {
  switch (mode) {
    case MATCH_MODE.ranked:
      return 'Ranked';
    case MATCH_MODE.unranked:
      return 'Unranked';
    case MATCH_MODE.privateLobby:
      return 'Private lobby';
    case MATCH_MODE.coopBot:
      return 'Bots';
    case MATCH_MODE.placement:
      return 'Placement';
    case MATCH_MODE.heroLabs:
      return 'Hero Labs';
    default:
      return 'Other';
  }
}

/** The rank tiers as `assets.server.ts` falls back to them; the card does not wait on the upstream for a name. */
const RANK_NAMES = [
  'Obscurus',
  'Initiate',
  'Seeker',
  'Acolyte',
  'Sentinel',
  'Mystic',
  'Ritualist',
  'Emissary',
  'Oracle',
  'Phantom',
  'Ascendant',
  'Eternus',
];

export function rankLabel(badge: number): string | null {
  if (!badge) return null;
  const name = RANK_NAMES[Math.floor(badge / 10)];
  if (!name) return null;
  const sub = badge % 10;
  return sub ? `${name} ${sub}` : name;
}

function rankArt(badge: number): string | null {
  if (!badge) return null;
  const tier = Math.floor(badge / 10);
  if (!RANK_ART_TIERS.includes(tier)) return null;
  return `${ART_BASE}/ranks/${tier}-${tier === 0 ? 0 : badge % 10}.webp`;
}

/** The repo's file slug for a hero, or null for a hero newer than the committed art. */
function heroSlug(heroId: number | null | undefined): string | null {
  return heroId ? (HERO_ART[heroId]?.[1] ?? null) : null;
}

function heroLabel(heroId: number): string {
  return HERO_ART[heroId]?.[0] ?? `Hero ${heroId}`;
}

/* -------------------------------------------------------------------------- */
/* Pictures                                                                   */
/* -------------------------------------------------------------------------- */

/**
 * Composited art, in-process (`lruL1`): a Buffer-backed data URI per hero and size, made once from committed files
 * and never stale. A few dozen heroes, so it stays small.
 */
const artCache = lruL1('og:deadlock-art', { maxEntries: 120, maxBytes: 16 * 1024 * 1024 });
const ART_KEEP_MS = 6 * 60 * 60 * 1000;

async function memoArt(key: string, make: () => Promise<string | null>): Promise<string | null> {
  const hit = artCache.get<string>(key);
  if (hit) return hit;
  // A missing or unreadable file draws the card without that picture; anything unexpected is reported once.
  const made = await orFallback(make, null, { source: 'og:deadlock-art' });
  if (made) artCache.set(key, made, ART_KEEP_MS, made.length);
  return made;
}

/**
 * The hero's collage on the night ground, 1200x630, as a JPEG data URI. The collage is open on its left, as the game
 * draws it, so the words sit on the open side; the card darkens it further with a gradient over the picture.
 */
function collageDataUri(slug: string | null): Promise<string | null> {
  if (!slug) return Promise.resolve(null);
  return memoArt(`bg:${slug}`, async () => {
    const bytes = await readImageSource(`${ART_BASE}/heroes/${slug}-bg.webp`);
    if (!bytes) return null;
    const jpg = await sharp(bytes)
      .resize({ width: W, height: H, fit: 'cover', position: 'right top' })
      .flatten({ background: P.bg })
      .jpeg({ quality: 82 })
      .toBuffer();
    return `data:image/jpeg;base64,${jpg.toString('base64')}`;
  });
}

/** The card frame's proportions (`frame/card-backer.webp`, 130x210). */
export const FRAME_RATIO = 210 / 130;

/**
 * The hero's painted card in the game's card frame, as the tracker's `.dl-portrait` draws it: the card covers the
 * frame from the top, a little left of centre, is cut to the backer's notched shape, and the frame's border is laid
 * over it in brass. A PNG data URI `width` wide.
 */
function portraitDataUri(slug: string | null, width: number): Promise<string | null> {
  if (!slug) return Promise.resolve(null);
  const height = Math.round(width * FRAME_RATIO);
  return memoArt(`card:${slug}:${width}`, async () => {
    const [card, backer, border] = await Promise.all([
      readImageSource(`${ART_BASE}/heroes/${slug}-card.webp`),
      readImageSource(`${ART_BASE}/frame/card-backer.webp`),
      readImageSource(`${ART_BASE}/frame/card-border.webp`),
    ]);
    if (!card || !backer || !border) return null;
    const meta = await sharp(card).metadata();
    const scaledW = Math.round(((meta.width ?? 210) * height) / (meta.height ?? 285));
    const cardLayer =
      scaledW >= width
        ? await sharp(card)
            .resize({ height })
            .extract({ left: Math.round((scaledW - width) * 0.4), top: 0, width, height })
            .png()
            .toBuffer()
        : await sharp(card).resize({ width, height, fit: 'cover', position: 'top' }).png().toBuffer();
    const mask = await sharp(backer).resize({ width, height, fit: 'fill' }).png().toBuffer();
    const brassBorder = await sharp({ create: { width, height, channels: 4, background: P.brass } })
      .composite([
        { input: await sharp(border).resize({ width, height, fit: 'fill' }).png().toBuffer(), blend: 'dest-in' },
      ])
      .png()
      .toBuffer();
    const png = await sharp({ create: { width, height, channels: 4, background: P['rule-2'] } })
      .composite([
        { input: cardLayer, left: 0, top: 0 },
        { input: mask, blend: 'dest-in' },
        { input: brassBorder, left: 0, top: 0 },
      ])
      .png()
      .toBuffer();
    return `data:image/png;base64,${png.toString('base64')}`;
  });
}

async function iconDataUri(slug: string | null, px: number): Promise<string | null> {
  if (!slug) return null;
  const image = await loadOgImage(`${ART_BASE}/heroes/${slug}-icon.webp`, { width: px, height: px, alpha: true });
  return image?.src ?? null;
}

async function badgeImage(badge: number): Promise<{ src: string; width: number; height: number } | null> {
  const src = rankArt(badge);
  if (!src) return null;
  return loadOgImage(src, { width: 84, height: 68, fit: 'contain', alpha: true });
}

/* -------------------------------------------------------------------------- */
/* Parts                                                                      */
/* -------------------------------------------------------------------------- */

/** The night ground, the collage on the right, and a veil that keeps the words' side dark. */
function frame(collage: string | null, children: React.ReactNode[]): React.ReactElement {
  return (
    <div
      style={{
        display: 'flex',
        position: 'relative',
        width: W,
        height: H,
        backgroundColor: P.bg,
        color: P.text,
        fontFamily: OG_FONT_VALVE_PULP,
      }}
    >
      {collage ? (
        <img alt="" src={collage} width={W} height={H} style={{ position: 'absolute', left: 0, top: 0 }} />
      ) : null}
      <div
        style={{
          display: 'flex',
          position: 'absolute',
          left: 0,
          top: 0,
          width: W,
          height: H,
          backgroundImage: `linear-gradient(90deg, ${P.bg} 0%, ${P.bg} 34%, rgba(11,16,15,0.82) 56%, rgba(11,16,15,0.35) 100%)`,
        }}
      />
      <div
        style={{
          display: 'flex',
          position: 'absolute',
          left: 0,
          top: 0,
          width: W,
          height: H,
          backgroundImage: 'linear-gradient(180deg, rgba(11,16,15,0) 55%, rgba(11,16,15,0.85) 100%)',
        }}
      />
      {/* The brass rule the tracker's header sits on, and its ember stroke. */}
      <div
        style={{ display: 'flex', position: 'absolute', left: 0, top: 0, width: W, height: 6, background: P.brass }}
      />
      <div
        style={{
          display: 'flex',
          position: 'absolute',
          left: PAD_X,
          top: 0,
          width: 96,
          height: 6,
          background: P.ember,
        }}
      />
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          position: 'relative',
          width: W,
          height: H,
          padding: `${PAD_Y}px ${PAD_X}px ${PAD_Y - 6}px`,
        }}
      >
        {children}
      </div>
    </div>
  );
}

/** The wordmark as the tracker's header prints it, the page's kicker after it, and the address on the right. */
function topBar(kicker: string): React.ReactElement {
  return (
    <div key="top" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 22 }}>
        <div
          style={{
            display: 'flex',
            fontFamily: OG_FONT_VALVE_ORACLE,
            fontWeight: 800,
            fontSize: 36,
            letterSpacing: 5,
            color: P.brass,
          }}
        >
          RMHLOCK
        </div>
        <div style={{ display: 'flex', width: 2, height: 30, background: P['brass-deep'] }} />
        <div style={{ display: 'flex', fontSize: 28, fontWeight: 800, letterSpacing: 3, color: P.ember }}>
          {kicker.toUpperCase()}
        </div>
      </div>
      <div style={{ display: 'flex', fontSize: 28, fontWeight: 500, color: P.muted }}>{SITE}</div>
    </div>
  );
}

export interface Figure {
  value: string;
  label: string;
  tone?: 'gold' | 'souls' | 'win' | 'loss';
}

const TONE: Record<NonNullable<Figure['tone']>, string> = { gold: P.gold, souls: P.souls, win: P.win, loss: P.loss };

/** A row of figures, each over a brass rule, as the tracker's tally prints them. */
function tally(list: Figure[]): React.ReactElement {
  return (
    <div key="tally" style={{ display: 'flex', gap: 40 }}>
      {list.map((f) => (
        <div
          key={f.label}
          style={{
            display: 'flex',
            flexDirection: 'column',
            borderTop: `2px solid ${P['brass-deep']}`,
            paddingTop: 10,
          }}
        >
          <div
            style={{
              display: 'flex',
              fontSize: 76,
              fontWeight: 800,
              lineHeight: 1,
              color: f.tone ? TONE[f.tone] : P.text,
            }}
          >
            {f.value}
          </div>
          <div
            style={{ display: 'flex', marginTop: 6, fontSize: 26, fontWeight: 500, letterSpacing: 1, color: P.muted }}
          >
            {f.label}
          </div>
        </div>
      ))}
    </div>
  );
}

/** The last games as W and L tiles: the letter says it, the colour only repeats it. */
function formRow(form: readonly boolean[]): React.ReactElement {
  return (
    <div key="form" style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
      <div style={{ display: 'flex', marginRight: 10, fontSize: 26, fontWeight: 500, color: P.muted }}>Last games</div>
      {form.map((won, i) => (
        <div
          key={i}
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            width: 36,
            height: 40,
            fontSize: 26,
            fontWeight: 800,
            color: won ? P.win : P.loss,
            border: `2px solid ${won ? 'rgba(95,230,158,0.55)' : 'rgba(238,89,69,0.55)'}`,
            background: won ? 'rgba(95,230,158,0.10)' : 'rgba(238,89,69,0.08)',
          }}
        >
          {won ? 'W' : 'L'}
        </div>
      ))}
    </div>
  );
}

/** The hero's framed card, with its name under it. */
function portrait(src: string | null, width: number, caption: string | null): React.ReactElement | null {
  if (!src) return null;
  return (
    <div key="portrait" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0 }}>
      <img alt="" src={src} width={width} height={Math.round(width * FRAME_RATIO)} />
      {caption ? (
        <div
          style={{ display: 'flex', marginTop: 12, fontSize: 28, fontWeight: 800, letterSpacing: 2, color: P.brass }}
        >
          {caption.toUpperCase()}
        </div>
      ) : null}
    </div>
  );
}

const spacer = (key: string) => <div key={key} style={{ display: 'flex', flex: 1 }} />;

/** Title sizes by length: one line where it fits, two at most. */
function titleSize(s: string, room: number): number {
  const per = room / Math.max(1, s.length);
  return Math.max(64, Math.min(112, Math.floor(per * 2.1)));
}

/* -------------------------------------------------------------------------- */
/* Rendering                                                                  */
/* -------------------------------------------------------------------------- */

/**
 * Rendered PNGs, in-process (`lruL1`): a PNG is a Buffer (no Redis round trip for it), and each key holds everything
 * its card draws, so an entry is never stale, only old.
 */
const pngCache = lruL1('og:deadlock-card', { maxEntries: 120, maxBytes: 24 * 1024 * 1024 });
const PNG_KEEP_MS = 15 * 60 * 1000;

async function renderPng(key: string, build: () => Promise<React.ReactElement>): Promise<Buffer> {
  const hit = pngCache.get<Buffer>(key);
  if (hit) return hit;
  return dedupeOgRender(`deadlock:${key}`, async () => {
    const png = await renderCard(await build(), { width: W, height: H, fonts: deadlockFontFaces() });
    pngCache.set(key, png, PNG_KEEP_MS, png.byteLength);
    return png;
  });
}

/* ---- the stack card -------------------------------------------------------- */

export interface StackCardFallback {
  title: string;
  subtitle: string;
}

/** The collage behind the stack card before anyone has played: Infernus, the first hero in the game's list. */
const DEFAULT_BACKDROP = 1;

/** What the stack card draws, as data. Exported for tests. */
export function stackCardModel(o: StackOverview, fallback: StackCardFallback) {
  const pick = (win: WindowKey) => {
    const board = modeImpactBoard<StackMemberCard>(o.members, (m) => m.impact[win], o.impactWeights, minGames(win));
    return board[0] ? { win, board, top: board[0] } : null;
  };
  const lead = pick('today') ?? pick('week');
  if (!lead) {
    const all = o.totals.all;
    // No leader this week: the collage of the most active member's hero, drawn without a portrait or a name.
    const busiest = [...o.members].sort((a, b) => b.windows.all.matches - a.windows.all.matches)[0];
    return {
      backdropId: busiest?.topHeroes[0]?.heroId ?? DEFAULT_BACKDROP,
      title: fallback.title,
      line: fallback.subtitle,
      figures:
        all.matches > 0
          ? [
              { value: pct(all.winRate, 1), label: 'Win rate, all time', tone: 'gold' as const },
              { value: en(all.kda, 2), label: 'KDA' },
              { value: en(all.matches), label: 'Games' },
            ]
          : [],
      heroId: null as number | null,
      caption: null as string | null,
    };
  }
  const { win, board, top } = lead;
  const member = top.item;
  const s = o.totals[win];
  const lf = leadFigure(top, member.impact[win]);
  const base = lf.input ? impactFigure(lf.key, lf.input) : impactFigure(null, member.windows[win]);
  const fig = lf.mode ? { ...base, unit: `${base.unit} in ${MODE_NAMES_EN[lf.mode]}` } : base;
  const name = member.identity.name;
  const title =
    win === 'today'
      ? board.length > 1
        ? `${name} led the stack today`
        : `${name} carried the flag alone today`
      : `${name} leads the week`;
  const impact = board.length > 1 ? `, impact ${top.rating}` : '';
  const heroId = member.topHeroes[0]?.heroId ?? null;
  return {
    backdropId: heroId,
    title,
    line: `${fig.value} ${fig.unit}${impact}. The stack is ${en(s.wins)}-${en(s.losses)} ${win === 'today' ? 'today' : 'this week'}.`,
    figures: [
      { value: pct(s.winRate, 1), label: 'Win rate', tone: 'gold' as const },
      { value: en(s.kda, 2), label: 'KDA' },
      { value: en(s.soulsPerMin), label: 'Souls a minute', tone: 'souls' as const },
      { value: en(s.matches), label: 'Games' },
    ],
    heroId,
    caption: heroId ? heroLabel(heroId) : null,
  };
}

export function renderDeadlockStackCard(o: StackOverview, fallback: StackCardFallback): Promise<Buffer> {
  const m = stackCardModel(o, fallback);
  const key = [
    'stack',
    m.title,
    m.line,
    ...m.figures.map((f) => `${f.label}=${f.value}`),
    m.heroId ?? '-',
    m.backdropId ?? '-',
  ].join('|');
  return renderPng(key, async () => {
    const [collage, card] = await Promise.all([
      collageDataUri(heroSlug(m.backdropId)),
      portraitDataUri(heroSlug(m.heroId), 220),
    ]);
    const room = card ? 760 : 1060;
    const words = (
      <div key="words" style={{ display: 'flex', flexDirection: 'column', flex: 1, minWidth: 0 }}>
        <div
          style={{
            display: 'block',
            fontSize: titleSize(m.title, room),
            fontWeight: 800,
            lineHeight: 0.98,
            lineClamp: 2,
            overflow: 'hidden',
          }}
        >
          {m.title}
        </div>
        <div
          style={{
            display: 'flex',
            marginTop: 18,
            fontSize: 32,
            fontWeight: 500,
            lineHeight: 1.2,
            color: P.muted,
            maxWidth: room,
          }}
        >
          {truncate(m.line, 110)}
        </div>
      </div>
    );
    return frame(collage, [
      topBar('The RMH Stack'),
      spacer('s1'),
      <div key="main" style={{ display: 'flex', alignItems: 'flex-end', gap: 48 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minWidth: 0, gap: 34 }}>
          {[words, ...(m.figures.length ? [tally(m.figures)] : [])]}
        </div>
        {portrait(card, 220, m.caption)}
      </div>,
      spacer('s2'),
    ]);
  });
}

/** Any other page of the tracker (heroes, items, builds, patches): its own title and line over the stack's collage. */
export function renderDeadlockPageCard({ title, subtitle }: StackCardFallback): Promise<Buffer> {
  return renderPng(`page|${title}|${subtitle}`, async () => {
    const room = 1060;
    return frame(await collageDataUri(heroSlug(DEFAULT_BACKDROP)), [
      topBar('The RMH Stack'),
      spacer('s1'),
      <div
        key="title"
        style={{
          display: 'block',
          fontSize: titleSize(title, room),
          fontWeight: 800,
          lineHeight: 0.98,
          lineClamp: 2,
          overflow: 'hidden',
        }}
      >
        {title}
      </div>,
      <div
        key="line"
        style={{
          display: 'flex',
          marginTop: 18,
          fontSize: 32,
          fontWeight: 500,
          lineHeight: 1.2,
          color: P.muted,
          maxWidth: room,
        }}
      >
        {subtitle}
      </div>,
      spacer('s2'),
    ]);
  });
}

/* ---- the player card ------------------------------------------------------- */

/** What the player card draws, as data. Exported for tests. */
export function playerCardModel(r: PlayerReport) {
  const s = r.windows.all;
  const top = r.heroes[0] ?? null;
  return {
    kicker: r.identity.isStack ? 'RMH Stack' : 'Player record',
    name: r.identity.name,
    rank: rankLabel(r.identity.rankBadge),
    badge: r.identity.rankBadge,
    figures:
      s.matches > 0
        ? [
            { value: pct(s.winRate, 1), label: 'Win rate', tone: 'gold' as const },
            { value: en(s.kda, 2), label: 'KDA' },
            { value: en(s.soulsPerMin), label: 'Souls a minute', tone: 'souls' as const },
            { value: en(s.matches), label: 'Games' },
          ]
        : [],
    empty: s.matches === 0,
    form: r.form.slice(0, 10),
    heroId: top?.heroId ?? null,
    heroLine: top ? `Most played: ${heroLabel(top.heroId)}, ${en(top.matches)} games, ${pct(top.winRate)} won` : null,
  };
}

export function renderDeadlockPlayerCard(r: PlayerReport): Promise<Buffer> {
  const m = playerCardModel(r);
  const key = [
    'player',
    r.identity.accountId,
    m.kicker,
    m.name,
    m.badge,
    ...m.figures.map((f) => `${f.label}=${f.value}`),
    m.form.map((w) => (w ? 'W' : 'L')).join(''),
    m.heroId ?? '-',
    m.heroLine ?? '',
  ].join('|');
  return renderPng(key, async () => {
    const slug = heroSlug(m.heroId);
    const [collage, card, badge] = await Promise.all([
      collageDataUri(slug),
      portraitDataUri(slug, 220),
      badgeImage(m.badge),
    ]);
    const room = card ? 760 : 1060;
    const nameSize = m.name.length <= 12 ? 120 : m.name.length <= 18 ? 100 : 84;
    const rankRow = m.rank ? (
      <div key="rank" style={{ display: 'flex', alignItems: 'center', gap: 14, marginTop: 8 }}>
        {badge ? <img alt="" src={badge.src} width={badge.width} height={badge.height} /> : null}
        <div style={{ display: 'flex', fontSize: 38, fontWeight: 800, color: P.brass }}>{m.rank}</div>
      </div>
    ) : null;
    const left = [
      <div
        key="name"
        style={{
          display: 'block',
          fontSize: nameSize,
          fontWeight: 800,
          lineHeight: 1,
          lineClamp: 1,
          overflow: 'hidden',
          maxWidth: room,
        }}
      >
        {m.name}
      </div>,
      ...(rankRow ? [rankRow] : []),
      <div key="gap" style={{ display: 'flex', height: 30 }} />,
      m.empty ? (
        <div key="empty" style={{ display: 'flex', fontSize: 34, fontWeight: 500, color: P.muted }}>
          No matchmade games on record yet.
        </div>
      ) : (
        tally(m.figures)
      ),
      ...(m.form.length ? [<div key="gap2" style={{ display: 'flex', height: 26 }} />, formRow(m.form)] : []),
    ];
    return frame(collage, [
      topBar(m.kicker),
      spacer('s1'),
      <div key="main" style={{ display: 'flex', alignItems: 'flex-end', gap: 48 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minWidth: 0 }}>{left}</div>
        {portrait(card, 220, m.heroId ? heroLabel(m.heroId) : null)}
      </div>,
      spacer('s2'),
      <div key="foot" style={{ display: 'flex', fontSize: 26, fontWeight: 500, color: P.muted }}>
        {m.heroLine ? `${m.heroLine}. Matchmade games, all time.` : 'Matchmade games, all time.'}
      </div>,
    ]);
  });
}

/* ---- the match card -------------------------------------------------------- */

const TEAM = [
  { name: 'The Hidden King', ink: P['amber-text'], edge: P.amber },
  { name: 'The Archmother', ink: P.sapphire, edge: P['sapphire-edge'] },
] as const;

/** What the match card draws, as data. Exported for tests. */
export function matchCardModel(b: MatchBoard) {
  const stack = b.players.filter((p) => p.isStack);
  const stackWon = stack.length > 0 && stack.every((p) => p.team === b.winningTeam);
  const stackLost = stack.length > 0 && stack.every((p) => p.team !== b.winningTeam);
  const teams = [0, 1].map((team) => {
    const players = b.players.filter((p) => p.team === team).sort((x, y) => y.netWorth - x.netWorth);
    return {
      team,
      name: TEAM[team]!.name,
      won: team === b.winningTeam,
      kills: players.reduce((n, p) => n + p.kills, 0),
      souls: players.reduce((n, p) => n + p.netWorth, 0),
      players: players.slice(0, 6).map((p) => ({
        heroId: p.heroId,
        name: truncate(p.name ?? `Account ${p.accountId}`, 18),
        isStack: p.isStack,
        mvp: p.mvpRank === 1,
        kda: `${p.kills} / ${p.deaths} / ${p.assists}`,
        souls: compact(p.netWorth),
      })),
    };
  });
  const mvp = b.players.find((p) => p.mvpRank === 1) ?? [...b.players].sort((x, y) => y.netWorth - x.netWorth)[0];
  return {
    title: `${TEAM[b.winningTeam]?.name ?? 'A side'} took it`,
    line: `Match ${b.matchId}. ${modeLabel(b.matchMode)}, ${clock(b.durationS)} long.`,
    stackResult: stackWon ? ('won' as const) : stackLost ? ('lost' as const) : null,
    stackLine: stackWon ? 'The stack took this one.' : stackLost ? 'The stack fell in this one.' : null,
    teams,
    heroId: mvp?.heroId ?? null,
  };
}

export function renderDeadlockMatchCard(b: MatchBoard): Promise<Buffer> {
  const m = matchCardModel(b);
  const key = [
    'match',
    b.matchId,
    m.title,
    m.line,
    m.stackLine ?? '',
    ...m.teams.flatMap((t) => [
      t.kills,
      t.souls,
      ...t.players.map((p) => `${p.heroId}:${p.name}:${p.kda}:${p.souls}:${p.isStack}:${p.mvp}`),
    ]),
    m.heroId ?? '-',
  ].join('|');
  return renderPng(key, async () => {
    const [collage, icons] = await Promise.all([
      collageDataUri(heroSlug(m.heroId)),
      Promise.all(m.teams.map((t) => Promise.all(t.players.map((p) => iconDataUri(heroSlug(p.heroId), 38))))),
    ]);
    const column = (t: (typeof m.teams)[number], i: number) => (
      <div
        key={`team-${t.team}`}
        style={{
          display: 'flex',
          flexDirection: 'column',
          flex: 1,
          padding: '14px 20px 10px',
          background: 'rgba(19,28,25,0.88)',
          borderTop: `4px solid ${TEAM[t.team]!.edge}`,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between', marginBottom: 6 }}>
          <div style={{ display: 'flex', alignItems: 'baseline', gap: 14 }}>
            <div style={{ display: 'flex', fontSize: 34, fontWeight: 800, color: TEAM[t.team]!.ink }}>{t.name}</div>
            <div
              style={{
                display: 'flex',
                fontSize: 24,
                fontWeight: 800,
                letterSpacing: 2,
                color: t.won ? P.win : P.loss,
              }}
            >
              {t.won ? 'VICTORY' : 'DEFEAT'}
            </div>
          </div>
          <div style={{ display: 'flex', fontSize: 24, fontWeight: 500, color: P.muted }}>
            {`${en(t.kills)} kills, ${compact(t.souls)} souls`}
          </div>
        </div>
        {t.players.map((p, j) => (
          <div
            key={j}
            style={{
              display: 'flex',
              alignItems: 'center',
              height: 44,
              gap: 12,
              borderTop: j ? `1px solid ${P.rule}` : 'none',
            }}
          >
            {icons[i]![j] ? (
              <img alt="" src={icons[i]![j]!} width={38} height={38} />
            ) : (
              <div style={{ display: 'flex', width: 38, height: 38, background: P.rule }} />
            )}
            <div style={{ display: 'flex', flex: 1, minWidth: 0, alignItems: 'center', gap: 10 }}>
              <div
                style={{
                  display: 'flex',
                  fontSize: 28,
                  fontWeight: p.isStack ? 800 : 500,
                  color: p.isStack ? P.text : P.muted,
                }}
              >
                {p.name}
              </div>
              {p.isStack ? (
                <div
                  style={{
                    display: 'flex',
                    fontSize: 18,
                    fontWeight: 800,
                    letterSpacing: 1,
                    padding: '1px 6px',
                    color: P.bg,
                    background: P.brass,
                  }}
                >
                  STACK
                </div>
              ) : null}
              {p.mvp ? (
                <div
                  style={{
                    display: 'flex',
                    fontSize: 18,
                    fontWeight: 800,
                    letterSpacing: 1,
                    padding: '0 5px',
                    color: P.gold,
                    border: `2px solid ${P.gold}`,
                  }}
                >
                  MVP
                </div>
              ) : null}
            </div>
            <div style={{ display: 'flex', width: 130, justifyContent: 'flex-end', fontSize: 28, fontWeight: 800 }}>
              {p.kda}
            </div>
            <div
              style={{
                display: 'flex',
                width: 66,
                justifyContent: 'flex-end',
                fontSize: 28,
                fontWeight: 800,
                color: P.souls,
              }}
            >
              {p.souls}
            </div>
          </div>
        ))}
      </div>
    );
    return frame(collage, [
      topBar('After-action report'),
      <div key="head" style={{ display: 'flex', flexDirection: 'column', marginTop: 20 }}>
        <div style={{ display: 'flex', fontSize: 76, fontWeight: 800, lineHeight: 1 }}>{m.title}</div>
        <div style={{ display: 'flex', gap: 10, marginTop: 8, fontSize: 30, fontWeight: 500, color: P.muted }}>
          <span style={{ display: 'flex' }}>{m.line}</span>
          {m.stackLine ? (
            <span style={{ display: 'flex', fontWeight: 800, color: m.stackResult === 'won' ? P.win : P.loss }}>
              {m.stackLine}
            </span>
          ) : null}
        </div>
      </div>,
      spacer('s1'),
      <div key="teams" style={{ display: 'flex', gap: 20 }}>
        {m.teams.map(column)}
      </div>,
    ]);
  });
}
