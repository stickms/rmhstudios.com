/** Developer API endpoints: articles, the library and builds. */
import { PAGE_PARAMS, AUTHOR_OBJECT } from './shared';
import type { ApiEndpoint } from './types';

export const CONTENT_ENDPOINTS: ApiEndpoint[] = [
  // ─── Content ─────────────────────────────────────────────────────────────
  {
    method: 'GET',
    path: '/api/v1/builds',
    operationId: 'listBuilds',
    group: 'Content',
    scope: 'read:builds',
    paginated: true,
    summary: 'List public builds',
    description: 'The public builds marketplace, newest first.',
    params: [
      {
        name: 'category',
        in: 'query',
        type: 'string',
        description: 'Filter by category slug.',
      },
      ...PAGE_PARAMS,
    ],
    responseExample: {
      data: [
        {
          slug: 'my-build',
          title: 'My Build',
          description: '…',
          author: AUTHOR_OBJECT,
          technologies: ['react'],
          price: null,
          metrics: {
            likes: 4,
            comments: 1,
            views: 90,
          },
          publishedAt: '2026-06-01T00:00:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/builds/{slug}',
    operationId: 'getBuild',
    group: 'Content',
    scope: 'read:builds',
    summary: 'Get a build',
    description:
      'A single public build, including its readme, its cover description (`thumbnailAlt`), its described `screenshots` in order (up to 8) and its latest releases (up to 20, newest first). A paid build (`price` above 0) that the key owner did not make and has not unlocked on RMH Studios comes back with `locked: true` and `readme`, `repoUrl` and `demoUrl` null; `unlocked` is true when they can read them. `versions` is deprecated: it carries the same releases without `commitHash`; read `releases` instead.',
    params: [
      {
        name: 'slug',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The build slug.',
      },
    ],
    responseExample: {
      slug: 'my-build',
      title: 'My Build',
      description: '…',
      readme: '# My Build',
      repoUrl: null,
      demoUrl: null,
      locked: false,
      unlocked: true,
      thumbnailAlt: null,
      screenshots: [
        {
          url: 'https://rmhstudios.com/api/image/example.webp',
          width: 1280,
          height: 720,
          description: 'The title screen with the level list open.',
        },
      ],
      author: AUTHOR_OBJECT,
      technologies: ['react'],
      metrics: {
        likes: 4,
        comments: 1,
        views: 90,
      },
      versions: [
        {
          version: '1.1',
          changelog: 'Faster loading.',
          createdAt: '2026-11-20T12:00:00.000Z',
        },
      ],
      releases: [
        {
          version: '1.1',
          changelog: 'Faster loading.',
          commitHash: '3f2a9c1',
          createdAt: '2026-11-20T12:00:00.000Z',
        },
      ],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/blog',
    operationId: 'listBlog',
    group: 'Content',
    scope: 'read:content',
    paginated: true,
    params: PAGE_PARAMS,
    summary: 'List blog posts',
    description: 'RMH Studios devlog posts, newest first.',
    responseExample: {
      data: [
        {
          slug: 'hello',
          title: 'Hello',
          description: '…',
          date: '2026-06-01',
          tags: ['news'],
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/blog/{slug}',
    operationId: 'getBlogPost',
    group: 'Content',
    scope: 'read:content',
    summary: 'Get a blog post',
    description: 'A single blog post, including markdown content.',
    params: [
      {
        name: 'slug',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post slug.',
      },
    ],
    responseExample: {
      slug: 'hello',
      title: 'Hello',
      description: '…',
      date: '2026-06-01',
      tags: ['news'],
      content: '# Hello',
    },
  },
  {
    method: 'GET',
    path: '/api/v1/news',
    operationId: 'listNews',
    group: 'Content',
    scope: 'read:content',
    paginated: true,
    summary: 'List news articles',
    description: 'Published news articles, newest first.',
    params: [
      {
        name: 'category',
        in: 'query',
        type: 'string',
        description: 'Filter by category.',
      },
      ...PAGE_PARAMS,
    ],
    responseExample: {
      data: [
        {
          slug: 'big-news',
          title: 'Big News',
          description: '…',
          date: '2026-06-01',
          category: 'updates',
          featured: false,
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/news/{slug}',
    operationId: 'getNewsArticle',
    group: 'Content',
    scope: 'read:content',
    summary: 'Get a news article',
    description: 'A single published news article.',
    params: [
      {
        name: 'slug',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The article slug.',
      },
    ],
    responseExample: {
      slug: 'big-news',
      title: 'Big News',
      description: '…',
      date: '2026-06-01',
      category: 'updates',
      content: '…',
      source: {
        title: '…',
        url: 'https://…',
        publisher: '…',
      },
    },
  },
  {
    method: 'GET',
    path: '/api/v1/leaderboards/{game}',
    operationId: 'getLeaderboard',
    group: 'Content',
    scope: 'read:leaderboards',
    paginated: true,
    summary: 'Get a game leaderboard',
    description: 'Top scores for a game. Supported games are listed in the response of an unknown game (400).',
    params: [
      {
        name: 'game',
        in: 'path',
        required: true,
        type: 'string',
        description:
          'Game key, e.g. `vega`, `void-breaker`, `signal-forge`, `neon-driftway`, `laundry`, `synapse-storm`.',
      },
      {
        name: 'limit',
        in: 'query',
        type: 'integer',
        description: 'Page size, 1–100 (default 25).',
      },
    ],
    responseExample: {
      game: 'vega',
      metric: 'highScore',
      data: [
        {
          rank: 1,
          username: 'ada',
          score: 99999,
          gamesPlayed: 12,
        },
      ],
    },
  },
];
