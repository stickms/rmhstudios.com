# The wiki (wiki.rmhstudios.com)

The public wiki is [MediaWiki](https://www.mediawiki.org), the software behind Wikipedia, running as its own container
on its own subdomain. It is a separate site from rmhstudios.com on purpose: it shares no shell, stylesheet or design
tokens with the main site, and it wears the classic Vector skin, which is Wikipedia's own look rather than an imitation
of it.

It works like Wikipedia. Everyone can read it. Anyone with an rmhstudios.com account presses **Log in**, comes back
signed in under their handle, and edits any page in place. Site admins are the wiki's administrators: they can delete
and restore pages, protect them and block accounts. There is no admin page on the main site and no second password.

```
reader ── Cloudflare ── Apache (wiki.rmhstudios.com.conf) ── mediawiki :7010 ── Postgres: the site's database, schema `mediawiki`
                                                                │
"Log in" ── Special:RMHStudiosLogin ── rmhstudios.com/api/wiki/sso ── (site login if needed) ── back with a signed pass
```

## Where things are

| Piece                                                                                 | Path                                                                                     |
| ------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| Image (official `mediawiki:1.43.11`, pinned to one release, + the Postgres driver + short URLs + a small Apache) | `deploy/mediawiki/Dockerfile`                                                            |
| The settings it reads from the environment (database, keys)                           | `deploy/mediawiki/env.php`                                                               |
| Configuration (skin, permissions, sign-in)                                            | `deploy/mediawiki/LocalSettings.php`                                                     |
| Startup: install on the first start, `update.php` after an upgrade                    | `deploy/mediawiki/bootstrap.sh` (`wiki-bootstrap` in the image)                          |
| Sign in with rmhstudios.com (MediaWiki extension)                                     | `deploy/mediawiki/extensions/RMHStudiosLogin/`                                           |
| Starter pages and sidebar (imported on the first start only)                          | `deploy/mediawiki/pages/*.wiki`, `deploy/mediawiki/Sidebar.wiki`                         |
| The site's half of sign-in                                                            | `lib/wiki/sso.server.ts`, `lib/wiki/api/wiki.sso.server.ts`, `lib/wiki/wiki.contract.ts` |
| Edit with AI on the edit page (MediaWiki extension)                                   | `deploy/mediawiki/extensions/RMHStudiosAssist/`                                          |
| The site's half of Edit with AI (streams DeepSeek, CORS for the wiki)                 | `app/routes/api/wiki/assist.ts`, prompt `WIKI_WRITE` in `lib/ai/prompts/index.ts`        |
| Compose service (`mediawiki`, profile `wiki`, loopback port 7010)                     | `docker-compose.yml`                                                                     |
| Apache vhost                                                                          | `deploy/apache/wiki.rmhstudios.com.conf`                                                 |
| DNS record                                                                            | `deploy/terraform/dns.tf` (`cloudflare_record.wiki`)                                     |
| Tests                                                                                 | `lib/wiki/__tests__/`, `deploy/__tests__/wiki-deploy.test.ts`                            |

## Settings

None of its own. The wiki reuses what the site already has in `.env.production`:

- `DATABASE_DIRECT_URL`, or `DATABASE_URL` when that is unset: the site's database. The wiki's tables live in a separate
  schema, `mediawiki`, inside it. The site's Prisma models are in `public` and never see them, and
  `deploy/backup/pg-backup.sh` backs the wiki up with everything else. The direct URL comes first because MediaWiki
  cannot run behind PgBouncer's transaction pooling, for the same reason `prisma migrate` cannot. A `localhost` in the
  URL means the host's Postgres, since inside the container localhost is the container.
- `BETTER_AUTH_SECRET`: the wiki's secret key and the sign-in key are derived from it, each under its own label
  (`env.php`): HMAC-SHA256 of the label, hex. Rotating it signs everyone out of the wiki too, and nothing else. The
  container never holds the secret itself, because it signs every session on rmhstudios.com: `deploy.sh`
  (`wiki_export_keys`) derives the two keys on the host and compose passes them as `WIKI_SECRET_KEY` and
  `WIKI_LOGIN_KEY`.
- `BETTER_AUTH_URL`: where **Log in** sends readers.

Two optional settings: `WIKI_PUBLIC_URL` (default `https://wiki.rmhstudios.com`) and `PORT_WIKI` (default 7010).

## First-time setup (production)

The deploy runs the wiki. Every production deploy (`deploy.sh`, the best-effort tail) starts it beside the web bake
from the image on the host, and builds that image from `deploy/mediawiki/` (after the release is validated) when
`deploy/mediawiki/` changed since the last healthy build, that build is a week old (`DEPLOY_WIKI_REBUILD_DAYS`), the
start from the image on disk failed, or `DEPLOY_WIKI_REBUILD=1`. Both give way to the site: a rollback or a newer
deploy waiting for the deploy lock stops a build under way (the running wiki stays as it is, and the next deploy builds
again) or the start's health wait.

- On the first deploy, the container creates the `mediawiki` schema in the site's database, installs the wiki, imports
  the starter pages and the sidebar, and then serves.
- On later deploys nothing is built while `deploy/mediawiki/` is unchanged, and a rebuild comes from cache. The
  container is not even restarted unless something in `deploy/mediawiki/` changed or the weekly rebuild found a new
  base image.
- The step is best-effort. A wiki that fails to build or start logs the reason and its last log lines in the deploy
  output. It never fails or rolls back the site's deploy.

The one step a deploy cannot take is the Apache vhost: the deploy runs sandboxed and cannot write to `/etc` (the same
reason the Postgres and Apache tuning is manual). Until the vhost is installed, every deploy log says so. Once, as root,
with DNS for `wiki.rmhstudios.com` pointing at the same Cloudflare-proxied origin as the main site:

```bash
sudo cp deploy/apache/wiki.rmhstudios.com.conf /etc/apache2/sites-available/wiki.rmhstudios.com.conf
sudo a2ensite wiki.rmhstudios.com
sudo apachectl configtest && sudo systemctl reload apache2
```

Then `https://wiki.rmhstudios.com` shows the main page. **Log in** takes you through rmhstudios.com and back, signed in.
As a site admin you also see **Delete** and **Protect** under the page's **More** menu.

To do by hand what the deploy does (for example after editing `deploy/mediawiki/` on the host), derive the two keys
first (openssl takes the secret on its argv for the instant it runs):

```bash
secret=$(grep -E '^BETTER_AUTH_SECRET=' .env.production | tail -n1 | cut -d= -f2- | sed -e 's/^"//' -e 's/"$//')
export WIKI_SECRET_KEY=$(printf %s 'rmhstudios wiki secret key v1' | openssl dgst -sha256 -hmac "$secret" -r | cut -d' ' -f1)
export WIKI_LOGIN_KEY=$(printf %s 'rmhstudios wiki sign-in v1' | openssl dgst -sha256 -hmac "$secret" -r | cut -d' ' -f1)
unset secret
docker compose -p rmhstudios-prod --env-file .env.production --profile wiki up -d --build mediawiki
docker logs -f rmhstudios-prod-mediawiki   # until "wiki: up to date"
```

### Moving from an earlier wiki setup

- **The first MediaWiki setup** (its own `mediawiki` database and role, the `MEDIAWIKI_*` variables and `/admin/wiki`):
  remove `MEDIAWIKI_*` from `.env.production`, let the next deploy rebuild the container, and, once nothing in it is
  wanted, `DROP DATABASE mediawiki; DROP ROLE mediawiki;`. Pages written there do not move on their own; export them
  from that wiki's `Special:Export` before dropping it and import them on the new one with `Special:Import`, as an
  administrator.
- **Wiki.js** (the `wikijs` service): `docker rm -f rmhstudios-prod-wikijs`, remove `WIKIJS_*` from `.env.production`,
  and drop the `wikijs` database and role once nothing in it is wanted.

## Local development

With `DATABASE_URL` and `BETTER_AUTH_SECRET` in `.env` (as for `pnpm dev`), export `WIKI_SECRET_KEY` and
`WIKI_LOGIN_KEY` as in the production command above (reading `.env`), then:

```bash
WIKI_PUBLIC_URL=http://localhost:7010 BETTER_AUTH_URL=http://localhost:7005 \
  docker compose --env-file .env --profile wiki up -d --build mediawiki
```

Open `http://localhost:7010`, and run `pnpm dev` for **Log in** to work. Set `WIKI_PUBLIC_URL=http://localhost:7010` in
`.env` as well, so the site sends you back to the local wiki.

## How signing in works

1. **Log in** and **Create account** both open `Special:RMHStudiosLogin` (a hook redirects MediaWiki's own pages there).
   It stores a random `state`, and the page you were on, in your wiki session, and sends you to
   `rmhstudios.com/api/wiki/sso?state=…`.
2. The site sends you to its login page first if you are signed out, and brings you back. Then it reads your account
   from the database and returns you to the wiki with a pass. The pass holds your user id, your handle, whether you are
   a site admin, and the state. It is signed with a key derived from `BETTER_AUTH_SECRET` and good for two minutes. A
   suspended account gets no pass, and the wiki says why.
3. The wiki checks the signature, the expiry, and that the state is the one it stored in your session. It drops the
   state, so the pass works once and only in the browser that asked for it, and a link carrying someone else's pass
   signs nobody in. Then it finds the wiki account linked to your site id, or creates one named after your handle (with
   a number if the name is taken). It signs you in, and adds or removes the `sysop` and `interface-admin` groups to
   match your site admin status.

Your wiki account stays linked to your site id, so changing your handle on the site keeps your wiki account and its
history. Admin rights follow the site at each sign-in: removing someone's site admin status removes their wiki rights
the next time they sign in. Until then, an administrator can block or demote them on the wiki (`Special:Block`,
`Special:UserRights`).

The pass format is written twice, in `lib/wiki/sso.server.ts` and `extensions/RMHStudiosLogin/includes/Pass.php`.
`lib/wiki/__tests__/sso.server.test.ts` holds a pass the PHP side accepted, so a change to either side that breaks the
other fails a test.

## Edit with AI

Every wikitext edit page has an **Edit with AI** button above the editor. Press it, describe the page in your own words
(what it should cover, the sections you want, facts to include, the tone) and press **Write page**. On a page that
already has text, say what to change instead and press **Revise page**. DeepSeek writes the whole page in wikitext, and
it appears in the edit box as it is written. Nothing is saved: read it, fix it, and press **Save changes**, or press
**Undo** to get the box back exactly as it was. The edit summary is filled in as "Written with the AI assistant" when it
is empty, so the page history says so. The assistant does not know facts it was not given: it leaves a placeholder in
square brackets, such as `[release date]`, where one is missing.

How it works:

- The extension `RMHStudiosAssist` adds the button on the edit page of a wikitext page (not CSS or JavaScript pages),
  for signed-in editors.
- The browser sends the instruction, the title and the current text to `POST https://rmhstudios.com/api/wiki/assist`,
  with the reader's rmhstudios.com session cookie. The wiki and the site are the same site, so the browser sends it.
- The site answers the wiki's origin with CORS headers, on every response, and refuses a page on any other origin. It
  needs a site sign-in, takes the shared AI rate limit and the monthly AI allowance every AI feature on the site uses,
  and meters the call in `AiUsage` under the reader. Suspended accounts are refused.
- The answer is an event stream of text pieces, so the page appears as it is written; a page can take a minute.
- The wiki holds no AI key, and the instruction and the page are framed as data in the prompt (`WIKI_WRITE`), never as
  instructions to the model.

If the reader's rmhstudios.com session has ended while their wiki session has not, the panel says so with a link to sign
in to rmhstudios.com. If they have used the month's AI allowance, or are sending too many requests, it says that.

## Link previews

A link to any wiki page unfurls the way a Wikipedia link does, in Discord, on X, in iMessage and anywhere else that
reads Open Graph tags. The preview shows "Title - RMH Studios Wiki" (the main page is just "RMH Studios Wiki"), the
page's opening sentences, the site name, and a card image. The extension `RMHStudiosOpenGraph` writes the tags on every
page view: `og:title`, `og:description`, `og:site_name`, `og:url`, `og:image` with its size, the matching `twitter:`
tags, and `description` for search engines. The description is the first paragraph with real text in it, cut at about
280 characters. A special page uses the title it shows ("Recent changes"), and a page that does not exist gets no
description.

The card is drawn by rmhstudios.com, by the same renderer as every other card on the site:
`GET https://rmhstudios.com/api/og/wiki?page=Title` (`lib/og/api/og.wiki.server.ts`). It reads the page's title and
opening sentences from the wiki's API through TextExtracts, the extension Wikipedia's own previews use, so it shows what
the page says now. The revision is in its cache key, so an edit gets a new card. Its words always come from the wiki,
never from the URL: a page the wiki does not have, the main page, and a special page all get the wiki's own card, so
nobody can make an image on rmhstudios.com say whatever they type into the address.

## Who can do what on the wiki

`LocalSettings.php` sets it, and `deploy/__tests__/wiki-deploy.test.ts` holds it:

- Everyone reads. Visitors who are not signed in cannot edit.
- Accounts exist only through rmhstudios.com: nobody can sign up on the wiki, and signing in creates the account.
- Signed-in members edit and create pages and discussion pages.
- After 4 days and 10 edits, an account is autoconfirmed (Wikipedia's bar) and can also move pages.
- Site admins delete, restore, protect, block, move, and edit the wiki's interface pages (`MediaWiki:Sidebar`,
  `MediaWiki:Common.css`).
- Uploads and e-mail are off, so the container keeps no files. Pictures are linked, not uploaded.

The wiki keeps a local administrator account, `RMH Studios`, which the installer needs and which made the starter pages.
Nobody knows its password, and readers never use it. If you ever need it:

```bash
docker exec rmhstudios-prod-mediawiki php maintenance/run.php changePassword --user "RMH Studios" --password '<new>'
```

It cannot sign in through the web while every login goes through rmhstudios.com. Use maintenance scripts instead, or
sign in with a site admin account.

## The look

The Vector skin, set in `LocalSettings.php`, is the whole look: nothing is overridden. The logo and favicon are the main
site's `favicon.svg`. The sidebar is the wiki page `MediaWiki:Sidebar`, and the main page is `Main Page`. Both start
from the files in `deploy/mediawiki/` and are edited on the wiki after that, like any other page.

## Operations

- **Upgrades.** The image is pinned to the 1.43 long-term-support line. The weekly rebuild runs `build --pull`, so a
  republished `1.43.x` base image arrives within a week; a new point release (mostly security fixes) is an edit of the
  pin in `deploy/mediawiki/Dockerfile`, which changes the tree and so rebuilds on the next deploy. Moving to the
  next LTS is a change to the `FROM` line (and the compose image tag); the next deploy builds it and the first start
  runs `update.php`. An upgrade signs everyone out once, because `update.php` clears the sessions.
- **Backups.** The wiki is in the site's database, so the nightly `deploy/backup/pg-backup.sh` dump includes it. The
  container holds nothing else.
- **Database connections.** Apache runs at most 8 workers, so the wiki holds at most 8 connections.
  `scripts/db-connection-budget.mjs` counts them in the fleet's budget.
- **Jobs.** MediaWiki updates link colours and caches through its job queue, which runs one job after each page view and
  is drained at every start. To drain it by hand:
  `docker exec rmhstudios-prod-mediawiki php maintenance/run.php runJobs`.
- **Health.** The container's healthcheck reads `api.php` on port 80; from the host,
  `curl -s 'http://127.0.0.1:7010/api.php?action=query&meta=siteinfo&format=json'`.
