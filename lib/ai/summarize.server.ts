/**
 * AI thread summaries — condense a post's comment thread into a few lines.
 *
 * Reuses the same server-only DeepSeek key already configured for RMHark AI /
 * RMHVibe / the Discord bot. Server-only; never reaches the client.
 */

import OpenAI from 'openai';
import { DEEPSEEK_FLASH } from '@/lib/ai/deepseek-models';
import { meteredAiFetch } from './metered-fetch.server';

const deepseek = new OpenAI({ fetch: meteredAiFetch('summarize-legacy'),
  apiKey: process.env.DEEPSEEK_API_KEY || 'missing',
  baseURL: 'https://api.deepseek.com/v1',
  maxRetries: 1,
});


export function isSummarizerConfigured(): boolean {
  return Boolean(process.env.DEEPSEEK_API_KEY);
}

/**
 * Bounds on what one summary sends the model, so a thread seeded with long (or CJK- and emoji-heavy) comments cannot
 * inflate every call: each comment is cut to `COMMENT_CHARS`, the post to `POST_CHARS`, and the transcript stops at
 * `TRANSCRIPT_CHARS` (roughly 2k tokens of English, and a fixed ceiling in any script). Plenty for 2-4 bullet points.
 */
export const POST_CHARS = 1000;
export const COMMENT_CHARS = 300;
export const TRANSCRIPT_CHARS = 8000;

/** The transcript the model is asked to summarize, within the bounds above. */
export function threadTranscript(thread: ThreadForSummary): string {
  const lines = [`POST by ${thread.post.author.slice(0, 80)}: ${thread.post.content.slice(0, POST_CHARS)}`];
  let length = lines[0]!.length;
  for (const c of thread.comments.slice(0, 80)) {
    const line = `- ${c.author.slice(0, 80)}: ${c.content.slice(0, COMMENT_CHARS)}`;
    if (length + 1 + line.length > TRANSCRIPT_CHARS) break;
    lines.push(line);
    length += 1 + line.length;
  }
  return lines.join('\n');
}

export interface ThreadForSummary {
  post: { author: string; content: string };
  comments: { author: string; content: string }[];
}

/**
 * Summarize a thread into 2–4 short bullet-style lines. Returns null if the AI
 * is unavailable or the thread is too small to be worth summarizing.
 */
export async function summarizeThread(thread: ThreadForSummary): Promise<string | null> {
  if (!isSummarizerConfigured()) return null;
  if (thread.comments.length < 3) return null;

  const transcript = threadTranscript(thread);

  const res = await deepseek.chat.completions.create({
    ...DEEPSEEK_FLASH,
    messages: [
      {
        role: 'system',
        content:
          'You summarize social media comment threads. Produce 2-4 concise bullet points capturing the main discussion points, disagreements, and overall sentiment. Be neutral and factual. Do not add commentary, headers, or a preamble. Each bullet starts with "• ".',
      },
      { role: 'user', content: `Summarize this thread:\n\n${transcript}` },
    ],
    max_tokens: 220,
    temperature: 0.4,
    stream: false,
  });

  const text = res.choices[0]?.message?.content?.trim();
  return text || null;
}
