/**
 * The pool of bot members: settings, upkeep, names, pictures and new bots.
 */
import { isDeepseekPeak } from '@/lib/ai/deepseek-peak';
import { composePersona, hasNameStyle, pickNameStyle, rollPersona, withNameStyle } from '../persona';
import {
  cartoonAvatarUrl,
  genericAvatarQuery,
  genericBannerQuery,
  initialsAvatarUrl,
  needsFirstUpdate,
  refreshPlan,
  rollAvatarKind,
  wantsBanner,
} from '../bot-look';
import { clampSettings, maintenanceDue, sanitizeHandle } from '../bot-worker-config';
import { DEFAULT_BOT_SETTINGS, type BotWorkerSettingsInput } from '../bot-stats';
import type { BotProfilePatch, BotProfileRow } from './repo.server';
import { aiPersona, type BotDeps, type BotLook } from './deps.server';

// ─── helpers ────────────────────────────────────────────────────────────────

/** Fisher-Yates over a copy. */
export function shuffled<T>(items: readonly T[], random: () => number): T[] {
  const out = [...items];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(random() * (i + 1));
    [out[i], out[j]] = [out[j]!, out[i]!];
  }
  return out;
}

export function pickOne<T>(items: readonly T[], random: () => number): T {
  return items[Math.floor(random() * items.length)]!;
}

/** `fn(0..n-1)` with at most `limit` in flight; stops starting new work once `stop()` is true. */
export async function forEachLimited(
  n: number,
  limit: number,
  fn: (i: number) => Promise<void>,
  stop: () => boolean = () => false,
): Promise<void> {
  let next = 0;
  const workers = Array.from({ length: Math.min(Math.max(limit, 1), n) }, async () => {
    while (next < n && !stop()) {
      const i = next++;
      await fn(i);
    }
  });
  await Promise.all(workers);
}

/** The live admin settings: the saved row, else the env defaults. A failed read keeps the last good value. */
let lastSettings: BotWorkerSettingsInput | null = null;
let lastSettingsSave: Date | null = null;
interface LiveSettings extends BotWorkerSettingsInput {
  /** The row's save time; null while the defaults are in force. */
  updatedAt: Date | null;
}
export async function currentSettings(d: BotDeps): Promise<LiveSettings> {
  try {
    const s = await d.repo.loadSettings();
    lastSettings = s ? clampSettings(s) : d.cfg.defaults;
    lastSettingsSave = s?.updatedAt ?? null;
  } catch (e) {
    d.log.warn('bot_worker.settings_failed', { err: (e as Error)?.message });
  }
  return {
    ...(lastSettings ?? d.cfg.defaults ?? DEFAULT_BOT_SETTINGS),
    updatedAt: lastSettingsSave,
  };
}

/** Test hook. */
export function resetBotWorkerState(): void {
  lastSettings = null;
  lastSettingsSave = null;
  lastMaintain = null;
  lastMaintainSave = null;
}

/** Run one unit of work; any throw is logged and counted, never propagated. */
export async function isolated(d: BotDeps, event: string, fn: () => Promise<void>): Promise<void> {
  try {
    await fn();
  } catch (e) {
    d.log.error(event, { err: (e as Error)?.message });
  }
}

// ─── pool maintenance ───────────────────────────────────────────────────────

/** Derive a unique handle from the model's suggestion (6 attempts, then a time-based fallback). */
export async function uniqueHandle(d: BotDeps, base: string): Promise<string> {
  let candidate = sanitizeHandle(base);
  for (let attempt = 0; attempt < 6; attempt++) {
    if (!(await d.repo.handleExists(candidate))) return candidate;
    const suffix = Math.floor(d.random() * 9000) + 100;
    candidate = `${candidate.slice(0, 14)}${suffix}`;
  }
  return `${candidate.slice(0, 10)}${d.now() % 100000}`;
}

/** Generate a persona + profile and insert a new bot user. */
async function createBot(d: BotDeps): Promise<void> {
  // Roll across every axis; the habit label lands verbatim in the ACTIVITY line so the pace regexes fire.
  const spec = rollPersona();
  const profile = await d.ai.profile(spec);
  const handle = await uniqueHandle(d, profile.handle);
  const persona = composePersona(spec);
  // Minted with a cartoon, never the old placeholder: a new bot must not count as one still waiting
  // for its first update, or a failed photo search would hold drift back for every bot.
  // `dressNewBot` then rolls its real look.
  const id = await d.repo.createBotUser({
    name: profile.name,
    handle,
    image: cartoonAvatarUrl(handle, d.random(), d.random()),
    persona,
    bio: [...profile.bio].slice(0, 160).join(''),
  });
  d.log.info('bot_worker.bot_created', { handle, name: profile.name });
  if (id) {
    await isolated(d, 'bot_worker.look_failed', () => dressNewBot(d, { id, handle, name: profile.name, persona }));
  }
}

// ─── looks ──────────────────────────────────────────────────────────────────

/** One picture-fetch allowance shared by a run (Openverse's anonymous quota is 200 a day). */
interface ImageBudget {
  left: number;
}

function takeImage(budget: ImageBudget): boolean {
  if (budget.left <= 0) return false;
  budget.left--;
  return true;
}

/** Searches for this persona, with the generic list behind them. */
async function imageQueries(d: BotDeps, persona: string): Promise<{ avatar: string[]; banner: string[] }> {
  try {
    return await d.ai.imageQueries(persona);
  } catch {
    return { avatar: [], banner: [] };
  }
}

function pickQuery(list: string[], generic: (r: number) => string, d: BotDeps): string {
  // One time in five a generic subject even when the persona's own exist: people's pictures are
  // not always about their hobby.
  if (list.length === 0 || d.random() < 0.2) return generic(d.random());
  return pickOne(list, d.random);
}

/**
 * A new avatar of a freshly rolled kind: a photo (fetched; null when the fetch failed or the
 * budget is spent), a cartoon or initials (URLs, always available).
 */
async function newAvatar(
  d: BotDeps,
  look: BotLook,
  bot: { id: string; handle: string; name: string },
  queries: () => Promise<{ avatar: string[]; banner: string[] }>,
  budget: ImageBudget,
  /** Try a generic subject once more when the persona's search finds nothing (the first update). */
  retryGeneric = false,
): Promise<string | null> {
  const kind = rollAvatarKind(d.random());
  if (kind === 'cartoon') return cartoonAvatarUrl(`${bot.handle}-${d.now()}`, d.random(), d.random());
  if (kind === 'initials') return initialsAvatarUrl(bot.name || bot.handle, d.random());
  if (!takeImage(budget)) return null;
  const q = await queries();
  const photo = await look.avatar(bot.id, pickQuery(q.avatar, genericAvatarQuery, d));
  if (photo || !retryGeneric || !takeImage(budget)) return photo;
  return look.avatar(bot.id, genericAvatarQuery(d.random()));
}

async function newBanner(
  d: BotDeps,
  look: BotLook,
  botId: string,
  queries: () => Promise<{ avatar: string[]; banner: string[] }>,
  budget: ImageBudget,
): Promise<{ url: string; sizeBytes: number } | null> {
  if (!takeImage(budget)) return null;
  const q = await queries();
  return look.banner(botId, pickQuery(q.banner, genericBannerQuery, d));
}

/** Memoise the persona's searches so a run asks the model at most once per bot. */
function lazyQueries(d: BotDeps, persona: string) {
  let p: Promise<{ avatar: string[]; banner: string[] }> | null = null;
  return () => (p ??= imageQueries(d, persona));
}

/** Give a just-minted bot its first look: an avatar of a rolled kind and, two times in three, a banner. */
export async function dressNewBot(
  d: BotDeps,
  bot: { id: string; handle: string; name: string; persona: string },
): Promise<void> {
  const look = d.look;
  if (!look || !d.cfg.profileRefresh) return;
  const budget: ImageBudget = { left: 2 };
  const queries = lazyQueries(d, bot.persona);
  const patch: BotProfilePatch = {};
  const image = await newAvatar(d, look, bot, queries, budget);
  if (image) patch.image = image;
  if (wantsBanner(d.random())) {
    const banner = await newBanner(d, look, bot.id, queries, budget);
    if (banner) patch.banner = banner;
  }
  if (Object.keys(patch).length > 0) await d.repo.updateBotProfile(bot.id, patch);
}

/** Apply a patch, then delete the pictures it replaced. */
async function applyPatch(
  d: BotDeps,
  look: BotLook,
  b: BotProfileRow,
  patch: BotProfilePatch,
  event: string,
): Promise<boolean> {
  const fields = Object.keys(patch);
  if (fields.length === 0) return false;
  await d.repo.updateBotProfile(b.id, patch);
  if (patch.image) await look.removeAvatar(b.image);
  if (patch.banner) await look.removeBanner(b.bannerUrl);
  d.log.info(event, { botId: b.id, fields });
  return true;
}

/**
 * The first pass: bots still on the old placeholder avatar get a new avatar and, two times in
 * three when they have none, a banner. Up to `firstUpdatesPerTick` bots a run. A photo search that
 * finds nothing tries a generic subject once; when that fails too the bot keeps its placeholder and
 * the next run tries again. Returns how many bots were updated.
 */
async function firstUpdates(d: BotDeps, look: BotLook, pending: BotProfileRow[]): Promise<number> {
  const budget: ImageBudget = { left: d.cfg.firstUpdateImagesPerTick };
  let changed = 0;
  for (const b of pending.slice(0, d.cfg.firstUpdatesPerTick)) {
    await isolated(d, 'bot_worker.first_update_failed', async () => {
      const persona = b.botPersona === '' ? '' : aiPersona(b.id, b.botPersona);
      const queries = persona === '' ? async () => ({ avatar: [], banner: [] }) : lazyQueries(d, persona);
      const patch: BotProfilePatch = {};
      const image = await newAvatar(d, look, b, queries, budget, true);
      if (!image) return; // still a placeholder: retried next run, and drift keeps waiting
      patch.image = image;
      if (b.bannerUrl == null && wantsBanner(d.random())) {
        const banner = await newBanner(d, look, b.id, queries, budget);
        if (banner) patch.banner = banner;
      }
      if (await applyPatch(d, look, b, patch, 'bot_worker.first_update')) changed++;
    });
  }
  d.log.info('bot_worker.first_pass', { updated: changed, remaining: pending.length - changed });
  return changed;
}

/**
 * The restyle pass: a bot minted before name styles gets one rolled (a gamer tag, an anime or
 * pop-culture nod, a hashtag, …), stored as a NAME STYLE line in its persona, and a display name
 * written in it. Up to `restylesPerTick` bots a run; a failed generation leaves the bot for the next
 * run. Handles never change. Returns how many bots were renamed.
 */
async function restyleNames(d: BotDeps, pending: BotProfileRow[]): Promise<number> {
  let changed = 0;
  await forEachLimited(Math.min(pending.length, d.cfg.restylesPerTick), d.cfg.genConcurrency, (i) =>
    isolated(d, 'bot_worker.restyle_failed', async () => {
      const b = pending[i]!;
      const style = pickNameStyle(d.random());
      const persona = withNameStyle(b.botPersona, style);
      const name = await d.ai.styledName(aiPersona(b.id, persona), b.name);
      await d.repo.updateBotProfile(b.id, { name, persona });
      changed++;
      d.log.info('bot_worker.restyle', { botId: b.id, style: style.id });
    }),
  );
  d.log.info('bot_worker.restyle_pass', { renamed: changed, remaining: pending.length - changed });
  return changed;
}

/**
 * The refresh run. While any bot is still waiting for a one-time update (its first look: the old
 * placeholder avatar; or its name style: no NAME STYLE line), it only does those passes
 * (`firstUpdates`, `restyleNames`): no bot drifts until every bot has had both. After that, every
 * bot gets a small chance of a new avatar, banner, bio or display name (`refreshPlan`), with at most
 * `refreshMaxImagesPerTick` pictures fetched a run. Handles never change. Returns how many bots
 * changed.
 */
export async function runRefreshTick(d: BotDeps): Promise<number> {
  const look = d.look;
  if (!look || !d.cfg.profileRefresh) return 0;
  // Bio, name and picture drift is never urgent: it waits for DeepSeek's off-peak hours.
  if (isDeepseekPeak(d.now())) return 0;
  const bots = shuffled(await d.repo.botProfiles(), d.random);
  const pendingLooks = bots.filter((b) => needsFirstUpdate(b.image));
  const pendingNames = bots.filter((b) => b.botPersona !== '' && !hasNameStyle(b.botPersona));
  if (pendingLooks.length > 0 || pendingNames.length > 0) {
    let changed = 0;
    if (pendingLooks.length > 0) changed += await firstUpdates(d, look, pendingLooks);
    if (pendingNames.length > 0) changed += await restyleNames(d, pendingNames);
    return changed;
  }

  const budget: ImageBudget = { left: d.cfg.refreshMaxImagesPerTick };
  let changed = 0;
  for (const b of bots) {
    if (b.botPersona === '') continue;
    const plan = refreshPlan(b, d.cfg.drift, d.now(), d.random);
    // A bannerless bot drifting into a banner change gets one only as often as new bots do.
    const bannerDue = plan.banner && (b.bannerUrl != null || wantsBanner(d.random()));
    if (!plan.avatar && !bannerDue && !plan.bio && !plan.name) continue;

    await isolated(d, 'bot_worker.refresh_failed', async () => {
      const persona = aiPersona(b.id, b.botPersona);
      const queries = lazyQueries(d, persona);
      const patch: BotProfilePatch = {};
      if (plan.avatar) {
        const image = await newAvatar(d, look, b, queries, budget);
        if (image && image !== b.image) patch.image = image;
      }
      if (bannerDue) {
        const banner = await newBanner(d, look, b.id, queries, budget);
        if (banner) patch.banner = banner;
      }
      if (plan.bio) {
        const bio = await d.ai.bio(persona, b.bio).catch(() => '');
        if (bio && bio !== b.bio) patch.bio = [...bio].slice(0, 160).join('');
      }
      if (plan.name && b.name) {
        const name = await d.ai.nameVariant(persona, b.name).catch(() => '');
        if (name && name !== b.name) patch.name = name;
      }
      if (await applyPatch(d, look, b, patch, 'bot_worker.profile_refreshed')) changed++;
    });
  }
  return changed;
}

/** Top the pool up if below target, at most one batch per pass. Lowering the target never deletes bots. */
export async function maintainBotPool(d: BotDeps, s: BotWorkerSettingsInput): Promise<void> {
  const count = await d.repo.countBots();
  if (count >= s.targetBotCount) return;
  const toCreate = Math.min(s.createBatch, s.targetBotCount - count);
  d.log.info('bot_worker.minting', {
    current: count,
    target: s.targetBotCount,
    creating: toCreate,
  });
  await forEachLimited(toCreate, d.cfg.genConcurrency, () =>
    isolated(d, 'bot_worker.create_failed', () => createBot(d)),
  );
}

// Pool-loop bookkeeping (process-local, as in the Go worker): when the pool was last topped up
// and which settings save it last saw (a newer save tops up at once instead of waiting out the interval).
let lastMaintain: number | null = null;
let lastMaintainSave: number | null = null;

/** The maintenance job body: a top-up when one is due under the current settings. */
export async function runMaintainTick(d: BotDeps): Promise<boolean> {
  const now = d.now();
  // Minting bots (profile + picture queries) waits for DeepSeek's off-peak hours; the next
  // off-peak tick tops the pool up, since `lastMaintain` is not advanced here.
  if (isDeepseekPeak(now)) return false;
  const s = await currentSettings(d);
  if (!maintenanceDue(now, lastMaintain, lastMaintainSave, s)) return false;
  lastMaintain = now;
  lastMaintainSave = s.updatedAt?.getTime() ?? null;
  await isolated(d, 'bot_worker.maintain_failed', () => maintainBotPool(d, s));
  return true;
}
