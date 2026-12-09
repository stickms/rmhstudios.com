const http = require('http');
const crypto = require('crypto');
const { spawn } = require('child_process');
const SECRET = process.env.WEBHOOK_SECRET;
if (!SECRET || SECRET === 'change-me') {
  console.error('FATAL: WEBHOOK_SECRET must be set to a secure value');
  process.exit(1);
}
const PORT = Number(process.env.WEBHOOK_PORT ?? 7002);
// Compose deploy (the production path). DEPLOY_SCRIPT can override the path.
const DEPLOY_SCRIPT = process.env.DEPLOY_SCRIPT || '/home/rmhstudios/rmhstudios.com/deploy.sh';
const PROJECT_DIR = process.env.DEPLOY_PROJECT_DIR || '/home/rmhstudios/rmhstudios.com';
const LOG_FILE = process.env.WEBHOOK_LOG_FILE || '/home/rmhstudios/webhook.log';

/* Map git refs to deploy environments */
const BRANCH_ENV_MAP = {
  'refs/heads/main': 'production',
};

const fs = require('fs');
const path = require('path');

/* The one thing this file needs from the release journal, kept here so the listener is a single file that runs from
   anywhere (it lives in the host's home directory, outside the repository checkout, so a relative import of
   deploy/release-state.mjs cannot resolve). Same rules as readState() in deploy/release-state.mjs; the parity test in
   lib/__tests__/release-webhook.test.ts keeps the two in step. */
const RELEASE_ID_PATTERN = /^[a-zA-Z0-9][a-zA-Z0-9_-]{0,95}$/;
function readState(dir, name) {
  if (!RELEASE_ID_PATTERN.test(name)) throw new Error('Invalid release identity');
  const file = path.join(dir, `${name}.json`);
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : null;
}
const acceptedReleases = new Map();

/* The GHCR repositories a prefetch pulls from. Only from this listener's own environment, never from a request: they
   are the names deploy.sh pulls (same variables, same defaults; deploy.sh inherits this environment), and a signed
   request names only digests. */
const PREFETCH_IMAGES = {
  web: process.env.GHCR_IMAGE || 'ghcr.io/stickms/rmhstudios-app',
  full: process.env.GHCR_IMAGE_FULL || 'ghcr.io/stickms/rmhstudios-app-full',
  exchange: process.env.GHCR_IMAGE_EXCHANGE || 'ghcr.io/stickms/rmhstudios-exchange',
};
const DIGEST_PATTERN = /^sha256:[0-9a-f]{64}$/;
const prefetchRequests = new Set();

/* A fixed PATH for the deploy (no inherited surprises), plus the directory of
   the node running THIS listener first: deploy.sh runs node for the release
   journal, and node is often not in the system directories (nvm/fnm/volta/tarball
   installs). The listener is itself a node process, so it always knows where. */
const DEPLOY_PATH = [
  path.dirname(process.execPath),
  '/usr/local/sbin',
  '/usr/local/bin',
  '/usr/sbin',
  '/usr/bin',
  '/sbin',
  '/bin',
]
  .filter((dir, index, all) => all.indexOf(dir) === index)
  .join(path.delimiter);

/* `name` as found in one of the deploy PATH's directories (executable), or ''. */
function onPath(name) {
  for (const dir of DEPLOY_PATH.split(path.delimiter)) {
    const file = path.join(dir, name);
    try {
      fs.accessSync(file, fs.constants.X_OK);
      return file;
    } catch {
      /* not here */
    }
  }
  return '';
}

function logMsg(msg) {
  const line = `[${new Date().toISOString()}] ${msg}\n`;
  process.stdout.write(line);
  fs.appendFileSync(LOG_FILE, line);
}

http
  .createServer((req, res) => {
    if (req.method !== 'POST' || req.url !== '/webhook') {
      res.writeHead(404);
      return res.end();
    }

    let body = '';
    req.on('data', (chunk) => {
      body += chunk;
      if (body.length > 65536) req.destroy();
    });
    req.on('end', async () => {
      const sig = req.headers['x-hub-signature-256'];
      const expected = 'sha256=' + crypto.createHmac('sha256', SECRET).update(body).digest('hex');

      // Constant-time signature comparison. `timingSafeEqual` throws on a
      // length mismatch, so guard on presence + equal length first: a
      // missing header or a wrong-length signature is treated as invalid
      // without throwing.
      const sigBuf = Buffer.from(sig || '', 'utf8');
      const expBuf = Buffer.from(expected, 'utf8');
      if (!sig || sigBuf.length !== expBuf.length || !crypto.timingSafeEqual(sigBuf, expBuf)) {
        // Never log the server-computed `expected` HMAC or the secret length —
        // doing so would weaken the signature gate. Only log non-sensitive context.
        logMsg(`WARN: Invalid signature — rejected. bodyLen=${body.length} hasSig=${!!sig}`);
        res.writeHead(401);
        return res.end('Unauthorized');
      }

      let payload;
      try {
        payload = JSON.parse(body);
      } catch {
        res.writeHead(400);
        return res.end('Bad JSON');
      }
      if (!payload || typeof payload !== 'object' || Array.isArray(payload)) {
        res.writeHead(400);
        return res.end('Expected a release object');
      }

      const releaseId = payload.release_id;
      if (typeof releaseId !== 'string' || !/^release-[a-zA-Z0-9_-]{1,80}$/.test(releaseId)) {
        res.writeHead(400);
        return res.end('A valid release_id is required');
      }
      if (payload.action === 'status') {
        try {
          const state = readState(
            process.env.DEPLOY_STATE_DIR || `${PROJECT_DIR}/.deploy/releases`,
            releaseId,
          );
          res.writeHead(state ? 200 : 404, {
            'Content-Type': 'application/json',
            'Cache-Control': 'no-store',
          });
          return res.end(JSON.stringify(state || { phase: 'not-found' }));
        } catch {
          res.writeHead(503);
          return res.end('Release status unavailable');
        }
      }

      /* CI pushed a release's images: pull them now (deploy/prefetch-images.sh), so the deploy that follows minutes
         later, after the CI gate and the integration suite, finds them on disk instead of spending ~50 s pulling.
         Best effort and fire-and-forget: the script waits its turn behind another prefetch, skips when disk is short,
         never touches a container or a release tag, and records nothing in the release journal. Only the digests
         come from the request (strictly validated); the repositories are this listener's own (PREFETCH_IMAGES).
         Two kinds of request, told apart by the action and the release id:
           action=prefetch
           release-prefetch-<run>-<attempt>          a merge's release (deploy.yml);
           action=prefetch-pr
           release-prefetch-pr<n>-<run>-<attempt>    a pull request's tested candidate, before it merges
                                                     (candidate-image.yml), tagged in that pull request's own namespace;
           release-prefetch-pr<n>-drop-<run>-<attempt> with `drop: true`: the pull request closed unmerged
                                                     (candidate-prefetch-drop.yml), or merged and its release ran
                                                     (deploy.yml release-completion), so remove its prefetch tags.
                                                     It removes nothing else and pulls nothing.
         A pull request's requests use their own action so that a listener from before them (this file is updated by
         hand, deploy/README.md) ignores them as an unknown push instead of running them as a merge's prefetch, with
         no cap and no giving way to a deploy. */
      if (payload.action === 'prefetch' || payload.action === 'prefetch-pr') {
        const prMatch = /^release-prefetch-pr(\d{1,10})-(drop-)?(\d{1,18})-\d{1,6}$/.exec(releaseId);
        const runMatch = /^release-prefetch-(\d{1,18})-\d{1,6}$/.exec(releaseId);
        if ((payload.action === 'prefetch-pr') !== Boolean(prMatch)) {
          res.writeHead(400);
          return res.end('A pull request prefetch (release-prefetch-pr<n>-…) uses action=prefetch-pr, and only it does');
        }
        const drop = payload.drop === true;
        if (drop !== Boolean(prMatch && prMatch[2])) {
          res.writeHead(400);
          return res.end('A drop names a pull request (release-prefetch-pr<n>-drop-…) and only a drop does');
        }
        const script = process.env.PREFETCH_SCRIPT || path.join(PROJECT_DIR, 'deploy/prefetch-images.sh');
        if (drop) {
          if (prefetchRequests.has(releaseId)) {
            res.writeHead(202);
            return res.end('Drop already requested');
          }
          if (!fs.existsSync(script)) {
            res.writeHead(503);
            return res.end('Prefetch is not available on this host yet');
          }
          prefetchRequests.add(releaseId);
          if (prefetchRequests.size > 256) prefetchRequests.delete(prefetchRequests.values().next().value);
          logMsg(`Prefetch ${releaseId}: dropping pull request #${prMatch[1]}'s prefetch tags`);
          const logFd = fs.openSync(LOG_FILE, 'a');
          const child = spawn(process.env.DEPLOY_SHELL || 'bash', [script, '--drop-pr', prMatch[1]], {
            detached: true,
            stdio: ['ignore', logFd, logFd],
            cwd: PROJECT_DIR,
            env: { ...process.env, PATH: DEPLOY_PATH, PREFETCH_REPOSITORIES: Object.values(PREFETCH_IMAGES).join(' ') },
          });
          fs.closeSync(logFd);
          child.once('error', (error) => {
            prefetchRequests.delete(releaseId);
            logMsg(`Prefetch drop failed to start: ${error.message}`);
            res.writeHead(503);
            res.end('Prefetch drop failed to start');
          });
          child.once('spawn', () => {
            res.writeHead(202);
            res.end('Dropping');
            child.unref();
          });
          return;
        }
        const digests = [
          ['web', payload.web_digest],
          ['full', payload.full_digest],
          ['exchange', payload.exchange_digest],
        ];
        for (const [name, digest] of digests) {
          const optional = name === 'exchange';
          if (optional && (digest === undefined || digest === null || digest === '')) continue;
          if (typeof digest !== 'string' || !DIGEST_PATTERN.test(digest)) {
            res.writeHead(400);
            return res.end(`A valid ${name} image digest is required`);
          }
        }
        if (prefetchRequests.has(releaseId)) {
          res.writeHead(202);
          return res.end('Prefetch already requested');
        }
        if (!fs.existsSync(script)) {
          logMsg(`Prefetch ${releaseId} ignored: ${script} is not in this checkout yet`);
          res.writeHead(503);
          return res.end('Prefetch is not available on this host yet');
        }
        const refs = digests
          .filter(([, digest]) => typeof digest === 'string' && DIGEST_PATTERN.test(digest))
          .map(([name, digest]) => `${PREFETCH_IMAGES[name]}@${digest}`);
        const runId = (prMatch ? prMatch[3] : runMatch && runMatch[1]) || '0';
        /* Lower priority for the script and the docker CLI. The download and extraction run inside dockerd, which
           neither reaches; what keeps a prefetch light is the script itself (one prefetch at a time, nothing to do
           when the images are on disk, and pull requests' prefetches capped and removed when done). */
        const shell = process.env.DEPLOY_SHELL || 'bash';
        const nice = onPath('nice');
        const ionice = onPath('ionice');
        const argv = [
          ...(ionice ? [ionice, '-c', '3'] : []),
          ...(nice ? [nice, '-n', '10'] : []),
          shell,
          script,
          ...refs,
        ];
        prefetchRequests.add(releaseId);
        if (prefetchRequests.size > 256) prefetchRequests.delete(prefetchRequests.values().next().value);
        logMsg(`Prefetch ${releaseId}: pulling ${refs.join(' ')}`);
        const logFd = fs.openSync(LOG_FILE, 'a');
        const child = spawn(argv[0], argv.slice(1), {
          detached: true,
          stdio: ['ignore', logFd, logFd],
          cwd: PROJECT_DIR,
          env: {
            ...process.env,
            PATH: DEPLOY_PATH,
            PREFETCH_RUN_ID: runId,
            // A pull request's prefetch: its own tag namespace, replaced by its next one, capped and dropped on close.
            PREFETCH_PR: prMatch ? prMatch[1] : '',
            PREFETCH_REPOSITORIES: Object.values(PREFETCH_IMAGES).join(' '),
          },
        });
        fs.closeSync(logFd);
        child.once('error', (error) => {
          prefetchRequests.delete(releaseId);
          logMsg(`Prefetch process failed to start: ${error.message}`);
          res.writeHead(503);
          res.end('Prefetch process failed to start');
        });
        child.once('spawn', () => {
          res.writeHead(202);
          res.end('Prefetching');
          child.unref();
        });
        return;
      }

      /* Post-deploy verification failed (CI runs the slow suites AFTER the release
         ships): put the previous release back. The bad release's own journal entry
         names what was serving before it, so the request carries only the id —
         nothing here is attacker-chosen beyond which already-journaled release to
         undo. deploy.sh refuses (DEPLOY_EXPECT_LIVE_ID) unless that release is
         still the live one, so a stale or repeated request cannot roll back a newer
         release; it queues behind any deploy in progress on the same flock. */
      if (payload.action === 'rollback') {
        const stateDir = process.env.DEPLOY_STATE_DIR || `${PROJECT_DIR}/.deploy/releases`;
        let bad;
        try {
          bad = readState(stateDir, releaseId);
          const rollbackId = `release-rollback-${releaseId.slice('release-'.length)}`.slice(0, 89);
          const previous = bad && bad.previous;
          const digest = (ref) =>
            String(ref || '')
              .split('@')
              .pop();
          if (
            !bad ||
            !previous ||
            !/^[0-9a-f]{40}$/.test(previous.sha || '') ||
            !/^sha256:[0-9a-f]{64}$/.test(digest(previous.webDigest)) ||
            !/^sha256:[0-9a-f]{64}$/.test(digest(previous.fullDigest))
          ) {
            res.writeHead(409);
            return res.end('No journaled previous release to roll back to');
          }
          if (readState(stateDir, rollbackId) || acceptedReleases.has(rollbackId)) {
            res.writeHead(202);
            return res.end('Rollback already requested');
          }
          acceptedReleases.set(rollbackId, previous.sha);
          const reason = String(payload.reason || 'post-deploy verification failed').slice(0, 200);
          logMsg(
            `Rollback of ${releaseId} requested (${reason}) — restoring ${previous.sha.slice(0, 7)}`,
          );
          const logFd = fs.openSync(LOG_FILE, 'a');
          const child = spawn(
            process.env.DEPLOY_SHELL || 'bash',
            [DEPLOY_SCRIPT, 'production', previous.sha],
            {
              detached: true,
              stdio: ['ignore', logFd, logFd],
              cwd: PROJECT_DIR,
              env: {
                ...process.env,
                PATH: DEPLOY_PATH,
                ALLOW_OLDER_DEPLOY: '1',
                POST_DEPLOY_GUARD: '0',
                DEPLOY_EXPECT_LIVE_ID: releaseId,
                DEPLOY_DISCORD_MSG_ID: '',
                DEPLOY_RELEASE_ID: rollbackId,
                DEPLOY_REQUESTED_AT: String(Math.floor(Date.now() / 1000)),
                RELEASE_EXPECT_WEB_DIGEST: digest(previous.webDigest),
                RELEASE_EXPECT_FULL_DIGEST: digest(previous.fullDigest),
              },
            },
          );
          fs.closeSync(logFd);
          child.once('error', (error) => {
            acceptedReleases.delete(rollbackId);
            logMsg(`Rollback process failed to start: ${error.message}`);
            res.writeHead(503);
            res.end('Rollback process failed to start');
          });
          child.once('spawn', () => {
            res.writeHead(202);
            res.end('Rolling back');
            child.unref();
          });
          return;
        } catch {
          res.writeHead(503);
          return res.end('Release journal unavailable');
        }
      }

      const environment = BRANCH_ENV_MAP[payload.ref];
      if (!environment) {
        logMsg(`Ignored push to ${payload.ref} (no matching environment)`);
        res.writeHead(200);
        return res.end('Ignored');
      }

      /* The exact commit whose images GitHub Actions built + pushed to GHCR.
             deploy.sh pulls this SHA's images and checks out this SHA, so the
             running code and the image always match. This request is now sent by
             the CI build workflow AFTER the push+build (not by GitHub's raw push
             webhook), which is what sequences the deploy after the image exists.
             Reject a missing or invalid SHA before it becomes a process argument;
             an authenticated release must never silently use the branch tip. */
      const rawSha = typeof payload.after === 'string' ? payload.after : '';
      if (!/^[0-9a-f]{40}$/.test(rawSha)) {
        res.writeHead(400);
        return res.end('An exact commit SHA is required');
      }
      const sha = rawSha;
      const images = payload.images;
      if (
        !images ||
        !/^sha256:[0-9a-f]{64}$/.test(images.web || '') ||
        !/^sha256:[0-9a-f]{64}$/.test(images.full || '')
      ) {
        res.writeHead(400);
        return res.end('Approved candidate image digests are required');
      }
      // The exchange digest is optional (releases from before rmx-server joined the bake have none) but, when sent,
      // must be well formed: a bad one is refused, never dropped into a by-tag pull.
      if (images.exchange !== undefined && !/^sha256:[0-9a-f]{64}$/.test(images.exchange || '')) {
        res.writeHead(400);
        return res.end('Malformed exchange image digest');
      }
      const deployArgs = [DEPLOY_SCRIPT, environment, sha];
      try {
        const previousRequest = readState(
          process.env.DEPLOY_STATE_DIR || `${PROJECT_DIR}/.deploy/releases`,
          releaseId,
        );
        if (previousRequest) {
          res.writeHead(previousRequest.sha === sha ? 202 : 409);
          return res.end('Release identity already recorded');
        }
      } catch {
        res.writeHead(503);
        return res.end('Release journal unavailable');
      }
      if (acceptedReleases.has(releaseId)) {
        res.writeHead(acceptedReleases.get(releaseId) === sha ? 202 : 409);
        return res.end('Release already accepted');
      }
      acceptedReleases.set(releaseId, sha);
      // Bound process-local replay memory; durable release files retain history.
      if (acceptedReleases.size > 1024)
        acceptedReleases.delete(acceptedReleases.keys().next().value);

      /* Discord message id from the CI build phase. Passing it to deploy.sh
             (via DEPLOY_DISCORD_MSG_ID) lets it EDIT the same message through the
             deploy phase, so push → build → deploy is one evolving embed. It comes
             in the `X-Discord-Msg-Id` HEADER (kept out of the signed JSON body — a
             19-digit id in the body tripped an origin WAF PAN/numeric rule and the
             POST was blocked with a 400). Fall back to a body field for safety.
             Validate it's a snowflake before it becomes an env value; empty =
             deploy.sh posts its own message. */
      const rawMid =
        req.headers['x-discord-msg-id'] ||
        (typeof payload.discord_msg_id === 'string' ? payload.discord_msg_id : '');
      const discordMsgId = /^[0-9]{5,25}$/.test(rawMid) ? rawMid : '';

      logMsg(
        `Deploy request for ${payload.ref} (${sha ? sha.slice(0, 7) : 'tip'}) — triggering ${environment} deploy`,
      );
      /* Run deploy script detached so it outlives the request */
      const logFd = fs.openSync(LOG_FILE, 'a');
      const child = spawn(process.env.DEPLOY_SHELL || 'bash', deployArgs, {
        detached: true,
        stdio: ['ignore', logFd, logFd],
        cwd: PROJECT_DIR,
        env: {
          ...process.env,
          PATH: DEPLOY_PATH,
          DEPLOY_DISCORD_MSG_ID: discordMsgId,
          DEPLOY_RELEASE_ID: releaseId,
          DEPLOY_REQUESTED_AT: String(Math.floor(Date.now() / 1000)),
          RELEASE_EXPECT_WEB_DIGEST: images.web,
          RELEASE_EXPECT_FULL_DIGEST: images.full,
          // Optional: a release built before rmx-server joined the bake has none, and deploy.sh then pulls by SHA tag.
          RELEASE_EXPECT_EXCHANGE_DIGEST: images.exchange || '',
        },
      });
      fs.closeSync(logFd);
      child.once('error', (error) => {
        acceptedReleases.delete(releaseId);
        logMsg(`Release process failed to start: ${error.message}`);
        res.writeHead(503);
        res.end('Release process failed to start');
      });
      child.once('spawn', () => {
        res.writeHead(202);
        res.end(`Deploying ${environment}`);
        child.unref();
      });
    });
  })
  .listen(PORT, '127.0.0.1', function () {
    logMsg(`Webhook server listening on 127.0.0.1:${this.address().port}`);
  });
