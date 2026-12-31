import { cases } from './particles';
import { canonical } from '../../../../scripts/web-rs/trace-lines';
const sin = Math.sin; const n = Number(process.argv[2]);
const run = (from: number) => { let i = 0; for (const c of cases(n + 1)) if (i++ === n) return canonical(c.got); };
const a = run(0);
Math.sin = (x) => { const v = sin(x); return v * (1 + 2.3e-16); };
const b = run(0);
console.log('same with sin one bit off:', a === b);
