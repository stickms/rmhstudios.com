// What the comparison reads: every row a feed or a sitemap must show or must not. For an empty database. See run.sh.
import { db } from '@/lib/db.server';

const t = (days: number, ms = 0) => new Date(Date.UTC(2026, 0, 1) + days * 86_400_000 + ms);
const odd = `Tag <b> & "q" 'a' ]]> \u0001\u000b\ud7ff end`;
const long = 'word  \n\t\u00a0'.repeat(30) + 'x'.repeat(380) + '😀'.repeat(40);

void (async () => {
  const user = (id: string, extra: object = {}) =>
    db.user.create({ data: { id, handle: id, name: `${id} <&> name`, email: `${id}@x.test`, postCount: 3, ...extra } as never });
  await user('alice', { followerCount: 20 });
  await user('noname', { name: null });
  await user('banned', { bannedUntil: new Date(Date.UTC(2030, 0, 1)) });
  await user('lapsed', { bannedUntil: t(0) });
  await user('leaving', { deletionScheduledAt: t(400) });
  await user('botty', { isBot: true });
  await user('cbanned');
  await user('timedout');
  await user('empty', { postCount: 0 });

  const community = (id: string, extra: object = {}) =>
    db.community.create({ data: { id, slug: id, name: `${id} & co`, createdById: 'alice', createdAt: t(5), ...extra } as never });
  await community('open', { description: '  About <us>  ' });
  await community('blank', { description: '   ', createdAt: t(6) });
  await community('secret', { isPrivate: true });
  await community('delisted', { delistedAt: t(9) });
  await db.communityBan.create({ data: { communityId: 'open', userId: 'cbanned', kind: 'ban' } as never });
  await db.communityBan.create({ data: { communityId: 'open', userId: 'timedout', kind: 'timeout', endsAt: t(900) } as never });
  await db.communityBan.create({ data: { communityId: 'open', userId: 'alice', kind: 'ban', liftedAt: t(1) } as never });

  await db.hashtag.create({ data: { id: 'h1', tag: 'rust' } as never });
  let n = 0;
  const post = async (id: string, userId: string, extra: Record<string, unknown> = {}, tagged = true) => {
    n += 1;
    await db.rMHark.create({ data: { id, userId, content: `post ${id} ${odd}`, createdAt: t(10, n), updatedAt: t(11, n), ...extra } as never });
    if (tagged) await db.postHashtag.create({ data: { hashtagId: 'h1', rmheetId: id } as never });
  };
  await post('p_public', 'alice');
  await post('p_long', 'alice', { content: long });
  await post('p_blank', 'alice', { content: '   ' });
  await post('p_warned', 'alice', { contentWarning: ' Spoilers <&> ' });
  await post('p_followers', 'alice', { audience: 'FOLLOWERS' });
  await post('p_deleted', 'alice', { deletedAt: t(12) });
  await post('p_paid', 'alice', { unlockPrice: 5 });
  await post('p_free', 'alice', { unlockPrice: 0 });
  await post('p_repost', 'alice', { originalId: 'p_public' });
  await post('p_noname', 'noname');
  await post('p_banned', 'banned');
  await post('p_leaving', 'leaving');
  await post('p_bot', 'botty');
  for (const who of ['alice', 'banned', 'lapsed', 'leaving', 'cbanned', 'timedout']) {
    await post(`c_${who}`, who, { communityId: 'open' });
  }
  await post('c_secret', 'alice', { communityId: 'secret' });
  await post('c_poll', 'alice', { communityId: 'open', content: '' });
  await db.rMHarkPoll.create({ data: { id: 'poll1', rmheetId: 'c_poll', question: 'Which? <&>', closesAt: t(900), correctOptionId: 'o2' } as never });
  await db.rMHarkPollOption.create({ data: { id: 'o2', pollId: 'poll1', text: 'second', position: 1 } as never });
  await db.rMHarkPollOption.create({ data: { id: 'o1', pollId: 'poll1', text: 'first', position: 0 } as never });

  const build = (id: string, extra: object = {}) =>
    db.userBuild.create({ data: { id, slug: id, userId: 'alice', title: `${id} <T>`, description: 'd', visibility: 'PUBLIC', publishedAt: t(3), updatedAt: t(20), ...extra } as never });
  await build('shown');
  await build('unlisted', { visibility: 'UNLISTED', updatedAt: t(21) });
  await build('hidden', { visibility: 'PRIVATE', updatedAt: t(22) });
  await build('unpublished', { publishedAt: null, updatedAt: t(23) });
  await build('ofbanned', { userId: 'banned', updatedAt: t(24) });
  await build('ofleaving', { userId: 'leaving', updatedAt: t(25) });
  await db.buildVersion.create({ data: { id: 'v1', buildId: 'shown', version: '1.0', changelog: '## New\n![shot](/a.png) [link](http://x) **bold** `code`\r\n### Two __u__ ]]> &', createdAt: t(30) } as never });
  await db.buildVersion.create({ data: { id: 'v2', buildId: 'shown', version: '1.1', changelog: null, createdAt: t(31) } as never });

  const blog = (slug: string, extra: object = {}) =>
    db.blogPost.create({ data: { slug, title: `${slug} <&>`, date: '2026-02-03', description: odd, content: 'c', tags: ['a&b', ''], status: 'published', publishedAt: t(2), updatedAt: t(40), ...extra } as never });
  await blog('live', { image: '/img.png' });
  await blog('live2', { date: '2026-03-04T05:06:07.000Z', image: 'https://cdn.test/a.png', tags: [], updatedAt: t(41) });
  await blog('draft', { status: 'draft' });
  await blog('future', { publishedAt: new Date(Date.UTC(2031, 0, 1)) });
  await blog('newsroom', { newsroomOnly: true, business: 'rmh-pmc' });

  const news = (slug: string, extra: object = {}) =>
    db.newsArticle.create({ data: { id: slug, slug, title: `${slug} & news`, date: '2026-04-05', description: 'd <&>', content: 'c', category: 'tech', sourceTitle: 's', sourceUrl: 'u', sourcePublisher: 'p', status: 'PUBLISHED', origin: 'EDITORIAL', publishedAt: t(50), updatedAt: t(51), ...extra } as never });
  await news('ed');
  await news('wire', { origin: 'WIRE', title: 'apple', image: '/w.png', publishedAt: t(52) });
  await news('same-b', { title: 'Banana', publishedAt: t(53), updatedAt: t(52) });
  await news('same-a', { title: 'éclair', publishedAt: t(54), updatedAt: t(53) });
  await news('old', { title: 'zed', date: '2026-01-02', publishedAt: t(1), updatedAt: t(54) });
  await news('hiddenish', { status: 'STAGING' });
  await db.newsStory.create({ data: { id: 's1', slug: 'story', title: 'Story <&>', summary: '' } as never });
  for (const [i, slug] of ['ed', 'wire', 'same-b', 'same-a', 'old', 'hiddenish'].entries()) {
    await db.newsStoryArticle.create({ data: { id: `sa${i}`, storyId: 's1', articleSlug: slug } as never });
  }

  await db.gamePatchNote.create({ data: { id: 'n1', gameId: process.argv[2], version: '1.0', title: 'First <&>', body: odd, createdAt: t(60) } as never });
  await db.gamePatchNote.create({ data: { id: 'n2', gameId: process.argv[2], version: '1.1', title: 'Second', body: 'b', createdAt: t(61) } as never });

  await db.libraryDocument.create({ data: { slug: 'doc', title: 't', description: 'd', pages: 1, pdfKey: 'k', sizeBytes: 1, createdAt: t(70) } as never });
  await db.libraryDocument.create({ data: { slug: 'doc-hidden', title: 't', description: 'd', pages: 1, pdfKey: 'k', sizeBytes: 1, hidden: true } as never });
  await db.libraryDocument.create({ data: { slug: 'doc-reported', title: 't', description: 'd', pages: 1, pdfKey: 'k', sizeBytes: 1, reported: true } as never });
  await db.album.create({ data: { slug: 'album', title: 't', description: 'd', updatedAt: t(71) } as never });
  await db.gameGuide.create({ data: { id: 'g1', authorId: 'alice', gameId: 'x', title: 't', body: 'b', published: true, updatedAt: t(72) } as never });
  await db.gameGuide.create({ data: { id: 'g2', authorId: 'alice', gameId: 'x', title: 't', body: 'b', published: false } as never });
  await db.gameGuide.create({ data: { id: 'g3', authorId: 'alice', gameId: 'x', title: 't', body: 'b', published: true, moderatedAt: t(1) } as never });
  for (const c of ['open', 'secret', 'delisted']) {
    await db.communityPage.create({ data: { id: `w_${c}`, communityId: c, slug: `page-${c}`, title: 't', body: 'b', updatedAt: t(73) } as never });
  }
  await db.vibePage.create({ data: { slug: 'vibe', prompt: 'p', html: 'h', conversationHistory: [], status: 'ready', updatedAt: t(74) } as never });
  await db.vibePage.create({ data: { slug: 'vibe-wip', prompt: 'p', html: 'h', conversationHistory: [], status: 'generating' } as never });
  for (const isPublic of [true, false]) {
    const k = isPublic ? 'pub' : 'priv';
    await db.aiPersona.create({ data: { id: `persona-${k}`, ownerId: 'alice', name: 'n', systemPrompt: 's', isPublic, updatedAt: t(75) } as never });
    await db.flashcardDeck.create({ data: { id: `deck-${k}`, userId: 'alice', title: 't', isPublic, updatedAt: t(76) } as never });
  }
  for (const visibility of ['public', 'private']) {
    await db.tournament.create({ data: { id: `cup-${visibility}`, name: 'n', gameId: 'x', createdById: 'alice', visibility, updatedAt: t(77) } as never });
  }
  for (const status of ['ACTIVE', 'SOLD', 'RENTED']) {
    await db.homeListing.create({ data: { id: `home-${status}`, status, listingType: 'RENT', propertyType: 'APARTMENT', title: 't', description: 'd', priceCents: 1, beds: 1, baths: 1, city: 'c', state: 's', lat: 0, lng: 0, updatedAt: t(78) } as never });
  }
  await db.ladderCompany.create({ data: { id: 'co', name: 'n', normalizedName: 'n', industry: 'i', firmType: 'f', priorityLevel: 1 } as never });
  await db.ladderCompany.create({ data: { id: 'co-off', name: 'm', normalizedName: 'm', industry: 'i', firmType: 'f', priorityLevel: 1, enabled: false } as never });
  const job = async (id: string, verification: string[], extra: object = {}) => {
    await db.ladderJob.create({ data: { id, companyId: 'co', title: 't', normalizedTitle: 't', sourcePlatform: 'greenhouse', sourceUrl: 'u', originalPostingUrl: id, dedupeHash: id, status: 'active', earlyCareerClassification: 'yes', discoveredAt: t(80), ...extra } as never });
    for (const [i, status] of verification.entries()) {
      await db.ladderVerification.create({ data: { jobId: id, status, confidence: 1, evidence: 'e', checkedAt: t(81 + i) } as never });
    }
  };
  await job('j-ok', ['verified_active'], { lastVerifiedAt: t(90) });
  await job('j-probable', ['unverified', 'verified_probable'], { lastCheckedAt: t(91) });
  await job('j-gone', ['verified_active', 'unverified'], { lastVerifiedAt: t(92) });
  await job('j-never', []);
  await job('j-closed', ['verified_active'], { status: 'expired' });
  await job('j-off', ['verified_active'], { companyId: 'co-off' });
  await job('j-own', ['verified_active'], { ownerId: 'alice' });
  await db.medSchool.create({ data: { slug: 'zeta', name: 'n', shortName: 's', degree: 'MD', city: 'c', state: 's', country: 'US', updatedAt: t(95) } as never });
  await db.medSchool.create({ data: { slug: 'alpha', name: 'n', shortName: 's', degree: 'DO', city: 'c', state: 's', country: 'US', updatedAt: t(96) } as never });
  await db.medSchool.create({ data: { slug: 'closed', name: 'n', shortName: 's', degree: 'DO', city: 'c', state: 's', country: 'US', active: false } as never });
  console.log('seeded');
  process.exit(0);
})().catch((e) => { console.error(String(e.message ?? e).slice(0, 1500), e.cause?.message ?? ''); process.exit(1); });
