import { trace } from '../../web-rs/games/studio/trace';
let i = -1;
for (const [act, state] of trace(Number(process.argv[2])) as Generator<[any, any]>) {
  if (i === Number(process.argv[3])) { console.log(JSON.stringify(state)); break; }
  i++;
}
