/**
 * Loads `./.env` into `process.env` — the job `import 'dotenv/config'` used to do, with Node's own parser.
 *
 * Import it for its side effect, and import it FIRST: ES imports evaluate in order, so a module imported after this
 * one sees the variables at module init, and a plain `process.loadEnvFile()` statement in the entry would run only
 * after every import had already read `process.env`.
 *
 * Like dotenv's default, a variable that is already set (the container's own environment) wins over the file, and a
 * missing `.env` is not an error: production gets its environment from the orchestrator and has no file.
 */
try {
  process.loadEnvFile();
} catch (err) {
  if ((err as NodeJS.ErrnoException).code !== 'ENOENT') throw err;
}
