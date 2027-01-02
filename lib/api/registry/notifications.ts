/** Developer API endpoints: notifications. */
import type { ApiEndpoint } from './types';

export const NOTIFICATIONS_ENDPOINTS: ApiEndpoint[] = [
  // s15-10 notifications-api
  {
    method: 'GET',
    path: '/api/v1/me/notifications/unread-count',
    operationId: 'getMyUnreadNotificationCount',
    group: 'Account',
    scope: 'read:notifications',
    summary: 'Get your unread notification count',
    description: 'How many notifications you have not read: the number on the site’s badge.',
    responseExample: { count: 3 },
  },
  {
    method: 'POST',
    path: '/api/v1/me/notifications/read',
    operationId: 'markMyNotificationsRead',
    group: 'Account',
    scope: 'write:notifications',
    idempotent: true,
    summary: 'Mark your notifications read',
    description:
      'Mark notifications read, as the site’s inbox does. Send `ids` (1–100 of your own notification ids; ids that are not yours are ignored) or `before` (every unread notification created at or before that time), not both. Answers how many changed; marking a read notification read again changes nothing. Needs the explicit `write:notifications` scope.',
    requestBody: {
      fields: [
        {
          name: 'ids',
          type: 'string[]',
          description: '1–100 notification ids. Use this or `before`.',
        },
        {
          name: 'before',
          type: 'string',
          description:
            'An ISO 8601 time. Every unread notification created at or before it is marked read. Use this or `ids`.',
        },
      ],
      example: { ids: ['ck_n1'] },
    },
    responseExample: { updated: 1 },
  },
];
