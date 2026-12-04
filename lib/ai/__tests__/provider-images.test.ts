/** `runTask({ images })`: the user turn carries the text and each image as an `image_url` part; without images it stays a string. */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({ create: vi.fn(), usage: vi.fn() }));
vi.mock('openai', () => ({
  default: class {
    chat = { completions: { create: h.create } };
  },
}));
vi.mock('@/lib/prisma.server', () => ({ prisma: { aiUsage: { create: h.usage } } }));

import { runTask } from '@/lib/ai/provider.server';

beforeEach(() => {
  process.env.DEEPSEEK_API_KEY = 'k';
  h.create
    .mockReset()
    .mockResolvedValue({
      choices: [{ message: { content: '{}' } }],
      usage: { prompt_tokens: 1, completion_tokens: 1 },
    });
  h.usage.mockReset().mockResolvedValue({});
});

describe('runTask images', () => {
  it('sends the images as parts after the text', async () => {
    await runTask('music-import', 'sys', 'read this', {
      images: ['data:image/png;base64,AAA', 'data:image/png;base64,BBB'],
    });
    const [body] = h.create.mock.calls[0]!;
    expect(body.messages[1].content).toEqual([
      { type: 'text', text: 'read this' },
      { type: 'image_url', image_url: { url: 'data:image/png;base64,AAA' } },
      { type: 'image_url', image_url: { url: 'data:image/png;base64,BBB' } },
    ]);
  });
  it('keeps a plain string turn without images', async () => {
    await runTask('music-import', 'sys', 'hello');
    expect(h.create.mock.calls[0]![0].messages[1].content).toBe('hello');
  });
});
