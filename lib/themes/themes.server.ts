/**
 * Theme Studio — server logic (§14). Theme CRUD, publish gate, purchase
 * (storefront ledger pattern → creator earnings), and the shop shelf.
 * Ownership rides UserInventory (kind THEME, itemId "user:<themeId>").
 *
 * **Member gate (§14.2):** creating/updating/publishing a theme requires an
 * active membership — the same Stripe-subscription check the rest of the economy
 * uses (`getUserTier` !== 'free'). Buying stays open to anyone with coins.
 */
import { officialThemeView } from '@/lib/themes/official';
import { prisma } from '@/lib/prisma.server';
import { transferCoins, InsufficientFundsError } from '@/lib/economy/ledger.server';
import { type ThemeTokens, type UserThemeView } from '@/lib/themes/tokens';
import { readTokens } from '@/lib/themes/tokens-schema';
import { validateTheme, validateThemeForPublish } from '@/lib/themes/validate';
import { getUserTier } from '@/lib/entitlements';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';

const FEE_RATE = 0.1; // 10% burned, mirrors storefront

export class ThemeError extends Error {}

/** The theme's price is not the one the buyer was shown; nothing was charged. Carries the current price. */
export class ThemePriceChanged extends ThemeError {
  constructor(readonly price: number | null) {
    super('PRICE_CHANGED');
  }
}

const inventoryItemId = (themeId: string) => `user:${themeId}`;

/**
 * The ledger dedupe token for a theme sale. Stable per (buyer, theme) because
 * ownership is boolean — buying twice is never a legitimate intent, so a repeat
 * is always a retry or a double-click.
 */
export const themeBuyRefId = (buyerId: string, themeId: string) => `theme-buy:${buyerId}:${themeId}`;

/**
 * Storage gate — the closed token contract plus a safety check on the DERIVED
 * `--site-*` map (see `./validate`). Drafts are allowed to be illegible; the
 * contrast gate belongs to publish, not to save.
 */
function parseTokens(raw: unknown): ThemeTokens {
  const result = validateTheme(raw);
  if (!result.ok) throw new ThemeError(result.code);
  return result.tokens;
}

/**
 * Members-only gate for authoring (create/update/publish). Uses the shared
 * entitlement resolver — any active paid tier counts; free does not (§14.2).
 */
export async function requireMember(userId: string): Promise<void> {
  const tier = await getUserTier(userId).catch(() => 'free' as const);
  if (tier === 'free') throw new ThemeError('MEMBERS_ONLY');
}

export async function listMyThemes(authorId: string): Promise<UserThemeView[]> {
  const rows = await prisma.userTheme.findMany({
    where: { authorId },
    orderBy: { updatedAt: 'desc' },
    select: { id: true, name: true, tokens: true, status: true, priceCoins: true, sales: true },
  });
  return rows.map((r) => ({
    id: r.id,
    name: r.name,
    tokens: readTokens(r.tokens), // v1 rows upcast to v2 on read (§14.1)
    status: String(r.status),
    priceCoins: r.priceCoins,
    sales: r.sales,
    isAuthor: true,
  }));
}

export async function getTheme(id: string, viewerId: string | null): Promise<UserThemeView | null> {
  const t = await prisma.userTheme.findUnique({
    where: { id },
    select: {
      id: true,
      authorId: true,
      name: true,
      tokens: true,
      status: true,
      priceCoins: true,
      sales: true,
      author: { select: userDisplaySelect },
    },
  });
  if (!t) return null;
  const isAuthor = viewerId === t.authorId;
  if (t.status === 'DRAFT' && !isAuthor) return null;
  const owned = viewerId ? await isOwned(viewerId, id) : false;
  const a = resolveUser(t.author);
  return {
    id: t.id,
    name: t.name,
    tokens: readTokens(t.tokens),
    status: String(t.status),
    priceCoins: t.priceCoins,
    sales: t.sales,
    author: { name: a.name, handle: a.handle },
    owned,
    isAuthor,
  };
}

async function isOwned(userId: string, themeId: string): Promise<boolean> {
  const row = await prisma.userInventory.findFirst({
    where: { userId, itemId: inventoryItemId(themeId) },
    select: { id: true },
  });
  return !!row;
}

export async function createTheme(authorId: string, name: string, tokens: unknown): Promise<string> {
  await requireMember(authorId);
  const valid = parseTokens(tokens);
  const count = await prisma.userTheme.count({ where: { authorId } });
  if (count >= 50) throw new ThemeError('LIMIT');
  const theme = await prisma.userTheme.create({
    data: { authorId, name, tokens: valid as object },
    select: { id: true },
  });
  return theme.id;
}

export async function updateTheme(
  authorId: string,
  id: string,
  data: { name?: string; tokens?: unknown },
): Promise<void> {
  await requireMember(authorId);
  const theme = await prisma.userTheme.findUnique({ where: { id }, select: { authorId: true, status: true } });
  if (!theme) throw new ThemeError('NOT_FOUND');
  if (theme.authorId !== authorId) throw new ThemeError('FORBIDDEN');
  // Published token maps are immutable (buyers snapshot legibility); name/price stay editable.
  if (data.tokens !== undefined && theme.status !== 'DRAFT') throw new ThemeError('IMMUTABLE');
  const patch: { name?: string; tokens?: object } = {};
  if (data.name !== undefined) patch.name = data.name;
  if (data.tokens !== undefined) patch.tokens = parseTokens(data.tokens) as object;
  // A token edit is conditional on the theme still being a DRAFT: one racing
  // publish must not land unvalidated tokens on a published theme.
  const { count } = await prisma.userTheme.updateMany({
    where: { id, ...(data.tokens !== undefined ? { status: 'DRAFT' } : {}) },
    data: patch,
  });
  if (count === 0) throw new ThemeError('IMMUTABLE');
}

export async function deleteOrDelistTheme(authorId: string, id: string): Promise<void> {
  const theme = await prisma.userTheme.findUnique({ where: { id }, select: { authorId: true, status: true } });
  if (!theme) throw new ThemeError('NOT_FOUND');
  if (theme.authorId !== authorId) throw new ThemeError('FORBIDDEN');
  if (theme.status === 'DRAFT') await prisma.userTheme.delete({ where: { id } });
  else await prisma.userTheme.update({ where: { id }, data: { status: 'DELISTED' } });
}

export async function publishTheme(authorId: string, id: string, priceCoins: number): Promise<void> {
  await requireMember(authorId);
  const theme = await prisma.userTheme.findUnique({
    where: { id },
    select: { authorId: true, tokens: true, status: true, updatedAt: true },
  });
  if (!theme) throw new ThemeError('NOT_FOUND');
  if (theme.authorId !== authorId) throw new ThemeError('FORBIDDEN');
  // One gate for price, token safety and WCAG AA. v1 drafts upcast inside it,
  // so an old draft is held to the same legibility bar as a new one.
  const result = validateThemeForPublish(theme.tokens, priceCoins);
  if (!result.ok) throw new ThemeError(result.code === 'CONTRAST' ? 'CONTRAST_GATE' : result.code);
  // CAS on the exact row the gate validated (status + updatedAt): a token edit
  // or a delist landing after the read makes count 0, so the published tokens
  // are always the ones that passed the contrast gate.
  const { count } = await prisma.userTheme.updateMany({
    where: { id, status: theme.status, updatedAt: theme.updatedAt },
    data: { status: 'PUBLISHED', priceCoins },
  });
  if (count === 0) throw new ThemeError('CONFLICT');
}

export interface BuyResult {
  balance: number;
}

/**
 * Buy a published theme. `expectedPrice` is the price the buyer was shown: an author can republish a theme at a new
 * price (and the shop is cached publicly), so the price is read again under a row lock inside the transaction and a
 * different one charges nothing ({@link ThemePriceChanged}).
 */
export async function buyTheme(buyerId: string, id: string, expectedPrice: number): Promise<BuyResult> {
  const theme = await prisma.userTheme.findUnique({
    where: { id },
    select: { authorId: true, status: true, priceCoins: true, name: true },
  });
  if (!theme || theme.status !== 'PUBLISHED' || theme.priceCoins == null) throw new ThemeError('NOT_FOR_SALE');
  if (theme.authorId === buyerId) throw new ThemeError('OWN_THEME');
  if (theme.priceCoins !== expectedPrice) throw new ThemePriceChanged(theme.priceCoins);
  if (await isOwned(buyerId, id)) throw new ThemeError('ALREADY_OWNED');

  const price = expectedPrice;
  const payout = price - Math.floor(price * FEE_RATE);

  try {
    return await prisma.$transaction(async (tx) => {
      // Read again under a row lock, so a republish racing this buy waits for it: the charge is the price the buyer
      // was shown or nothing.
      const [row] = await tx.$queryRaw<{ priceCoins: number | null; status: string }[]>`
        SELECT "priceCoins", "status"::text AS "status" FROM "user_theme" WHERE "id" = ${id} FOR UPDATE`;
      if (!row || row.status !== 'PUBLISHED' || row.priceCoins == null) throw new ThemeError('NOT_FOR_SALE');
      if (row.priceCoins !== expectedPrice) throw new ThemePriceChanged(row.priceCoins);

      // One transfer replaces the debit/credit pair AND the two ledger rows it
      // used to write. Those rows double-counted the buyer: they recorded the
      // buyer as sender of `payout` *and* as recipient of `-price`, so summing
      // the ledger overstated the spend by the payout every time.
      //
      // The idempotency key is what makes a double-submit safe. `isOwned` above
      // is a read-then-write check: two concurrent buys both observe "not
      // owned" and both used to charge. The key is unique per (buyer, theme) —
      // a user can own a theme exactly once — so the second transaction
      // collides on it and unwinds instead of charging again.
      const paid = await transferCoins(buyerId, theme.authorId, price, {
        tx,
        fee: price - payout,
        type: 'PURCHASE',
        entityType: 'user_theme',
        entityId: id,
        note: `Theme: ${theme.name}`,
        idempotencyKey: themeBuyRefId(buyerId, id),
      });

      // A replay means the buyer already paid for this theme. Re-granting the
      // entitlement is harmless (the upsert is a no-op) but re-counting the
      // sale is not, so the increment is conditional on money having moved.
      await tx.userInventory.upsert({
        where: { userId_itemId: { userId: buyerId, itemId: inventoryItemId(id) } },
        create: { userId: buyerId, itemId: inventoryItemId(id), kind: 'THEME' },
        update: {},
      });
      if (paid.applied) {
        await tx.userTheme.update({ where: { id }, data: { sales: { increment: 1 } } });
      }

      const buyer = await tx.userProfile.findUnique({ where: { userId: buyerId }, select: { coins: true } });
      return { balance: Number(buyer?.coins ?? 0) };
    });
  } catch (err) {
    if (err instanceof InsufficientFundsError) throw new ThemeError('INSUFFICIENT_COINS');
    // The loser of a concurrent double-submit collides on the idempotency key
    // or the inventory unique — both mean "already bought", not a server error.
    if (typeof err === 'object' && err !== null && (err as { code?: string }).code === 'P2002') {
      throw new ThemeError('ALREADY_OWNED');
    }
    throw err;
  }
}

/** Themes the viewer owns (bought or authored) — the inventory shelf (§14.2). */
export async function listOwnedThemes(userId: string): Promise<UserThemeView[]> {
  const rows = await prisma.userInventory.findMany({
    where: { userId, kind: { in: ['THEME', 'SITE_THEME'] } },
    select: { itemId: true, kind: true },
  });
  // Official site themes bought in the store (kind SITE_THEME, itemId `site.<id>`), resolved from code. Profile
  // themes share kind THEME with marketplace themes but are not `user:` ids, so the filter below leaves them out.
  const official = rows
    .filter((r) => r.kind === 'SITE_THEME')
    .map((r) => officialThemeView(r.itemId.replace(/^site\./, '')))
    .filter((v): v is UserThemeView => !!v);
  const ids = rows
    .filter((r) => r.kind === 'THEME' && r.itemId.startsWith('user:'))
    .map((r) => r.itemId.replace(/^user:/, ''))
    .filter(Boolean);
  if (ids.length === 0) return official;
  const themes = await prisma.userTheme.findMany({
    where: { id: { in: ids } },
    select: {
      id: true,
      name: true,
      tokens: true,
      status: true,
      priceCoins: true,
      sales: true,
      author: { select: userDisplaySelect },
    },
  });
  const community = themes.map((r) => {
    const a = resolveUser(r.author);
    return {
      id: r.id,
      name: r.name,
      tokens: readTokens(r.tokens),
      status: String(r.status),
      priceCoins: r.priceCoins,
      sales: r.sales,
      author: { name: a.name, handle: a.handle },
      owned: true,
    };
  });
  return [...official, ...community];
}

export async function listShop(sort: 'top' | 'new' = 'top'): Promise<UserThemeView[]> {
  const rows = await prisma.userTheme.findMany({
    where: { status: 'PUBLISHED' },
    orderBy: sort === 'new' ? { createdAt: 'desc' } : { sales: 'desc' },
    take: 60,
    select: {
      id: true,
      name: true,
      tokens: true,
      priceCoins: true,
      sales: true,
      author: { select: userDisplaySelect },
    },
  });
  return rows.map((r) => {
    const a = resolveUser(r.author);
    return {
      id: r.id,
      name: r.name,
      tokens: readTokens(r.tokens),
      status: 'PUBLISHED',
      priceCoins: r.priceCoins,
      sales: r.sales,
      author: { name: a.name, handle: a.handle },
    };
  });
}
