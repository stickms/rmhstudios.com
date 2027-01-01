# Cloud saves

Worlds that a player keeps on their account, for games that run on the player's own machine and sign in with RMH Studios
([hosted-worlds.md](hosted-worlds.md#sign-in)). First user:
[Industrial Messiah](https://github.com/rmhstudios/industrial-messiah). This page is the contract between the site and a
game. Change both sides together.

A cloud save is private and has one player. A world that several people play in turn is a
[hosted world](hosted-worlds.md). The browser games of the site have saves of their own (`lib/game-saves/`), one small
JSON document each.

The code is in `lib/cloud-saves/`, the tables are `cloud_save` and `cloud_save_version`. The bytes of a save are in
object storage. The site never looks into them.

## What the site promises

- **No computer writes over another.** Every version has a number, and a new one names the version it was made from. If
  that is not the newest any more, the site refuses and says what is there. The game then asks its player.
- **A version is stored before anything makes way for it.** Its SHA-256 is checked on the way in and on the way out.
- **An update of the game can be taken back.** The last save of each of the three latest versions of the game stays,
  besides about a dozen older ones, close together at first and then further apart (`lib/cloud-saves/rules.ts`). A game
  with an older save format cannot replace a newer save.
- **Sending twice stores once.** If the answer is lost the game sends the same again.

What the game does for its part: it saves on its own disk first, sends in the background, and keeps what it replaces.

## API

Authorization, errors and limits are those of the [Worlds API](hosted-worlds.md#worlds-api): a bearer token with the
scope `worlds`, and `{ error, code }` for a refusal.

```ts
type CloudSaveVersion = {
  rev: number; // 1, 2, 3 …
  sha256: string;
  size: number;
  version: string; // of the game that wrote it
  format: number; // of its save format
  playedSeconds: number;
  device: string | null; // what kind of computer: "Windows"
  savedAt: string;
};
type CloudSave = CloudSaveVersion & { id: string; name: string; createdAt: string }; // with its newest version
```

| Call                                | Query                                                                                  | Answer                                               |
| ----------------------------------- | -------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| `GET /api/cloud-saves`              | `game`                                                                                 | `{ saves: CloudSave[] }`, the last played first      |
| `PUT /api/cloud-saves/$id/data`     | `game`, `name`, `base`, `sha256`, `version`, `format`, `seconds`, `device?`; the bytes | `{ save: CloudSave }`                                |
| `GET /api/cloud-saves/$id/data`     | `rev?`                                                                                 | the bytes, of the newest version without `rev`       |
| `GET /api/cloud-saves/$id/versions` |                                                                                        | `{ versions: CloudSaveVersion[] }`, the newest first |
| `DELETE /api/cloud-saves/$id`       |                                                                                        | `{ ok }`: off the account, with all versions         |

`name` comes with every version, so a world that gets another name is sent like one that was played on. `createdAt` is
when the account got the world first.

`$id` is 32 small hex digits that the game draws at random before it first sends a world. `base` is the `rev` the save
was made from, `0` for a world the account does not have yet.

| Code         | Status | When                                                                                    |
| ------------ | ------ | --------------------------------------------------------------------------------------- |
| `conflict`   | 409    | `base` is not the newest version. `save` in the answer is                               |
| `newer_save` | 409    | The newest version has a newer `format`. `save` in the answer is that one               |
| `full`       | 409    | The account has no room left, see "Limits"                                              |
| `not_found`  | 404    | No such save on this account. With `base` above 0: it was taken off on another computer |
| `damaged`    | 422    | The bytes do not have that `sha256`                                                     |
| `sign_in`    | 401    | No token, or one that has run out                                                       |
| `bad_input`  | 400    | Anything else that cannot be right                                                      |

Refusals are [counted](hosted-worlds.md#who-is-turned-away).

If the answer to a `PUT` is lost and the player has played on since, the next `PUT` gets a `conflict` with the game's
own save. So a game remembers the `sha256` of what it has sent without an answer, and goes on from that version when it
finds it there.

## Limits

A player may keep as many worlds as they like. A late world of Industrial Messiah has about 20 KB, half a megabyte with
all its versions. Only so that nobody fills the storage, an account ends at 1,000 worlds of a game and at 1 GB. A save
has 16 MB at most, and older versions of a world go first when they are larger than 64 MB together. Sixty saves a
minute, thirty downloads a minute, ten deletions a minute.

Deleting the account erases the saves, their versions and the files.
