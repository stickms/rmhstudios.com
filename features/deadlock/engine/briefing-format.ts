/**
 * A briefing body as blocks, for the panel to draw: `## ` lines are section heads, runs of `- ` lines are a list, and
 * everything else is a paragraph. Briefings written before the sectioned format are plain paragraphs and read the
 * same way. Pure and client-safe: the body is shown as text, never as HTML.
 */
export type BriefingBlock =
  { kind: 'head'; text: string } | { kind: 'list'; items: string[] } | { kind: 'para'; text: string };

export function briefingBlocks(body: string): BriefingBlock[] {
  const out: BriefingBlock[] = [];
  for (const raw of body.replace(/\r/g, '').split('\n')) {
    const line = raw.trim();
    if (!line) continue;
    const head = /^#{1,6}\s+(.+)$/.exec(line);
    const item = /^[-*•]\s+(.+)$/.exec(line);
    if (head) out.push({ kind: 'head', text: head[1]!.trim() });
    else if (item) {
      const last = out.at(-1);
      if (last?.kind === 'list') last.items.push(item[1]!.trim());
      else out.push({ kind: 'list', items: [item[1]!.trim()] });
    } else out.push({ kind: 'para', text: line });
  }
  return out;
}

/** The directive number the blog's releases carry (`RMH-PRO-0005`), from the briefing's day: `RMH-DLK-1214`. */
export function directiveNumber(day: string): string {
  return `RMH-DLK-${day.slice(5, 7)}${day.slice(8, 10)}`;
}

/** Headings and list lines are kept; anything else a model adds (bold, a title, a numbered list) is flattened. */
export function cleanBriefing(text: string): string {
  return text
    .replace(/\r/g, '')
    .split('\n')
    .map((line) => {
      const l = line.replace(/\*\*|__/g, '').trimEnd();
      if (/^#{1,6}\s+/.test(l)) return `## ${l.replace(/^#{1,6}\s+/, '').trim()}`;
      if (/^\s*(?:[-*•]|\d+[.)])\s+/.test(l)) return `- ${l.replace(/^\s*(?:[-*•]|\d+[.)])\s+/, '').trim()}`;
      return l.trim();
    })
    .join('\n')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
    .slice(0, 4000);
}
