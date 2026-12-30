/**
 * The crossing for hosted worlds, UDP (docs/hosted-worlds.md). Its own process: it needs no database and must not share
 * a loop with anything slow. `/health` answers on this machine only.
 */
import { createServer } from 'node:http';
import '../shared/load-env';
import { Crossing } from './crossing';

const number = (name: string, fallback: number) => {
  const value = Number(process.env[name]);
  return Number.isInteger(value) && value > 0 ? value : fallback;
};

const secret = process.env.CROSSING_SECRET ?? '';
if (secret.length < 32) {
  console.error('[crossing] CROSSING_SECRET is missing or shorter than 32 letters. The site needs the same one.');
  process.exit(1);
}

const port = number('CROSSING_PORT', 24600);
const crossing = new Crossing({
  secret,
  host: process.env.CROSSING_BIND ?? '0.0.0.0',
  port,
  firstLine: number('CROSSING_FIRST_LINE', port + 1),
  lines: number('CROSSING_LINES', 128),
  lineBytes: number('CROSSING_LINE_BYTES', 1_000_000),
});

const health = createServer((request, response) => {
  if (request.url !== '/health') {
    response.writeHead(404).end();
    return;
  }
  response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify({ ok: true, ...crossing.counts }));
});

function stop() {
  crossing.close();
  health.close(() => process.exit(0));
  setTimeout(() => process.exit(0), 1000).unref();
}
process.on('SIGTERM', stop);
process.on('SIGINT', stop);

crossing.open().then(
  () => {
    health.listen(number('CROSSING_HEALTH_PORT', 24600), '127.0.0.1');
    console.warn(`[crossing] open on UDP ${port}`);
  },
  (error: unknown) => {
    console.error('[crossing] could not open:', error);
    process.exit(1);
  },
);
