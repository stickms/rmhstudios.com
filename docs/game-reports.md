# Game reports

What Industrial Messiah sends the site about itself, and what the site keeps. This page is the contract between the site
and the game. Change both sides together. The privacy page (`/privacy`) tells players the same: change it too.

The game sends nothing unless the player has switched it on, with one switch for crash reports and another for play
statistics. Both endpoints are anonymous: send no cookie, no token and
no id. Every object is strict, so a field that is not listed here refuses the whole request with 400. Every field listed
is required. The schema is `lib/game-reports/schema.ts`.

| Answer | Means                                                    |
| ------ | -------------------------------------------------------- |
| 204    | Taken. No body. Also when the server's tables are full.  |
| 400    | Not what this page says. Do not send it again.           |
| 413    | The body is over 32 KB.                                  |
| 429    | Too many from this address. `Retry-After` is in seconds. |

## Crash reports

`POST /api/game/reports`, JSON, at most 10 an hour for each IP address. Send one after a game that broke off
(`kind: "broke"`) or after an error (`kind: "error"`).

| Field           | Form                                                           |
| --------------- | -------------------------------------------------------------- |
| `version`       | `x.y.z`, up to three digits each                               |
| `commit`        | up to 9 lowercase hex characters, or `""`                      |
| `os`            | text, at most 80                                               |
| `processor`     | text, at most 80                                               |
| `graphics`      | text, at most 120                                              |
| `driver`        | text, at most 80                                               |
| `preset`        | text, at most 20                                               |
| `kind`          | `"broke"` or `"error"`                                         |
| `seconds`       | whole number from 0: how long the game had run                 |
| `errors`        | at most 20 of `{ "text": …, "at": […] }`                       |
| `errors[].text` | at most 300 characters                                         |
| `errors[].at`   | the call list, at most 30 texts of at most 200 characters each |

Lengths are counted in UTF-16 units. The whole body must fit in 32 KB, so cut the list before the server refuses it.

Take out names, worlds and addresses before sending. The server scrubs again before it stores anything
(`lib/game-reports/scrub.server.ts`): the name in `C:\Users\NAME`, `/home/NAME` and `/Users/NAME`, e-mail addresses,
IPv4, IPv6 and MAC addresses. `res://` and `user://` paths are left as they are, and so is a `driver` that is only a
version number. The server cannot know a world's or a player's name in an error's text.

### What is kept

Reports are grouped by their kind, the first error's text (numbers blurred) and its first frame. A group holds a count,
the first and last time and version, a count for each of at most 20 versions, and the newest report. There are at most
1,000 groups: while that many exist, a report of a new kind is dropped and known ones still count. A group not reported
for 89 days is deleted by the daily job `game-reports.prune`, so nothing is older than 90 days.

## Play statistics

`POST /api/game/play`, JSON, at most 30 an hour for each IP address. Send one after a session.

| Field     | Form                                                                     |
| --------- | ------------------------------------------------------------------------ |
| `version` | `x.y.z`                                                                  |
| `commit`  | up to 9 lowercase hex characters, or `""`                                |
| `os`      | text, at most 80                                                         |
| `preset`  | text, at most 20                                                         |
| `minutes` | whole number, 1 to 1440                                                  |
| `fps`     | whole number, 0 to 1000                                                  |
| `slow`    | whole number, 0 to 1000: the fps of the slowest 1 in 100                 |
| `crew`    | whole number, 1 to 8                                                     |
| `planet`  | whole number, 1 to 100                                                   |
| `guide`   | at most 60 of `{ "step": …, "at": … }`, only steps finished this session |

`step` matches `[a-z0-9_]{1,40}`. `at` is the playing time in whole seconds at which the step was finished. A step that
is said twice counts once.

### What is kept

Only sums, never a row for a session. By day (UTC), version and preset: sessions, minutes, and the sums of `fps`,
`slow`, `crew` and `planet`. By day, version and step: how many finished it, in buckets of playing time from under 5
minutes to over a day. `os` and `commit` are not kept. A day takes at most 200 rows of sums and 3,000 of steps: after
that, what is not there yet is dropped. Days older than 400 are deleted by `game-reports.prune`.

## The IP address

It counts the rate limit, in the memory of the web process, and is neither stored nor logged by the application. Each web
process counts by itself. The web server and the CDN in front of the site see the address as they do for every request.

## Reading them

`/admin/industrial-messiah`, for admins: the crash groups with a version filter, the newest report of each and its call
list, and resolve. Under _Play_: sessions and minutes by version, average and slow fps by preset, and the guide as a
funnel with each step's median playing time. The steps are in the order of that median, since the site does not know the
guide's order. The crash tab reads `GET /api/admin/game-reports?version=` (the 50 groups reported last) and resolves with
`PATCH` `{ id, resolved }`; the statistics come from `GET /api/admin/game-reports/play?version=`. A resolved group that is reported again is marked regressed.
