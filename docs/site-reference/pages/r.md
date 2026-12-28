<!--
  GENERATED FILE — do not edit by hand.
  Source: app/routes/, lib/catalog.
  Regenerate with `pnpm docs:site`.
-->

# Page routes: R

Routes whose URL starts with `r`. See the [page inventory](../pages.md) for how to read the columns.

## Site shell

Standard pages, rendered inside the sidebar shell.

| URL | Title | Access | Source |
| --- | ----- | ------ | ------ |
| `/reading` | redirects to `/library?view=reading` | public | `app/routes/_site/reading/index.tsx` |
| `/rings` | Webrings | public | `app/routes/_site/rings/index.tsx` |
| `/rings/:slug` | Webring | public | `app/routes/_site/rings/$slug.tsx` |
| `/rmexchange/trade/:id` | — | public | `app/routes/_site/rmexchange.trade.$id.tsx` |
| `/rmhbox-packs` | RMH Box Prompt Packs | public | `app/routes/_site/rmhbox-packs.tsx` |
| `/roadmap` | Roadmap & requests | public | `app/routes/_site/roadmap.tsx` |

## Full-screen

Games, apps and standalone pages that intentionally render without the site shell.

| URL | Title | Access | Source |
| --- | ----- | ------ | ------ |
| `/rebar-rutabaga` | Rebar & Rutabaga \| Nine spherified courses in a Göteborg rebar foundry | public | `app/routes/rebar-rutabaga/index.tsx` |
| `/rebar-rutabaga/cellar` | The cellar — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/cellar.tsx` |
| `/rebar-rutabaga/house` | The house — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/house.tsx` |
| `/rebar-rutabaga/kitchen` | The kitchen — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/kitchen.tsx` |
| `/rebar-rutabaga/menu` | The menu — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/menu/index.tsx` |
| `/rebar-rutabaga/menu/:course` | — | public | `app/routes/rebar-rutabaga/menu/$course.tsx` |
| `/rebar-rutabaga/private-dining` | Private dining — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/private-dining.tsx` |
| `/rebar-rutabaga/reservations` | Reservations — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/reservations.tsx` |
| `/rebar-rutabaga/rooms` | The rooms — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/rooms.tsx` |
| `/rebar-rutabaga/visit` | Visit — Rebar & Rutabaga | public | `app/routes/rebar-rutabaga/visit.tsx` |
| `/ref/:code` | Join RMH Studios | public | `app/routes/ref.$code.tsx` |
| `/replays/:id` | — | public | `app/routes/replays.$id.tsx` |
| `/reset-password` | Reset password | public | `app/routes/reset-password.tsx` |
| `/rmexchange` | — | public | `app/routes/rmexchange/index.tsx` |
| `/rmexchange/account` | RMexcHange Account | public | `app/routes/rmexchange/account.tsx` |
| `/rmexchange/api` | RMexcHange API | public | `app/routes/rmexchange/api.tsx` |
| `/rmexchange/leaderboard` | RMexcHange Leaderboard | public | `app/routes/rmexchange/leaderboard.tsx` |
| `/rmexchange/street` | RMexcHange Street | public | `app/routes/rmexchange/street.tsx` |
| `/rmh-capital` | — | public | `app/routes/rmh-capital/index.tsx` |
| `/rmh-capital/businesses` | — | public | `app/routes/rmh-capital/businesses/index.tsx` |
| `/rmh-capital/businesses/:id` | — | public | `app/routes/rmh-capital/businesses/$id.tsx` |
| `/rmh-capital/careers` | — | public | `app/routes/rmh-capital/careers.tsx` |
| `/rmh-capital/careers/apply/:track` | — | public | `app/routes/rmh-capital/careers_/apply/$track.tsx` |
| `/rmh-capital/contact` | — | public | `app/routes/rmh-capital/contact.tsx` |
| `/rmh-capital/deals` | — | public | `app/routes/rmh-capital/deals/index.tsx` |
| `/rmh-capital/deals/:id` | — | public | `app/routes/rmh-capital/deals/$id.tsx` |
| `/rmh-capital/firm` | — | public | `app/routes/rmh-capital/firm.tsx` |
| `/rmh-capital/governance` | redirects to `/rmh-capital/team` | public | `app/routes/rmh-capital/governance.tsx` |
| `/rmh-capital/history` | — | public | `app/routes/rmh-capital/history.tsx` |
| `/rmh-capital/insights` | — | public | `app/routes/rmh-capital/insights/index.tsx` |
| `/rmh-capital/insights/:slug` | — | public | `app/routes/rmh-capital/insights/$slug.tsx` |
| `/rmh-capital/platform` | — | public | `app/routes/rmh-capital/platform.tsx` |
| `/rmh-capital/strategy` | redirects to `/rmh-capital/platform` | public | `app/routes/rmh-capital/strategy.tsx` |
| `/rmh-capital/team` | — | public | `app/routes/rmh-capital/team.tsx` |
| `/rmh-cars` | RMH Cars: the Royal Mews | public | `app/routes/rmh-cars/index.tsx` |
| `/rmh-cars/:page` | — | public | `app/routes/rmh-cars/$page.tsx` |
| `/rmh-cars/drive` | Drive with RMH \| RMH Cars | public | `app/routes/rmh-cars/drive.tsx` |
| `/rmh-cars/models` | The showroom \| RMH Cars | public | `app/routes/rmh-cars/models/index.tsx` |
| `/rmh-cars/models/:model` | — | public | `app/routes/rmh-cars/models/$model.tsx` |
| `/rmh-cars/ride` | Request a ride \| RMH Cars | public | `app/routes/rmh-cars/ride.tsx` |
| `/rmh-datacenter` | — | public | `app/routes/rmh-datacenter/index.tsx` |
| `/rmh-datacenter/contact` | — | public | `app/routes/rmh-datacenter/contact.tsx` |
| `/rmh-datacenter/cooling` | — | public | `app/routes/rmh-datacenter/cooling.tsx` |
| `/rmh-datacenter/facilities` | — | public | `app/routes/rmh-datacenter/facilities/index.tsx` |
| `/rmh-datacenter/facilities/:campus` | — | public | `app/routes/rmh-datacenter/facilities/$campus.tsx` |
| `/rmh-datacenter/network` | — | public | `app/routes/rmh-datacenter/network.tsx` |
| `/rmh-datacenter/platform` | — | public | `app/routes/rmh-datacenter/platform.tsx` |
| `/rmh-datacenter/power` | — | public | `app/routes/rmh-datacenter/power.tsx` |
| `/rmh-datacenter/sla` | — | public | `app/routes/rmh-datacenter/sla.tsx` |
| `/rmh-datacenter/sustainability` | — | public | `app/routes/rmh-datacenter/sustainability.tsx` |
| `/rmh-datacenter/tour` | — | public | `app/routes/rmh-datacenter/tour.tsx` |
| `/rmh-fashion` | RMH Fashion: a wardrobe cut to the one who wears it | public | `app/routes/rmh-fashion/index.tsx` |
| `/rmh-fashion/appointments` | Salons and appointments — RMH Fashion | public | `app/routes/rmh-fashion/appointments.tsx` |
| `/rmh-fashion/atelier` | Atelier — RMH Fashion | public | `app/routes/rmh-fashion/atelier.tsx` |
| `/rmh-fashion/collections` | Collections — RMH Fashion | public | `app/routes/rmh-fashion/collections/index.tsx` |
| `/rmh-fashion/collections/:id` | — | public | `app/routes/rmh-fashion/collections/$id.tsx` |
| `/rmh-fashion/lookbook` | Lookbook — RMH Fashion | public | `app/routes/rmh-fashion/lookbook.tsx` |
| `/rmh-fashion/maison` | The Maison — RMH Fashion | public | `app/routes/rmh-fashion/maison.tsx` |
| `/rmh-fashion/studio` | Studio — RMH Fashion | public | `app/routes/rmh-fashion/studio.tsx` |
| `/rmh-internal-affairs` | — | public | `app/routes/rmh-internal-affairs.ts` |
| `/rmh-internal-affairs/:page` | — | public | `app/routes/rmh-internal-affairs.$page.ts` |
| `/rmh-pmc` | — | public | `app/routes/rmh-pmc/index.tsx` |
| `/rmh-pmc/capabilities` | — | public | `app/routes/rmh-pmc/capabilities/index.tsx` |
| `/rmh-pmc/capabilities/:id` | — | public | `app/routes/rmh-pmc/capabilities/$id.tsx` |
| `/rmh-pmc/careers` | — | public | `app/routes/rmh-pmc/careers.tsx` |
| `/rmh-pmc/command` | — | public | `app/routes/rmh-pmc/command.tsx` |
| `/rmh-pmc/contact` | — | public | `app/routes/rmh-pmc/contact.tsx` |
| `/rmh-pmc/intelligence` | redirects to `/rmh-pmc/capabilities/$id` | public | `app/routes/rmh-pmc/intelligence.tsx` |
| `/rmh-pmc/newsroom` | redirects to `/rmh-pmc/operations` | public | `app/routes/rmh-pmc/newsroom/index.tsx` |
| `/rmh-pmc/newsroom/:slug` | — | public | `app/routes/rmh-pmc/newsroom/$slug.tsx` |
| `/rmh-pmc/operations` | — | public | `app/routes/rmh-pmc/operations.tsx` |
| `/rmh-pmc/operators` | redirects to `/rmh-pmc/careers` | public | `app/routes/rmh-pmc/operators.tsx` |
| `/rmh-research` | — | public | `app/routes/rmh-research/index.tsx` |
| `/rmh-research/archive` | redirects to `/rmh-research/search` | public | `app/routes/rmh-research/archive.tsx` |
| `/rmh-research/authors` | Researchers \| RMH Research | public | `app/routes/rmh-research/authors/index.tsx` |
| `/rmh-research/authors/:authorId` | redirects to `/rmh-research/search?kind=authors` | public | `app/routes/rmh-research/authors/$authorId.tsx` |
| `/rmh-research/authors/:authorId/works` | A researcher | public | `app/routes/rmh-research/authors/$authorId_.works.tsx` |
| `/rmh-research/credits` | redirects to `/rmh-research/sources` | public | `app/routes/rmh-research/credits.tsx` |
| `/rmh-research/fields` | Fields \| RMH Research | public | `app/routes/rmh-research/fields/index.tsx` |
| `/rmh-research/fields/:fieldId` | redirects to `/rmh-research/fields/$fieldId` | public | `app/routes/rmh-research/fields/$fieldId.tsx` |
| `/rmh-research/library` | Library \| RMH Research | public | `app/routes/rmh-research/library.tsx` |
| `/rmh-research/paper/:paperId` | redirects to `/rmh-research/search` | public | `app/routes/rmh-research/paper/$paperId.tsx` |
| `/rmh-research/paper/doi/*` | — | public | `app/routes/rmh-research/paper/doi/$.tsx` |
| `/rmh-research/psychology` | The psychology behind RMH \| RMH Research | public | `app/routes/rmh-research/psychology.tsx` |
| `/rmh-research/r-index` | redirects to `/rmh-research/authors/$authorId` | public | `app/routes/rmh-research/r-index.tsx` |
| `/rmh-research/read` | Read a PDF \| RMH Research | public | `app/routes/rmh-research/read/index.tsx` |
| `/rmh-research/read/:paperId` | redirects to `/rmh-research/read` | public | `app/routes/rmh-research/read/$paperId.tsx` |
| `/rmh-research/reports` | Reports \| RMH Research | public | `app/routes/rmh-research/reports/index.tsx` |
| `/rmh-research/reports/feature-leak` | — | public | `app/routes/rmh-research/reports/feature-leak.tsx` |
| `/rmh-research/reports/optimization` | Speed & Optimization \| RMH Research | public | `app/routes/rmh-research/reports/optimization.tsx` |
| `/rmh-research/search` | Search \| RMH Research | public | `app/routes/rmh-research/search.tsx` |
| `/rmh-research/sources` | Sources and credits \| RMH Research | public | `app/routes/rmh-research/sources.tsx` |
| `/rmh-research/topics` | Papers on a topic \| RMH Research | public | `app/routes/rmh-research/topics.tsx` |
| `/rmhbox` | — | sign-in | `app/routes/rmhbox/index.tsx` |
| `/rmhbox/:lobbyId` | — | sign-in | `app/routes/rmhbox/$lobbyId.tsx` |
| `/rmhbox/minigames` | RMH Box minigames | sign-in | `app/routes/rmhbox/minigames/index.tsx` |
| `/rmhbox/minigames/:minigameId/history` | — | sign-in | `app/routes/rmhbox/minigames/$minigameId/history.tsx` |
| `/rmhbox/players/:userId` | — | sign-in | `app/routes/rmhbox/players.$userId.tsx` |
| `/rmhcalculator` | RMH Calculator | sign-in | `app/routes/rmhcalculator.tsx` |
| `/rmhcharacters` | — | public | `app/routes/rmhcharacters.tsx` |
| `/rmhcode` | — | public | `app/routes/rmhcode/index.tsx` |
| `/rmhcode/auth` | — | public | `app/routes/rmhcode/auth.tsx` |
| `/rmhladder` | RMH Ladder \| Verified Early-Career Jobs | public | `app/routes/rmhladder/index.tsx` |
| `/rmhladder/:page` | How it works \| RMH Ladder | public | `app/routes/rmhladder/$page.tsx` |
| `/rmhladder/alerts` | — | sign-in | `app/routes/rmhladder/alerts.tsx` |
| `/rmhladder/companies` | — | admin | `app/routes/rmhladder/companies.tsx` |
| `/rmhladder/health` | — | admin | `app/routes/rmhladder/health.tsx` |
| `/rmhladder/insights` | — | sign-in | `app/routes/rmhladder/insights.tsx` |
| `/rmhladder/jobs` | Browse Jobs \| RMH Ladder | sign-in | `app/routes/rmhladder/jobs/index.tsx` |
| `/rmhladder/jobs/:jobId` | Job unavailable \| RMH Ladder | sign-in | `app/routes/rmhladder/jobs/$jobId.tsx` |
| `/rmhladder/offers` | — | sign-in | `app/routes/rmhladder/offers.tsx` |
| `/rmhladder/pipeline` | — | sign-in | `app/routes/rmhladder/pipeline.tsx` |
| `/rmhladder/referrals` | Referral Board \| RMH Ladder | sign-in | `app/routes/rmhladder/referrals.tsx` |
| `/rmhladder/resume` | — | sign-in | `app/routes/rmhladder/resume.tsx` |
| `/rmhladder/review` | — | admin | `app/routes/rmhladder/review.tsx` |
| `/rmhladder/settings` | — | sign-in | `app/routes/rmhladder/settings.tsx` |
| `/rmhmusic` | — | sign-in | `app/routes/rmhmusic/index.tsx` |
| `/rmhmusic/credits` | — | sign-in | `app/routes/rmhmusic/credits.tsx` |
| `/rmhmusic/daily` | — | sign-in | `app/routes/rmhmusic/daily.tsx` |
| `/rmhmusic/friends` | — | sign-in | `app/routes/rmhmusic/friends.tsx` |
| `/rmhmusic/history` | — | sign-in | `app/routes/rmhmusic/history.tsx` |
| `/rmhmusic/insights` | — | sign-in | `app/routes/rmhmusic/insights.tsx` |
| `/rmhmusic/lesson/:lessonId` | — | sign-in | `app/routes/rmhmusic/lesson.$lessonId.tsx` |
| `/rmhmusic/practice` | — | sign-in | `app/routes/rmhmusic/practice.tsx` |
| `/rmhmusic/r/:token` | A shared result \| RMH Music | public | `app/routes/rmhmusic_.r.$token.tsx` |
| `/rmhmusic/songs` | — | sign-in | `app/routes/rmhmusic/songs.index.tsx` |
| `/rmhmusic/songs/:songId` | — | sign-in | `app/routes/rmhmusic/songs.$songId.index.tsx` |
| `/rmhmusic/songs/:songId/edit` | — | sign-in | `app/routes/rmhmusic/songs.$songId.edit.tsx` |
| `/rmhmusic/songs/import` | — | sign-in | `app/routes/rmhmusic/songs.import.tsx` |
| `/rmhmusic/songs/new` | — | sign-in | `app/routes/rmhmusic/songs.new.tsx` |
| `/rmhmusic/songs/transcribe` | — | sign-in | `app/routes/rmhmusic/songs.transcribe.tsx` |
| `/rmhmusic/sprint` | — | sign-in | `app/routes/rmhmusic/sprint.tsx` |
| `/rmhmusic/today` | — | sign-in | `app/routes/rmhmusic/today.tsx` |
| `/rmhmusic/tuner` | — | sign-in | `app/routes/rmhmusic/tuner.tsx` |
| `/rmhstudy` | — | sign-in | `app/routes/rmhstudy/index.tsx` |
| `/rmhstudy/:roomId` | — | sign-in | `app/routes/rmhstudy/$roomId.tsx` |
| `/rmhstudy/history` | — | sign-in | `app/routes/rmhstudy/history.tsx` |
| `/rmhstudy/planner` | — | sign-in | `app/routes/rmhstudy/planner.tsx` |
| `/rmhtube` | — | sign-in | `app/routes/rmhtube/index.tsx` |
| `/rmhtube/:roomId` | — | sign-in | `app/routes/rmhtube/$roomId.tsx` |
| `/rmhtube/party/:roomId` | RMH Tube watch party | sign-in | `app/routes/rmhtube/party.$roomId.tsx` |
| `/rmhtype` | — | sign-in | `app/routes/rmhtype/index.tsx` |
| `/rmhtype/:roomId` | — | sign-in | `app/routes/rmhtype/$roomId.tsx` |
| `/rmhtype/challenges` | — | sign-in | `app/routes/rmhtype/challenges.tsx` |
| `/rmhtype/daily` | — | sign-in | `app/routes/rmhtype/daily.tsx` |
| `/rmhtype/lessons` | — | sign-in | `app/routes/rmhtype/lessons.index.tsx` |
| `/rmhtype/lessons/:lessonId` | — | sign-in | `app/routes/rmhtype/lessons.$lessonId.tsx` |
| `/rmhtype/multiplayer` | — | sign-in | `app/routes/rmhtype/multiplayer.tsx` |
| `/rmhtype/progress` | — | sign-in | `app/routes/rmhtype/progress.tsx` |
| `/rmhtype/solo` | — | sign-in | `app/routes/rmhtype/solo.tsx` |
| `/rmhtype/texts` | — | sign-in | `app/routes/rmhtype/texts.tsx` |
