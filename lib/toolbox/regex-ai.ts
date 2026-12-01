/**
 * What the regex builder's AI helper sends and accepts. Shared by the browser and the server, so
 * the limits and the check on the model's answer are written once.
 *
 * The answer is never trusted: the pattern must compile, its flags must be ones the tool knows,
 * and the explanation is cut to length. Anything else is an error, not a guess.
 */

import { compileRegex } from '@/lib/toolbox/regex';

export const REGEX_AI_LIMITS = {
  prompt: 600,
  sample: 2000,
  pattern: 500,
  explanation: 500,
} as const;

export interface RegexAiAnswer {
  pattern: string;
  flags: string;
  explanation: string;
}

export class RegexAiAnswerError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'RegexAiAnswerError';
  }
}

export function parseRegexAiAnswer(value: unknown): RegexAiAnswer {
  const o = (value ?? {}) as Record<string, unknown>;
  if (typeof o.pattern !== 'string' || o.pattern.trim() === '') throw new RegexAiAnswerError('no pattern');
  let pattern = o.pattern.trim();
  let flags = typeof o.flags === 'string' ? o.flags : '';
  // A model often answers with a literal, /ab+c/gi.
  const literal = /^\/(.*)\/([a-z]*)$/s.exec(pattern);
  if (literal) {
    pattern = literal[1] ?? '';
    flags += literal[2] ?? '';
  }
  if (pattern === '' || pattern.length > REGEX_AI_LIMITS.pattern) throw new RegexAiAnswerError('bad length');
  const known = [...new Set(flags.split(''))].filter((f) => 'gimsuy'.includes(f));
  const clean = ['g', 'i', 'm', 's', 'u', 'y'].filter((f) => known.includes(f)).join('');
  const compiled = compileRegex(pattern, clean);
  if (!compiled.ok) throw new RegexAiAnswerError('pattern does not compile');
  const explanation = typeof o.explanation === 'string' ? o.explanation.trim().slice(0, REGEX_AI_LIMITS.explanation) : '';
  return { pattern, flags: clean, explanation };
}
