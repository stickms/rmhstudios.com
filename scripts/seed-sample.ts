/**
 * Sample content for a LOCAL dev database, for visual design review.
 *
 *   pnpm db:seed:sample                       # seed (idempotent; safe to re-run)
 *   pnpm db:seed:sample --viewer=<handle>     # also give an existing local account
 *                                             # a wallet, inbox, DMs, shelf, positions…
 *   pnpm db:seed:sample --reset [--viewer=…]  # delete only what this script created
 *   pnpm db:seed:sample --force-images        # re-render stored images
 *
 * Every row it writes has an id starting with `sample-`, so a re-run upserts the
 * same rows and `--reset` removes exactly those. Images and book files are drawn
 * locally (sharp + a tiny PDF writer, no network) and put through the app's own
 * storage helpers (`lib/storage/s3.server.ts`): with S3 unset that is the local
 * filesystem backend (`LOCAL_STORAGE_DIR` or `.uploads/`), which the media routes
 * (/api/feed/image, /api/library/cover, /api/profile/avatar, …) serve as they
 * would serve R2 in production.
 *
 * It refuses to run unless DATABASE_URL points at localhost, and it never
 * creates passwords, sessions, API keys or any other credential.
 */
/* eslint-disable no-console -- CLI seed script: progress and summary go to stdout */
import { prisma } from '@/lib/prisma.server';
import { putObject, objectExists, deleteObject, s3Configured } from '@/lib/storage/s3.server';
import {
  feedImageKey,
  feedImageUrl,
  userAvatarKey,
  userAvatarUrl,
  userBannerKey,
  userBannerUrl,
  blogMediaKey,
  blogMediaUrl,
  vibeThumbKey,
  vibeThumbUrl,
  albumAssetKey,
  withImageDimensions,
} from '@/lib/storage/keys';
import { libraryCoverKey, libraryPdfKey } from '@/lib/library/keys';
import { linkPostHashtags, extractHashtags } from '@/lib/tags-extract.server';
import { WHOLE_EVENT, EVENT_KIND } from '@/lib/calendar/event-model';
import { renderImage, type ImageSpec } from './seed-sample/images';
import { buildPdf } from './seed-sample/pdf';
import { notice, noticeColumns, type NoticePreview } from '@/lib/notifications/notice-keys';
import {
  USERS,
  FOLLOWS,
  POSTS,
  COMMENTS,
  COMMUNITIES,
  BOOKS,
  COLLECTIONS,
  PARAGRAPHS,
  EVENTS,
  BLOG_POSTS,
  NEWS,
  PREDICTIONS,
  PRODUCTS,
  COSMETIC_LISTINGS,
  INVENTORY,
  ACHIEVEMENTS,
  GUESTBOOK,
  KUDOS,
  VIBES,
  DM_SCRIPT,
} from './seed-sample/content';

// ─── Setup ───────────────────────────────────────────────────────────────────

const args = process.argv.slice(2);
const RESET = args.includes('--reset');
const FORCE_IMAGES = args.includes('--force-images');
const VIEWER_ARG =
  args.find((a) => a.startsWith('--viewer='))?.slice('--viewer='.length) ??
  (args.includes('--viewer') ? args[args.indexOf('--viewer') + 1] : undefined) ??
  process.env.SAMPLE_VIEWER;

const P = 'sample-';
const sid = (...parts: (string | number)[]) => P + parts.join('-');
const NOW = Date.now();
const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const hoursAgo = (h: number) => new Date(NOW - h * HOUR);
const daysFromNow = (d: number) => new Date(NOW + d * DAY);

const userId = (key: string) => sid('user', key);
const postId = (i: number) => sid('post', i);
const communityId = (slug: string) => sid('community', slug);
const bookId = (i: number) => sid('book', i);

// The delegates are addressed generically by the upsert/delete helpers below.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Delegate = any;
const db = prisma as unknown as Record<string, Delegate>;

function assertLocalDatabase() {
  const url = process.env.DATABASE_URL ?? '';
  let host = '';
  try {
    host = new URL(url).hostname;
  } catch {
    /* empty */
  }
  if (!['localhost', '127.0.0.1', '::1', 'postgres', 'db'].includes(host)) {
    console.error(`[seed-sample] refusing to run: DATABASE_URL host "${host || '(unset)'}" is not a local database.`);
    process.exit(1);
  }
  if (s3Configured()) {
    console.error('[seed-sample] refusing to run with S3 configured: unset S3_BUCKET/S3_ENDPOINT to use local storage.');
    process.exit(1);
  }
}

async function up(model: string, id: string, data: Record<string, unknown>) {
  await db[model].upsert({ where: { id }, create: { id, ...data }, update: data });
}

/** Run `fn` over `items` with bounded concurrency (the pool is 10 connections). */
async function each<T>(items: readonly T[], fn: (item: T, i: number) => Promise<unknown>, limit = 6) {
  let next = 0;
  await Promise.all(
    Array.from({ length: Math.min(limit, items.length) }, async () => {
      while (next < items.length) {
        const i = next++;
        await fn(items[i]!, i);
      }
    }),
  );
}

const counts: Record<string, number> = {};
const tally = (label: string, n = 1) => (counts[label] = (counts[label] ?? 0) + n);

// ─── Storage ─────────────────────────────────────────────────────────────────

/** Every object key this script writes, so --reset can remove them. */
const storedKeys: string[] = [];

async function storeImage(key: string, spec: ImageSpec, format: 'jpeg' | 'webp' = 'jpeg') {
  storedKeys.push(key);
  if (RESET) return;
  if (!FORCE_IMAGES && (await objectExists(key))) return;
  const body = await renderImage(spec, format);
  await putObject(key, body, format === 'webp' ? 'image/webp' : 'image/jpeg');
  tally('storage: images');
}

async function storeFile(key: string, body: Buffer, contentType: string) {
  storedKeys.push(key);
  if (RESET) return;
  if (!FORCE_IMAGES && (await objectExists(key))) return;
  await putObject(key, body, contentType);
  tally('storage: files');
}

/** Deterministic pseudo-random pick, so re-runs choose the same likes and votes. */
function chance(seed: string, p: number): boolean {
  let h = 2166136261;
  for (let i = 0; i < seed.length; i++) h = Math.imul(h ^ seed.charCodeAt(i), 16777619);
  return ((h >>> 0) % 1000) / 1000 < p;
}

// ─── Viewer ──────────────────────────────────────────────────────────────────

interface Viewer {
  id: string;
  handle: string | null;
}

async function resolveViewer(): Promise<Viewer | null> {
  if (!VIEWER_ARG) return null;
  const q = VIEWER_ARG.replace(/^@/, '');
  const user = await prisma.user.findFirst({
    where: { OR: [{ id: q }, { handle: q.toLowerCase() }, { email: q }, { username: q }] },
    select: { id: true, handle: true },
  });
  if (!user) {
    console.error(`[seed-sample] --viewer "${VIEWER_ARG}" matched no user. Sign up locally first, then pass your handle.`);
    process.exit(1);
  }
  if (user.id.startsWith(P)) {
    console.error('[seed-sample] --viewer must be a real local account, not a sample user.');
    process.exit(1);
  }
  return user;
}

// ─── 1. People ───────────────────────────────────────────────────────────────

async function seedUsers() {
  await each(USERS, async (u, i) => {
    const id = userId(u.key);
    const avatarName = `${id}-avatar.jpg`;
    const bannerName = `${id}-banner.jpg`;
    await storeImage(userAvatarKey(avatarName), {
      seed: `${id}-avatar`,
      width: 400,
      height: 400,
      style: 'avatar',
      palette: u.palette,
      title: u.name
        .split(' ')
        .map((s) => s[0])
        .join('')
        .slice(0, 2),
    });
    await storeImage(userBannerKey(bannerName), {
      seed: `${id}-banner`,
      width: 1500,
      height: 500,
      style: (['landscape', 'waves', 'orbits', 'grid', 'blobs'] as const)[i % 5],
      palette: u.palette,
    });
    if (RESET) return;
    await up('user', id, {
      name: u.name,
      handle: u.handle,
      username: u.handle,
      email: `${u.handle}@sample.invalid`,
      emailVerified: false,
      image: userAvatarUrl(avatarName),
      isVerified: Boolean(u.verified),
      isAdmin: false,
      lastSeenAt: hoursAgo(i + 1),
      createdAt: new Date(NOW - (400 - i * 30) * DAY),
    });
    await prisma.userProfile.upsert({
      where: { userId: id },
      create: { id: sid('profile', u.key), userId: id },
      update: {},
    });
    await prisma.userProfile.update({
      where: { userId: id },
      data: {
        displayName: u.name,
        customImage: userAvatarUrl(avatarName),
        bannerUrl: userBannerUrl(bannerName),
        bio: u.bio,
        location: u.location,
        website: u.website ?? null,
        links: u.website ? [{ label: 'Website', url: u.website }] : [],
        statusEmoji: u.status?.[0] ?? null,
        statusText: u.status?.[1] ?? null,
        statusExpires: u.status ? daysFromNow(30) : null,
        guestbookMode: 'everyone',
        xp: u.xp,
        tipGoal: u.key === 'mika' ? 5000 : null,
        tipGoalLabel: u.key === 'mika' ? 'New drawing tablet' : null,
        membershipPriceCoins: u.key === 'sam' ? 200 : null,
      },
    });
    tally('User + UserProfile');
  });

  if (RESET) return;
  for (const [key, items] of Object.entries(INVENTORY)) {
    for (const [j, itemId] of items.entries()) {
      const kind = itemKind(itemId);
      await prisma.userInventory.upsert({
        where: { userId_itemId: { userId: userId(key), itemId } },
        create: { id: sid('inv', key, itemId), userId: userId(key), itemId, kind, equipped: j === 0, acquiredAt: hoursAgo(300 + j * 24) },
        update: { equipped: j === 0 },
      });
      tally('UserInventory');
    }
  }
  for (const [a, b] of FOLLOWS) {
    await up('follow', sid('follow', a, b), { followerId: userId(a), followingId: userId(b), createdAt: hoursAgo(500) });
    tally('Follow');
  }
}

function itemKind(itemId: string) {
  const head = itemId.split('.')[0];
  return (
    { color: 'NAME_COLOR', frame: 'AVATAR_FRAME', badge: 'BADGE', flair: 'POST_FLAIR', banner: 'BANNER', pet: 'PET', theme: 'THEME' } as const
  )[head as 'color'] ?? 'BADGE';
}

// ─── 2. Communities ──────────────────────────────────────────────────────────

async function seedCommunities() {
  for (const c of COMMUNITIES) {
    const id = communityId(c.slug);
    await up('community', id, {
      slug: `sample-${c.slug}`,
      name: c.name,
      description: c.description,
      icon: c.icon,
      color: c.color,
      createdById: userId(c.owner),
      createdAt: hoursAgo(2000),
    });
    tally('Community');
    for (const [j, m] of [c.owner, ...c.members].entries()) {
      await up('communityMember', sid('cm', c.slug, m), {
        communityId: id,
        userId: userId(m),
        role: j === 0 ? 'ADMIN' : j === 1 ? 'MOD' : 'MEMBER',
        joinedAt: hoursAgo(1900 - j * 24),
      });
      tally('CommunityMember');
    }
  }
}

// ─── 3. Feed ─────────────────────────────────────────────────────────────────

async function seedPosts() {
  await each(POSTS, async (p, i) => {
    const id = postId(i);
    const author = userId(p.author);
    const urls: string[] = [];
    const alts: string[] = [];
    for (const [j, img] of (p.images ?? []).entries()) {
      const filename = withImageDimensions(`${author}-p${i}-${j}.jpg`, img.w, img.h);
      await storeImage(feedImageKey(filename), { seed: `${id}-${j}`, width: img.w, height: img.h, style: img.style });
      urls.push(feedImageUrl(filename));
      alts.push(img.alt);
    }
    if (RESET) return;
    const createdAt = hoursAgo(p.hoursAgo);
    await up('rMHark', id, {
      userId: author,
      content: p.text,
      imageUrls: urls,
      imageAlts: alts,
      createdAt,
      communityId: p.community ? communityId(p.community) : null,
      isSensitive: Boolean(p.cw),
      contentWarning: p.cw ?? null,
      viewCount: 40 + ((i * 37) % 900),
      pinnedAt: i === 9 || i === 1 ? createdAt : null,
    });
    tally('RMHark (post)');
    for (const [j, url] of urls.entries()) {
      const filename = url.split('/').pop()!;
      await up('media', sid('media', i, j), {
        userId: author,
        key: feedImageKey(filename),
        url,
        contentType: 'image/jpeg',
        bytes: 120_000,
        status: 'ATTACHED',
        postId: id,
        attachedAt: createdAt,
        createdAt,
      });
      tally('Media');
    }
    if (p.poll) {
      const pollId = sid('poll', i);
      await up('rMHarkPoll', pollId, { rmheetId: id, question: p.poll.question, closesAt: new Date(createdAt.getTime() + 3 * DAY), createdAt });
      tally('RMHarkPoll');
      const voters = USERS.map((u) => u.key).filter((k) => k !== p.author);
      let v = 0;
      for (const [k, text] of p.poll.options.entries()) {
        const optionId = sid('pollopt', i, k);
        await up('rMHarkPollOption', optionId, { pollId, text, position: k });
        for (let n = 0; n < (p.poll.votes[k] ?? 0) && v < voters.length; n++, v++) {
          await up('rMHarkPollVote', sid('pollvote', i, voters[v]!), { optionId, userId: userId(voters[v]!) });
          tally('RMHarkPollVote');
        }
      }
    }
  });
  if (RESET) return;

  // Quotes point at their originals; set after every post exists (the loop above is concurrent).
  for (const [i, p] of POSTS.entries()) {
    await prisma.rMHark.update({ where: { id: postId(i) }, data: { originalId: p.quoteOf !== undefined ? postId(p.quoteOf) : null } });
  }

  // Hashtags: re-link through the app's own write-time extractor so trending and
  // /tag pages read exactly what a real post would have produced.
  const ids = POSTS.map((_, i) => postId(i));
  await prisma.postHashtag.deleteMany({ where: { rmheetId: { in: ids } } });
  for (const [i, p] of POSTS.entries()) {
    await linkPostHashtags(prisma as never, postId(i), p.text, hoursAgo(p.hoursAgo));
  }
  tally('Hashtag (distinct tags)', new Set(POSTS.flatMap((p) => extractHashtags(p.text))).size);

  // Replies.
  for (const [j, c] of COMMENTS.entries()) {
    const parent = POSTS[c.post]!;
    await up('rMHarkComment', sid('comment', j), {
      rmheetId: postId(c.post),
      userId: userId(c.author),
      content: c.text,
      parentId: c.replyTo !== undefined ? sid('comment', c.replyTo) : null,
      createdAt: hoursAgo(Math.max(0.2, parent.hoursAgo - 0.5 - j * 0.05)),
    });
    tally('RMHarkComment');
  }

  // Likes, reposts and reactions from the other sample people, chosen
  // deterministically so a re-run touches the same rows.
  const emojis = ['❤️', '🔥', '😂', '✨', '👏'];
  for (const [i, p] of POSTS.entries()) {
    for (const u of USERS) {
      if (u.key === p.author) continue;
      const likeP = 0.75 - i * 0.012;
      if (chance(`like-${i}-${u.key}`, likeP)) {
        await up('rMHarkLike', sid('like', i, u.key), { rmheetId: postId(i), userId: userId(u.key), createdAt: hoursAgo(p.hoursAgo - 0.1) });
        tally('RMHarkLike');
      }
      if (chance(`repost-${i}-${u.key}`, 0.18)) {
        await up('rMHarkRepost', sid('repost', i, u.key), { rmheetId: postId(i), userId: userId(u.key), createdAt: hoursAgo(p.hoursAgo - 0.2) });
        tally('RMHarkRepost');
      }
      if (chance(`react-${i}-${u.key}`, 0.2)) {
        const emoji = emojis[(i + u.key.length) % emojis.length]!;
        await up('rMHarkReaction', sid('react', i, u.key), { rmheetId: postId(i), userId: userId(u.key), emoji });
        tally('RMHarkReaction');
      }
    }
  }
}

// ─── 4. Library ──────────────────────────────────────────────────────────────

async function seedLibrary() {
  await each(BOOKS, async (b, i) => {
    const id = bookId(i);
    const coverKey = libraryCoverKey(id);
    const pdfKey = libraryPdfKey(id);
    await storeImage(coverKey, { seed: id, width: 600, height: 900, style: 'cover', title: b.title, subtitle: b.author, palette: i });
    const chapters = Array.from({ length: 3 }, (_, c) => ({
      heading: `Chapter ${c + 1}`,
      paragraphs: Array.from({ length: 7 }, (_, k) => PARAGRAPHS[(i + c * 3 + k) % PARAGRAPHS.length]!),
    }));
    const pdf = buildPdf({ title: b.title, author: b.author, chapters });
    await storeFile(pdfKey, pdf.bytes, 'application/pdf');
    if (RESET) return;
    await up('libraryDocument', id, {
      slug: `sample-${b.title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')}`,
      title: b.title,
      description: b.description,
      pages: pdf.pages,
      format: 'pdf',
      pdfKey,
      coverKey,
      sizeBytes: pdf.bytes.length,
      uploadedByUserId: b.uploader ? userId(b.uploader) : null,
      official: Boolean(b.official),
      position: i,
      toc: chapters.map((c, k) => ({ title: c.heading, page: 2 + k * 3 })),
      createdAt: hoursAgo(24 * (30 - i * 2)),
    });
    tally('LibraryDocument');
  });

  const slugs = await prisma.libraryDocument.findMany({
    where: { id: { startsWith: sid('book') } },
    select: { id: true, slug: true },
  });
  const slugOf = new Map(slugs.map((s) => [s.id, s.slug]));

  for (const [i, c] of COLLECTIONS.entries()) {
    const id = sid('collection', c.slug);
    await storeImage(libraryCoverKey(id), { seed: id, width: 600, height: 900, style: 'cover', title: c.title, subtitle: 'Collection', palette: 5 + i });
    if (RESET) continue;
    await up('libraryCollection', id, {
      slug: `sample-${c.slug}`,
      title: c.title,
      description: c.description,
      ownerUserId: c.owner ? userId(c.owner) : null,
      official: !c.owner,
      coverKey: libraryCoverKey(id),
      position: i,
    });
    tally('LibraryCollection');
    for (const [k, b] of c.books.entries()) {
      const bookSlug = slugOf.get(bookId(b));
      if (!bookSlug) continue;
      await up('libraryCollectionItem', sid('collitem', c.slug, b), { collectionId: id, bookSlug, position: k });
      tally('LibraryCollectionItem');
    }
  }

  // An album (library carousel) with four image slides.
  const albumId = sid('album', 'sketchbook');
  for (let s = 0; s < 4; s++) {
    const name = `slide-${s}.jpg`;
    const thumb = `slide-${s}-thumb.jpg`;
    await storeImage(albumAssetKey(albumId, name), { seed: `${albumId}-${s}`, width: 1600, height: 1000, style: (['landscape', 'orbits', 'waves', 'grid'] as const)[s]! });
    await storeImage(albumAssetKey(albumId, thumb), { seed: `${albumId}-${s}`, width: 480, height: 300, style: (['landscape', 'orbits', 'waves', 'grid'] as const)[s]! });
  }
  if (RESET) return;
  await up('album', albumId, { slug: 'sample-studio-sketchbook', title: 'Studio Sketchbook', description: 'Concept pieces and moodboards from the winter projects.', position: 0 });
  tally('Album');
  for (let s = 0; s < 4; s++) {
    await up('albumSlide', sid('slide', s), {
      albumId,
      type: 'image',
      position: s,
      srcKey: albumAssetKey(albumId, `slide-${s}.jpg`),
      fullKey: albumAssetKey(albumId, `slide-${s}.jpg`),
      thumbKey: albumAssetKey(albumId, `slide-${s}-thumb.jpg`),
      mime: 'image/jpeg',
      alt: ['A hill at dusk', 'Planets in orbit', 'Layered waves', 'A grid of shapes'][s],
    });
    tally('AlbumSlide');
  }

  // Reading progress for the sample readers.
  const shelf: [string, number, 'want' | 'reading' | 'read'][] = [
    ['priya', 0, 'read'], ['priya', 1, 'reading'], ['priya', 8, 'read'], ['priya', 3, 'want'],
    ['noor', 4, 'reading'], ['noor', 11, 'read'], ['leo', 5, 'read'], ['mika', 7, 'reading'],
  ];
  for (const [u, b, s] of shelf) {
    const slug = slugOf.get(bookId(b))!;
    await prisma.readingShelfEntry.upsert({
      where: { userId_docSlug: { userId: userId(u), docSlug: slug } },
      create: { id: sid('shelf', u, b), userId: userId(u), docSlug: slug, title: BOOKS[b]!.title, shelf: s, pages: 20, finishedAt: s === 'read' ? hoursAgo(100 + b) : null },
      update: { shelf: s },
    });
    tally('ReadingShelfEntry');
  }
  const year = new Date(NOW).getFullYear();
  for (const [u, target] of [['priya', 52], ['noor', 20]] as const) {
    await prisma.readingGoal.upsert({
      where: { userId_year: { userId: userId(u), year } },
      create: { id: sid('rgoal', u), userId: userId(u), year, unit: 'books', target },
      update: { target },
    });
    tally('ReadingGoal');
  }
}

// ─── 5. Events ───────────────────────────────────────────────────────────────

async function seedEvents() {
  for (const [i, e] of EVENTS.entries()) {
    const id = sid('event', i);
    const start = new Date(daysFromNow(e.daysFromNow));
    start.setUTCHours(e.hour, 0, 0, 0);
    const community = e.community ? COMMUNITIES.find((c) => c.slug === e.community)! : null;
    await up('event', id, {
      owner: community ? 'COMMUNITY' : 'USER',
      hostId: e.host ? userId(e.host) : userId(community!.owner),
      communityId: community ? communityId(community.slug) : null,
      kind: EVENT_KIND,
      title: e.title,
      description: e.description,
      startsAt: start,
      endsAt: new Date(start.getTime() + e.durationH * HOUR),
      venueKind: e.venue,
      venueRef: e.venueRef,
      href: e.venue === 'URL' ? e.venueRef : null,
      capacity: e.capacity ?? null,
      visibility: 'PUBLIC',
      createdById: e.host ? userId(e.host) : userId(community!.owner),
    });
    tally('Event');
    for (const u of e.rsvps) {
      await up('rsvp', sid('rsvp', i, u), { eventId: id, userId: userId(u), status: 'going', occurrenceAt: WHOLE_EVENT });
      tally('Rsvp');
    }
  }
}

// ─── 6. Blog and news ────────────────────────────────────────────────────────

async function seedArticles() {
  for (const [i, b] of BLOG_POSTS.entries()) {
    const filename = `${b.slug}-1600x900.jpg`;
    await storeImage(blogMediaKey(filename), { seed: b.slug, width: 1600, height: 900, style: (['waves', 'grid', 'orbits', 'blobs'] as const)[i % 4], palette: i + 2 });
    if (RESET) continue;
    const at = hoursAgo(b.daysAgo * 24);
    await up('blogPost', sid('blog', i), {
      slug: b.slug,
      title: b.title,
      date: at.toISOString().slice(0, 10),
      description: b.description,
      image: blogMediaUrl(filename),
      tags: b.tags,
      content: b.body,
      status: 'published',
      publishedAt: at,
      createdAt: at,
    });
    tally('BlogPost');
  }

  for (const [i, n] of NEWS.entries()) {
    const slug = `sample-${n.title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 60)}`;
    const filename = `sample-news-${i}-1600x900.jpg`;
    await storeImage(blogMediaKey(filename), { seed: slug, width: 1600, height: 900, style: n.style, palette: i + 4 });
    if (RESET) continue;
    const at = hoursAgo(n.hoursAgo);
    await up('newsArticle', sid('news', i), {
      slug,
      title: n.title,
      date: at.toISOString().slice(0, 10),
      description: n.description,
      content: `${n.description}\n\nThis is sample copy for local design review. ${PARAGRAPHS[i % PARAGRAPHS.length]}\n\n${PARAGRAPHS[(i + 3) % PARAGRAPHS.length]}`,
      category: n.category,
      tags: [n.category.toLowerCase(), 'sample'],
      featured: Boolean(n.featured),
      featuredAt: n.featured ? at : null,
      sourceTitle: n.title,
      sourceUrl: `https://example.com/news/${i}`,
      sourcePublisher: n.publisher,
      sourceDate: at.toISOString().slice(0, 10),
      image: blogMediaUrl(filename),
      status: 'PUBLISHED',
      origin: 'EDITORIAL',
      publishedAt: at,
      summary: n.description,
      createdAt: at,
    });
    tally('NewsArticle');
  }
  if (RESET) return;
  const storyId = sid('story', 'winter');
  await up('newsStory', storyId, {
    slug: 'sample-winter-science-roundup',
    title: 'Winter science roundup',
    summary: 'Stars, batteries and wetlands: the season\'s most hopeful research, followed as it develops.',
    createdById: userId('noor'),
  });
  tally('NewsStory');
  const arts = await prisma.newsArticle.findMany({ where: { id: { in: [sid('news', 0), sid('news', 3), sid('news', 4)] } }, select: { id: true, slug: true } });
  for (const a of arts) {
    const existing = await prisma.newsStoryArticle.findUnique({ where: { articleSlug: a.slug } });
    if (existing && !existing.id.startsWith(P)) continue;
    await up('newsStoryArticle', sid('storyart', a.id), { storyId, articleSlug: a.slug });
    tally('NewsStoryArticle');
  }
}

// ─── 7. Predictions ──────────────────────────────────────────────────────────

async function seedPredictions(viewer: Viewer | null) {
  for (const [i, m] of PREDICTIONS.entries()) {
    const id = sid('prediction', i);
    const b = 120;
    // LMSR: p(yes) = 1 / (1 + e^((qNo - qYes) / b)); put the whole spread on one side.
    const logit = Math.log(m.pYes / (1 - m.pYes)) * b;
    const resolved = m.status !== 'OPEN';
    await up('prediction', id, {
      title: m.title,
      description: m.description,
      creatorId: userId(m.creator),
      status: m.status,
      b,
      qYes: logit > 0 ? logit : 0,
      qNo: logit < 0 ? -logit : 0,
      volume: m.volume,
      closesAt: daysFromNow(m.closesInDays),
      resolvedAt: resolved ? daysFromNow(m.closesInDays + 1) : null,
      createdAt: hoursAgo(24 * (14 + i)),
    });
    tally('Prediction');
    const traders = [...USERS.map((u) => ({ key: u.key, id: userId(u.key) })), ...(viewer ? [{ key: 'viewer', id: viewer.id }] : [])];
    for (const [k, t] of traders.entries()) {
      if (t.key !== 'viewer' && !chance(`pos-${i}-${t.key}`, 0.6)) continue;
      if (t.key === 'viewer' && i > 2 && i !== 4) continue;
      const yes = (k + i) % 3 !== 0;
      const shares = 20 + ((k * 13 + i * 7) % 80);
      const spent = Math.round(shares * (yes ? m.pYes : 1 - m.pYes));
      const won = resolved && (yes === (m.status === 'RESOLVED_YES'));
      await up('predictionPosition', sid('pos', i, t.key), {
        predictionId: id,
        userId: t.id,
        yesShares: yes ? shares : 0,
        noShares: yes ? 0 : shares,
        spent,
        received: won ? shares : 0,
        settled: resolved,
        lastP: m.pYes,
      });
      tally('PredictionPosition');
    }
    const lines = ['Feels likely, the momentum is real.', 'Taking the other side, too optimistic.', 'Bought a little yes for fun.'];
    for (const [k, body] of lines.entries()) {
      const author = USERS[(i + k * 3) % USERS.length]!.key;
      await up('predictionComment', sid('predcomment', i, k), {
        predictionId: id,
        userId: userId(author),
        body,
        side: k === 1 ? 'no' : 'yes',
        shares: 10 + k * 15,
        createdAt: hoursAgo(20 - k * 3 + i),
      });
      tally('PredictionComment');
    }
  }
}

// ─── 8. Store ────────────────────────────────────────────────────────────────

async function seedStore() {
  for (const [i, p] of PRODUCTS.entries()) {
    const id = sid('product', i);
    await up('listing', id, {
      kind: 'PRODUCT',
      sellerId: userId(p.seller),
      priceCoins: p.price,
      status: 'ACTIVE',
      title: p.title,
      description: p.description,
      deliverable: 'https://example.com/download/sample',
      salesCount: p.sales,
      createdAt: hoursAgo(24 * (10 + i * 3)),
    });
    tally('Listing (PRODUCT)');
    for (const u of USERS) {
      if (u.key === p.seller || !chance(`buy-${i}-${u.key}`, 0.35)) continue;
      await up('listingPurchase', sid('purchase', i, u.key), { listingId: id, buyerId: userId(u.key), pricePaid: p.price, createdAt: hoursAgo(24 * (3 + i)) });
      tally('ListingPurchase');
    }
  }
  for (const [i, [seller, itemId, price]] of COSMETIC_LISTINGS.entries()) {
    const inv = await prisma.userInventory.findUnique({ where: { userId_itemId: { userId: userId(seller), itemId } }, select: { id: true, equipped: true } });
    if (!inv || inv.equipped) continue;
    await up('listing', sid('cosmetic', i), {
      kind: 'COSMETIC',
      sellerId: userId(seller),
      inventoryId: inv.id,
      itemId,
      priceCoins: price,
      status: 'ACTIVE',
      createdAt: hoursAgo(10 + i * 7),
    });
    tally('Listing (COSMETIC)');
  }
  // Two sold listings give the market a price history.
  for (const [i, [seller, buyer, itemId, price]] of ([['wren', 'leo', 'frame.neon', 850], ['leo', 'wren', 'badge.crown', 1400]] as const).entries()) {
    // After a sale the inventory row belongs to the buyer; the listing keeps pointing at it.
    const inv = await prisma.userInventory.upsert({
      where: { userId_itemId: { userId: userId(buyer), itemId } },
      create: { id: sid('inv', buyer, itemId), userId: userId(buyer), itemId, kind: itemKind(itemId), acquiredAt: hoursAgo(48 + i * 30) },
      update: {},
      select: { id: true },
    });
    await up('listing', sid('sold', i), {
      kind: 'COSMETIC',
      sellerId: userId(seller),
      buyerId: userId(buyer),
      inventoryId: inv.id,
      itemId,
      priceCoins: price,
      status: 'SOLD',
      closedAt: hoursAgo(48 + i * 30),
      createdAt: hoursAgo(80 + i * 30),
    });
    tally('Listing (COSMETIC, sold)');
  }
}

// ─── 9. Achievements, wallet, gifts ──────────────────────────────────────────

async function seedEconomy(viewer: Viewer | null) {
  for (const [ui, u] of USERS.entries()) {
    const n = 4 + ((ui * 3) % (ACHIEVEMENTS.length - 4));
    for (const [k, a] of ACHIEVEMENTS.slice(0, n).entries()) {
      await prisma.userAchievement.upsert({
        where: { userId_achievementId: { userId: userId(u.key), achievementId: a } },
        create: { id: sid('ach', u.key, a), userId: userId(u.key), achievementId: a, progress: 1, unlockedAt: hoursAgo(24 * (40 - k * 3)) },
        update: {},
      });
      tally('UserAchievement');
    }
  }

  // Ledger rows: rewards in, tips across, purchases out. Balances are set from
  // the ledger afterwards so `reconcileUser` shows no drift for sample people.
  const txns: { id: string; senderId: string | null; recipientId: string | null; amount: number; type: string; note: string; entityType?: string; h: number }[] = [];
  for (const [ui, u] of USERS.entries()) {
    const me = userId(u.key);
    const other = userId(USERS[(ui + 1) % USERS.length]!.key);
    txns.push(
      { id: sid('txn', u.key, 'welcome'), senderId: null, recipientId: me, amount: 500, type: 'REWARD', note: 'Welcome bonus', entityType: 'onboarding', h: 900 },
      { id: sid('txn', u.key, 'streak7'), senderId: null, recipientId: me, amount: 250, type: 'REWARD', note: '7-day streak bonus', entityType: 'streak', h: 300 },
      { id: sid('txn', u.key, 'quest'), senderId: null, recipientId: me, amount: 120 + ui * 15, type: 'REWARD', note: 'Weekly quest complete', entityType: 'quest', h: 50 },
      { id: sid('txn', u.key, 'wheel'), senderId: null, recipientId: me, amount: 40 + ui * 5, type: 'REWARD', note: 'Daily wheel', entityType: 'wheel', h: 20 },
      { id: sid('txn', u.key, 'tip'), senderId: me, recipientId: other, amount: 25 + ui * 10, type: 'TIP', note: 'Loved your latest post!', entityType: 'rmhark', h: 30 + ui },
      { id: sid('txn', u.key, 'shop'), senderId: me, recipientId: null, amount: 150, type: 'PURCHASE', note: `Bought ${INVENTORY[u.key]![0]}`, entityType: 'shop', h: 200 },
      { id: sid('txn', u.key, 'gift'), senderId: me, recipientId: other, amount: 100, type: 'GIFT', note: 'Happy holidays', entityType: 'gift', h: 10 + ui },
    );
  }
  if (viewer) {
    const v = viewer.id;
    txns.push(
      { id: sid('txn', 'viewer', 'welcome'), senderId: null, recipientId: v, amount: 1500, type: 'REWARD', note: 'Sample coins for design review', entityType: 'sample', h: 72 },
      { id: sid('txn', 'viewer', 'tip-in'), senderId: userId('ada'), recipientId: v, amount: 75, type: 'TIP', note: 'Thanks for the feedback!', entityType: 'rmhark', h: 5 },
      { id: sid('txn', 'viewer', 'tip-out'), senderId: v, recipientId: userId('mika'), amount: 40, type: 'TIP', note: 'Beautiful lighthouse', entityType: 'rmhark', h: 2 },
      { id: sid('txn', 'viewer', 'shop'), senderId: v, recipientId: null, amount: 120, type: 'PURCHASE', note: 'Bought Sixteen-colour palette pack', entityType: 'storefront', h: 26 },
      { id: sid('txn', 'viewer', 'quest'), senderId: null, recipientId: v, amount: 200, type: 'REWARD', note: 'Weekly quest complete', entityType: 'quest', h: 48 },
      { id: sid('txn', 'viewer', 'pledge'), senderId: v, recipientId: null, amount: 50, type: 'PURCHASE', note: 'Pledged to a community goal', entityType: 'community_goal', h: 12 },
    );
  }
  const viewerNetBefore = viewer ? await sampleNet(viewer.id) : 0;
  for (const t of txns) {
    await up('coinTransaction', t.id, {
      senderId: t.senderId,
      recipientId: t.recipientId,
      amount: BigInt(t.amount),
      type: t.type,
      note: t.note,
      entityType: t.entityType ?? null,
      createdAt: hoursAgo(t.h),
    });
    tally('CoinTransaction');
  }
  for (const u of USERS) await setBalanceFromLedger(userId(u.key));
  if (viewer) {
    const delta = (await sampleNet(viewer.id)) - viewerNetBefore;
    if (delta !== 0) {
      await prisma.userProfile.upsert({
        where: { userId: viewer.id },
        create: { userId: viewer.id, coins: BigInt(10 + delta) },
        update: { coins: { increment: BigInt(delta) } },
      });
    }
  }

  // Savings goals.
  const goals: [string, string, string, string | null, number][] = [
    ['ada', 'tablet', 'Neon frame', 'frame.neon', 900],
    ['mika', 'tablet', 'New drawing tablet fund', null, 5000],
    ['priya', 'crown', 'Crown badge', 'badge.crown', 1500],
    ...(viewer ? ([['viewer', 'frame', 'Galaxy banner', 'banner.galaxy', 1200], ['viewer', 'custom', 'Holiday gifts for friends', null, 800]] as [string, string, string, string | null, number][]) : []),
  ];
  for (const [who, key, title, itemId, target] of goals) {
    await up('savingsGoal', sid('savings', who, key), {
      userId: who === 'viewer' ? viewer!.id : userId(who),
      kind: itemId ? 'shop_item' : 'custom',
      itemId,
      title,
      targetCoins: target,
      createdAt: hoursAgo(200),
    });
    tally('SavingsGoal');
  }

  // Community goal pots.
  const pots = [
    { key: 'museum', title: 'Fund a pixel art museum wing', description: 'A permanent gallery for community pixel art, curated monthly.', unlock: 'A new Museum room for community art', target: 20_000, deadline: 20, status: 'OPEN' },
    { key: 'telescope', title: 'Night Sky loaner telescope', description: 'A shared telescope the community can borrow for star parties.', unlock: 'Monthly telescope raffle', target: 8_000, deadline: 9, status: 'OPEN' },
    { key: 'soundtrack', title: 'Commission a site soundtrack', description: 'An original ambient soundtrack for the site, by community musicians.', unlock: 'Background music option in settings', target: 5_000, deadline: -3, status: 'FUNDED' },
  ];
  for (const [i, g] of pots.entries()) {
    const id = sid('cgoal', g.key);
    const pledgers = USERS.filter((u) => chance(`pledge-${g.key}-${u.key}`, 0.7));
    const pledges = pledgers.map((u, k) => ({ userId: userId(u.key), coins: 100 + ((k * 211 + i * 97) % 900) }));
    if (viewer && i === 0) pledges.push({ userId: viewer.id, coins: 50 });
    const raised = g.status === 'FUNDED' ? g.target : pledges.reduce((s, p) => s + p.coins, 0);
    await up('communityGoal', id, {
      title: g.title,
      description: g.description,
      unlock: g.unlock,
      targetCoins: g.target,
      raisedCoins: raised,
      deadline: daysFromNow(g.deadline),
      status: g.status,
      createdById: userId(USERS[i]!.key),
      fundedAt: g.status === 'FUNDED' ? daysFromNow(g.deadline - 2) : null,
      createdAt: hoursAgo(24 * 20),
    });
    tally('CommunityGoal');
    // Pledge ids are autoincrement, so pledges are replaced rather than upserted.
    await prisma.communityGoalPledge.deleteMany({ where: { goalId: id } });
    await prisma.communityGoalPledge.createMany({ data: pledges.map((p) => ({ goalId: id, ...p })) });
    tally('CommunityGoalPledge', pledges.length);
  }

  // Scheduled gifts.
  const gifts: { key: string; from: string; to: string; itemId: string; price: number; message: string; deliverAt: Date; status: string }[] = [
    { key: 'ada-mika', from: userId('ada'), to: userId('mika'), itemId: 'color.rainbow', price: 400, message: 'For the lighthouse!', deliverAt: daysFromNow(10), status: 'SCHEDULED' },
    { key: 'sam-jonas', from: userId('sam'), to: userId('jonas'), itemId: 'badge.x.trophy', price: 300, message: 'For the PB', deliverAt: hoursAgo(30), status: 'DELIVERED' },
  ];
  if (viewer) {
    gifts.push(
      { key: 'viewer-priya', from: viewer.id, to: userId('priya'), itemId: 'badge.heart', price: 150, message: 'Happy reading year!', deliverAt: daysFromNow(11), status: 'SCHEDULED' },
      { key: 'sam-viewer', from: userId('sam'), to: viewer.id, itemId: 'frame.ice', price: 350, message: 'Happy holidays from the farm!', deliverAt: hoursAgo(6), status: 'DELIVERED' },
    );
  }
  for (const g of gifts) {
    await up('scheduledGift', sid('gift', g.key), {
      senderId: g.from,
      recipientId: g.to,
      itemId: g.itemId,
      price: g.price,
      message: g.message,
      deliverAt: g.deliverAt,
      status: g.status,
      deliveredAt: g.status === 'DELIVERED' ? g.deliverAt : null,
      createdAt: hoursAgo(72),
    });
    tally('ScheduledGift');
  }

  for (const [i, [from, to, body]] of GUESTBOOK.entries()) {
    await up('guestbookEntry', sid('guestbook', i), { ownerId: userId(to), authorId: userId(from), body, createdAt: hoursAgo(6 + i * 9) });
    tally('GuestbookEntry');
  }
  for (const [i, [from, to, reason]] of KUDOS.entries()) {
    await up('kudos', sid('kudos', i), { fromId: userId(from), toId: userId(to), reason, createdAt: hoursAgo(12 + i * 11) });
    tally('Kudos');
  }
  if (viewer) {
    await up('kudos', sid('kudos', 'viewer'), { fromId: userId('ada'), toId: viewer.id, reason: 'Gave thoughtful design feedback', createdAt: hoursAgo(3) });
    tally('Kudos');
  }
}

/** Net coins the sample ledger rows move for a user (credits minus debits). */
async function sampleNet(uid: string): Promise<number> {
  const [cr, dr] = await Promise.all([
    prisma.coinTransaction.aggregate({ where: { recipientId: uid, id: { startsWith: P } }, _sum: { amount: true } }),
    prisma.coinTransaction.aggregate({ where: { senderId: uid, id: { startsWith: P } }, _sum: { amount: true } }),
  ]);
  return Number(cr._sum.amount ?? 0) - Number(dr._sum.amount ?? 0);
}

async function setBalanceFromLedger(uid: string) {
  const [cr, dr] = await Promise.all([
    prisma.coinTransaction.aggregate({ where: { recipientId: uid }, _sum: { amount: true } }),
    prisma.coinTransaction.aggregate({ where: { senderId: uid }, _sum: { amount: true } }),
  ]);
  const balance = 10 + Number(cr._sum.amount ?? 0) - Number(dr._sum.amount ?? 0);
  await prisma.userProfile.update({ where: { userId: uid }, data: { coins: BigInt(balance) } });
}

// ─── 10. Notifications and messages ──────────────────────────────────────────

async function seedInbox(viewer: Viewer | null) {
  const handleOf = (key: string) => USERS.find((u) => u.key === key)!.handle;
  const postLink = (i: number) => `/u/${handleOf(POSTS[i]!.author)}/post/${postId(i)}`;
  const notes: { to: string; actor: string | null; type: string; i?: number; preview?: string; notice?: NoticePreview; h: number; read?: boolean; key: string }[] = [];
  for (const [ui, u] of USERS.entries()) {
    const own = POSTS.map((p, i) => ({ p, i })).filter(({ p }) => p.author === u.key);
    const a = USERS[(ui + 1) % USERS.length]!.key;
    const b = USERS[(ui + 3) % USERS.length]!.key;
    const first = own[0]?.i ?? 0;
    notes.push(
      { key: `${u.key}-like`, to: userId(u.key), actor: userId(a), type: 'LIKE', i: first, preview: POSTS[first]!.text.slice(0, 120), h: 0.5 + ui * 0.1 },
      { key: `${u.key}-comment`, to: userId(u.key), actor: userId(b), type: 'COMMENT', i: first, preview: 'This is wonderful, thank you for sharing!', h: 1 + ui * 0.2 },
      { key: `${u.key}-follow`, to: userId(u.key), actor: userId(b), type: 'FOLLOW', preview: '', h: 5 + ui, read: true },
      { key: `${u.key}-repost`, to: userId(u.key), actor: userId(a), type: 'REPOST', i: own[1]?.i ?? first, preview: POSTS[own[1]?.i ?? first]!.text.slice(0, 120), h: 9 + ui, read: true },
    );
  }
  if (viewer) {
    const v = viewer.id;
    notes.push(
      { key: 'viewer-follow-ada', to: v, actor: userId('ada'), type: 'FOLLOW', preview: '', h: 0.3 },
      { key: 'viewer-mention', to: v, actor: userId('mika'), type: 'MENTION', i: 1, preview: `Would love your thoughts on this palette @${viewer.handle ?? 'you'}!`, h: 0.8 },
      { key: 'viewer-like', to: v, actor: userId('sam'), type: 'LIKE', i: 0, preview: POSTS[0]!.text.slice(0, 120), h: 1.5 },
      { key: 'viewer-reply', to: v, actor: userId('priya'), type: 'REPLY', i: 3, preview: 'Agreed, the ending was perfect.', h: 2.5 },
      { key: 'viewer-repost', to: v, actor: userId('noor'), type: 'REPOST', i: 2, preview: POSTS[2]!.text.slice(0, 120), h: 4, read: true },
      { key: 'viewer-follow-sam', to: v, actor: userId('sam'), type: 'FOLLOW', preview: '', h: 7, read: true },
      // A SYSTEM notice is written as a key (lib/__tests__/notice-preview-ratchet.test.ts), as the app writes them.
      { key: 'viewer-system', to: v, actor: null, type: 'SYSTEM', notice: notice('coins-added', { amount: 1500, reason: 'sample data' }), h: 8, read: true },
      { key: 'viewer-comment', to: v, actor: userId('leo'), type: 'COMMENT', i: 4, preview: 'You have to try the miso version next!', h: 20, read: true },
    );
  }
  for (const n of notes) {
    await up('notification', sid('notif', n.key), {
      userId: n.to,
      actorId: n.actor,
      type: n.type,
      entityType: n.i !== undefined ? 'rmhark' : n.type === 'FOLLOW' ? 'user' : 'system',
      entityId: n.i !== undefined ? postId(n.i) : n.actor,
      ...(n.notice ? noticeColumns(n.notice) : { preview: n.preview || null }),
      link: n.i !== undefined ? postLink(n.i) : n.actor ? `/u/${USERS.find((u) => userId(u.key) === n.actor)!.handle}` : '/wallet',
      read: Boolean(n.read),
      createdAt: hoursAgo(n.h),
    });
    tally('Notification');
  }

  // A DM between two sample people, a group chat, and (with a viewer) DMs into
  // the viewer's inbox.
  const dms: { key: string; a: string; b: string; script: [string, string][] }[] = [
    { key: 'ada-mika', a: userId('ada'), b: userId('mika'), script: DM_SCRIPT.map(([w, t]) => [userId(w), t]) },
  ];
  if (viewer) {
    dms.push(
      { key: 'viewer-ada', a: viewer.id, b: userId('ada'), script: [[userId('ada'), 'Hey! Saw your note on the explore layout.'], [viewer.id, 'Thanks! Trying a denser trending list.'], [userId('ada'), 'Love it. The tags read much better now.'], [userId('ada'), 'Coffee chat about the library shelf later?']] },
      { key: 'viewer-mika', a: viewer.id, b: userId('mika'), script: [[userId('mika'), 'Made you a little lighthouse sticker 🗼'], [viewer.id, 'It is perfect, thank you!']] },
    );
  }
  for (const dm of dms) {
    const [p1, p2] = [dm.a, dm.b].sort();
    const dmKey = `${p1}:${p2}`;
    const chatId = sid('chat', dm.key);
    const existing = await prisma.chat.findUnique({ where: { dmKey }, select: { id: true } });
    if (existing && existing.id !== chatId) continue; // a real DM already exists; leave it alone
    const last = hoursAgo(0.2);
    await up('chat', chatId, { kind: 'dm', dmKey, lastMessageAt: last });
    tally('Chat (DM)');
    await up('chatMember', sid('chatmember', dm.key, 1), { chatId, userId: p1, slot: 1, lastReadAt: hoursAgo(3) });
    await up('chatMember', sid('chatmember', dm.key, 2), { chatId, userId: p2, slot: 2, lastReadAt: hoursAgo(3) });
    for (const [k, [from, text]] of dm.script.entries()) {
      await up('chatMessage', sid('msg', dm.key, k), { chatId, senderId: from, content: text, createdAt: hoursAgo(2 - k * 0.3), read: k < dm.script.length - 1 });
      tally('ChatMessage');
    }
  }
  const groupId = sid('chat', 'group-makers');
  await up('chat', groupId, { kind: 'group', name: 'Makers Corner', ownerId: userId('sam'), lastMessageAt: hoursAgo(1) });
  tally('Chat (group)');
  const groupMembers = ['sam', 'ada', 'mika', 'leo', ...(viewer ? ['viewer'] : [])];
  for (const m of groupMembers) {
    await up('chatMember', sid('chatmember', 'group', m), { chatId: groupId, userId: m === 'viewer' ? viewer!.id : userId(m), role: m === 'sam' ? 'owner' : 'member', lastReadAt: hoursAgo(4) });
  }
  const groupScript: [string, string][] = [['sam', 'Build night Friday? I will bring the frogs.'], ['leo', 'I will bring cookies.'], ['mika', 'I will bring stickers.'], ['ada', 'I will bring a synth that sounds like a frog.']];
  for (const [k, [m, text]] of groupScript.entries()) {
    await up('chatMessage', sid('msg', 'group', k), { chatId: groupId, senderId: userId(m), content: text, createdAt: hoursAgo(3 - k * 0.5) });
    tally('ChatMessage');
  }
}

// ─── 11. Creations (vibe gallery on /create) ─────────────────────────────────

async function seedVibes() {
  for (const v of VIBES) {
    await storeImage(vibeThumbKey(v.slug), { seed: v.slug, width: 640, height: 400, style: 'blobs' }, 'webp');
    if (RESET) continue;
    const html = `<!doctype html><html><head><meta charset="utf-8"><title>${v.title}</title><style>body{margin:0;height:100vh;display:grid;place-items:center;font-family:system-ui;background:linear-gradient(135deg,hsl(${v.hue} 70% 20%),hsl(${(v.hue + 60) % 360} 70% 45%));color:#fff}h1{font-size:3rem}</style></head><body><h1>${v.title}</h1></body></html>`;
    await up('vibePage', sid('vibe', v.slug), {
      slug: v.slug,
      prompt: v.prompt,
      title: v.title,
      description: v.prompt,
      html,
      status: 'ready',
      thumbnailUrl: vibeThumbUrl(v.slug, 1),
      thumbnailStale: false,
      conversationHistory: [],
      ownerId: userId(v.owner),
      kind: 'page',
    });
    tally('VibePage');
  }
}

// ─── 12. The viewer's own corner ─────────────────────────────────────────────

async function seedViewer(viewer: Viewer) {
  const v = viewer.id;
  for (const k of ['ada', 'mika', 'priya', 'noor', 'sam']) {
    await up('follow', sid('follow', 'viewer', k), { followerId: v, followingId: userId(k) });
    tally('Follow');
  }
  for (const k of ['ada', 'mika', 'sam']) {
    await up('follow', sid('follow', k, 'viewer'), { followerId: userId(k), followingId: v });
    tally('Follow');
  }
  for (const slug of ['pixel-artists', 'book-club', 'night-sky']) {
    const existing = await prisma.communityMember.findUnique({ where: { communityId_userId: { communityId: communityId(slug), userId: v } } });
    if (existing && !existing.id.startsWith(P)) continue;
    await up('communityMember', sid('cm', slug, 'viewer'), { communityId: communityId(slug), userId: v, role: 'MEMBER' });
    tally('CommunityMember');
  }
  for (const i of [0, 1, 2, 5, 8]) {
    await up('rMHarkLike', sid('like', i, 'viewer'), { rmheetId: postId(i), userId: v });
    tally('RMHarkLike');
  }
  for (const i of [1, 2]) {
    await up('rsvp', sid('rsvp', i, 'viewer'), { eventId: sid('event', i), userId: v, status: 'going', occurrenceAt: WHOLE_EVENT });
    tally('Rsvp');
  }
  const books = await prisma.libraryDocument.findMany({ where: { id: { startsWith: sid('book') } }, select: { id: true, slug: true, title: true, pages: true } });
  const byId = new Map(books.map((b) => [b.id, b]));
  for (const [b, shelf] of [[0, 'read'], [1, 'reading'], [3, 'reading'], [8, 'want'], [10, 'want']] as const) {
    const doc = byId.get(bookId(b));
    if (!doc) continue;
    const existing = await prisma.readingShelfEntry.findUnique({ where: { userId_docSlug: { userId: v, docSlug: doc.slug } } });
    if (existing && !existing.id.startsWith(P)) continue;
    await up('readingShelfEntry', sid('shelf', 'viewer', b), { userId: v, docSlug: doc.slug, title: doc.title, shelf, pages: doc.pages, finishedAt: shelf === 'read' ? hoursAgo(50) : null });
    tally('ReadingShelfEntry');
  }
  const year = new Date(NOW).getFullYear();
  const goal = await prisma.readingGoal.findUnique({ where: { userId_year: { userId: v, year } } });
  if (!goal || goal.id.startsWith(P)) {
    await up('readingGoal', sid('rgoal', 'viewer'), { userId: v, year, unit: 'books', target: 24 });
    tally('ReadingGoal');
  }
  const day = (d: number) => new Date(NOW - d * DAY).toISOString().slice(0, 10);
  for (let d = 0; d < 10; d++) {
    const doc = byId.get(bookId(d % 2 ? 1 : 3));
    if (!doc) continue;
    await prisma.readingTimeDay.upsert({
      where: { userId_day_docKind_docKey: { userId: v, day: day(d), docKind: 'library', docKey: doc.slug } },
      create: { userId: v, day: day(d), docKind: 'library', docKey: doc.slug, seconds: 600 + ((d * 431) % 1800) },
      update: {},
    });
    tally('ReadingTimeDay');
  }
  await up('playlist', sid('playlist', 'viewer'), { userId: v, name: 'Focus mix (sample)', kind: 'video', itemCount: 4 });
  tally('Playlist');
  for (let k = 0; k < 4; k++) {
    await up('playlistItem', sid('plitem', 'viewer', k), {
      playlistId: sid('playlist', 'viewer'),
      position: k,
      externalId: `sample-${k}`,
      title: ['Rain on a harbour, 1 hour', 'Lo-fi pixel beats', 'Modular ambient session', 'Night sky timelapse'][k]!,
      subtitle: ['Wren Calloway', 'Mika Tanaka', 'Ada Okafor', 'Noor Haddad'][k],
      durationMs: [3_600_000, 1_800_000, 2_700_000, 600_000][k],
    });
    tally('PlaylistItem');
  }
  for (const [k, a] of ACHIEVEMENTS.slice(0, 5).entries()) {
    const existing = await prisma.userAchievement.findUnique({ where: { userId_achievementId: { userId: v, achievementId: a } } });
    if (existing) continue;
    await up('userAchievement', sid('ach', 'viewer', a), { userId: v, achievementId: a, progress: 1, unlockedAt: hoursAgo(24 * (10 - k)) });
    tally('UserAchievement');
  }
}

// ─── Counters ────────────────────────────────────────────────────────────────

async function recount(viewer: Viewer | null) {
  const like = `${P}%`;
  await prisma.$executeRawUnsafe(
    `UPDATE rmheet r SET
       "likeCount" = (SELECT count(*) FROM rmheet_like l WHERE l."rmheetId" = r.id),
       "commentCount" = (SELECT count(*) FROM rmheet_comment c WHERE c."rmheetId" = r.id AND c."deletedAt" IS NULL),
       "repostCount" = (SELECT count(*) FROM rmheet_repost x WHERE x."rmheetId" = r.id)
                     + (SELECT count(*) FROM rmheet q WHERE q."originalId" = r.id AND q."deletedAt" IS NULL)
     WHERE r.id LIKE $1`,
    like,
  );
  await prisma.$executeRawUnsafe(
    `UPDATE rmheet_comment c SET "replyCount" = (SELECT count(*) FROM rmheet_comment d WHERE d."parentId" = c.id) WHERE c.id LIKE $1`,
    like,
  );
  await prisma.$executeRawUnsafe(
    `UPDATE rmheet_poll_option o SET "voteCount" = (SELECT count(*) FROM rmheet_poll_vote v WHERE v."optionId" = o.id) WHERE o.id LIKE $1`,
    like,
  );
  const ids = [...USERS.map((u) => userId(u.key)), ...(viewer ? [viewer.id] : [])];
  await prisma.$executeRawUnsafe(
    `UPDATE "user" u SET
       "followerCount" = (SELECT count(*) FROM follow f WHERE f."followingId" = u.id),
       "followingCount" = (SELECT count(*) FROM follow f WHERE f."followerId" = u.id),
       "postCount" = (SELECT count(*) FROM rmheet r WHERE r."userId" = u.id AND r."deletedAt" IS NULL)
     WHERE u.id = ANY($1::text[])`,
    ids,
  );
  await prisma.$executeRawUnsafe(
    `UPDATE community c SET
       "memberCount" = (SELECT count(*) FROM community_member m WHERE m."communityId" = c.id),
       "postCount" = (SELECT count(*) FROM rmheet r WHERE r."communityId" = c.id AND r."deletedAt" IS NULL)
     WHERE c.id LIKE $1`,
    like,
  );
  await recountHashtags();
}

async function recountHashtags() {
  const tags = [...new Set(POSTS.flatMap((p) => extractHashtags(p.text)))];
  await prisma.$executeRawUnsafe(
    `UPDATE hashtag h SET "postCount" = (
       SELECT count(*) FROM post_hashtag ph JOIN rmheet r ON r.id = ph."rmheetId"
       WHERE ph."hashtagId" = h.id AND r."deletedAt" IS NULL)
     WHERE h.tag = ANY($1::text[])`,
    tags,
  );
  // A tag no post links any more is what the app would never have created.
  await prisma.$executeRawUnsafe(
    `DELETE FROM hashtag h WHERE h.tag = ANY($1::text[]) AND NOT EXISTS (SELECT 1 FROM post_hashtag ph WHERE ph."hashtagId" = h.id)`,
    tags,
  );
}

// ─── Reset ───────────────────────────────────────────────────────────────────

/** Child-first, so nothing is left pointing at a deleted parent. */
const RESET_ORDER = [
  'notification', 'chatMessage', 'chatMember', 'chat',
  'kudos', 'guestbookEntry', 'scheduledGift', 'communityGoal', 'savingsGoal', 'coinTransaction',
  'userAchievement', 'listingPurchase', 'listing', 'userInventory',
  'predictionComment', 'predictionPosition', 'prediction',
  'newsStoryArticle', 'newsStory', 'newsArticle', 'blogPost',
  'rsvp', 'event',
  'readingShelfEntry', 'readingGoal', 'playlistItem', 'playlist',
  'albumSlide', 'album', 'libraryCollectionItem', 'libraryCollection', 'libraryDocument',
  'rMHarkReaction', 'rMHarkRepost', 'rMHarkLike', 'rMHarkComment', 'rMHarkPollVote', 'rMHarkPollOption', 'rMHarkPoll',
  'media', 'rMHark', 'communityMember', 'community', 'follow', 'vibePage', 'userProfile', 'user',
];

async function reset(viewer: Viewer | null) {
  const viewerNet = viewer ? await sampleNet(viewer.id) : 0;
  // Viewer reading-time rows have composite keys; they are only ever written for sample books.
  if (viewer) {
    const slugs = await prisma.libraryDocument.findMany({ where: { id: { startsWith: sid('book') } }, select: { slug: true } });
    await prisma.readingTimeDay.deleteMany({ where: { userId: viewer.id, docKey: { in: slugs.map((s) => s.slug) } } });
  }
  for (const model of RESET_ORDER) {
    const { count } = await db[model].deleteMany({ where: { id: { startsWith: P } } });
    if (count) tally(`deleted ${model}`, count);
  }
  await recountHashtags();
  if (viewer) {
    if (viewerNet !== 0) {
      await prisma.userProfile.updateMany({ where: { userId: viewer.id }, data: { coins: { decrement: BigInt(viewerNet) } } });
    }
    await prisma.$executeRawUnsafe(
      `UPDATE "user" u SET
         "followerCount" = (SELECT count(*) FROM follow f WHERE f."followingId" = u.id),
         "followingCount" = (SELECT count(*) FROM follow f WHERE f."followerId" = u.id)
       WHERE u.id = $1`,
      viewer.id,
    );
  }
  // Re-derive every key (rendering is skipped under --reset) and remove the objects.
  await seedUsers();
  await seedPosts();
  await seedLibrary();
  await seedArticles();
  await seedVibes();
  for (const key of storedKeys) {
    await deleteObject(key).catch(() => {});
  }
  tally('deleted storage objects', storedKeys.length);
}

// ─── Main ────────────────────────────────────────────────────────────────────

async function main() {
  assertLocalDatabase();
  const viewer = await resolveViewer();
  const started = Date.now();

  if (RESET) {
    await reset(viewer);
  } else {
    const step = async (label: string, fn: () => Promise<void>) => {
      const t = Date.now();
      await fn();
      console.log(`[seed-sample] ${label} (${((Date.now() - t) / 1000).toFixed(1)}s)`);
    };
    await step('people', seedUsers);
    await step('communities', seedCommunities);
    await step('feed', seedPosts);
    await step('library', seedLibrary);
    await step('events', seedEvents);
    await step('blog + news', seedArticles);
    await step('predictions', () => seedPredictions(viewer));
    await step('store', seedStore);
    await step('economy', () => seedEconomy(viewer));
    await step('inbox', () => seedInbox(viewer));
    await step('creations', seedVibes);
    if (viewer) await step(`viewer @${viewer.handle ?? viewer.id}`, () => seedViewer(viewer));
    await step('counters', () => recount(viewer));
  }

  console.log(`\n[seed-sample] ${RESET ? 'reset' : 'seeded'} in ${((Date.now() - started) / 1000).toFixed(1)}s`);
  for (const [k, n] of Object.entries(counts).sort()) console.log(`  ${k.padEnd(34)} ${n}`);
  if (!RESET && !viewer) {
    console.log('\n  Tip: sign up locally, then re-run with --viewer=<your handle> to fill your own wallet, inbox and DMs.');
  }
}

main()
  .catch((err) => {
    console.error(err);
    process.exitCode = 1;
  })
  .finally(() => prisma.$disconnect());
