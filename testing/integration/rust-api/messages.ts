import type { Domain, World } from './cases';
import { ago, put } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-m-${name}`;

export const messages: Domain = {
  name: 'messages',
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin, banned } = ids;
    const at = (name: string) => id(world, name);

    // Saved Messages: of `member` with a note behind those that are gone, of `other` with a picture, of `admin` with
    // nothing left. `banned` has never opened it.
    const own = (who: string) => ({ id: at(`own-${who}`), kind: 'dm', dmKey: `${who}:${who}` });
    await put(db, 'chat', [own(member), own(other), own(admin)]);
    await put(db, 'chat', [{ id: at('own-group'), kind: 'group', dmKey: `${banned}:${banned}` }]);
    await put(
      db,
      'chat_member',
      [member, other, admin].map((who) => ({ id: at(`own-${who}-1`), chatId: at(`own-${who}`), userId: who, slot: 1 })),
    );
    const note = (name: string, who: string, minutes: number, content: string, more: Record<string, unknown> = {}) => ({
      id: at(name),
      chatId: at(`own-${who}`),
      senderId: who,
      content,
      createdAt: ago(minutes, 'minute'),
      ...more,
    });
    await put(db, 'chat_message', [
      note('n1', member, 9, '  remember "the" <milk> 👍 \u2028'),
      note('n2', member, 8, 'taken back', { deletedAt: new Date() }),
      note('n3', member, 7, 'burnt', { expiresAt: ago(1, 'minute') }),
      note('n4', other, 3, ' ', { imageUrls: ['/a.png'], expiresAt: new Date('2099-01-01') }),
      note('n5', admin, 3, 'burnt', { expiresAt: new Date(0) }),
    ]);

    await put(db, 'chat_folder', [
      ...Array.from({ length: 11 }, (_, n) => ({
        id: at(`folder-${n}`),
        userId: member,
        name: `Folder ${n} é`,
        position: n >> 2,
        createdAt: ago((n >> 1) * 1000),
      })),
      { id: at('folder-other'), userId: other, name: 'Not yours', position: 0 },
    ]);
    await put(db, 'chat_folder_item', [
      ...['dm:b', 'dm:A', 'group:x', 'dm:a-1'].map((scopeKey) => ({ folderId: at('folder-2'), scopeKey })),
      ...Array.from({ length: 203 }, (_, n) => ({ folderId: at('folder-3'), scopeKey: `dm:${n}` })),
      { folderId: at('folder-other'), scopeKey: 'dm:theirs' },
    ]);

    const pref = (scopeKey: string, more: Record<string, unknown>) => ({
      userId: member,
      scopeKey,
      updatedAt: new Date(),
      ...more,
    });
    await put(db, 'conversation_pref', [
      pref('dm:muted', { muteUntil: new Date('2099-01-01'), mentionsOnly: true, pinned: true }),
      pref('dm:over', { muteUntil: new Date(0) }),
      pref('group:over', { muteUntil: new Date(0), mentionsOnly: true }),
      { ...pref('post:x_-9', { pinned: true }), userId: other },
    ]);
    return {};
  },
  cases: [
    { endpoint: 'GET /api/chat-folders', paths: ['/api/chat-folders'] },
    { endpoint: 'GET /api/messages/saved', paths: ['/api/messages/saved'] },
    {
      endpoint: 'GET /api/preferences/conversation',
      paths: [
        ...[
          'dm:muted',
          'dm:over',
          'group:over',
          'post:x_-9',
          'space:nothing',
          'game-thread:nothing',
          `dm:${'x'.repeat(60)}`,
          `dm:${'x'.repeat(61)}`,
          'dm:',
          'dm:a:b',
          'mail:a',
          'dm:a%0A',
          'dm:%C3%A9',
          '%20dm:a',
          '',
        ].map((key) => `/api/preferences/conversation?scopeKey=${key}`),
        '/api/preferences/conversation',
      ],
    },
  ],
};
