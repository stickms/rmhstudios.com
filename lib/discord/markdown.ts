/**
 * Text the bot puts into an embed on someone else's behalf (a player's name, a rating label) is shown as Discord
 * markdown under the bot's identity. Render it inert: no formatting, no masked links (`[text](url)`), no
 * autolinked URLs, no mentions, one line, bounded length. Client-safe.
 */

/** Backslash-escape every character Discord markdown gives meaning to. */
export function escapeDiscordMarkdown(text: string): string {
  return text.replace(/[\\*_~`|>[\]()<#:@-]/g, '\\$&');
}

/**
 * `text` as one inert line of at most `max` characters: control characters and line breaks collapsed, markdown
 * escaped, and every `//` broken with a zero-width space so Discord does not turn a URL into a link.
 */
export function inertDiscordText(text: unknown, max = 32): string {
  if (typeof text !== 'string') return '';
  const line = text
    // eslint-disable-next-line no-control-regex -- stripping control characters is the point
    .replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  const cut = Array.from(line).slice(0, max).join('');
  return escapeDiscordMarkdown(cut).replace(/\/(?=\/)/g, '/\u200b');
}
