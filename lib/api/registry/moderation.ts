/** Developer API endpoints: community moderation. */
import { PAGE_PARAMS, AUTHOR_OBJECT } from './shared';
import type { ApiEndpoint } from './types';

export const MODERATION_ENDPOINTS: ApiEndpoint[] = [
  // s10-13 api-moderation
  {
    method: 'GET',
    path: '/api/v1/communities/{slug}/modqueue',
    operationId: 'listModQueue',
    group: 'Moderation',
    scope: 'manage:moderation',
    summary: "List a community's mod queue",
    description:
      "Held and flagged posts and comments, newest first, for a community you moderate. `view=pending` (default) is what still needs a decision; `view=log` is what was already decided. A held post's text comes back in `post`, serialised like every other post the API returns (content warnings, GIF descriptions and quiet counts apply); a held comment has no `post`. `text` is the held text either way, which is what the queue is for. `403 not_moderator` when you are not a moderator of the community now (checked on every call, never cached on the key), `404` for a community you cannot see. Needs the `manage:moderation` scope, which `*` and `manage:*` do not grant: a key must list it. Each call counts as 2 requests against the daily quota.",
    paginated: true,
    params: [
      { name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true },
      { name: 'view', in: 'query', type: 'string', description: '`pending` (default) or `log`.' },
      ...PAGE_PARAMS,
    ],
    responseExample: {
      data: [
        {
          id: 'clmodq1',
          type: 'comment',
          action: 'hold',
          status: 'PENDING',
          ruleName: 'New account links',
          snapshot: 'Check out my new site',
          text: 'Check out my new site',
          reporters: null,
          citedRule: null,
          createdAt: '2026-11-22T09:30:00.000Z',
          author: AUTHOR_OBJECT,
          post: null,
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/communities/{slug}/modqueue/{itemId}',
    operationId: 'decideModItem',
    group: 'Moderation',
    scope: 'manage:moderation',
    summary: 'Approve or remove a queued item',
    description:
      "Decide one item as the key owner, through the same code the site's queue uses: approving a held post publishes it and queues its alerts; removing with a `rule_id` records the citation and tells the author which rule it broke, with your `message` if you send one. The decision is in the community's moderator log as yours, marked as made through the API (the public log does not show the marker). `409 item_resolved` when someone already decided it, `400 rule_not_found` for a rule of another community. At most 120 decisions a key an hour, on top of the write limit.",
    idempotent: true,
    params: [
      { name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true },
      { name: 'itemId', in: 'path', type: 'string', description: 'The queue item id.', required: true },
    ],
    requestBody: {
      fields: [
        { name: 'decision', type: 'string', required: true, description: '`approve` or `remove`.' },
        {
          name: 'rule_id',
          type: 'string',
          description: 'The community rule a removal cites (`GET /communities/{slug}/rules`).',
        },
        {
          name: 'message',
          type: 'string',
          description: 'A note sent to the author with a removal, up to 1000 characters.',
        },
      ],
      example: { decision: 'remove', rule_id: 'clrule1', message: 'Please keep promotion to the weekly thread.' },
    },
    responseExample: { id: 'clmodq1', status: 'REMOVED' },
  },
  {
    method: 'GET',
    path: '/api/v1/communities/{slug}/sanctions',
    operationId: 'listSanctions',
    group: 'Moderation',
    scope: 'manage:moderation',
    summary: "List a community's timeouts and bans",
    description:
      "Current timeouts and bans (`active=true`, the default), or the lifted and ended ones (`active=false`), newest first. `reason` is the private note moderators wrote (an empty string when there is none); it is never shown to the member. `endsAt` is `null` for a ban with no end; `moderator` is `null` when that moderator's account was erased. `403 not_moderator` when you are not a moderator of the community now.",
    paginated: true,
    params: [
      { name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true },
      { name: 'active', in: 'query', type: 'string', description: '`true` (default) or `false`.' },
      ...PAGE_PARAMS,
    ],
    responseExample: {
      data: [
        {
          id: 'clsanction1',
          kind: 'ban',
          member: { id: 'ck_user456', name: 'Grace', handle: 'grace' },
          moderator: null,
          endsAt: null,
          createdAt: '2026-11-22T09:30:00.000Z',
          liftedAt: null,
          rule: null,
          reason: 'Second warning today.',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/communities/{slug}/sanctions',
    operationId: 'createSanction',
    group: 'Moderation',
    scope: 'manage:moderation',
    summary: 'Time out or ban a member',
    description:
      "Sanction a member as the key owner, by `handle`, through the site's own rules: a moderator can act on members, only the owner can sanction a moderator, and nobody can sanction the owner or themselves (`409 sanction_refused`, with the site's reason). A timeout lasts `1h`, `1d` (default), `3d` or `7d`; a ban `1d`, `7d` (default), `30d` or `forever`. A new sanction replaces the member's active one. The member is told the kind, the end and the rule's title, never the `reason`. `404` for a handle that is not a member (a timeout needs a member), `400 rule_not_found` for a rule of another community. At most 30 sanctions a key an hour, on top of the write limit. Answers `201`.",
    idempotent: true,
    status: 201,
    params: [{ name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true }],
    requestBody: {
      fields: [
        { name: 'handle', type: 'string', required: true, description: 'The member, with or without a leading `@`.' },
        { name: 'kind', type: 'string', required: true, description: '`timeout` or `ban`.' },
        {
          name: 'duration',
          type: 'string',
          description: '`1h`, `1d`, `3d`, `7d`, `30d` or `forever`; which are allowed depends on `kind`.',
        },
        { name: 'rule_id', type: 'string', description: 'The community rule the sanction cites.' },
        { name: 'reason', type: 'string', description: 'A private note for moderators, up to 300 characters.' },
      ],
      example: {
        handle: 'grace',
        kind: 'timeout',
        duration: '1d',
        rule_id: 'clrule1',
        reason: 'Second warning today.',
      },
    },
    responseExample: { id: 'clsanction1', kind: 'ban', endsAt: null },
  },
  {
    method: 'DELETE',
    path: '/api/v1/communities/{slug}/sanctions/{id}',
    operationId: 'liftSanction',
    group: 'Moderation',
    scope: 'manage:moderation',
    summary: 'Lift a timeout or ban',
    description:
      "Lift a still-active sanction early, through the site's `lift`; the member is told. Answers `204`. `404` for an unknown sanction or one that already ended. Counts against the 30 sanctions a key an hour.",
    idempotent: true,
    status: 204,
    params: [
      { name: 'slug', in: 'path', type: 'string', description: 'The community slug.', required: true },
      { name: 'id', in: 'path', type: 'string', description: 'The sanction id.', required: true },
    ],
  },
];
