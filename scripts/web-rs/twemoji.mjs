// Writes @twemoji/api's own pattern in the syntax of Rust's `regex`, so the server replaces the same emoji with the
// same pictures as `TwemojiProvider` does in the browser. Run from the repo root: node scripts/web-rs/twemoji.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire(`${process.cwd()}/package.json`);
const source = readFileSync(require.resolve('@twemoji/api').replace(/[^/]+$/, 'twemoji.cjs.js'), 'utf8');
const pattern = source.match(/const regex = \{ re: \/(.*)\/g\b/)?.[1];
if (!pattern) throw new Error('the emoji pattern moved');

const unit = (text) => parseInt(text, 16);
const point = (high, low) => `\\x{${(0x10000 + (high - 0xd800) * 0x400 + (low - 0xdc00)).toString(16)}}`;
// A high surrogate with what follows it (one low surrogate, or a class of them) is one code point, or a class of them.
const out = pattern
  .replace(/\\u(d[89ab][0-9a-f]{2})(?:\\u(d[c-f][0-9a-f]{2})|\[((?:\\u[0-9a-f]{4}|-)+)\])/g, (_, high, low, set) =>
    low ? point(unit(high), unit(low)) : `[${set.replace(/\\u([0-9a-f]{4})/g, (__, l) => point(unit(high), unit(l)))}]`,
  )
  .replace(/\\u([0-9a-f]{4})/g, '\\x{$1}');
// `regex` has no look-ahead: "FE0F, or not FE0E" is an optional FE0F here, and the caller refuses a following FE0E.
const plain = out.replaceAll('(?:\\x{fe0f}|(?!\\x{fe0e}))', '\\x{fe0f}?');
if (plain.includes('(?!') || plain.includes('(?=')) throw new Error('the emoji pattern looks ahead elsewhere');
if (/\\x\{d[89a-f]/.test(out)) throw new Error('a surrogate was left alone');
writeFileSync('web-rs/crates/ui/src/ui/post/emoji.regex', plain);
