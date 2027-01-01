# Harbours

Ships that carry goods from one world to another, for games that sign in with RMH Studios
([hosted-worlds.md](hosted-worlds.md#sign-in)). One crew loads what it has too much of and names what it wants, and the
other accepts, haggles or sends it back, whether or not the two ever play at the same time. First user:
[Industrial Messiah](https://github.com/rmhstudios/industrial-messiah). This page is the contract between the site and a
game. Change both sides together.

The code is in `lib/harbours/`, the tables are `harbour`, `harbour_route` and `harbour_voyage`. The site knows nothing
of goods except names and numbers. What may be loaded, and how much a world can take in, is up to the game.

## Whose harbour

- The **game draws the id** of a harbour, 32 hex digits, and keeps it in the save of its world. The first
  `PUT /api/harbours/$id` makes it.
- A harbour in a world of the player's own computer belongs to their account. One in a [hosted world](hosted-worlds.md)
  is spoken for by whoever hosts that world: every call names the `epoch` that `join` gave, and once somebody else hosts
  the site answers `not_host`.
- `after` names the harbour of the garden before, whose friends come along. It counts only when the harbour is new, and
  only if both are the same crew's. Offers of the garden before turn round at that moment.

**The code is the consent.** Whoever knows the code of a harbour can send ships there. It looks like the join code of a
world and opens nothing else. `part` ends it for both and gives the harbour that parted a new code.

## A voyage

`cargo` is what the ship carries and never changes. The terms are `take`, what of it stays there, and `pay`, what is
given for it. `rev` goes up with every word.

| `state`  | What it means                        | `wait`                         |
| -------- | ------------------------------------ | ------------------------------ |
| `open`   | `turn` says whose answer is awaited  | seconds until the ship arrives |
| `agreed` | the terms count                      | seconds until it is home again |
| `home`   | nothing changed hands, it comes back | seconds until it is home again |

- A ship sails ten minutes each way.
- The receiving side can answer once it is there. The sender can call it back at any time while it is `open`.
- An offer that nobody answers for a week turns round, and so does one whose other harbour is gone.
- After `agreed` the receiving side has `take`, and the sender gets `pay` and the rest of `cargo` once `wait` is 0.

## Nothing lost, nothing twice

Goods are always in one save or in one voyage. A game keeps this order:

1. **Set aside, save, then say.** What goes on a ship, or is offered as `pay`, leaves the stores first. The call goes
   out only after a save has it. After a crash the game says it again.
2. **Say it again as often as needed.** A voyage has an id that the game drew, and an answer names the `rev` it answers.
   Said twice, both count once and get the same reply.
3. **Unload, save, then `landed`.** The game writes down the ids it has unloaded. `landed` tells the site to forget the
   voyage, and it goes once both sides have said so.

`pay` that was set aside goes back to the stores when the voyage comes home, or when other terms were agreed.

## API

Authorization, errors and limits are those of the [Worlds API](hosted-worlds.md#worlds-api): a bearer token with the
scope `worlds`, and `{ error, code }` for a refusal. `error` is a text for the player. Every call answers the whole
state, so a game that missed one answer knows all of it from the next.

```ts
type Goods = Record<string, number>; // item to how many, 1 to 1,000,000, at most 8 kinds

type HarbourState = {
  harbour: { id: string; name: string; code: string };
  friends: {
    id: string;
    name: string;
    owner: string;
    about: unknown; // what its game last said, at most 4000 characters of JSON
    away: number; // seconds since its world was last open
  }[];
  voyages: {
    id: string;
    side: 'from' | 'to'; // from: this harbour sent it
    friend: string | null; // null: that harbour is gone
    friendName: string;
    cargo: Goods;
    take: Goods;
    pay: Goods;
    state: 'open' | 'agreed' | 'home';
    turn: 'from' | 'to';
    rev: number;
    wait: number; // seconds
  }[]; // those this harbour has not said `landed` for, the oldest first
};
```

All bodies of a harbour in a hosted world also carry `epoch`.

| Call                             | Body                                                                 | What it does                                                    |
| -------------------------------- | -------------------------------------------------------------------- | --------------------------------------------------------------- |
| `PUT /api/harbours/$id`          | `game`, `name`, `about`, `world?`, `after?`                          | The world is open. Again every half minute while it is          |
| `POST /api/harbours/$id/friends` | `code`                                                               | Ships may go between the two                                    |
| `POST /api/harbours/$id/part`    | `friend`                                                             | No more ships between them. Open offers turn round              |
| `POST /api/harbours/$id/voyages` | `id`, `to`, `cargo`, `pay`                                           | A ship sails. `pay` is what is wanted, and `{}` makes it a gift |
| `POST /api/harbours/$id/answer`  | `id`, `rev`, `say`: `agree`, `offer` with `take` and `pay`, or `end` | Answers the offer, or calls the ship back                       |
| `POST /api/harbours/$id/landed`  | `ids`                                                                | These are unloaded and saved                                    |

| Code         | Status | What the game should do                                        |
| ------------ | ------ | -------------------------------------------------------------- |
| `sign_in`    | 401    | Refresh the token, then ask to sign in                         |
| `not_found`  | 404    | The id belongs to somebody else: draw a new one                |
| `not_host`   | 409    | Somebody else hosts the world now: stop                        |
| `no_harbour` | 404    | No harbour has that code                                       |
| `no_friend`  | 409    | The route has ended. The goods go back to the stores           |
| `moved_on`   | 409    | The offer changed meanwhile: `PUT` again and show the new one  |
| `at_sea`     | 409    | The ship is not there yet                                      |
| `full`       | 409    | Too many harbours, friends, ships or words. `error` says which |
| `bad_input`  | 400    | A mistake in the game                                          |

Refusals are [counted](hosted-worlds.md#who-is-turned-away).

A harbour has at most 16 friends, 12 ships of its own that are not back, and 40 ships that wait for it. An offer goes to
and fro at most 20 times. One account has at most 200 harbours in a game,
and one hosted world at most 40 of them, because whoever hosts it makes them.

Tests: `lib/harbours/__tests__/rules.test.ts` for the rules, `testing/integration/harbours.test.ts` for the API.
