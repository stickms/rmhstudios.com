/** Developer API endpoints: communities. */
import { PAGE_PARAMS, QUIET_COUNTS_NOTE, AUTHOR_OBJECT } from './shared';
import type { ApiEndpoint } from './types';

export const COMMUNITIES_ENDPOINTS: ApiEndpoint[] = [
  // s07-11 api-communities
  {
    method: 'GET',
    path: '/api/v1/me/communities',
    operationId: 'listMyCommunities',
    group: 'Communities',
    scope: 'read:communities',
    summary: 'List your communities',
    description:
      'The communities you belong to, newest membership first, with your role and the day you joined. Joining and leaving stay on the site.',
    paginated: true,
    params: PAGE_PARAMS,
    responseExample: {
      data: [
        {
          id: 'clcommunity1',
          slug: 'retro-gamers',
          name: 'Retro Gamers',
          icon: '🎮',
          isPrivate: false,
          memberCount: 128,
          role: 'MEMBER',
          joinedAt: '2026-10-01T12:00:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/communities/{slug}',
    operationId: 'getCommunity',
    group: 'Communities',
    scope: 'read:communities',
    summary: 'Get a community',
    description:
      'A community you can see: its description, member count, privacy, posting requirements, flairs and whether you are a member (`role` is `null` when you are not). A private community you are not a member of is a 404. Member lists are not exposed.',
    params: [{ name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true }],
    responseExample: {
      id: 'clcommunity1',
      slug: 'retro-gamers',
      name: 'Retro Gamers',
      description: 'Talk about the old ones.',
      icon: '🎮',
      color: '#4455aa',
      isPrivate: false,
      memberCount: 128,
      createdAt: '2026-09-01T12:00:00.000Z',
      isMember: true,
      role: 'MEMBER',
      posting: {
        verification: { level: 'none', value: 0 },
        flairRequired: false,
        requireImageAlt: false,
      },
      flairs: [{ id: 'clflair1', name: 'Discussion', color: 'accent' }],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/communities/{slug}/rules',
    operationId: 'getCommunityRules',
    group: 'Communities',
    scope: 'read:communities',
    summary: "Get a community's rules",
    description:
      'The rules as the site shows them, in order (`position` starts at 1). Same visibility as `GET /communities/{slug}`.',
    params: [{ name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true }],
    responseExample: {
      data: [{ id: 'clrule1', position: 1, title: 'Be kind', description: 'No harassment.' }],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/communities/{slug}/posts',
    operationId: 'listCommunityPosts',
    group: 'Communities',
    scope: 'read:communities',
    summary: "List a community's posts",
    description:
      'The community feed as the site returns it to you, newest first: the same visibility, removed and held posts left out, and quiet counts. Paginate with the opaque `nextCursor`. ' +
      QUIET_COUNTS_NOTE,
    paginated: true,
    params: [
      { name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true },
      ...PAGE_PARAMS,
      { name: 'flair', in: 'query', type: 'string', description: 'Only posts with this flair id.' },
    ],
    responseExample: {
      data: [
        {
          id: 'ck_post123',
          content: 'What is everyone playing this week?',
          imageUrls: [],
          imageAlts: [],
          gifUrl: null,
          gifAlt: null,
          sensitive: false,
          contentWarning: null,
          pinnedReplyId: null,
          pinned: false,
          createdAt: '2026-11-20T10:00:00.000Z',
          author: AUTHOR_OBJECT,
          metrics: { likes: 3, comments: 1, reposts: 0, views: 42 },
          flair: { id: 'clflair1', name: 'Discussion', color: 'accent' },
        },
      ],
      nextCursor: null,
    },
  },
];
