# RMH Studios

[rmhstudios.com](https://rmhstudios.com) is a social site with games and apps built in. The home page opens with what is
new and unrolls into a feed of short posts, called RMHarks, with profiles, threads, communities, direct messages and
calls around it. The same account plays 25 browser games and uses 18 apps, from a watch-together room and a typing racer
to a browser music studio and a D&D character builder. One coin wallet works across all of them. The site runs in 9
languages, Arabic right-to-left included, in Day and Night.

![The home feed in Day on a desktop, with the site's places riding as drops on a planet of dark water at the left edge](docs/images/readme/home-day.webp)

<table>
  <tr>
    <td width="50%"><img src="docs/images/readme/home-night.webp" alt="The home feed in Night on a desktop, on a rust-coloured ground with trending tags and people to follow in the margin"></td>
    <td width="50%"><img src="docs/images/readme/globe-open.webp" alt="The globe opened over the Games page, every place of the site in a ring of drops around it"></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/images/readme/home-phone.webp" width="560" alt="Three phones: the home feed in Day over its chain of drops, the globe open, and the library in Night"></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/images/readme/pages.webp" alt="Six pages, each on a ground of its own: Games, Services, Library, Store, Communities and Ventures"></td>
  </tr>
</table>

## What's on the site

- **Feed and social.** Posts with pictures, link cards and polls; replies and threads; explore, search, tags, custom
  feeds, lists and saves; profiles at `/u/<handle>`; communities at `/c/<slug>`; messages and voice and video calls.
- **Games.** 25 browser games, from party games for a room of friends to arcade, strategy, cozy and daily puzzles, with
  shared leaderboards, seasons, tournaments, replays and cloud saves. Several are multiplayer and several are 3D.
- **Apps.** 18, among them RMHTube (watch together), RMH Type (typing races), RMH Studio (a browser DAW), RMH Music, RMH
  Study, RMHCharacters (D&D 5e and Pathfinder 2e) and RMexcHange (a simulated exchange).
- **Ventures and services.** Studio microsites at [`/ventures`](https://rmhstudios.com/ventures) and
  [`/services`](https://rmhstudios.com/services), each with its own look.
- **Economy.** One coin wallet: a store with site themes, a market, predictions, quests, achievements and memberships.
  Members can design and sell their own themes.
- **Developer API.** A scoped, versioned public API under `/api/v1`, with an OpenAPI spec, an explorer at
  [`/developer/explorer`](https://rmhstudios.com/developer/explorer) and a TypeScript SDK.

Every main page is a set of its own: Games is a marquee over a wall of posters, Settings a mixing desk, a profile a
backstage pass ([what is built and what is next](docs/design/sets.md)). One frame holds them all, and its navigation is
[a globe of plasma](docs/design/navigation.md): a tree of lightning grows in it, with a limb for each place
that ends beside its name. Games and full-screen apps keep their own looks.

## For developers

### Run it locally

You need Node 26 (see `.nvmrc`), pnpm (pinned in `package.json`) and PostgreSQL.

```bash
git clone https://github.com/stickms/rmhstudios.com.git
cd rmhstudios.com
cp .env.example .env   # set DATABASE_URL and BETTER_AUTH_SECRET at least
pnpm install
pnpm db:migrate        # create the schema in a local, disposable database
pnpm dev               # http://localhost:7005
```

`pnpm dev` starts the TanStack Start app with its Socket.IO hubs and background workers. React draws every page there;
[docs/web-rs.md](docs/web-rs.md#run-it) says how to run the Rust pages. `pnpm test <path>`, `pnpm typecheck` and `pnpm
lint` check a change, and `pnpm check:consistency` is the gate to run before every commit.

### Where to read next

| You want to…                                    | Read                                                                                                     |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| Find where a change belongs and what to rerun   | [CLAUDE.md](CLAUDE.md), the map for people and agents alike (also linked from [AGENTS.md](AGENTS.md))    |
| See every doc and which are current             | [docs/README.md](docs/README.md)                                                                         |
| Understand the services and how they fit        | [docs/architecture.md](docs/architecture.md)                                                             |
| Add a page or an API route                      | [app/CLAUDE.md](app/CLAUDE.md), [components/CLAUDE.md](components/CLAUDE.md)                             |
| Build or change a game or app                   | [features/CLAUDE.md](features/CLAUDE.md)                                                                 |
| Work with stored data and shared logic          | [lib/CLAUDE.md](lib/CLAUDE.md)                                                                           |
| Work on realtime hubs, workers or Go services   | [server/CLAUDE.md](server/CLAUDE.md), [go-services/CLAUDE.md](go-services/CLAUDE.md)                     |
| Work on a page drawn by Rust, or find out if one is | [docs/web-rs.md](docs/web-rs.md) |
| Redesign a main page                            | [docs/design/sets.md](docs/design/sets.md)                                                               |
| Work on the globe or the space behind the pages | [docs/design/navigation.md](docs/design/navigation.md), [docs/design/epoch.md](docs/design/epoch.md) |
| Let another site or game sign in with RMH Studios | [docs/hosted-worlds.md](docs/hosted-worlds.md) |
| Change the UI                                   | [design.md](design.md), then [docs/design-language.md](docs/design-language.md) and [docs/page-consistency.md](docs/page-consistency.md) |
| Use design references and assets                | [docs/design-sources.md](docs/design-sources.md) (rules and the shelf of licensed sources)               |
| Run the right tests                             | [docs/testing.md](docs/testing.md)                                                                       |
| Add or change wording                           | [docs/translations.md](docs/translations.md)                                                             |
| Build on the public API                         | [docs/developer-api](docs/developer-api/index.md) and the SDK in [packages/sdk](packages/sdk)            |
| Deploy or operate production                    | [deploy/README.md](deploy/README.md)                                                                     |

### How it is built

A Rust web server (Leptos and hyper) stands in front and draws the pages that have moved to it; TanStack Start and React
draw the rest on a Node (Nitro) server, which also answers the API, with Drizzle on PostgreSQL. The site is moving to
Rust one section at a time ([docs/web-rs.md](docs/web-rs.md)). Node also runs the Socket.IO hubs and the pg-boss
workers. Go runs the status dashboard and the asset streamer, and two more Rust services run the RMexcHange matching
engine and the crossing between players of hosted worlds. Production is Docker Compose on a VPS behind Apache and
Cloudflare. A push to `main` builds the images and deploys with a blue/green swap of the web container. Details are in
[docs/architecture.md](docs/architecture.md).

```text
app/           Routes (app/routes/_site holds the pages in the site shell)
features/<id>/ Self-contained games and apps
components/    Shared React components
lib/           Shared logic and domains (*.server.ts is server-only)
server/        Node hubs and workers
web-rs/        Rust web server, the pages it draws (Leptos), and the crossing
go-services/   Go status and assets services
exchange/      Rust exchange engine
drizzle/       Database migrations (the schema is lib/db/schema)
packages/sdk/  Generated developer SDK
docs/          Reference docs, runbooks and design docs
deploy/        Apache, blue/green swap, Postgres, backups
```

## Credits

Design assets and their licences: [docs/design-sources.md](docs/design-sources.md). Game art:
[docs/game-art-credits.md](docs/game-art-credits.md). README screenshots:
[docs/images/readme/CREDITS.md](docs/images/readme/CREDITS.md). The repository is private and carries no open-source
licence.
