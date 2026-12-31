import { writeFileSync } from 'node:fs';
const { cases } = await import('./play.ts');
const { canonical } = await import('../../../../scripts/web-rs/trace-lines.ts');
const S = '/tmp/claude-0/s/131046588115/scratchpad/';
let i = 0;
for await (const c of cases(60)) { if (i++ === 0) { writeFileSync(S + 'raw.jsonl', JSON.stringify({ ask: c.ask, got: 0 }) + '\n'); writeFileSync(S + 'raw-ts.json', canonical(c.got)); break; } }
process.exit(0);
