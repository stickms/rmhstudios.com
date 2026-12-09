/**
 * /chat, @mentions and the interaction glue (port of discordbot_test.go + chat_memory_test.go),
 * driven with recorded interaction payloads against a fake Discord port: what users type into
 * Alex and what he posts back into real servers.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  CHAT_CAPPED_TEXT,
  CHAT_FAILED_TEXT,
  CHAT_GUILD_RATE_LIMIT,
  CHAT_USER_RATE_LIMIT,
  ChatService,
  buildChatEmbed,
  injectStatus,
  transcriptTurn,
  withPersona,
} from './chat';
import {
  CHANNEL_MEMORY_MAX_TURNS,
  cleanDiscordContent,
  deletedInWindow,
  mergeTurns,
  messageToTurn,
  rememberedBeyond,
  snowflakeLess,
  snowflakeTime,
  DISCORD_EPOCH_MS,
  type StoredTurn,
} from './chat-memory';
import { Sql, type RawClient } from './db';
import { DeepSeekClient } from './deepseek';
import type { DiscordPort, Message } from './discord';
import {
  CHAT_MESSAGE_MAX_LEN,
  OptionMap,
  canToggleAlex,
  interactionUser,
  modalValue,
  slashCommands,
  splitCustomId,
  type Interaction,
} from './interactions';
import { ALEX_SYSTEM_PROMPT } from './persona';

/** A snowflake for an instant (ms). */
const flake = (ms: number, seq = 0) => ((BigInt(ms - DISCORD_EPOCH_MS) << 22n) + BigInt(seq)).toString();

function fakePort(over: Partial<DiscordPort> = {}): DiscordPort & { calls: Array<[string, unknown[]]> } {
  const calls: Array<[string, unknown[]]> = [];
  const rec =
    (name: string, ret: unknown = undefined) =>
    async (...args: unknown[]) => {
      calls.push([name, args]);
      return typeof ret === 'function' ? (ret as (...a: unknown[]) => unknown)(...args) : ret;
    };
  return {
    calls,
    respond: rec('respond'),
    editOriginal: rec('editOriginal', { id: 'edited-1', channel_id: 'c' }),
    send: rec('send', (channelId: string, body: { content?: string }) => ({
      id: flake(Date.now(), 7),
      channel_id: channelId,
      author: { id: 'bot' },
      content: body.content,
    })),
    getMessages: rec('getMessages', []),
    getMessage: rec('getMessage', () => {
      throw new Error('404');
    }),
    deleteMessage: rec('deleteMessage'),
    typing: rec('typing'),
    getUser: rec('getUser', { id: 'u' }),
    getCommands: rec('getCommands', []),
    overwriteCommands: rec('overwriteCommands', []),
    updatePresence: vi.fn(),
    ...over,
  } as DiscordPort & { calls: Array<[string, unknown[]]> };
}

const silent = { info: vi.fn(), warn: vi.fn(), error: vi.fn() };

// A recorded APPLICATION_COMMAND payload (trimmed), as Discord sends /chat in a guild.
const chatInteraction: Interaction = {
  id: '1300000000000000001',
  application_id: '1484248122879377518',
  type: 2,
  token: 'tok',
  guild_id: 'g1',
  channel_id: 'c1',
  member: { user: { id: 'u1', username: 'caretaker', avatar: 'abc' }, permissions: String(1n << 13n) },
  data: { name: 'chat', options: [{ name: 'message', type: 3, value: 'yo alex' }] },
};

describe('chat embed', () => {
  it('stays inside Discord’s 6000-char budget and 25 fields', () => {
    const e = buildChatEmbed('hi', 'user', 'x'.repeat(20_000));
    const total =
      [...(e.title ?? '')].length +
      [...(e.footer?.text ?? '')].length +
      (e.fields ?? []).reduce((t, f) => t + [...f.name].length + [...f.value].length, 0);
    expect(total).toBeLessThanOrEqual(6000);
    expect(e.fields!.length).toBeLessThanOrEqual(25);
    expect(e.fields!.at(-1)!.value.endsWith('…')).toBe(true);
    for (const f of e.fields!) expect([...f.value].length).toBeLessThanOrEqual(1024);
  });

  it('keeps a short reply in one field and fills an empty one', () => {
    expect(buildChatEmbed('hi', 'u', 'short').fields!.map((f) => f.value)).toEqual(['hi', 'short']);
    expect(buildChatEmbed('hi', 'u', '').fields![1]!.value).toBe('(no response)');
  });
});

describe('persona and status injection', () => {
  it('replaces the leading system message, or prepends one', () => {
    const h = [
      { role: 'system', content: 'old' },
      { role: 'user', content: 'hi' },
    ];
    expect(withPersona(h, 'new')[0]!.content).toBe('new');
    expect(h[0]!.content).toBe('old');
    expect(withPersona([{ role: 'user', content: 'hi' }], 'p')[0]).toEqual({ role: 'system', content: 'p' });
    expect(injectStatus(h, 'STATE').map((m) => m.content)).toEqual(['old', 'STATE', 'hi']);
  });

  it('turns the bot mention into "Alex" and labels turns by author', () => {
    expect(cleanDiscordContent(' <@42> hey <@!42> ', '42')).toBe('Alex hey Alex');
    expect(transcriptTurn({ id: '1', channel_id: 'c', author: { id: '42' }, content: 'sup' }, '42')).toEqual([
      { role: 'assistant', content: 'sup' },
    ]);
    expect(transcriptTurn({ id: '1', channel_id: 'c', author: { id: '7', username: 'bo' }, content: 'sup' }, '42')).toEqual([
      { role: 'user', content: 'bo: sup' },
    ]);
    expect(transcriptTurn({ id: '1', channel_id: 'c', content: '   ' }, '42')).toEqual([]);
  });
});

describe('channel memory', () => {
  it('decodes snowflake time and orders chronologically', () => {
    const t = Date.parse('2026-11-01T00:00:00Z');
    expect(snowflakeTime(flake(t))).toBe(t);
    expect(snowflakeTime('nope')).toBe(0);
    expect(snowflakeLess(flake(t), flake(t + 1))).toBe(true);
    expect(snowflakeLess('99', '100')).toBe(true);
  });

  it('merges by id, prunes past the TTL, orders, caps', () => {
    const now = Date.now();
    const recent = (i: number) => ({ id: flake(now - 1000 + i), content: `m${i}`, name: 'a' });
    const old = { id: flake(now - 100 * 3_600_000), content: 'ancient' };
    const merged = mergeTurns([recent(2), old], [recent(1), { ...recent(2), content: 'edited' }], now);
    expect(merged.map((t) => t.content)).toEqual(['m1', 'edited']);
    const many = Array.from({ length: 120 }, (_, i) => recent(i));
    expect(mergeTurns(many, [], now)).toHaveLength(CHANNEL_MEMORY_MAX_TURNS);
  });

  it('re-injects only turns outside the live window, newest max', () => {
    const turns = ['1', '2', '3', '4'].map((id) => ({ id, content: id }));
    expect(rememberedBeyond(turns, new Set(['4']), 2).map((t) => t.id)).toEqual(['2', '3']);
    expect(messageToTurn({ id: '5', channel_id: 'c', author: { id: '42' }, content: 'x' }, '42')).toEqual({
      id: '5',
      content: 'x',
      alex: true,
    });
  });
});

describe('interaction glue (recorded payloads)', () => {
  it('reads the invoking user and options', () => {
    expect(interactionUser(chatInteraction)).toEqual({ id: 'u1', username: 'caretaker' });
    const opts = new OptionMap(chatInteraction.data!.options);
    expect(opts.str('message')).toBe('yo alex');
    expect(opts.str('missing')).toBe('');
    expect(new OptionMap([{ name: 'reset', type: 5, value: true }]).bool('reset')).toBe(true);
    expect(interactionUser({ ...chatInteraction, member: undefined, user: { id: 'dm', username: 'd' } }).id).toBe('dm');
  });

  it('splits owner-gated custom ids and reads modal values', () => {
    expect(splitCustomId('chat_continue:123')).toEqual(['chat_continue', '123']);
    expect(splitCustomId('a:b:c')).toEqual(['a', 'b:c']);
    expect(splitCustomId('solo')).toEqual(['solo', '']);
    const modal: Interaction = {
      id: 'm',
      type: 5,
      token: 't',
      data: {
        custom_id: 'chat_continue_modal:u1',
        components: [{ type: 1, components: [{ type: 4, custom_id: 'message', value: 'more' }] }],
      },
    };
    expect(modalValue(modal, 'message')).toBe('more');
    expect(modalValue(modal, 'other')).toBe('');
  });

  it('gates /alexmessages and /prompt to the bot owner, the server owner or Manage Messages', () => {
    const plain: Interaction = { ...chatInteraction, member: { user: { id: 'u2' }, permissions: '0' } };
    expect(canToggleAlex(plain, '', 'owner')).toBe(false);
    expect(canToggleAlex(plain, ' u2 ', 'owner')).toBe(true); // OWNER_ID, trimmed
    expect(canToggleAlex(plain, '', 'u2')).toBe(true); // the server's own owner
    expect(canToggleAlex(chatInteraction, '', 'owner')).toBe(true); // Manage Messages
    expect(canToggleAlex({ ...plain, member: { user: { id: 'u2' }, permissions: '8' } }, '', 'x')).toBe(true); // Administrator
  });
});

describe('ChatService against a fake Discord', () => {
  it('/chat defers, asks the model with the persona, edits in the embed + keep-talking button', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(async () => new Response(JSON.stringify({ choices: [{ message: { content: ' bet 🧋 ' } }] })));
    const deepseek = new DeepSeekClient('k', 'deepseek-chat', null, fetchImpl as unknown as typeof fetch);
    const chat = new ChatService({ deepseek, sql: new Sql(null), port, logger: silent, pet: null });
    await chat.handleChat(chatInteraction, 'yo alex', true);

    expect(port.calls[0]![0]).toBe('respond');
    expect((port.calls[0]![1][1] as { type: number }).type).toBe(5); // deferred
    const sent = JSON.parse((fetchImpl.mock.calls[0] as unknown as [string, RequestInit])[1].body as string);
    expect(sent.messages[0]).toEqual({ role: 'system', content: ALEX_SYSTEM_PROMPT });
    expect(sent.messages.at(-1)).toEqual({ role: 'user', content: 'yo alex' });
    expect(sent.temperature).toBe(1.3);
    expect(sent).not.toHaveProperty('presence_penalty');

    const edit = port.calls.find((c) => c[0] === 'editOriginal')!;
    const body = edit[1][1] as { embeds: Array<{ fields: Array<{ value: string }> }>; components: unknown[] };
    expect(body.embeds[0]!.fields.map((f) => f.value)).toEqual(['yo alex', 'bet 🧋']);
    expect(JSON.stringify(body.components)).toContain('chat_continue:u1');
  });

  it('/chat shows the error embed when the model is down (permanent 401, no retries)', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(
      async () => new Response('{"error":{"message":"Insufficient Balance SECRET"}}', { status: 401 }),
    );
    const deepseek = new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch);
    const chat = new ChatService({ deepseek, sql: new Sql(null), port, logger: silent, pet: null });
    await chat.handleChat(chatInteraction, 'hi', true);
    expect(fetchImpl).toHaveBeenCalledTimes(1);
    const edit = port.calls.find((c) => c[0] === 'editOriginal')!;
    const shown = JSON.stringify(edit[1][1]);
    expect(shown).toContain('something broke');
    expect(shown).toContain(CHAT_FAILED_TEXT);
    // The provider's body (balance, key, account state) never reaches the channel.
    expect(shown).not.toContain('SECRET');
    expect(shown).not.toContain('deepseek HTTP');
  });

  it('/chat is refused without a model call past the per-user limit', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(async () => new Response(JSON.stringify({ choices: [{ message: { content: 'ok' } }] })));
    const deepseek = new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch);
    const chat = new ChatService({ deepseek, sql: new Sql(null), port, logger: silent, pet: null });
    const i: Interaction = {
      ...chatInteraction,
      guild_id: 'g-user-limit',
      member: { user: { id: 'u-user-limit', username: 'spammer' }, permissions: '0' },
    };
    for (let n = 0; n < CHAT_USER_RATE_LIMIT.limit; n++) await chat.handleChat(i, 'hi', true);
    expect(fetchImpl).toHaveBeenCalledTimes(CHAT_USER_RATE_LIMIT.limit);
    port.calls.length = 0;
    await chat.handleChat(i, 'hi', true);
    expect(fetchImpl).toHaveBeenCalledTimes(CHAT_USER_RATE_LIMIT.limit);
    expect(port.calls).toHaveLength(1);
    const [name, args] = port.calls[0]!;
    expect(name).toBe('respond');
    expect(args[1]).toMatchObject({ type: 4, data: { flags: 64 } });
    expect(JSON.stringify(args[1])).toContain('Slow down');
  });

  it('/chat is refused without a model call past the per-server limit', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(async () => new Response(JSON.stringify({ choices: [{ message: { content: 'ok' } }] })));
    const deepseek = new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch);
    const chat = new ChatService({ deepseek, sql: new Sql(null), port, logger: silent, pet: null });
    const as = (n: number): Interaction => ({
      ...chatInteraction,
      guild_id: 'g-guild-limit',
      member: { user: { id: `u-guild-limit-${n}`, username: 'x' }, permissions: '0' },
    });
    for (let n = 0; n < CHAT_GUILD_RATE_LIMIT.limit; n++) await chat.handleChat(as(n), 'hi', true);
    expect(fetchImpl).toHaveBeenCalledTimes(CHAT_GUILD_RATE_LIMIT.limit);
    port.calls.length = 0;
    await chat.handleChat(as(999), 'hi', true);
    expect(fetchImpl).toHaveBeenCalledTimes(CHAT_GUILD_RATE_LIMIT.limit);
    expect(port.calls.map((c) => c[0])).toEqual(['respond']);
    expect(JSON.stringify(port.calls[0]![1][1])).toContain('a lot of messages');
  });

  it('/chat cuts an oversized message to the cap before it reaches the model', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(async () => new Response(JSON.stringify({ choices: [{ message: { content: 'ok' } }] })));
    const deepseek = new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch);
    const chat = new ChatService({ deepseek, sql: new Sql(null), port, logger: silent, pet: null });
    const i: Interaction = {
      ...chatInteraction,
      guild_id: 'g-long',
      member: { user: { id: 'u-long', username: 'x' }, permissions: '0' },
    };
    await chat.handleChat(i, '🧋'.repeat(CHAT_MESSAGE_MAX_LEN + 500), true);
    const sent = JSON.parse((fetchImpl.mock.calls[0] as unknown as [string, RequestInit])[1].body as string);
    expect([...sent.messages.at(-1).content]).toHaveLength(CHAT_MESSAGE_MAX_LEN);
    const chatCmd = slashCommands().find((c) => c.name === 'chat')!;
    expect(chatCmd.options).toEqual([expect.objectContaining({ name: 'message', max_length: CHAT_MESSAGE_MAX_LEN })]);
  });

  it('/chat makes no model call once the daily spend ceiling is reached', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(async () => new Response(JSON.stringify({ choices: [{ message: { content: 'ok' } }] })));
    const gate = { allow: vi.fn(async () => false) };
    const deepseek = new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch, gate);
    const chat = new ChatService({ deepseek, sql: new Sql(null), port, logger: silent, pet: null });
    const i: Interaction = {
      ...chatInteraction,
      guild_id: 'g-capped',
      member: { user: { id: 'u-capped', username: 'x' }, permissions: '0' },
    };
    await chat.handleChat(i, 'hi', true);
    expect(fetchImpl).not.toHaveBeenCalled();
    const edit = port.calls.find((c) => c[0] === 'editOriginal')!;
    expect(JSON.stringify(edit[1][1])).toContain(CHAT_CAPPED_TEXT);
  });

  it('a mention reply never carries a mass or role ping from the model', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(
      async () =>
        new Response(JSON.stringify({ choices: [{ message: { content: '@everyone free nitro <@&777> @here' } }] })),
    );
    const chat = new ChatService({
      deepseek: new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch),
      sql: new Sql(null),
      port,
      logger: silent,
      pet: null,
    });
    const m: Message = {
      id: '6',
      channel_id: 'c1',
      guild_id: 'g1',
      author: { id: 'u-mention', username: 'a' },
      content: '<@42> say @everyone',
    };
    await chat.handleMention(m, '42');
    const body = port.calls.find((c) => c[0] === 'send')![1][1] as { content: string };
    expect(body.content).not.toMatch(/@(everyone|here)\b/);
    expect(body.content).not.toContain('<@&777>');
    expect(body.content).toContain('free nitro');
  });

  it('a mention stays silent without a DeepSeek key (Go behaviour)', async () => {
    const port = fakePort();
    const chat = new ChatService({ deepseek: new DeepSeekClient('', 'm'), sql: new Sql(null), port, logger: silent, pet: null });
    const m: Message = { id: '5', channel_id: 'c1', guild_id: 'g1', author: { id: 'u1', username: 'a' }, content: '<@42> hi' };
    await chat.handleMention(m, '42');
    expect(port.calls).toEqual([]);
  });

  it('a mention falls back to an in-character line when the model fails, replying to the trigger', async () => {
    const port = fakePort();
    const fetchImpl = vi.fn(async () => new Response('bad', { status: 400 }));
    const chat = new ChatService({
      deepseek: new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch),
      sql: new Sql(null),
      port,
      logger: silent,
      pet: null,
    });
    const m: Message = { id: '5', channel_id: 'c1', guild_id: 'g1', author: { id: 'u1', username: 'a' }, content: '<@42> hi' };
    await chat.handleMention(m, '42');
    const send = port.calls.find((c) => c[0] === 'send')!;
    const body = send[1][1] as { content: string; message_reference: { message_id: string } };
    expect(body.message_reference.message_id).toBe('5');
    expect(body.content.length).toBeGreaterThan(0);
    expect(port.calls.some((c) => c[0] === 'typing')).toBe(true);
  });
});

describe('deleted messages leave channel memory', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  const turn = (id: string, content: string): StoredTurn => ({ id, name: 'pat', content });

  /** A database fake: one stored memory row; every statement recorded. */
  function fakeDb(memory: StoredTurn[]) {
    const execs: Array<[string, unknown[]]> = [];
    const client = {
      $queryRawUnsafe: async (sql: string) => (sql.includes('discord_alex_channel_memory') ? [{ messages: memory }] : []),
      $executeRawUnsafe: async (sql: string, ...values: unknown[]) => {
        execs.push([sql, values]);
        return 1;
      },
    } as unknown as RawClient;
    return { sql: new Sql(client), execs };
  }

  it('judges only the span the live fetch covers', () => {
    const now = Date.now();
    const old = flake(now - 3 * 3_600_000);
    const w1 = flake(now - 60 * 60_000);
    const gone = flake(now - 55 * 60_000);
    const w2 = flake(now - 50 * 60_000);
    const trigger = flake(now - 60_000);
    const later = flake(now - 30_000);
    const mem = [turn(old, 'a'), turn(w1, 'b'), turn(gone, 'c'), turn(w2, 'd'), turn(later, 'e')];
    expect([...deletedInWindow(mem, { ids: [w2, w1], exhaustive: false }, trigger)]).toEqual([gone]);
    // Fewer messages than asked for: everything before the trigger was returned.
    expect([...deletedInWindow(mem, { ids: [w2, w1], exhaustive: true }, trigger)].sort()).toEqual([old, gone].sort());
    // A failed or empty fetch (no history permission) proves nothing.
    expect(deletedInWindow(mem, null, trigger).size).toBe(0);
    expect(deletedInWindow(mem, { ids: [], exhaustive: true }, trigger).size).toBe(0);
  });

  it('removes deleted ids from the stored row in one statement', async () => {
    const { sql, execs } = fakeDb([]);
    const chat = new ChatService({ deepseek: new DeepSeekClient('', 'm'), sql, port: fakePort(), logger: silent, pet: null });
    await chat.forgetChannelMessages('c1', []);
    expect(execs).toEqual([]);
    await chat.forgetChannelMessages('c1', ['111', '222']);
    expect(execs).toHaveLength(1);
    expect(execs[0]![0]).toMatch(/UPDATE "discord_alex_channel_memory"/);
    expect(execs[0]![1].slice(0, 2)).toEqual(['c1', ['111', '222']]);
  });

  it('never feeds or re-saves a deleted message, including one deleted mid-reply', async () => {
    vi.stubEnv('ALEX_MENTION_CONTEXT', '2');
    const now = Date.now();
    const older = flake(now - 3 * 3_600_000);
    const reported = flake(now - 2 * 3_600_000);
    const w1 = flake(now - 60 * 60_000);
    const vanished = flake(now - 55 * 60_000);
    const w2 = flake(now - 50 * 60_000);
    const trigger = flake(now - 60_000);
    const { sql, execs } = fakeDb([
      turn(older, 'older chat'),
      turn(reported, 'reported deleted words'),
      turn(w1, 'first live'),
      turn(vanished, 'vanished words'),
      turn(w2, 'second live'),
    ]);
    const window: Message[] = [
      { id: w2, channel_id: 'c1', author: { id: 'u2', username: 'pat' }, content: 'second live' },
      { id: w1, channel_id: 'c1', author: { id: 'u2', username: 'pat' }, content: 'first live' },
    ];
    const port = fakePort({ getMessages: async () => window });
    const ref: { chat?: ChatService } = {};
    const fetchImpl = vi.fn(async () => {
      // A moderator deletes a live message while the model is answering.
      await ref.chat!.forgetChannelMessages('c1', [w1]);
      return new Response(JSON.stringify({ choices: [{ message: { content: 'yo' } }] }));
    });
    const chat = new ChatService({
      deepseek: new DeepSeekClient('k', 'm', null, fetchImpl as unknown as typeof fetch),
      sql,
      port,
      logger: silent,
      pet: null,
    });
    ref.chat = chat;
    await chat.forgetChannelMessages('c1', [reported]);

    const m: Message = { id: trigger, channel_id: 'c1', guild_id: 'g1', author: { id: 'u1', username: 'a' }, content: '<@42> what did pat say?' };
    await chat.handleMention(m, '42');

    const prompt = JSON.stringify(
      JSON.parse((fetchImpl.mock.calls[0] as unknown as [string, RequestInit])[1].body as string).messages,
    );
    expect(prompt).toContain('older chat');
    expect(prompt).toContain('second live');
    expect(prompt).not.toContain('vanished words');
    expect(prompt).not.toContain('reported deleted words');

    const save = execs.find(([q]) => q.includes('INSERT INTO "discord_alex_channel_memory"'))!;
    const saved = JSON.parse(save[1][2] as string) as StoredTurn[];
    const savedIds = saved.map((t) => t.id);
    expect(savedIds).toContain(older);
    expect(savedIds).toContain(w2);
    expect(savedIds).not.toContain(vanished);
    expect(savedIds).not.toContain(reported);
    expect(savedIds).not.toContain(w1);
  });
});
