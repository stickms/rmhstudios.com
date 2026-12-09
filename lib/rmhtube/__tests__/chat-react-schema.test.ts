import { describe, expect, it } from 'vitest';
import { ChatReactSchema } from '@/lib/rmhtube/schemas';
import { CHAT_REACTION_EMOJIS } from '@/lib/rmhtube/constants';

/**
 * A chat reaction is kept per message for the room's life and sent to the whole room, so the hub takes only the
 * chat's own reaction set (what `ChatPanel` offers), never an arbitrary string.
 */
describe('ChatReactSchema', () => {
  it('accepts every reaction the chat offers', () => {
    for (const emoji of CHAT_REACTION_EMOJIS) {
      expect(ChatReactSchema.safeParse({ messageId: 'abc123def456', emoji }).success).toBe(true);
    }
  });

  it('refuses a string outside the set, however short', () => {
    for (const emoji of ['🍕', 'abc', 'x'.repeat(8), 'x'.repeat(10_000), '']) {
      expect(ChatReactSchema.safeParse({ messageId: 'abc123def456', emoji }).success).toBe(false);
    }
  });

  it('refuses an oversized message id', () => {
    expect(ChatReactSchema.safeParse({ messageId: 'm'.repeat(10_000), emoji: '👍' }).success).toBe(false);
  });
});
