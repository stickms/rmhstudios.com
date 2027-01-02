/**
 * What the bot worker's ticks are given: the notifier, the log, the models, the look and the headlines.
 */
import { botPromptPersona, rollPersona } from '../persona';
import {
  generateBotBio,
  generateBotImageQueries,
  generateBotNameVariant,
  generateBotProfile,
  generateBotStyledName,
  generateDirectMessageOpener,
  generateDirectMessageReply,
  generateImagePrompt,
  generatePost,
  generateReactionPost,
  generateReply,
} from '../generate.server';
import { generatePostImage, isImageGenConfigured } from '../image.server';
import { dbBotQueueRepo, type BotQueueRepo } from '../bot-queue.server';
import { loadBotConfig, type BotConfig } from '../bot-worker-config';
import { type Headline } from '../reaction-model';
import { dbBotRepo, type BotRepo, type DmPayload, type LiveAnnouncement, type ReactionKind } from './repo.server';

// ─── SSE notify bridge ──────────────────────────────────────────────────────

/** Web origin the worker calls for the SSE bridge: INTERNAL_API_URL, else the origin of BETTER_AUTH_URL. */
export function internalApiBase(env: Record<string, string | undefined> = process.env): string {
  if (env.INTERNAL_API_URL) return env.INTERNAL_API_URL.replace(/\/+$/, '');
  if (env.BETTER_AUTH_URL) {
    try {
      const u = new URL(env.BETTER_AUTH_URL);
      if (u.protocol && u.host) return `${u.protocol}//${u.host}`;
    } catch {
      /* fall through to the local default */
    }
  }
  return 'http://127.0.0.1:7005';
}

interface Notifier {
  messageDelivered(userId: string, message: DmPayload): Promise<void>;
  typing(userId: string, typing: { conversationId: string; senderId: string; isTyping: boolean }): Promise<void>;
}

/**
 * Best-effort live push into the web process (`/api/internal/notify-message` and
 * `-typing`). The message is already persisted, so a missing secret or a failed
 * call is logged at most, never an error.
 */
function httpNotifier(log: BotLog, fetchImpl: typeof fetch = fetch): Notifier {
  async function post(path: string, body: object): Promise<void> {
    const secret = process.env.INTERNAL_API_SECRET;
    if (!secret) return; // SSE bridge disabled
    try {
      await fetchImpl(`${internalApiBase()}${path}`, {
        method: 'POST',
        headers: { 'content-type': 'application/json', 'x-internal-secret': secret },
        body: JSON.stringify(body),
        signal: AbortSignal.timeout(5000),
      });
    } catch (e) {
      log.warn('bot_worker.notify_failed', { path, err: (e as Error)?.message });
    }
  }
  return {
    messageDelivered: (userId, message) => post('/api/internal/notify-message', { userId, message }),
    typing: (userId, typing) => post('/api/internal/notify-typing', { userId, typing }),
  };
}

// ─── logging, deps ──────────────────────────────────────────────────────────

export interface BotLog {
  info(event: string, fields?: Record<string, unknown>): void;
  warn(event: string, fields?: Record<string, unknown>): void;
  error(event: string, fields?: Record<string, unknown>): void;
}

export const consoleLog: BotLog = {
  info: (event, fields) =>
    void process.stdout.write(JSON.stringify({ level: 'info', service: 'jobs', event, ...fields }) + '\n'),
  warn: (event, fields) => console.warn(JSON.stringify({ level: 'warn', service: 'jobs', event, ...fields })),
  error: (event, fields) => console.error(JSON.stringify({ level: 'error', service: 'jobs', event, ...fields })),
};

/**
 * The persona text as the AI is handed it: a bot that predates the political or typing axis gets
 * its lean and typing habit from a hash of its id (nothing stored). An empty persona stays empty: callers skip those bots.
 * Every `d.ai.*` call that takes a persona goes through here.
 */
export function aiPersona(botId: string, persona: string): string {
  return botPromptPersona(persona, botId);
}

/** The text generation + image calls, injectable so ticks can run without DeepSeek. */
export interface BotAi {
  profile(spec: ReturnType<typeof rollPersona>): Promise<{ name: string; handle: string; bio: string }>;
  post(persona: string): Promise<string>;
  reply(o: { persona: string; postContent: string; quotedPostContent: string; thread: string[] }): Promise<string>;
  dmReply(persona: string, history: { from: 'them' | 'you'; text: string }[]): Promise<string>;
  dmOpener(persona: string): Promise<string>;
  /** An in-character post reacting to an announcement or a headline (no link: the worker adds it). */
  reactionPost(o: {
    persona: string;
    kind: ReactionKind;
    title: string;
    summary: string;
    source: string;
  }): Promise<string>;
  /**
   * A hosted feed image URL for the post, or null on any failure. `prompt`: a visual prompt
   * written earlier (the off-peak queue), so only the paid image call happens now.
   */
  image(text: string, userId: string, prompt?: string): Promise<string | null>;
  /** The visual prompt for a post's picture, written ahead by the off-peak queue. Absent: no queued pictures. */
  imagePrompt?(text: string): Promise<string>;
  imageConfigured(): boolean;
  /** Stock-photo searches for the bot's avatar and banner; empty lists on failure. */
  imageQueries(persona: string): Promise<{ avatar: string[]; banner: string[] }>;
  /** A rewritten bio in the persona's voice. Throws on failure. */
  bio(persona: string, currentBio: string): Promise<string>;
  /** A small change to the display name. Throws on failure or no change. */
  nameVariant(persona: string, currentName: string): Promise<string>;
  /** A display name in the persona's NAME STYLE (the restyle pass). Throws on failure. */
  styledName(persona: string, currentName: string): Promise<string>;
}

/**
 * Where a bot's pictures come from: public-domain photos found online and
 * stored in our object storage (`./stock-image.server`). Injectable so ticks
 * run without the network; every method returns null rather than throwing.
 */
export interface BotLook {
  avatar(userId: string, query: string): Promise<string | null>;
  banner(userId: string, query: string): Promise<{ url: string; sizeBytes: number } | null>;
  /** Delete a replaced picture the bot owned (best effort). */
  removeAvatar(url: string | null): Promise<void>;
  removeBanner(url: string | null): Promise<void>;
}

/** The Openverse-backed `BotLook`. Loaded lazily so the worker's import graph stays light. */
function stockLook(random: () => number): BotLook {
  const mod = () => import('../stock-image.server');
  return {
    avatar: async (userId, query) => (await mod()).storeBotAvatar(userId, query, random),
    banner: async (userId, query) => (await mod()).storeBotBanner(userId, query, random),
    removeAvatar: async (url) => (await mod()).removeBotAvatar(url),
    removeBanner: async (url) => (await mod()).removeBotBanner(url),
  };
}

function deepseekAi(model: string): BotAi {
  return {
    profile: (spec) => generateBotProfile(spec, { model, strict: true }),
    post: (persona) => generatePost({ persona, model }),
    reply: (o) =>
      generateReply({
        persona: o.persona,
        postContent: o.postContent,
        quotedPostContent: o.quotedPostContent,
        thread: o.thread,
        model,
      }),
    dmReply: (persona, history) => generateDirectMessageReply({ persona, history, model }),
    dmOpener: (persona) => generateDirectMessageOpener({ persona, model }),
    reactionPost: (o) => generateReactionPost({ ...o, model }),
    image: (text, userId, prompt) => generatePostImage({ text, userId, model, ...(prompt ? { prompt } : {}) }),
    imagePrompt: (text) => generateImagePrompt(text, { model }),
    imageConfigured: isImageGenConfigured,
    imageQueries: (persona) => generateBotImageQueries(persona, { model }),
    bio: (persona, currentBio) => generateBotBio(persona, currentBio, { model }),
    nameVariant: (persona, currentName) => generateBotNameVariant(persona, currentName, { model }),
    styledName: (persona, currentName) => generateBotStyledName(persona, currentName, { model }),
  };
}

export interface BotDeps {
  repo: BotRepo;
  ai: BotAi;
  notify: Notifier;
  cfg: BotConfig;
  log: BotLog;
  now: () => number;
  random: () => number;
  /**
   * Fresh outside headlines ([] when outside news is off). Optional so a test that predates
   * reactions can leave it out: absent means none.
   */
  headlines?: () => Promise<Headline[]>;
  /**
   * Turns a headline's feed link into the article it points at (Google News links are redirects
   * that do not unfurl). Must return the input when it cannot resolve. Absent means no change.
   */
  resolveLink?: (url: string) => Promise<string>;
  /** The live sitewide announcement, or null (also on any error). Absent means none. */
  announcement?: () => Promise<LiveAnnouncement | null>;
  /** Where pictures come from. Absent means bots keep the avatar they were minted with. */
  look?: BotLook;
  /**
   * The off-peak queue of pre-written usual posts (`./bot-queue.server`). Absent means every
   * post is generated live, as before the queue existed.
   */
  queue?: BotQueueRepo;
}

/**
 * Default for `BotDeps.headlines`: `getFreshHeadlines()`, [] on any error; `log` receives feed failures and
 * empty refreshes. Loaded lazily so the worker's import graph stays light.
 */
export async function freshHeadlines(log?: BotLog): Promise<Headline[]> {
  try {
    const { getFreshHeadlines } = await import('../headlines.server');
    return await getFreshHeadlines(Date.now(), log);
  } catch {
    return [];
  }
}

/** Default for `BotDeps.resolveLink`: `resolveArticleUrl()`, the input on any error. */
async function resolveHeadlineLink(url: string): Promise<string> {
  try {
    const { resolveArticleUrl } = await import('../headlines.server');
    return await resolveArticleUrl(url);
  } catch {
    return url;
  }
}

/** Default for `BotDeps.announcement`:`getCurrentAnnouncement()` adapted; null on any error. */
export async function liveAnnouncement(): Promise<LiveAnnouncement | null> {
  try {
    const { getCurrentAnnouncement } = await import('@/lib/sitewide-announcement.server');
    const a = await getCurrentAnnouncement();
    if (!a) return null;
    const announcedAt = Date.parse(a.announcedAt);
    if (!Number.isFinite(announcedAt)) return null;
    return {
      id: a.id,
      title: a.title,
      description: a.description,
      slug: a.slug,
      business: a.business,
      announcedAt,
      content: a.content,
    };
  } catch {
    return null;
  }
}

export function defaultDeps(overrides: Partial<BotDeps> = {}): BotDeps {
  const cfg = overrides.cfg ?? loadBotConfig();
  const log = overrides.log ?? consoleLog;
  const random = overrides.random ?? Math.random;
  return {
    repo: dbBotRepo,
    ai: deepseekAi(cfg.model),
    notify: httpNotifier(log),
    cfg,
    log,
    now: Date.now,
    random,
    headlines: () => freshHeadlines(log),
    resolveLink: resolveHeadlineLink,
    announcement: liveAnnouncement,
    look: stockLook(random),
    queue: dbBotQueueRepo,
    ...overrides,
  };
}
