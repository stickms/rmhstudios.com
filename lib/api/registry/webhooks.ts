/** Developer API endpoints: webhooks and the API itself. */
import type { ApiEndpoint } from './types';

export const WEBHOOKS_ENDPOINTS: ApiEndpoint[] = [
  // ─── Webhooks ────────────────────────────────────────────────────────────
  {
    method: 'GET',
    path: '/api/v1/webhooks',
    operationId: 'listWebhooks',
    group: 'Webhooks',
    scope: 'manage:webhooks',
    summary: 'List webhook endpoints',
    description: 'Your registered webhook endpoints.',
    responseExample: {
      data: [
        {
          id: 'wh_1',
          url: 'https://example.com/hook',
          events: ['post.created'],
          enabled: true,
          createdAt: '2026-06-01T00:00:00.000Z',
        },
      ],
    },
  },
  {
    method: 'POST',
    path: '/api/v1/webhooks',
    operationId: 'createWebhook',
    group: 'Webhooks',
    scope: 'manage:webhooks',
    idempotent: true,
    status: 201,
    summary: 'Create a webhook endpoint',
    description: 'Register a URL to receive HMAC-signed event deliveries. The signing `secret` is returned once.',
    requestBody: {
      fields: [
        {
          name: 'url',
          type: 'string',
          required: true,
          description: 'HTTPS URL to deliver events to.',
        },
        {
          name: 'events',
          type: 'string[]',
          required: true,
          description: 'Event names to subscribe to, or `["*"]` for all. See the Webhooks guide.',
        },
        {
          name: 'description',
          type: 'string',
          description: 'Optional label.',
        },
      ],
      example: {
        url: 'https://example.com/hook',
        events: ['post.created', 'follow.created'],
      },
    },
    responseExample: {
      id: 'wh_1',
      url: 'https://example.com/hook',
      events: ['post.created', 'follow.created'],
      enabled: true,
      secret: 'whsec_…',
      createdAt: '2026-06-01T00:00:00.000Z',
    },
  },
  {
    method: 'GET',
    path: '/api/v1/webhooks/{id}',
    operationId: 'getWebhook',
    group: 'Webhooks',
    scope: 'manage:webhooks',
    summary: 'Get a webhook endpoint',
    description: 'One webhook endpoint with recent delivery attempts.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The webhook id.',
      },
    ],
    responseExample: {
      id: 'wh_1',
      url: 'https://example.com/hook',
      events: ['post.created'],
      enabled: true,
      failureCount: 0,
      recentDeliveries: [],
    },
  },
  {
    method: 'PATCH',
    path: '/api/v1/webhooks/{id}',
    operationId: 'updateWebhook',
    group: 'Webhooks',
    scope: 'manage:webhooks',
    summary: 'Update a webhook endpoint',
    description: 'Update the URL, subscribed events, description, or enabled state.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The webhook id.',
      },
    ],
    requestBody: {
      fields: [
        {
          name: 'url',
          type: 'string',
          description: 'New HTTPS URL.',
        },
        {
          name: 'events',
          type: 'string[]',
          description: 'New event subscription list.',
        },
        {
          name: 'description',
          type: 'string',
          description: 'New label.',
        },
        {
          name: 'enabled',
          type: 'boolean',
          description: 'Enable or disable deliveries.',
        },
      ],
      example: {
        enabled: false,
      },
    },
    responseExample: {
      id: 'wh_1',
      url: 'https://example.com/hook',
      events: ['post.created'],
      enabled: false,
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/webhooks/{id}',
    operationId: 'deleteWebhook',
    group: 'Webhooks',
    scope: 'manage:webhooks',
    status: 204,
    summary: 'Delete a webhook endpoint',
    description: 'Permanently remove a webhook endpoint.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The webhook id.',
      },
    ],
  },

  // ─── Meta ────────────────────────────────────────────────────────────────
  {
    method: 'GET',
    path: '/api/v1/openapi.json',
    operationId: 'getOpenApi',
    group: 'Meta',
    scope: null,
    summary: 'OpenAPI document',
    description: 'The machine-readable OpenAPI 3.1 description of this API. No authentication required.',
    responseExample: {
      openapi: '3.1.0',
      info: {
        title: 'RMH Studios API',
        version: 'v1',
      },
    },
  },
];
