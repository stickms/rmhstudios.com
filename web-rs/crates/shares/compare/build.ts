// Writes what scripts/web-rs/bridge.ts gives the server for feeds and sitemaps. See run.sh.
import { writeFileSync } from 'node:fs';
import { shares } from './shares';
void (async () => { writeFileSync(process.argv[2]!, JSON.stringify(await shares())); process.exit(0); })();
